use crate::{config::{Config,server_url,valid_time,is_night},diagnostics::{Diagnostics,set_autostart},vault_worker::{Vault,Reply},decoder::{Pool,Job,Signature},engine::{Engine,View},blueiris::Camera,replay::Frame};
use eframe::egui::{self,Color32,Pos2,Rect,Vec2,TextureHandle,Align2,FontId,Stroke,StrokeKind,Sense,Key};
use std::{collections::{HashMap,HashSet},time::{Duration,Instant}};
use zeroize::{Zeroize,Zeroizing};
struct Tile{texture:Option<TextureHandle>,shown:Option<Signature>,pending:Option<Signature>,bad:bool}
impl Default for Tile{fn default()->Self{Self{texture:None,shown:None,pending:None,bad:false}}}
pub struct App{
    config:Config,draft:Config,password:Zeroizing<String>,settings:bool,settings_tab:usize,
    rt:tokio::runtime::Runtime,engine:Option<Engine>,pool:Pool,tiles:HashMap<String,Tile>,
    generation:u64,focus:Option<String>,delay:f32,paused:Option<Instant>,fullscreen:bool,borderless:bool,
    message:String,settings_error:String,geometry_saved:Instant,chrome_set:bool,
    vault:Vault,pending_password:Option<Zeroizing<String>>,diagnostics:Diagnostics,
    last_saved_geometry:String,last_activity:Instant,render_replay:bool,was_minimized:bool,
}
impl App{
    pub fn new(cc:&eframe::CreationContext<'_>,config:Config,warning:Option<String>)->Self{
        let mut visuals=egui::Visuals::dark();
        visuals.panel_fill=Color32::from_gray(21);visuals.window_fill=Color32::from_gray(31);
        visuals.extreme_bg_color=Color32::from_gray(13);visuals.widgets.inactive.bg_fill=Color32::from_gray(48);
        visuals.widgets.hovered.bg_fill=Color32::from_gray(66);
        cc.egui_ctx.set_visuals(visuals);
        let rt=tokio::runtime::Builder::new_multi_thread().enable_all().worker_threads(2).build().expect("network runtime");
        let pool=Pool::new(cc.egui_ctx.clone());
        let vault=Vault::new(cc.egui_ctx.clone());let last_saved_geometry=config.geometry.clone();let startup_fullscreen=config.startup_fullscreen;
        let mut app=Self{draft:config.clone(),config,password:Zeroizing::new(String::new()),settings:true,settings_tab:0,rt,engine:None,pool,tiles:HashMap::new(),generation:0,focus:None,delay:0.,paused:None,fullscreen:startup_fullscreen,borderless:false,message:warning.unwrap_or_else(||"Open Settings to connect.".into()),settings_error:String::new(),geometry_saved:Instant::now(),chrome_set:false,vault,pending_password:None,diagnostics:Diagnostics::new(),last_saved_geometry,last_activity:Instant::now(),render_replay:false,was_minimized:false};
        if app.config.always_on_top{cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));}
        if app.config.remember_credentials&&!app.config.url.is_empty(){
            app.settings=false;app.message="Loading saved credentials...".into();app.vault.load(app.config.clone(),true);
        }
        app
    }
    fn persist(&mut self){match self.config.save(){Ok(())=>self.last_saved_geometry=self.config.geometry.clone(),Err(_)=>self.message="Settings could not be saved.".into()}}
    fn invalidate_render(&mut self){self.generation=self.generation.wrapping_add(1);self.pool.clear();self.tiles.clear();}
    fn disconnect(&mut self){self.vault.invalidate();self.pending_password=None;self.engine=None;self.invalidate_render();self.focus=None;self.live();self.diagnostics.event("Disconnected");self.message="Disconnected. Replay and active session cleared.".into();}
    fn connect(&mut self,password:Zeroizing<String>,remember:bool,ctx:&egui::Context){
        self.disconnect();self.message="Connecting to Blue Iris...".into();
        if remember&&self.config.remember_credentials{self.pending_password=Some(password.clone());}
        self.diagnostics.event("Connecting");self.engine=Some(Engine::start(&self.rt,self.config.clone(),password,ctx.clone()));
    }
    fn open_settings(&mut self){if self.engine.is_none(){self.vault.invalidate();}self.last_activity=Instant::now();self.draft=self.config.clone();self.password.zeroize();self.settings_error.clear();self.settings=true;}
    fn live(&mut self){if self.paused.is_some()||self.delay>0.{self.invalidate_render();}self.delay=0.;self.paused=None;}
    fn pause(&mut self,available:f32){if available<=0.{return}let now=Instant::now();if let Some(t)=self.paused.take(){self.delay=now.saturating_duration_since(t).as_secs_f32()}else{self.paused=now.checked_sub(Duration::from_secs_f32(self.delay.max(0.)))}}
    fn step(&mut self,amount:f32,available:f32){if available<=0.{return}let delay=self.paused.take().map(|t|t.elapsed().as_secs_f32()).unwrap_or(self.delay);self.delay=(delay+amount).clamp(0.,available);self.invalidate_render();}
    fn toggle_full(&mut self,ctx:&egui::Context){self.fullscreen=!self.fullscreen;ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));}
    fn toggle_border(&mut self,ctx:&egui::Context){if self.fullscreen{self.toggle_full(ctx)}self.borderless=!self.borderless;ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!self.borderless));self.chrome_set=false;}
    fn apply(&mut self,reconnect:bool,ctx:&egui::Context){
        self.draft.clamp();
        if !valid_time(&self.draft.night_start)||!valid_time(&self.draft.night_end){self.settings_error="Night schedule must use HH:MM.".into();return}
        if !reconnect && !self.config.same_capture(&self.draft){self.settings_error="Use Connect / Reconnect for connection or capture changes.".into();return}
        let mut password=Zeroizing::new(String::new());
        if reconnect{
            match server_url(&self.draft.url){Ok(u)=>self.draft.url=u.to_string(),Err(e)=>{self.settings_error=e;return}}
            password=Zeroizing::new(std::mem::take(&mut *self.password));
            // Credential operations are serialized on a background worker.
        }
        if self.draft.start_with_windows!=self.config.start_with_windows{
            if let Err(err)=set_autostart(self.draft.start_with_windows){self.settings_error=err;return}
        }
        self.config=self.draft.clone();self.password.zeroize();self.focus=None;self.settings=false;self.invalidate_render();
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.config.always_on_top{egui::WindowLevel::AlwaysOnTop}else{egui::WindowLevel::Normal}));
        self.persist();ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{} {}",self.config.title,env!("CARGO_PKG_VERSION"))));
        if reconnect{
            if !self.config.remember_credentials{self.connect(password,false,ctx);self.vault.forget();}
            else if password.is_empty(){self.disconnect();self.message="Loading saved credentials...".into();self.vault.load(self.config.clone(),false);}
            else{self.connect(password,true,ctx);}
        }
    }
    fn settings_ui(&mut self,ctx:&egui::Context,cameras:&[Camera]){
        let mut open=self.settings;let mut action=None;
        egui::Window::new("Viewer settings").open(&mut open).collapsible(false).resizable(true).default_width(465.).show(ctx,|ui|{
            ui.horizontal(|ui|{for (i,name) in ["Connection","Display","Replay / Night","Cameras","Performance"].iter().enumerate(){ui.selectable_value(&mut self.settings_tab,i,*name);}});
            ui.separator();
            let c=&mut self.draft;
            match self.settings_tab{
                0=>{egui::Grid::new("connection").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                    field(ui,"Blue Iris web URL",&mut c.url);field(ui,"Username",&mut c.username);
                    ui.label("Password");ui.add(egui::TextEdit::singleline(&mut *self.password).password(true));ui.end_row();
                    field(ui,"Optional CA PEM file",&mut c.ca_file);choice(ui,"Transport",&mut c.mode,&["jpeg","mjpeg"]);
                    number(ui,"Capture interval (ms)",&mut c.interval,50..=60000);number(ui,"JPEG quality (0 = server)",&mut c.quality,0..=100);
                });ui.checkbox(&mut c.remember_credentials,"Remember credentials and connect at startup");ui.small("Leave password blank to reuse a saved password for this exact server/account.");}
                1=>{egui::Grid::new("display").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                    field(ui,"Window title",&mut c.title);number(ui,"Columns (0 = auto)",&mut c.columns,0..=64);number(ui,"Rows (0 = auto)",&mut c.rows,0..=64);
                    choice(ui,"Layout",&mut c.fit,&["grid","server","fill"]);choice(ui,"Resolution",&mut c.resolution,&["auto","native","wall"]);number(ui,"Stalled feed seconds",&mut c.stall,1..=600);
                                    number(ui,"Camera gap (px)",&mut c.camera_gap,0..=24);number(ui,"Header height (px)",&mut c.header_height,18..=48);
                    number(ui,"Auto-hide controls (0 = off)",&mut c.auto_hide_seconds,0..=120);
                });ui.checkbox(&mut c.heartbeat,"Show heartbeat");ui.checkbox(&mut c.always_on_top,"Always on top");ui.checkbox(&mut c.startup_fullscreen,"Start fullscreen");
                #[cfg(windows)] ui.checkbox(&mut c.start_with_windows,"Start with Windows");}
                2=>{ui.checkbox(&mut c.replay,"Enable RAM replay (reconnect)");ui.checkbox(&mut c.night,"Scheduled night mode");
                    egui::Grid::new("replay").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                        number(ui,"Replay budget (MiB)",&mut c.memory,16..=512);number(ui,"Replay duration (minutes)",&mut c.minutes,1..=60);
                        field(ui,"Night start (HH:MM)",&mut c.night_start);field(ui,"Night end (HH:MM)",&mut c.night_end);
                        number(ui,"Day red filter (%)",&mut c.day_filter,0..=100);number(ui,"Night red filter (%)",&mut c.night_filter,0..=100);number(ui,"Night brightness (%)",&mut c.brightness,0..=100);
                    });}
                3=>{if cameras.is_empty(){ui.label("Connect to a server first.");}
                    egui::ScrollArea::vertical().max_height(300.).show(ui,|ui|{for camera in cameras{let mut show=!c.hidden.contains(&camera.id);if ui.checkbox(&mut show,&camera.name).changed(){if show{c.hidden.remove(&camera.id);}else{c.hidden.insert(camera.id.clone());}}}});}
                _=>{egui::Grid::new("performance").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                    choice(ui,"Performance profile",&mut c.profile,&["legacy","eco","balanced","performance","custom"]);
                    if c.profile=="custom"{number(ui,"Grid FPS",&mut c.grid_fps,1..=30);number(ui,"Focused FPS",&mut c.focus_fps,1..=30);number(ui,"Background FPS",&mut c.background_fps,1..=30);number(ui,"Maximum width",&mut c.resolution_cap,320..=1920);}
                });ui.checkbox(&mut c.pause_minimized,"Pause capture when minimized (unless replay enabled)");ui.checkbox(&mut c.show_metrics,"Show performance statistics");ui.small("Legacy retains the previous interval. Profiles apply on reconnect. MJPEG throttling does not reduce incoming stream bandwidth.");}
            }
            if !self.settings_error.is_empty(){ui.colored_label(Color32::LIGHT_RED,&self.settings_error);}
            ui.separator();
            ui.horizontal(|ui|{if ui.button("Connect / Reconnect").clicked(){action=Some(true)}if ui.button("Save display").clicked(){action=Some(false)}if ui.button("Cancel").clicked(){self.settings=false;self.password.zeroize();}});
        });
        if !open{self.settings=false;self.password.zeroize();}
        if let Some(reconnect)=action{self.apply(reconnect,ctx)}
    }
    fn poll_vault(&mut self,ctx:&egui::Context){
        while let Ok(reply)=self.vault.receive.try_recv(){match reply{
            Reply::Loaded(epoch,startup,result) if epoch==self.vault.current()=>match result{
                Ok(Some(password))=>self.connect(password,!startup,ctx),
                Ok(None) if !startup=>self.connect(Zeroizing::new(String::new()),true,ctx),
                Ok(None)=>self.open_settings(),
                Err(e)=>{self.open_settings();self.settings_error=e;self.message="Manual sign-in available.".into();}
            },
            Reply::Saved(epoch,Err(_)) if epoch==self.vault.current()=>{self.diagnostics.event("Secure credential save failed");self.settings_error="Connected, but password was not saved in the OS credential store.".into();self.settings=true;},
            Reply::Forgot(Err(_))=>{self.diagnostics.event("Credential removal failed");self.settings_error="Automatic login disabled; remove the old credential manually from your OS credential store.".into();self.settings=true;},
            _=>{}
        }}
    }
    fn snapshot(&mut self)->(Vec<Camera>,f32,f32,HashMap<String,Frame>,HashMap<String,String>,u64,usize){
        let now=Instant::now();
        let target=self.paused.or_else(||if self.delay>0.{now.checked_sub(Duration::from_secs_f32(self.delay))}else{None});
        if let Some(engine)=&self.engine{
            let mut s=engine.state.lock().unwrap();s.history.prune(now);
            let available=s.history.oldest().map(|t|now.saturating_duration_since(t).as_secs_f32()).unwrap_or(0.);
            if let Some(error)=&s.failure{self.message=error.clone();self.pending_password=None;self.diagnostics.event("Connection failed");}
            else if let Some(warning)=&s.warning{self.message=warning.clone();self.diagnostics.event("Server reconnecting");}
            else if s.connected{
                let active=s.cameras.iter().filter(|c|!self.config.hidden.contains(&c.id)).count();
                let failed=s.errors.keys().filter(|id|!self.config.hidden.contains(*id)).count();
                self.message=if active>0&&failed==active{"Server unavailable · retrying".into()}else if failed>0{format!("Connected · {failed} feeds retrying")}else{format!("Connected · {}",self.config.mode.to_uppercase())};
                self.diagnostics.event(if active>0&&failed==active{"Server unavailable"}else if failed>0{"One or more feeds retrying"}else{"Connected"});
                if let Some(password)=self.pending_password.take(){self.vault.save(self.config.clone(),password);}
            }
            if self.config.show_metrics{self.diagnostics.sample(s.count,s.network_bytes);}
            let frames=s.cameras.iter().filter(|c|!self.config.hidden.contains(&c.id)&&self.focus.as_ref().is_none_or(|id|id==&c.id)).filter_map(|c|{
                let f=if let Some(target)=target{s.history.at(&c.id,target)}else{s.latest.get(&c.id).cloned()};
                f.map(|f|(c.id.clone(),f))
            }).collect();
            return(s.cameras.clone(),s.aspect,available,frames,s.errors.clone(),s.count,s.history.bytes)
        }
        if self.config.show_metrics{self.diagnostics.sample(0,0);}
        (vec![],16./9.,0.,HashMap::new(),HashMap::new(),0,0)
    }
    fn wall(&mut self,ui:&mut egui::Ui,cameras:&[Camera],aspect:f32,frames:&HashMap<String,Frame>,errors:&HashMap<String,String>){
        let area=ui.available_rect_before_wrap();ui.allocate_rect(area,Sense::hover());
        let visible:Vec<_>=cameras.iter().filter(|c|!self.config.hidden.contains(&c.id)&&self.focus.as_ref().is_none_or(|id|id==&c.id)).collect();
        let visible_ids:HashSet<_>=visible.iter().map(|c|c.id.as_str()).collect();
        self.tiles.retain(|id,_|visible_ids.contains(id.as_str()));self.pool.retain(&visible_ids);
        let mut widths=HashMap::new();
        if visible.is_empty(){ui.painter().text(area.center(),Align2::CENTER_CENTER,if cameras.is_empty(){"Open Settings to connect"}else{"All cameras are hidden"},FontId::proportional(18.),Color32::GRAY);}
        let cols=if self.config.columns==0{(visible.len() as f32).sqrt().ceil().max(1.) as usize}else{self.config.columns};
        let rows=self.config.rows.max(visible.len().div_ceil(cols)).max(1);
        let server=self.config.fit=="server" && self.focus.is_none() && visible.iter().all(|c|c.rect.is_some());
        let night=self.config.night&&is_night(&chrono::Local::now().format("%H:%M").to_string(),&self.config.night_start,&self.config.night_end);
        let red=if night{self.config.night_filter}else{self.config.day_filter};
        let brightness=if night{self.config.brightness}else{100};
        let level=((brightness as u32*255)/100) as u8;let gb=((level as u32*(100-red as u32))/100) as u8;
        let tint=Color32::from_rgb(level,gb,gb);
        let mut clicked=None;let mut hide=None;let mut refresh=None;
        for (i,camera) in visible.iter().enumerate(){
            let rect=if self.focus.is_some(){area}else if server{
                let w=area.width().min(area.height()*aspect);let h=w/aspect;let base=Rect::from_center_size(area.center(),Vec2::new(w,h));let r=camera.rect.unwrap();
                Rect::from_min_size(base.min+Vec2::new(w*r[0],h*r[1]),Vec2::new(w*r[2],h*r[3]))
            }else{let w=area.width()/cols as f32;let h=area.height()/rows as f32;Rect::from_min_size(area.min+Vec2::new((i%cols)as f32*w,(i/cols)as f32*h),Vec2::new(w,h))};
            let gap=if self.focus.is_some(){0.}else{self.config.camera_gap as f32/2.};let rect=rect.shrink(gap);
            if rect.width()<5.||rect.height()<5.{continue}
            let header=Rect::from_min_max(rect.min,Pos2::new(rect.right(),(rect.top()+self.config.header_height as f32).min(rect.bottom())));
            let image_rect=Rect::from_min_max(Pos2::new(rect.left()+1.,header.bottom()),rect.max-Vec2::splat(1.));
            let painter=ui.painter_at(rect);
            painter.rect_filled(rect,2.,Color32::BLACK);painter.rect_filled(header,2.,Color32::from_gray(36));
            painter.rect_stroke(rect,2.,Stroke::new(1.,Color32::from_gray(62)),StrokeKind::Inside);
            let dpi=ui.ctx().pixels_per_point();let cap=self.config.pixel_cap();
            let width=match self.config.resolution.as_str(){"native"=>0,"wall"=>((area.width()*dpi) as u32).clamp(64,cap).min(camera.width),_=>((rect.width()*dpi) as u32).clamp(64,cap).min(camera.width)};
            widths.insert(camera.id.clone(),width);
            let tile=self.tiles.entry(camera.id.clone()).or_default();
            let replay=self.paused.is_some()||self.delay>0.;
            let frame=frames.get(&camera.id);
            let status=if frame.is_none(){if replay{"No retained frame"}else{errors.get(&camera.id).map(String::as_str).unwrap_or("Waiting")}}else if replay{"REPLAY"}else{errors.get(&camera.id).map(String::as_str).unwrap_or_else(||if frame.unwrap().time.elapsed().as_secs()>self.config.stall{"Stalled"}else{"LIVE"})};
            let status=if tile.bad && frame.is_some(){"Invalid JPEG"}else{status};
            let color=match status{"LIVE"=>Color32::from_rgb(157,214,170),"REPLAY"=>Color32::from_rgb(184,204,230),_=>Color32::from_rgb(226,180,124)};
            let status_galley=painter.layout_no_wrap(status.into(),FontId::proportional(12.),color);
            let name_rect=Rect::from_min_max(header.min,Pos2::new((header.right()-status_galley.size().x-14.).max(header.left()),header.bottom()));
            painter.with_clip_rect(name_rect).text(header.left_center()+Vec2::new(7.,0.),Align2::LEFT_CENTER,&camera.name,FontId::proportional(13.),Color32::from_gray(237));
            painter.text(header.right_center()-Vec2::new(7.,0.),Align2::RIGHT_CENTER,status,FontId::proportional(12.),color);
            if let Some(frame)=frame{
                let pxw=image_rect.width().max(1.)*dpi;let pxh=image_rect.height().max(1.)*dpi;
                let scale=(cap as f32/pxw).min(1080./pxh).min(1.);
                let sig=Signature{generation:self.generation,sequence:frame.sequence,width:(pxw*scale).max(1.) as u32,height:(pxh*scale).max(1.) as u32,fill:self.config.fit=="fill"};
                if tile.shown!=Some(sig)&&tile.pending!=Some(sig){
                    if self.pool.submit(Job{id:camera.id.clone(),sig,data:frame.data.clone()},self.focus.is_some()){tile.pending=Some(sig);}
                }
                if let Some(tex)=&tile.texture{
                    if !replay||tile.shown.is_some_and(|s|s.sequence==sig.sequence){
                        let size=tex.size_vec2();let dest=if sig.fill{image_rect}else{let scale=(image_rect.width()/size.x).min(image_rect.height()/size.y);Rect::from_center_size(image_rect.center(),size*scale)};
                        painter.image(tex.id(),dest,Rect::from_min_max(Pos2::ZERO,Pos2::new(1.,1.)),tint);
                    }
                }
            }else{tile.texture=None;tile.shown=None;tile.bad=false;}
            let response=ui.interact(rect,ui.id().with(&camera.id),Sense::click());
            if response.clicked(){clicked=Some(camera.id.clone())}
            response.context_menu(|ui|{
                if ui.button(if self.focus.is_some(){"Return to grid"}else{"Focus camera"}).clicked(){clicked=Some(camera.id.clone());ui.close_menu();}
                if ui.button("Hide camera").clicked(){hide=Some(camera.id.clone());ui.close_menu();}
                if ui.button("Refresh displayed image").clicked(){refresh=Some(camera.id.clone());ui.close_menu();}
                ui.label(format!("Source: {} × {}",camera.width,camera.height));ui.label(format!("Status: {status}"));
            });
        }
        if let Some(id)=refresh{self.tiles.remove(&id);self.invalidate_render();}
        if let Some(id)=hide{self.config.hidden.insert(id);self.focus=None;self.invalidate_render();self.persist();}
        if let Some(id)=clicked{self.focus=if self.focus.as_deref()==Some(&id){None}else{Some(id)};self.invalidate_render();}
        if let Some(engine)=&self.engine{engine.view(View{hidden:self.config.hidden.clone(),focus:self.focus.clone(),widths,minimized:false});}
    }
    fn receive(&mut self,ctx:&egui::Context){
        while let Ok(frame)=self.pool.receive.try_recv(){
            if frame.sig.generation!=self.generation{continue}
            if let Some(tile)=self.tiles.get_mut(&frame.id){
                let Some(pending)=tile.pending else{continue};
                if pending.width!=frame.sig.width||pending.height!=frame.sig.height||pending.fill!=frame.sig.fill{continue}
                let replay=self.paused.is_some()||self.delay>0.;
                if (replay&&pending.sequence!=frame.sig.sequence)||(!replay&&tile.shown.is_some_and(|s|s.sequence>frame.sig.sequence)){continue}
                if pending==frame.sig{tile.pending=None;}
                tile.shown=Some(frame.sig);self.diagnostics.decoded(frame.decode_ms,frame.image.is_some());
                if let Some(image)=frame.image{
                    if let Some(tex)=tile.texture.as_mut(){tex.set(image,egui::TextureOptions::LINEAR)}else{tile.texture=Some(ctx.load_texture(&frame.id,image,egui::TextureOptions::LINEAR))}
                    tile.bad=false;
                }else{tile.texture=None;tile.bad=true;}
            }
        }
    }
    fn geometry(&mut self,ctx:&egui::Context){
        if self.fullscreen||self.borderless{return}
        let g=ctx.input(|i|{let v=i.viewport();Some((v.inner_rect?.size(),v.outer_rect?.min,v.maximized.unwrap_or(false)))});
        if let Some((size,pos,false))=g{
            let value=format!("{}x{}{:+}{:+}",size.x as i32,size.y as i32,pos.x as i32,pos.y as i32);
            if value!=self.config.geometry{self.config.geometry=value;if self.settings{self.draft.geometry=self.config.geometry.clone();}}
        }
        if self.geometry_saved.elapsed()>Duration::from_secs(5){self.geometry_saved=Instant::now();if self.last_saved_geometry!=self.config.geometry{self.persist();}}
    }
}
impl eframe::App for App{
    fn update(&mut self,ctx:&egui::Context,frame:&mut eframe::Frame){
        if !self.chrome_set&&!self.borderless{dark_chrome(frame);self.chrome_set=true;}
        self.poll_vault(ctx);
        let minimized=ctx.input(|i|i.viewport().minimized.unwrap_or(false));
        if let Some(engine)=&self.engine{engine.minimized(minimized);}
        if minimized!=self.was_minimized{self.was_minimized=minimized;self.invalidate_render();}
        if minimized{while self.pool.receive.try_recv().is_ok(){}ctx.request_repaint_after(Duration::from_secs(2));return}
        let replay=self.paused.is_some()||self.delay>0.;
        if replay!=self.render_replay{self.render_replay=replay;self.invalidate_render();}
        self.receive(ctx);let(mut cameras,mut aspect,available,mut frames,mut errors,count,bytes)=self.snapshot();
        let before=self.generation;
        if ctx.input(|i|i.pointer.delta()!=Vec2::ZERO||i.pointer.any_pressed()||!i.events.is_empty()){self.last_activity=Instant::now();}
        let controls=self.settings||self.config.auto_hide_seconds==0||self.last_activity.elapsed()<Duration::from_secs(self.config.auto_hide_seconds.into());
        self.diagnostics.dropped=self.pool.dropped.load(std::sync::atomic::Ordering::Relaxed);
        if !self.settings&&!ctx.wants_keyboard_input(){
            let pressed=|k|ctx.input(|i|i.key_pressed(k));
            if pressed(Key::O){self.open_settings()}if pressed(Key::F){self.toggle_full(ctx)}if pressed(Key::L){self.live()}if pressed(Key::Space){self.pause(available)}if pressed(Key::ArrowLeft){self.step(1.,available)}if pressed(Key::ArrowRight){self.step(-1.,available)}
            if pressed(Key::Escape){if self.focus.is_some(){self.focus=None}else if self.fullscreen{self.toggle_full(ctx)}else if self.borderless{self.toggle_border(ctx)}}
        }
        if controls{egui::TopBottomPanel::top("toolbar").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                if ui.small_button("Settings").on_hover_text("Settings (O)").clicked(){self.open_settings()}if ui.small_button("Disconnect").clicked(){self.disconnect()}if ui.small_button("Full").on_hover_text("Fullscreen (F)").clicked(){self.toggle_full(ctx)}if ui.small_button("Border").on_hover_text("Toggle borderless mode").clicked(){self.toggle_border(ctx)}if ui.small_button("Live").on_hover_text("Return to live (L)").clicked(){self.live()}if ui.add_enabled(available>0.,egui::Button::new("Pause").small()).on_hover_text("Pause / resume (Space)").clicked(){self.pause(available)}
                ui.label(&self.message);if self.config.heartbeat{let on=chrono::Local::now().timestamp()%2==0;ui.colored_label(if on{Color32::LIGHT_GREEN}else{Color32::DARK_GRAY},"●");}
            });
        });}
        if controls||self.paused.is_some()||self.delay>0.{egui::TopBottomPanel::bottom("replay").show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.label(if self.paused.is_some(){"PAUSED".into()}else if self.delay>0.{format!("-{:.1}s",self.delay)}else{"LIVE".into()});
                let mut seek=self.paused.map(|t|t.elapsed().as_secs_f32()).unwrap_or(self.delay);
                if ui.add_enabled(available>0.,egui::Slider::new(&mut seek,0.0..=available.max(0.1)).show_value(false)).changed(){self.delay=seek;self.paused=None;self.invalidate_render();}
                ui.label(format!("{} cameras · {:.1} MiB replay · {} frames",cameras.len(),bytes as f64/1048576.,count));
            });
            if self.config.show_metrics{ui.horizontal_wrapped(|ui|{ui.small(self.diagnostics.summary());if ui.small_button("Export diagnostics").clicked(){match self.diagnostics.export(){Ok(path)=>self.message=format!("Diagnostics saved: {}",path.display()),Err(_)=>self.message="Diagnostic export failed.".into()}}});}
        });}
        if self.generation!=before{let (c,ar,_,f,e,_,_)=self.snapshot();cameras=c;aspect=ar;frames=f;errors=e;}
        egui::CentralPanel::default().show(ctx,|ui|self.wall(ui,&cameras,aspect,&frames,&errors));
        if self.settings{self.settings_ui(ctx,&cameras)}
        self.geometry(ctx);
        // Network/decoder workers request repaint on new data. Timers cover heartbeat, stale labels, replay and controls.
        let ms=if self.delay>0.&&self.paused.is_none(){100}else if self.config.auto_hide_seconds>0||self.config.heartbeat{500}else{1000};
        ctx.request_repaint_after(Duration::from_millis(ms));
    }
}
impl Drop for App{fn drop(&mut self){self.vault.invalidate();self.pending_password=None;self.engine=None;let _=self.config.save();}}
fn field(ui:&mut egui::Ui,label:&str,value:&mut String){ui.label(label);ui.text_edit_singleline(value);ui.end_row();}
fn choice(ui:&mut egui::Ui,label:&str,value:&mut String,options:&[&str]){
    ui.label(label);egui::ComboBox::from_id_salt(label).selected_text(value.as_str()).show_ui(ui,|ui|{for opt in options{ui.selectable_value(value,(*opt).into(),*opt);}});ui.end_row();
}
fn number<T:egui::emath::Numeric>(ui:&mut egui::Ui,label:&str,value:&mut T,range:std::ops::RangeInclusive<T>){ui.label(label);ui.add(egui::DragValue::new(value).range(range));ui.end_row();}
#[cfg(windows)]
fn dark_chrome(frame:&eframe::Frame){
    use raw_window_handle::{HasWindowHandle,RawWindowHandle};
    #[link(name="dwmapi")] extern "system"{fn DwmSetWindowAttribute(hwnd:isize,attr:u32,value:*const std::ffi::c_void,size:u32)->i32;}
    if let Ok(handle)=frame.window_handle(){if let RawWindowHandle::Win32(h)=handle.as_raw(){
        for (attr,value) in [(20,1u32),(34,0x383838),(35,0x202020),(36,0xededed)]{
            unsafe{DwmSetWindowAttribute(h.hwnd.get(),attr,(&value as *const u32).cast(),4);}
        }
    }}
}
#[cfg(not(windows))] fn dark_chrome(_: &eframe::Frame){}
