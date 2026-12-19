use crate::{blueiris::{Client,Camera,Error},config::Config,replay::{Frame,History},servers::{self,Profile,Passwords,PRIMARY},monitor::{ServerHealth,Health},alerts::{self,Alert},security::Ptz};
use bytes::Bytes;
use std::{collections::{HashMap,HashSet},sync::{Arc,Mutex},time::{Duration,Instant}};
use tokio::{task::JoinHandle,time::sleep,sync::mpsc};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;
#[derive(Default,Clone,PartialEq)]
pub struct View{pub hidden:HashSet<String>,pub focus:Option<String>,pub widths:HashMap<String,u32>,pub minimized:bool,pub ptz_focus:HashSet<String>}
pub struct State{pub cameras:Vec<Camera>,pub aspect:f32,pub connected:bool,pub failure:Option<String>,pub warning:Option<String>,pub latest:HashMap<String,Frame>,pub errors:HashMap<String,String>,pub history:History,pub count:u64,pub network_bytes:u64,pub view:View,pub servers:HashMap<String,ServerHealth>,pub health:Health,pub alerts:alerts::Store,pub thumbnail:Option<(String,Result<Bytes,String>)>,pub control_message:Option<String>}
enum Control{Ptz(String,Ptz,Instant),Thumbnail(Alert)}
pub struct Engine{pub state:Arc<Mutex<State>>,cancel:CancellationToken,tasks:HashMap<String,(CancellationToken,JoinHandle<()>)>,controls:HashMap<String,mpsc::Sender<Control>>}
impl Engine{
    pub fn start(rt:&tokio::runtime::Runtime,c:Config,password:Option<Zeroizing<String>>,mut passwords:Passwords,auto_only:bool,ctx:eframe::egui::Context)->Self{
        let state=Arc::new(Mutex::new(State{cameras:vec![],aspect:16./9.,connected:false,failure:None,warning:None,latest:HashMap::new(),errors:HashMap::new(),history:History::new(c.memory*1048576,Duration::from_secs(if c.replay{c.minutes*60}else{0})),count:0,network_bytes:0,view:View{hidden:c.hidden.clone(),..View::default()},servers:HashMap::new(),health:HashMap::new(),alerts:Default::default(),thumbnail:None,control_message:None}));
        let mut engine=Self{state,cancel:CancellationToken::new(),tasks:HashMap::new(),controls:HashMap::new()};
        if c.primary_enabled&&!c.url.is_empty(){if let Some(password)=password{engine.start_server(rt,&c,servers::primary_profile(&c),Some(password),ctx.clone());}}
        for p in &c.servers{if p.enabled&&(!auto_only||p.auto_connect)&&!p.url.is_empty(){engine.start_server(rt,&c,p.clone(),passwords.remove(&p.id),ctx.clone());}}
        engine
    }
    pub fn start_server(&mut self,rt:&tokio::runtime::Runtime,c:&Config,profile:Profile,password:Option<Zeroizing<String>>,ctx:eframe::egui::Context){
        if profile.url.is_empty(){return}
        self.stop_server(&profile.id);
        let id=profile.id.clone();let token=self.cancel.child_token();let (tx,rx)=mpsc::channel(8);
        self.controls.insert(id.clone(),tx);
        self.state.lock().unwrap().servers.insert(id.clone(),ServerHealth{name:profile.name.clone(),status:"Connecting".into(),..Default::default()});
        let task=rt.spawn(supervise(profile,password,c.clone(),self.state.clone(),token.clone(),ctx,rx));
        self.tasks.insert(id,(token,task));
    }
    pub fn stop_server(&mut self,id:&str){
        if let Some((token,task))=self.tasks.remove(id){token.cancel();task.abort();}
        self.controls.remove(id);
        let mut s=self.state.lock().unwrap();
        s.cameras.retain(|cam|cam.server!=id);
        let keep=|key:&str|servers::split_camera(key).is_none_or(|(server,_)|server!=id);
        s.latest.retain(|k,_|keep(k));s.errors.retain(|k,_|keep(k));s.health.retain(|k,_|keep(k));s.alerts.new.retain(|a|a.server!=id);
        if let Some(h)=s.servers.get_mut(id){h.status="Disconnected".into();h.connected=false;h.account_ptz=false;}
        s.connected=s.servers.values().any(|h|h.connected);
    }
    pub fn minimized(&self,minimized:bool){self.state.lock().unwrap().view.minimized=minimized;}
    pub fn view(&self,mut view:View){let mut s=self.state.lock().unwrap();view.minimized=s.view.minimized;if s.view!=view{s.latest.retain(|id,_|!view.hidden.contains(id));s.view=view;}}
    pub fn ptz(&self,key:&str,command:Ptz)->bool{let Some((server,_))=servers::split_camera(key)else{return false};self.controls.get(server).is_some_and(|tx|tx.try_send(Control::Ptz(key.into(),command,Instant::now())).is_ok())}
    pub fn thumbnail(&self,alert:Alert)->bool{self.controls.get(&alert.server).is_some_and(|tx|tx.try_send(Control::Thumbnail(alert)).is_ok())}
}
impl Drop for Engine{fn drop(&mut self){self.cancel.cancel();for (_,task) in self.tasks.values(){task.abort();}}}
fn server_status(state:&Mutex<State>,id:&str,status:&str,connected:bool){
    let mut s=state.lock().unwrap();if let Some(h)=s.servers.get_mut(id){h.status=status.into();h.connected=connected;}
    s.connected=s.servers.values().any(|h|h.connected);
}
async fn supervise(profile:Profile,password:Option<Zeroizing<String>>,base:Config,state:Arc<Mutex<State>>,token:CancellationToken,ctx:eframe::egui::Context,mut rx:mpsc::Receiver<Control>){
    let c=profile.config(&base);let entered=password.is_some();let password=match password{
        Some(p)=>p,
        None=>{let p=profile.clone();let b=base.clone();match tokio::task::spawn_blocking(move||if p.id==PRIMARY{crate::credentials::load(&p.config(&b))}else{crate::credentials::profile_load(&p,&b)}).await{
            Ok(Ok(Some(p)))=>p,Ok(Ok(None))=>Zeroizing::new(String::new()),_=>{server_status(&state,&profile.id,"Credential store unavailable",false);ctx.request_repaint();return;}
        }}
    };
    let client=match Client::new(&c,password.clone()){Ok(c)=>Arc::new(c),Err(_)=>{server_status(&state,&profile.id,"Invalid connection settings",false);ctx.request_repaint();return;}};
    let mut tries=0u32;
    let (mut cameras,aspect)=loop{
        let result=tokio::select!{_=token.cancelled()=>return,r=client.cameras()=>r};
        match result{
            Ok(v)=>break v,
            Err(e) if e.message.contains("network or TLS")||e.message.starts_with("Blue Iris HTTP 5")=>{
                tries=(tries+1).min(6);{let mut s=state.lock().unwrap();if let Some(h)=s.servers.get_mut(&profile.id){h.retries+=1;h.status="Retrying connection".into();}}
                ctx.request_repaint();tokio::select!{_=token.cancelled()=>return,_=sleep(Duration::from_millis((500u64<<tries).min(30000)))=>{}}
            }
            Err(_)=>{server_status(&state,&profile.id,"Authentication or discovery failed",false);ctx.request_repaint();return;}
        }
    };
    {
        let mut s=state.lock().unwrap();if token.is_cancelled(){return}
        cameras.truncate(servers::MAX_CAMERAS.saturating_sub(s.cameras.len()));
        for cam in &mut cameras{cam.server=profile.id.clone();cam.id=servers::camera_key(&profile.id,&cam.remote);}
        if cameras.is_empty(){if let Some(h)=s.servers.get_mut(&profile.id){h.status="No accessible cameras or global camera limit reached".into();}ctx.request_repaint();return}
        s.cameras.extend(cameras.clone());if s.cameras.iter().all(|cam|cam.server==profile.id){s.aspect=aspect;}else{s.aspect=16./9.;}
        if let Some(h)=s.servers.get_mut(&profile.id){h.connected=true;h.status="Connected".into();h.connected_at=Some(Instant::now());h.account_ptz=client.account_ptz();h.last_metadata=Some(Instant::now());}
        s.connected=true;
    }
    ctx.request_repaint();
    if entered&&profile.remember&&profile.id!=PRIMARY&&!token.is_cancelled(){
        let p=profile.clone();let b=base.clone();let password=password.clone();
        // Each vault entry also validates server URL and username on retrieval.
        let result=tokio::task::spawn_blocking(move||crate::credentials::profile_save(&p,&b,&password)).await;
        if !matches!(result,Ok(Ok(()))){server_status(&state,&profile.id,"Connected; credential save failed",true);}
    }
    drop(password);
    let mut workers=tokio::task::JoinSet::new();
    for cam in cameras{
        let capture_config=servers::effective(&base,&profile.id,&cam.id);
        let cap=servers::pixel_cap(&base,&profile.id,&cam.id);
        workers.spawn(camera_loop(client.clone(),capture_config,cam.id,cam.remote,[cam.width,cam.height],cap,state.clone(),token.clone(),ctx.clone()));
    }
    workers.spawn(metadata(client.clone(),profile.clone(),base.clone(),state.clone(),token.clone(),ctx.clone()));
    if base.monitoring.alerts_enabled&&profile.alerts{workers.spawn(alert_loop(client.clone(),profile.clone(),base.monitoring.alerts_seconds,state.clone(),token.clone(),ctx.clone()));}
    let mut last_ptz:Option<Instant>=None;
    loop{
        let cmd=tokio::select!{_=token.cancelled()=>break,x=rx.recv()=>match x{Some(x)=>x,None=>break}};
        match cmd{
            Control::Thumbnail(alert)=>{
                let result=tokio::select!{_=token.cancelled()=>break,r=client.thumbnail(&alert.path)=>r.map_err(|_|"Alert image unavailable.".into())};
                state.lock().unwrap().thumbnail=Some((alert.key,result));ctx.request_repaint();
            }
            Control::Ptz(key,command,queued)=>{
                if queued.elapsed()>Duration::from_secs(1){continue}
                if last_ptz.is_some_and(|t|t.elapsed()<Duration::from_millis(250)){continue}
                last_ptz=Some(Instant::now());
                let target={let s=state.lock().unwrap();s.cameras.iter().find(|cam|cam.id==key&&cam.server==profile.id&&s.view.ptz_focus.contains(&cam.id)).map(|cam|(cam.remote.clone(),cam.status.ptz&&cam.status.fresh(base.monitoring.metadata_seconds)))};
                if let Some((remote,capable))=target{
                    let r=tokio::select!{_=token.cancelled()=>break,r=client.ptz_step(&remote,command,base.read_only,profile.ptz,capable)=>r};
                    state.lock().unwrap().control_message=Some(if r.is_ok(){"PTZ command accepted".into()}else{"PTZ denied or failed".into()});ctx.request_repaint();
                }
            }
        }
    }
    workers.abort_all();
}
async fn metadata(client:Arc<Client>,p:Profile,base:Config,state:Arc<Mutex<State>>,token:CancellationToken,ctx:eframe::egui::Context){
    loop{
        tokio::select!{_=token.cancelled()=>return,_=sleep(Duration::from_secs(base.monitoring.metadata_seconds))=>{}}
        let start=Instant::now();let result=tokio::select!{_=token.cancelled()=>return,r=client.cameras()=>r};
        {let mut s=state.lock().unwrap();if token.is_cancelled(){return}
        match result{
            Ok((cams,_))=>{
                for cam in s.cameras.iter_mut().filter(|cam|cam.server==p.id){if let Some(new)=cams.iter().find(|new|new.remote==cam.remote){cam.status=new.status.clone();}else{cam.status=Default::default();}}
                if let Some(h)=s.servers.get_mut(&p.id){h.last_metadata=Some(Instant::now());h.latency_ms=start.elapsed().as_millis()as u64;h.account_ptz=client.account_ptz();h.status="Connected".into();h.connected=true;}
            }
            Err(_)=>{for cam in s.cameras.iter_mut().filter(|cam|cam.server==p.id){cam.status=Default::default();}if let Some(h)=s.servers.get_mut(&p.id){h.status="Metadata unavailable; retrying".into();h.account_ptz=false;h.retries+=1;}}
        }
        }ctx.request_repaint();
    }
}
async fn alert_loop(client:Arc<Client>,p:Profile,seconds:u64,state:Arc<Mutex<State>>,token:CancellationToken,ctx:eframe::egui::Context){
    let mut initialized=false;
    loop{
        let now=chrono::Utc::now().timestamp();
        let since=now-if initialized{300}else{86400};
        let result=tokio::select!{_=token.cancelled()=>return,r=client.alert_list(&p.id,since)=>r};
        if let Ok(mut items)=result{
            // Old events remain browsable, but only recent previously unseen events notify.
            if initialized{items.retain(|a|a.date>=now-300);}
            let mut s=state.lock().unwrap();s.alerts.merge(items,initialized);drop(s);initialized=true;ctx.request_repaint();
        }else{initialized=false;}
        tokio::select!{_=token.cancelled()=>return,_=sleep(Duration::from_secs(seconds))=>{}}
    }
}
fn settings(state:&Mutex<State>,id:&str,c:&Config)->(bool,u32,Duration){
    let s=state.lock().unwrap();let focused=s.view.focus.as_deref()==Some(id);let background=s.view.focus.as_deref().is_some_and(|f|f!=id);
    (s.view.hidden.contains(id)||(s.view.minimized&&c.pause_minimized&&!c.replay),s.view.widths.get(id).copied().unwrap_or(0),c.capture_interval(focused,background))
}
fn save(state:&Mutex<State>,id:&str,data:Bytes,raw:Option<[u32;2]>,transport:&'static str,replay:bool,ctx:&eframe::egui::Context){
    let mut s=state.lock().unwrap();if s.view.hidden.contains(id)||!s.cameras.iter().any(|c|c.id==id){return}
    let time=Instant::now();let h=s.health.entry(id.into()).or_default();h.frames+=1;h.last_frame=Some(time);h.consecutive=0;h.transport=transport;
    if transport=="H264 HW"{h.video_detail.clear();}
    s.count+=1;let repaint=!s.view.minimized&&s.view.focus.as_deref().is_none_or(|f|f==id);
    let f=Frame{sequence:s.count,time,data,raw,transport};s.latest.insert(id.into(),f.clone());if replay{s.history.add(id,f);}s.errors.remove(id);drop(s);if repaint{ctx.request_repaint();}
}
fn received(state:&Mutex<State>,id:&str,n:usize){let mut s=state.lock().unwrap();if !s.cameras.iter().any(|c|c.id==id){return}s.network_bytes=s.network_bytes.saturating_add(n as u64);let h=s.health.entry(id.into()).or_default();h.bytes=h.bytes.saturating_add(n as u64);}
async fn capture(client:&Client,c:&Config,id:&str,remote:&str,state:&Mutex<State>,ctx:&eframe::egui::Context,width:u32)->Result<(),Error>{
    if c.mode!="mjpeg"{let data=client.jpeg(remote,width,c.quality).await?;received(state,id,data.len());save(state,id,data,None,if c.mode=="h264"{"JPEG fallback"}else{"JPEG"},c.replay,ctx);return Ok(())}
    let mut stream=client.mjpeg(remote).await?;let mut last:Option<Instant>=None;
    loop{let data=stream.next().await?;received(state,id,data.len());let (hidden,_,delay)=settings(state,id,c);if hidden{return Ok(())}
        let now=Instant::now();if last.is_none_or(|t|now.saturating_duration_since(t)>=delay){save(state,id,data,None,"MJPEG",c.replay,ctx);last=Some(now)}}
}
async fn capture_h264(client:&Client,c:&Config,id:&str,remote:&str,source:[u32;2],cap:u32,state:&Mutex<State>,ctx:&eframe::egui::Context,width:u32)->Result<(),Error>{
    let _slot=crate::video::SLOTS.try_acquire().map_err(|_|crate::video::failure("Hardware stream limit reached."))?;
    let size=crate::video::size(source,width,cap);
    let decoder=crate::video::Decoder::start(size)?;
    let response=client.h264(remote).await?;
    let mut last:Option<Instant>=None;
    let started=Instant::now();
    decoder.run(response,|n|received(state,id,n),|data|{
        let (hidden,requested,delay)=settings(state,id,c);
        if hidden{return false}
        // Avoid reopening on small resize jitter. Restart on a meaningful layout change.
        if started.elapsed()>=Duration::from_secs(5){
            let target=crate::video::size(source,requested,cap);
            if target[0].abs_diff(size[0])>128&&(target[0] as f32>size[0] as f32*1.5||size[0] as f32>target[0] as f32*1.5){return false}
        }
        let now=Instant::now();
        if last.is_none_or(|t|now.saturating_duration_since(t)>=delay){
            save(state,id,Bytes::copy_from_slice(data),Some(size),"H264 HW",c.replay,ctx);
            last=Some(now);
        }
        true
    }).await
}
async fn wait_hidden(state:&Mutex<State>,id:&str,c:&Config){loop{if settings(state,id,c).0{return}sleep(Duration::from_millis(150)).await;}}
async fn camera_loop(client:Arc<Client>,c:Config,id:String,remote:String,source:[u32;2],cap:u32,state:Arc<Mutex<State>>,token:CancellationToken,ctx:eframe::egui::Context){
    let mut failures=0u32;let mut next_video=Instant::now();
    loop{
        let (hidden,width,mut delay)=settings(&state,&id,&c);
        if hidden{tokio::select!{_=token.cancelled()=>return,_=sleep(Duration::from_millis(200))=>{}};continue}
        state.lock().unwrap().health.entry(id.clone()).or_default().requested_width=width;
        let session=client.session().await;let started=Instant::now();let attempt_video=c.mode=="h264"&&started>=next_video;
        let result=tokio::select!{_=token.cancelled()=>return,_=wait_hidden(&state,&id,&c)=>{continue},r=async{if attempt_video{capture_h264(&client,&c,&id,&remote,source,cap,&state,&ctx,width).await}else{capture(&client,&c,&id,&remote,&state,&ctx,width).await}}=>r};
        match result{
            Ok(())=>{failures=0;delay=delay.saturating_sub(started.elapsed());}
            Err(error) if attempt_video&&!error.auth=>{
                next_video=Instant::now()+crate::video::RETRY;
                {let mut s=state.lock().unwrap();let h=s.health.entry(id.clone()).or_default();h.video_detail=error.message;}
                ctx.request_repaint();continue;
            }
            Err(error)=>{
                {let mut s=state.lock().unwrap();s.errors.insert(id.clone(),if error.auth{"Session expired; retrying".into()}else{"Feed unavailable; retrying".into()});let h=s.health.entry(id.clone()).or_default();h.errors+=1;h.consecutive=h.consecutive.saturating_add(1);}
                ctx.request_repaint();
                if error.auth{let r=tokio::select!{_=token.cancelled()=>return,r=client.login(Some(&session))=>r};if r.is_err(){state.lock().unwrap().errors.insert(id.clone(),"Login failed; retrying".into());}}
                failures=(failures+1).min(6);delay=Duration::from_millis((500u64<<failures).min(30000));
            }
        }
        tokio::select!{_=token.cancelled()=>return,_=sleep(delay)=>{}}
    }
}
