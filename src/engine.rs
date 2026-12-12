use crate::{blueiris::{Client,Camera,Error},config::Config,replay::{Frame,History}};
use bytes::Bytes;
use std::{collections::{HashMap,HashSet},sync::{Arc,Mutex},time::{Duration,Instant}};
use tokio::{task::JoinHandle,time::sleep};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;
#[derive(Default,Clone,PartialEq)]
pub struct View{pub hidden:HashSet<String>,pub focus:Option<String>,pub widths:HashMap<String,u32>}
pub struct State{pub cameras:Vec<Camera>,pub aspect:f32,pub connected:bool,pub failure:Option<String>,pub warning:Option<String>,pub latest:HashMap<String,Frame>,pub errors:HashMap<String,String>,pub history:History,pub count:u64,pub view:View}
pub struct Engine{pub state:Arc<Mutex<State>>,cancel:CancellationToken,task:JoinHandle<()>}
impl Engine{
    pub fn start(rt:&tokio::runtime::Runtime,c:Config,password:Zeroizing<String>,remember:bool,ctx:eframe::egui::Context)->Self{
        let state=Arc::new(Mutex::new(State{cameras:vec![],aspect:16./9.,connected:false,failure:None,warning:None,latest:HashMap::new(),errors:HashMap::new(),history:History::new(c.memory*1048576,Duration::from_secs(if c.replay{c.minutes*60}else{0})),count:0,view:View{hidden:c.hidden.clone(),..View::default()}}));
        let cancel=CancellationToken::new();let token=cancel.clone();let shared=state.clone();
        let task=rt.spawn(async move{
            let result=tokio::select!{
                _=token.cancelled()=>return,
                result=async{
                    let client=Arc::new(Client::new(&c,password.clone())?);
                    let (cameras,aspect)=client.cameras().await?;
                    if cameras.is_empty(){return Err(Error{auth:false,message:"No accessible cameras.".into()})}
                    Ok((client,cameras,aspect))
                }=>result
            };
            match result{
                Err(e)=>{shared.lock().unwrap().failure=Some(e.message);ctx.request_repaint();}
                Ok((client,cameras,aspect))=>{
                    {let mut s=shared.lock().unwrap();s.cameras=cameras.clone();s.aspect=aspect;s.connected=true;}
                    ctx.request_repaint();
                    let mut tasks=tokio::task::JoinSet::new();
                    if remember && c.remember_credentials{
                        let (config,ctx,state)=(c.clone(),ctx.clone(),shared.clone());
                        tasks.spawn(async move{
                            let saved=tokio::task::spawn_blocking(move||crate::credentials::save(&config,&password)).await;
                            if !matches!(saved,Ok(Ok(()))){state.lock().unwrap().warning=Some("Connected, but secure password storage failed.".into());ctx.request_repaint();}
                        });
                    }else{drop(password)}
                    for cam in cameras{
                        tasks.spawn(camera_loop(client.clone(),c.clone(),cam.id,shared.clone(),token.clone(),ctx.clone()));
                    }
                    token.cancelled().await;tasks.abort_all();
                }
            }
        });
        Self{state,cancel,task}
    }
    pub fn view(&self,view:View){let mut s=self.state.lock().unwrap();if s.view!=view{s.latest.retain(|id,_|!view.hidden.contains(id));s.view=view;}}
}
impl Drop for Engine{fn drop(&mut self){self.cancel.cancel();self.task.abort();}}
fn settings(state:&Mutex<State>,id:&str,c:&Config)->(bool,u32,Duration){
    let s=state.lock().unwrap();
    (s.view.hidden.contains(id),s.view.widths.get(id).copied().unwrap_or(0),
        Duration::from_millis(c.interval+if s.view.focus.as_deref().is_some_and(|f|f!=id){1000}else{0}))
}
fn save(state:&Mutex<State>,id:&str,data:Bytes,ctx:&eframe::egui::Context){
    let mut s=state.lock().unwrap();if s.view.hidden.contains(id){return}
    s.count+=1;
    let f=Frame{sequence:s.count,time:Instant::now(),data};s.latest.insert(id.into(),f.clone());s.history.add(id,f);s.errors.remove(id);drop(s);ctx.request_repaint();
}
async fn capture(client:&Client,c:&Config,id:&str,state:&Mutex<State>,ctx:&eframe::egui::Context,width:u32)->Result<(),Error>{
    if c.mode!="mjpeg"{save(state,id,client.jpeg(id,width,c.quality).await?,ctx);return Ok(())}
    let mut stream=client.mjpeg(id).await?;
    let mut last:Option<Instant>=None;
    loop{
        let data=stream.next().await?;
        let (hidden,_,delay)=settings(state,id,c);if hidden{return Ok(())}
        let now=Instant::now();
        if last.is_none_or(|t|now.saturating_duration_since(t)>=delay){save(state,id,data,ctx);last=Some(now)}
    }
}
async fn wait_hidden(state:&Mutex<State>,id:&str){
    loop{if state.lock().unwrap().view.hidden.contains(id){return}sleep(Duration::from_millis(150)).await;}
}
async fn camera_loop(client:Arc<Client>,c:Config,id:String,state:Arc<Mutex<State>>,token:CancellationToken,ctx:eframe::egui::Context){
    let mut failures=0u32;
    loop{
        let (hidden,width,mut delay)=settings(&state,&id,&c);
        if hidden{tokio::select!{_=token.cancelled()=>return,_=sleep(Duration::from_millis(200))=>{}};continue}
        let session=client.session().await;
        let result=tokio::select!{
            _=token.cancelled()=>return,
            _=wait_hidden(&state,&id)=>{continue},
            r=capture(&client,&c,&id,&state,&ctx,width)=>r
        };
        match result{
            Ok(())=>failures=0,
            Err(error)=>{
                state.lock().unwrap().errors.insert(id.clone(),if error.auth{"Session expired; retrying".into()}else{"Feed unavailable; retrying".into()});ctx.request_repaint();
                if error.auth{
                    let r=tokio::select!{_=token.cancelled()=>return,r=client.login(Some(&session))=>r};
                    if r.is_err(){state.lock().unwrap().errors.insert(id.clone(),"Login failed; retrying".into());}
                }
                failures=(failures+1).min(6);delay=Duration::from_millis((500u64<<failures).min(30000));
            }
        }
        tokio::select!{_=token.cancelled()=>return,_=sleep(delay)=>{}}
    }
}
