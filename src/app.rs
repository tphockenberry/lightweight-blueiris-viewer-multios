use crate::{config::{Config,server_url,valid_time,is_night},credentials,decoder::{Pool,Job,Signature},engine::{Engine,View},blueiris::Camera,replay::Frame};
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
        let mut app=Self{draft:config.clone(),config,password:Zeroizing::new(String::new()),settings:true,settings_tab:0,rt,engine:None,pool,tiles:HashMap::new(),generation:0,focus:None,delay:0.,paused:None,fullscreen:false,borderless:false,message:warning.unwrap_or_else(||"Open Settings to connect.".into()),settings_error:String::new(),geometry_saved:Instant::now(),chrome_set:false};
        match credentials::load(&app.config){
            Ok(Some(password))=>{app.settings=false;app.connect(password,false,&cc.egui_ctx);}
            Ok(None)=>{},
            Err(e)=>app.settings_error=e,
        }
        app
    }
    fn persist(&mut self){if let Err(e)=self.config.save(){self.message=format!("Settings not saved: {e}")}}
    fn disconnect(&mut self){self.engine=None;self.generation+=1;self.tiles.clear();self.focus=None;self.live();self.message="Disconnected. Replay and active session cleared.".into();}
    fn connect(&mut self,password:Zeroizing<String>,remember:bool,ctx:&egui::Context){
        self.disconnect();self.message="Connecting to Blue Iris...".into();
        self.engine=Some(Engine::start(&self.rt,self.config.clone(),password,remember,ctx.clone()));
    }
    fn open_settings(&mut self){self.draft=self.config.clone();self.password.zeroize();self.settings_error.clear();self.settings=true;}
    fn live(&mut self){self.delay=0.;self.paused=None;}
    fn pause(&mut self,available:f32){if available<=0.{return}let now=Instant::now();if let Some(t)=self.paused.take(){self.delay=now.saturating_duration_since(t).as_secs_f32()}else{self.paused=now.checked_sub(Duration::from_secs_f32(self.delay.max(0.)))}}
    fn step(&mut self,amount:f32,available:f32){if available<=0.{return}let delay=self.paused.take().map(|t|t.elapsed().as_secs_f32()).unwrap_or(self.delay);self.delay=(delay+amount).clamp(0.,available);}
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
            if self.draft.remember_credentials && password.is_empty(){
                match credentials::load(&self.draft){
                    Ok(Some(p))=>password=p,
                    Ok(None)=>{},
                    Err(e)=>self.message=e,
                }
            }else if !self.draft.remember_credentials{
                if let Err(e)=credentials::forget(){self.settings_error=e;self.draft.remember_credentials=false;self.config.remember_credentials=false;self.persist();return}
            }
        }
        self.config=self.draft.clone();self.password.zeroize();self.focus=None;self.settings=false;
        self.persist();ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{} {}",self.config.title,env!("CARGO_PKG_VERSION"))));
        if reconnect{self.connect(password,self.config.remember_credentials,ctx);}
    }
    fn settings_ui(&mut self,ctx:&egui::Context,cameras:&[Camera]){
        let mut open=self.settings;let mut action=None;
        egui::Window::new("Viewer settings").open(&mut open).collapsible(false).resizable(true).default_width(465.).show(ctx,|ui|{
            ui.horizontal(|ui|{for (i,name) in ["Connection","Display","Replay / Night","Cameras"].iter().enumerate(){ui.selectable_value(&mut self.settings_tab,i,*name);}});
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
                });ui.checkbox(&mut c.heartbeat,"Show heartbeat");}
                2=>{ui.checkbox(&mut c.replay,"Enable RAM replay (reconnect)");ui.checkbox(&mut c.night,"Scheduled night mode");
                    egui::Grid::new("replay").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                        number(ui,"Replay budget (MiB)",&mut c.memory,16..=512);number(ui,"Replay duration (minutes)",&mut c.minutes,1..=60);
                        field(ui,"Night start (HH:MM)",&mut c.night_start);field(ui,"Night end (HH:MM)",&mut c.night_end);
                        number(ui,"Day red filter (%)",&mut c.day_filter,0..=100);number(ui,"Night red filter (%)",&mut c.night_filter,0..=100);number(ui,"Night brightness (%)",&mut c.brightness,0..=100);
                    });}
                _=>{if cameras.is_empty(){ui.label("Connect to a server first.");}
                    egui::ScrollArea::vertical().max_height(300.).show(ui,|ui|{for camera in cameras{let mut show=!c.hidden.contains(&camera.id);if ui.checkbox(&mut show,&camera.name).changed(){if show{c.hidden.remove(&camera.id);}else{c.hidden.insert(camera.id.clone());}}}});}
            }
            if !self.settings_error.is_empty(){ui.colored_label(Color32::LIGHT_RED,&self.settings_error);}
            ui.separator();
            ui.horizontal(|ui|{if ui.button("Connect / Reconnect").clicked(){action=Some(true)}if ui.button("Save display").clicked(){action=Some(false)}if ui.button("Cancel").clicked(){self.settings=false;self.password.zeroize();}});
        });
        if !open{self.settings=false;self.password.zeroize();}
        if let Some(reconnect)=action{self.apply(reconnect,ctx)}
    }
    fn snapshot(&mut self)->(Vec<Camera>,f32,f32,HashMap<String,Frame>,HashMap<String,String>,u64,usize){
        let now=Instant::now();
        let target=self.paused.or_else(||if self.delay>0.{now.checked_sub(Duration::from_secs_f32(self.delay))}else{None});
        if let Some(engine)=&self.engine{
            let mut s=engine.state.lock().unwrap();s.history.prune(now);
            let available=s.history.oldest().map(|t|now.saturating_duration_since(t).as_secs_f32()).unwrap_or(0.);
            if let Some(error)=&s.failure{self.message=error.clone();}
            else if let Some(warning)=&s.warning{self.message=warning.clone();}
            else if s.connected{self.message=format!("Connected · {}",self.config.mode.to_uppercase());}
            let frames=s.cameras.iter().filter(|c|!self.config.hidden.contains(&c.id)&&self.focus.as_ref().is_none_or(|id|id==&c.id)).filter_map(|c|{
                let f=if let Some(target)=target{s.history.at(&c.id,target)}else{s.latest.get(&c.id).cloned()};
                f.map(|f|(c.id.clone(),f))
            }).collect();
            return(s.cameras.clone(),s.aspect,available,frames,s.errors.clone(),s.count,s.history.bytes)
        }
        (vec![],16./9.,0.,HashMap::new(),HashMap::new(),0,0)
    }
    fn wall(&mut self,ui:&mut egui::Ui,cameras:&[Camera],aspect:f32,frames:&HashMap<String,Frame>,errors:&HashMap<String,String>){
        let area=ui.available_rect_before_wrap();ui.allocate_rect(area,Sense::hover());
        let visible:Vec<_>=cameras.iter().filter(|c|!self.config.hidden.contains(&c.id)&&self.focus.as_ref().is_none_or(|id|id==&c.id)).collect();
        let visible_ids:HashSet<_>=visible.iter().map(|c|c.id.as_str()).collect();
        self.tiles.retain(|id,_|visible_ids.contains(id.as_str()));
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
        let mut clicked=None;
        for (i,camera) in visible.iter().enumerate(){
            let rect=if self.focus.is_some(){area}else if server{
                let w=area.width().min(area.height()*aspect);let h=w/aspect;let base=Rect::from_center_size(area.center(),Vec2::new(w,h));let r=camera.rect.unwrap();
                Rect::from_min_size(base.min+Vec2::new(w*r[0],h*r[1]),Vec2::new(w*r[2],h*r[3]))
            }else{let w=area.width()/cols as f32;let h=area.height()/rows as f32;Rect::from_min_size(area.min+Vec2::new((i%cols)as f32*w,(i/cols)as f32*h),Vec2::new(w,h))};
            let rect=rect.shrink(2.);
            if rect.width()<5.||rect.height()<5.{continue}
            let header=Rect::from_min_max(rect.min,Pos2::new(rect.right(),(rect.top()+25.).min(rect.bottom())));
            let image_rect=Rect::from_min_max(Pos2::new(rect.left()+1.,header.bottom()),rect.max-Vec2::splat(1.));
            let painter=ui.painter_at(rect);
            painter.rect_filled(rect,2.,Color32::BLACK);painter.rect_filled(header,2.,Color32::from_gray(36));
            painter.rect_stroke(rect,2.,Stroke::new(1.,Color32::from_gray(62)),StrokeKind::Inside);
            let width=match self.config.resolution.as_str(){"native"=>0,"wall"=>(area.width() as u32).clamp(64,1920).min(camera.width),_=>(rect.width() as u32).clamp(64,1920).min(camera.width)};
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
                let scale=(1920./image_rect.width().max(1.)).min(1080./image_rect.height().max(1.)).min(1.);
                let sig=Signature{generation:self.generation,sequence:frame.sequence,width:(image_rect.width()*scale).max(1.) as u32,height:(image_rect.height()*scale).max(1.) as u32,fill:self.config.fit=="fill"};
                if tile.shown!=Some(sig)&&tile.pending.is_none(){
                    if self.pool.send.try_send(Job{id:camera.id.clone(),sig,data:frame.data.clone()}).is_ok(){tile.pending=Some(sig);}
                }
                if let Some(tex)=&tile.texture{
                    if !replay||tile.shown.is_some_and(|s|s.sequence==sig.sequence){
                        let size=tex.size_vec2();let dest=if sig.fill{image_rect}else{let scale=(image_rect.width()/size.x).min(image_rect.height()/size.y);Rect::from_center_size(image_rect.center(),size*scale)};
                        painter.image(tex.id(),dest,Rect::from_min_max(Pos2::ZERO,Pos2::new(1.,1.)),tint);
                    }
                }
            }else{tile.texture=None;tile.shown=None;tile.bad=false;}
            if ui.interact(rect,ui.id().with(&camera.id),Sense::click()).clicked(){clicked=Some(camera.id.clone())}
        }
        if let Some(id)=clicked{self.focus=if self.focus.as_deref()==Some(&id){None}else{Some(id)}}
        if let Some(engine)=&self.engine{engine.view(View{hidden:self.config.hidden.clone(),focus:self.focus.clone(),widths});}
    }
    fn receive(&mut self,ctx:&egui::Context){
        while let Ok(frame)=self.pool.receive.try_recv(){
            if frame.sig.generation!=self.generation{continue}
            if let Some(tile)=self.tiles.get_mut(&frame.id){
                if tile.pending!=Some(frame.sig){continue}
                tile.pending=None;tile.shown=Some(frame.sig);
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
        if self.geometry_saved.elapsed()>Duration::from_secs(5){self.geometry_saved=Instant::now();self.persist();}
    }
}
impl eframe::App for App{
    fn update(&mut self,ctx:&egui::Context,frame:&mut eframe::Frame){
        if !self.chrome_set&&!self.borderless{dark_chrome(frame);self.chrome_set=true;}
        self.receive(ctx);let(cameras,aspect,available,frames,errors,count,bytes)=self.snapshot();
        if !self.settings&&!ctx.wants_keyboard_input(){
            let pressed=|k|ctx.input(|i|i.key_pressed(k));
            if pressed(Key::O){self.open_settings()}if pressed(Key::F){self.toggle_full(ctx)}if pressed(Key::L){self.live()}if pressed(Key::Space){self.pause(available)}if pressed(Key::ArrowLeft){self.step(1.,available)}if pressed(Key::ArrowRight){self.step(-1.,available)}
            if pressed(Key::Escape){if self.focus.is_some(){self.focus=None}else if self.fullscreen{self.toggle_full(ctx)}else if self.borderless{self.toggle_border(ctx)}}
        }
        egui::TopBottomPanel::top("toolbar").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                if ui.button("Settings").clicked(){self.open_settings()}if ui.button("Disconnect").clicked(){self.disconnect()}if ui.button("Full screen").clicked(){self.toggle_full(ctx)}if ui.button("Borderless").clicked(){self.toggle_border(ctx)}if ui.button("Live").clicked(){self.live()}if ui.add_enabled(available>0.,egui::Button::new("Pause / Resume")).clicked(){self.pause(available)}
                ui.label(&self.message);if self.config.heartbeat{let on=chrono::Local::now().timestamp()%2==0;ui.colored_label(if on{Color32::LIGHT_GREEN}else{Color32::DARK_GRAY},"●");}
            });
        });
        egui::TopBottomPanel::bottom("replay").show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.label(if self.paused.is_some(){"PAUSED".into()}else if self.delay>0.{format!("-{:.1}s",self.delay)}else{"LIVE".into()});
                let mut seek=self.paused.map(|t|t.elapsed().as_secs_f32()).unwrap_or(self.delay);
                if ui.add_enabled(available>0.,egui::Slider::new(&mut seek,0.0..=available.max(0.1)).show_value(false)).changed(){self.delay=seek;self.paused=None;}
                ui.label(format!("{} cameras · {:.1} MiB replay · {} frames",cameras.len(),bytes as f64/1048576.,count));
            });
        });
        egui::CentralPanel::default().show(ctx,|ui|self.wall(ui,&cameras,aspect,&frames,&errors));
        if self.settings{self.settings_ui(ctx,&cameras)}
        self.geometry(ctx);
        ctx.request_repaint_after(Duration::from_millis(if self.engine.is_some(){100}else{500}));
    }
}
impl Drop for App{fn drop(&mut self){self.engine=None;let _=self.config.save();}}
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
