use crate::{config::{Config,server_url,valid_time,is_night},diagnostics::{Diagnostics,set_autostart},vault_worker::{Vault,Reply},decoder::{Pool,Job,Signature},engine::{Engine,View},blueiris::Camera,replay::Frame,layout::{self,LayoutPreset},desktop::Tray,servers::{self,Profile,Passwords,PRIMARY},security::Ptz};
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
    secondary_focus:Option<String>,secondary_last_geometry:String,preset_name:String,config_file:String,
    benchmark_result:Option<std::sync::mpsc::Receiver<Result<String,String>>>,benchmark_text:String,tray:Option<Tray>,
    extra_passwords:Passwords,confirm_controls:bool,monitor_page:usize,filter:String,server_filter:String,alert_ack:HashSet<String>,alert_selected:Option<String>,alert_image:Option<TextureHandle>,alert_image_status:String,
    alerts_recent:HashMap<String,Instant>,automatic_focus:Option<(String,Instant,bool)>,last_auto:Option<Instant>,notification_worker:crate::notifications::Worker,
    zoom:HashMap<String,crate::transforms::Zoom>,schedule_base:Option<LayoutPreset>,active_schedule:Option<String>,automation_paused:bool,cycle_focus:Option<String>,cycle_due:Instant,log_text:String,confirm_clear_logs:bool,live_filter:String,ack_filter:usize,date_filter:String,health_samples:HashMap<String,crate::monitor::Sample>,health_sort:usize,test_receiver:Option<std::sync::mpsc::Receiver<String>>,test_message:String,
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
        let vault=Vault::new(cc.egui_ctx.clone());let last_saved_geometry=config.geometry.clone();let startup_fullscreen=config.startup_fullscreen;let secondary_last_geometry=config.secondary_geometry.clone();
        let config_file=Config::path().ok().map(|p|p.with_file_name("viewer-export.json").to_string_lossy().into_owned()).unwrap_or_else(||"viewer-export.json".into());
        let mut app=Self{draft:config.clone(),config,password:Zeroizing::new(String::new()),settings:true,settings_tab:0,rt,engine:None,pool,tiles:HashMap::new(),generation:0,focus:None,delay:0.,paused:None,fullscreen:startup_fullscreen,borderless:false,message:warning.unwrap_or_else(||"Open Settings to connect.".into()),settings_error:String::new(),geometry_saved:Instant::now(),chrome_set:false,vault,pending_password:None,diagnostics:Diagnostics::new(),last_saved_geometry,last_activity:Instant::now(),render_replay:false,was_minimized:false,secondary_focus:None,secondary_last_geometry,preset_name:String::new(),config_file,benchmark_result:None,benchmark_text:String::new(),tray:None,extra_passwords:Default::default(),confirm_controls:false,monitor_page:0,filter:String::new(),server_filter:String::new(),alert_ack:HashSet::new(),alert_selected:None,alert_image:None,alert_image_status:String::new(),alerts_recent:HashMap::new(),automatic_focus:None,last_auto:None,notification_worker:crate::notifications::Worker::new(),zoom:HashMap::new(),schedule_base:None,active_schedule:None,automation_paused:false,cycle_focus:None,cycle_due:Instant::now(),log_text:String::new(),confirm_clear_logs:false,live_filter:String::new(),ack_filter:0,date_filter:String::new(),health_samples:HashMap::new(),health_sort:0,test_receiver:None,test_message:String::new()};
        app.diagnostics.level=app.config.log_level.clone();app.diagnostics.event("Application started");
        if app.config.tray_enabled{match Tray::new(&cc.egui_ctx){Ok(t)=>app.tray=Some(t),Err(e)=>app.message=e}}
        if app.config.always_on_top{cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));}
        if app.config.primary_enabled&&app.config.remember_credentials&&!app.config.url.is_empty(){
            app.settings=false;app.message="Loading saved credentials...".into();app.vault.load(app.config.clone(),true);
        }else if app.config.servers.iter().any(|p|p.enabled&&p.auto_connect){app.settings=false;app.connect_all(None,false,true,&cc.egui_ctx);}
        app
    }
    fn saveable_config(&self)->Config{let mut c=self.config.clone();if let Some(p)=&self.schedule_base{p.apply(&mut c);}c}
    fn persist(&mut self){match self.saveable_config().save(){Ok(())=>{self.last_saved_geometry=self.config.geometry.clone();self.secondary_last_geometry=self.config.secondary_geometry.clone();},Err(_)=>self.message="Settings could not be saved.".into()}}
    fn invalidate_render(&mut self){self.generation=self.generation.wrapping_add(1);self.pool.clear();self.tiles.clear();}
    fn disconnect(&mut self){self.restore_schedule();self.cycle_focus=None;self.zoom.clear();self.vault.invalidate();self.pending_password=None;self.engine=None;self.alert_selected=None;self.alert_image=None;self.alert_ack.clear();self.alerts_recent.clear();self.health_samples.clear();self.automatic_focus=None;self.invalidate_render();self.focus=None;self.secondary_focus=None;self.live();self.diagnostics.event("Disconnected");self.message="Disconnected. Replay and active session cleared.".into();}
    fn connect(&mut self,password:Zeroizing<String>,remember:bool,ctx:&egui::Context){self.connect_all(Some(password),remember,false,ctx);}
    fn connect_all(&mut self,password:Option<Zeroizing<String>>,remember:bool,auto_only:bool,ctx:&egui::Context){
        let mut passwords=std::mem::take(&mut self.extra_passwords);passwords.retain(|_,password|!password.is_empty());
        self.disconnect();self.message="Connecting to Blue Iris servers...".into();
        if remember&&self.config.remember_credentials&&self.config.primary_enabled{self.pending_password=password.clone();}
        self.diagnostics.event("Connecting");self.engine=Some(Engine::start(&self.rt,self.config.clone(),password,passwords,auto_only,ctx.clone()));
    }
    fn open_settings(&mut self){self.manual_layout();if self.engine.is_none(){self.vault.invalidate();}self.last_activity=Instant::now();self.draft=self.config.clone();self.password.zeroize();self.extra_passwords.clear();self.confirm_controls=false;self.settings_error.clear();self.settings=true;}
    fn live(&mut self){if self.paused.is_some()||self.delay>0.{self.invalidate_render();}self.delay=0.;self.paused=None;}
    fn pause(&mut self,available:f32){if available<=0.{return}let now=Instant::now();if let Some(t)=self.paused.take(){self.delay=now.saturating_duration_since(t).as_secs_f32()}else{self.paused=now.checked_sub(Duration::from_secs_f32(self.delay.max(0.)))}}
    fn step(&mut self,amount:f32,available:f32){if available<=0.{return}let delay=self.paused.take().map(|t|t.elapsed().as_secs_f32()).unwrap_or(self.delay);self.delay=(delay+amount).clamp(0.,available);self.invalidate_render();}
    fn toggle_full(&mut self,ctx:&egui::Context){self.fullscreen=!self.fullscreen;ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));}
    fn toggle_border(&mut self,ctx:&egui::Context){if self.fullscreen{self.toggle_full(ctx)}self.borderless=!self.borderless;ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!self.borderless));self.chrome_set=false;}
    fn apply(&mut self,reconnect:bool,ctx:&egui::Context){
        self.draft.clamp();
        if !valid_time(&self.draft.night_start)||!valid_time(&self.draft.night_end){self.settings_error="Night schedule must use HH:MM.".into();return}
        if !reconnect && !self.config.same_capture(&self.draft){self.settings_error="Use Connect / Reconnect for connection or capture changes.".into();return}
        if self.config.read_only&&!self.draft.read_only&&!self.confirm_controls{self.settings_error="Confirm that you authorize camera control before disabling read-only mode.".into();return;}
        let mut password=Zeroizing::new(String::new());
        if reconnect{
            if self.draft.primary_enabled&&!self.draft.url.is_empty(){match server_url(&self.draft.url){Ok(u)=>self.draft.url=u.to_string(),Err(e)=>{self.settings_error=e;return}}}
            for profile in &mut self.draft.servers{if profile.enabled||!profile.url.is_empty(){match server_url(&profile.url){Ok(u)=>profile.url=u.to_string(),Err(e)=>{self.settings_error=e;return}}}}
            password=Zeroizing::new(std::mem::take(&mut *self.password));
            // Credential operations are serialized on a background worker.
        }
        if self.draft.start_with_windows!=self.config.start_with_windows{
            if let Err(err)=set_autostart(self.draft.start_with_windows){self.settings_error=err;return}
        }
        self.config=self.draft.clone();self.diagnostics.level=self.config.log_level.clone();self.automation_paused=false;self.cycle_due=Instant::now();self.password.zeroize();self.focus=None;self.secondary_focus=None;self.settings=false;self.invalidate_render();
        if self.config.tray_enabled&&self.tray.is_none(){match Tray::new(ctx){Ok(t)=>self.tray=Some(t),Err(e)=>self.message=e}}else if !self.config.tray_enabled{self.tray=None;}
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.config.always_on_top{egui::WindowLevel::AlwaysOnTop}else{egui::WindowLevel::Normal}));
        self.persist();ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{} {}",self.config.title,env!("CARGO_PKG_VERSION"))));
        if reconnect{
            if !self.config.primary_enabled||self.config.url.is_empty(){self.connect_all(None,false,false,ctx);}
            else if !self.config.remember_credentials{self.connect(password,false,ctx);self.vault.forget();}
            else if password.is_empty(){self.disconnect();self.message="Loading saved credentials...".into();self.vault.load(self.config.clone(),false);}
            else{self.connect(password,true,ctx);}
        }
    }
    fn settings_ui(&mut self,ctx:&egui::Context,cameras:&[Camera]){
        let mut open=self.settings;let mut action=None;let mut test=None;
        egui::Window::new("Viewer settings").open(&mut open).collapsible(false).resizable(true).default_width(465.).show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{for (i,name) in ["Servers","Display","Replay / Night","Cameras","Performance","Files","Alerts / Security","Automation","Logs"].iter().enumerate(){ui.selectable_value(&mut self.settings_tab,i,*name);}});
            ui.separator();
            let c=&mut self.draft;
            match self.settings_tab{
                0=>{ui.heading("Primary server");ui.checkbox(&mut c.primary_enabled,"Enabled");egui::Grid::new("connection").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                    field(ui,"Server name",&mut c.primary_name);field(ui,"Blue Iris web URL",&mut c.url);field(ui,"Username",&mut c.username);
                    ui.label("Password");ui.add(egui::TextEdit::singleline(&mut *self.password).password(true));ui.end_row();
                    field(ui,"Optional CA PEM file",&mut c.ca_file);choice(ui,"Transport",&mut c.mode,&["jpeg","mjpeg","h264"]);
                    number(ui,"Capture interval (ms)",&mut c.interval,50..=60000);number(ui,"JPEG quality (0 = server)",&mut c.quality,0..=100);
                });ui.checkbox(&mut c.remember_credentials,"Remember primary credentials and connect at startup");ui.checkbox(&mut c.primary_ptz,"Allow PTZ for primary server");
                    if ui.add_enabled(self.test_receiver.is_none(),egui::Button::new("Test primary connection")).clicked(){test=Some((servers::primary_profile(c),self.password.clone()));}
                    egui::CollapsingHeader::new("Primary performance overrides").show(ui,|ui|performance_ui(ui,&mut c.primary_performance));
                    ui.small("Leave password blank to reuse a saved password for this exact server/account.");
                    ui.small(format!("H.264 uses optional FFmpeg hardware decoding ({}). Up to four simultaneous hardware streams; automatic JPEG fallback if unavailable. Existing settings are unchanged.",crate::video::backend_name()));
                    let mut remove=None;let mut duplicate=None;
                    egui::ScrollArea::vertical().max_height(380.).show(ui,|ui|{
                        for (index,profile) in c.servers.iter_mut().enumerate(){
                            ui.push_id(profile.id.clone(),|ui|{
                                egui::CollapsingHeader::new(format!("{} ({})",profile.name,profile.id)).default_open(false).show(ui,|ui|{
                                    ui.horizontal(|ui|{ui.checkbox(&mut profile.enabled,"Enabled");ui.checkbox(&mut profile.auto_connect,"Connect at startup");});
                                    egui::Grid::new("profile").num_columns(2).show(ui,|ui|{
                                        field(ui,"Name",&mut profile.name);field(ui,"URL",&mut profile.url);field(ui,"Username",&mut profile.username);field(ui,"CA PEM",&mut profile.ca_file);
                                        ui.label("Password");let password=self.extra_passwords.entry(profile.id.clone()).or_insert_with(||Zeroizing::new(String::new()));ui.add(egui::TextEdit::singleline(&mut **password).password(true));ui.end_row();
                                    });
                                    ui.checkbox(&mut profile.remember,"Remember in OS credential store");ui.checkbox(&mut profile.ptz,"Allow PTZ");ui.checkbox(&mut profile.alerts,"Retrieve alerts");
                                    egui::CollapsingHeader::new("Performance overrides").show(ui,|ui|performance_ui(ui,&mut profile.performance));
                                    ui.horizontal_wrapped(|ui|{if ui.add_enabled(self.test_receiver.is_none(),egui::Button::new("Test").small()).clicked(){let password=self.extra_passwords.get(&profile.id).cloned().unwrap_or_else(||Zeroizing::new(String::new()));test=Some((profile.clone(),password));}if ui.small_button("Duplicate").clicked(){duplicate=Some(profile.clone());}if ui.small_button("Remove profile").clicked(){remove=Some(index);}});
                                });
                            });
                        }
                    });
                    if let Some(i)=remove{let profile=c.servers.remove(i);self.extra_passwords.remove(&profile.id);}
                    if let Some(mut profile)=duplicate{if c.servers.len()<servers::MAX_SERVERS-1{profile.id=new_server_id(c);profile.name=format!("{} copy",profile.name);profile.enabled=false;profile.auto_connect=false;profile.ptz=false;c.servers.push(profile);}}
                    if ui.add_enabled(c.servers.len()<servers::MAX_SERVERS-1,egui::Button::new("Add server")).clicked(){
                        let id=new_server_id(c);c.servers.push(Profile{id,name:"New server".into(),auto_connect:false,..Default::default()});
                    }
                    if !self.test_message.is_empty(){ui.label(&self.test_message);}
                    ui.small("Connect / Reconnect applies server changes. A blank secondary password uses its matching stored credential, or anonymous access. Removed profiles no longer connect; their vault entries can be removed in the OS credential manager.");
                }
                1=>{egui::Grid::new("display").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                    field(ui,"Window title",&mut c.title);number(ui,"Columns (0 = auto)",&mut c.columns,0..=64);number(ui,"Rows (0 = auto)",&mut c.rows,0..=64);
                    choice(ui,"Layout",&mut c.fit,&["grid","server","fill"]);choice(ui,"Arrangement",&mut c.arrangement,&["grid","featured","horizontal","vertical"]);choice(ui,"Resolution",&mut c.resolution,&["auto","native","wall"]);number(ui,"Stalled feed seconds",&mut c.stall,1..=600);
                                    number(ui,"Camera gap (px)",&mut c.camera_gap,0..=24);number(ui,"Header height (px)",&mut c.header_height,18..=48);
                    number(ui,"Auto-hide controls (0 = off)",&mut c.auto_hide_seconds,0..=120);
                });ui.checkbox(&mut c.heartbeat,"Show heartbeat");ui.checkbox(&mut c.always_on_top,"Always on top");ui.checkbox(&mut c.startup_fullscreen,"Start fullscreen");
                #[cfg(windows)] {ui.checkbox(&mut c.start_with_windows,"Start with Windows");ui.checkbox(&mut c.tray_enabled,"Windows notification-area icon");}
                ui.checkbox(&mut c.group_by_server,"Group cameras by server");ui.checkbox(&mut c.second_window,"Enable second camera window");ui.small("Assign cameras in Cameras, then move the second window to another monitor.");}
                2=>{ui.checkbox(&mut c.replay,"Enable RAM replay (reconnect)");ui.checkbox(&mut c.night,"Scheduled night mode");
                    egui::Grid::new("replay").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                        number(ui,"Replay budget (MiB)",&mut c.memory,16..=512);number(ui,"Replay duration (minutes)",&mut c.minutes,1..=60);
                        field(ui,"Night start (HH:MM)",&mut c.night_start);field(ui,"Night end (HH:MM)",&mut c.night_end);
                        number(ui,"Day red filter (%)",&mut c.day_filter,0..=100);number(ui,"Night red filter (%)",&mut c.night_filter,0..=100);number(ui,"Night brightness (%)",&mut c.brightness,0..=100);
                    });}
                3=>{
                    if cameras.is_empty(){ui.label("Connect to a server first.");}
                    let mut sorted=cameras.iter().collect::<Vec<_>>();
                    sorted.sort_by_key(|cam|layout::order_key(&c.camera_order,&cam.id));
                    if !sorted.is_empty(){let mut order:Vec<String>=sorted.iter().map(|cam|cam.id.clone()).collect();order.extend(c.camera_order.iter().filter(|id|!sorted.iter().any(|cam|cam.id==**id)).cloned());c.camera_order=order;}
                    let mut swap=None;
                    egui::ScrollArea::vertical().max_height(280.).show(ui,|ui|{
                        for (i,camera) in sorted.iter().enumerate(){
                            ui.push_id(&camera.id,|ui|{ui.horizontal(|ui|{
                                let mut show=!c.hidden.contains(&camera.id);
                                if ui.checkbox(&mut show,&camera.name).changed(){if show{c.hidden.remove(&camera.id);}else{c.hidden.insert(camera.id.clone());}}
                                let mut muted=c.muted_alerts.contains(&camera.id);if ui.checkbox(&mut muted,"Mute alerts").changed(){if muted{c.muted_alerts.insert(camera.id.clone());}else{c.muted_alerts.remove(&camera.id);}}
                                let mut second=c.secondary_ids.contains(&camera.id);
                                if ui.checkbox(&mut second,"Monitor 2").changed(){if second{c.secondary_ids.insert(camera.id.clone());}else{c.secondary_ids.remove(&camera.id);}}
                                if ui.add_enabled(i>0,egui::Button::new("↑").small()).clicked(){swap=Some((i,i.saturating_sub(1)));}
                                if ui.add_enabled(i+1<sorted.len(),egui::Button::new("↓").small()).clicked(){swap=Some((i,i+1));}
                            });egui::CollapsingHeader::new("Performance override").show(ui,|ui|{let settings=c.camera_performance.entry(camera.id.clone()).or_default();performance_ui(ui,settings);});});
                        }
                    });
                    if let Some((i,j))=swap{c.camera_order.swap(i,j);}
                    ui.separator();ui.horizontal(|ui|{ui.label("Layout name");ui.text_edit_singleline(&mut self.preset_name);
                        if ui.button("Save preset").clicked()&&!self.preset_name.trim().is_empty(){
                            let mut preset=LayoutPreset::from_config(self.preset_name.trim().to_string(),c);preset.clamp();
                            c.presets.retain(|p|p.name!=preset.name);
                            if c.presets.len()<32{c.presets.push(preset);}
                        }
                    });
                    let mut load=None;let mut delete=None;
                    for (i,p) in c.presets.iter().enumerate(){ui.horizontal(|ui|{ui.label(&p.name);if ui.small_button("Load").clicked(){load=Some(i)}if ui.small_button("Delete").clicked(){delete=Some(i)}});}
                    if let Some(i)=load{let preset=c.presets[i].clone();preset.apply(c);}
                    if let Some(i)=delete{c.presets.remove(i);}
                }
                4=>{egui::Grid::new("performance").num_columns(2).spacing([12.,8.]).show(ui,|ui|{
                    choice(ui,"Performance profile",&mut c.profile,&["legacy","eco","balanced","performance","custom"]);
                    if c.profile=="custom"{number(ui,"Grid FPS",&mut c.grid_fps,1..=30);number(ui,"Focused FPS",&mut c.focus_fps,1..=30);number(ui,"Background FPS",&mut c.background_fps,1..=30);number(ui,"Maximum width",&mut c.resolution_cap,320..=1920);}
                                    choice(ui,"JPEG decoder",&mut c.decoder,&["standard","scaled"]);choice(ui,"GPU texture filtering",&mut c.texture_filter,&["linear","nearest"]);number(ui,"Texture uploads per update",&mut c.upload_budget,1..=16);
                });ui.checkbox(&mut c.pause_minimized,"Pause capture when minimized (unless replay enabled)");ui.checkbox(&mut c.show_metrics,"Show performance statistics");ui.small("Legacy retains the previous interval. Profiles apply on reconnect. MJPEG throttling does not reduce incoming stream bandwidth.");
                    if ui.add_enabled(self.benchmark_result.is_none(),egui::Button::new("Run JPEG benchmark")).clicked(){
                        let (tx,rx)=std::sync::mpsc::channel();self.benchmark_result=Some(rx);self.benchmark_text="Running synthetic JPEG benchmark...".into();
                        let ctx=ctx.clone();std::thread::spawn(move||{let _=tx.send(crate::benchmark::run());ctx.request_repaint();});
                    }
                    if !self.benchmark_text.is_empty(){ui.monospace(&self.benchmark_text);}
                }
                5=>{
                    ui.label("Configuration file (JSON)");ui.text_edit_singleline(&mut self.config_file);
                    ui.small("Export includes server URL, username and preferences, but never passwords or session tokens. Import loads a draft for review; automatic login and Windows startup are disabled until explicitly enabled.");
                    if ui.button("Export current configuration").clicked(){
                        let path=std::path::Path::new(&self.config_file);
                        self.settings_error=match self.config.export(path){Ok(())=>"Configuration exported.".into(),Err(e)=>e};
                    }
                    if ui.button("Import configuration for review").clicked(){
                        match Config::import(std::path::Path::new(&self.config_file)){Ok(imported)=>{*c=imported;self.password.zeroize();self.settings_error="Imported draft. Review the settings and choose Connect / Reconnect to apply.".into();},Err(e)=>self.settings_error=e}
                    }
                }
                6=>{
                    ui.heading("Read-only security");ui.checkbox(&mut c.read_only,"Read-only mode (recommended)");
                    if !c.read_only{ui.colored_label(Color32::LIGHT_RED,"PTZ can move authorized cameras. Server account permissions still apply.");ui.checkbox(&mut self.confirm_controls,"I authorize PTZ on explicitly enabled servers");}
                    ui.separator();ui.checkbox(&mut c.monitoring.alerts_enabled,"Fetch server alerts");ui.checkbox(&mut c.monitoring.notifications,"Native desktop notifications");ui.checkbox(&mut c.monitoring.auto_focus,"Automatically focus qualifying alerts");
                    ui.checkbox(&mut c.monitoring.show_server,"Show server name in camera headers");
                    egui::Grid::new("monitoring").num_columns(2).show(ui,|ui|{
                        number(ui,"Metadata poll (sec)",&mut c.monitoring.metadata_seconds,2..=120);
                        number(ui,"Alert poll (sec)",&mut c.monitoring.alerts_seconds,5..=120);
                        number(ui,"Alert cooldown (sec)",&mut c.monitoring.cooldown,5..=600);
                        number(ui,"Automatic focus (sec)",&mut c.monitoring.focus_seconds,1..=120);
                        field(ui,"Quiet hours start",&mut c.monitoring.quiet_start);field(ui,"Quiet hours end",&mut c.monitoring.quiet_end);
                        field(ui,"Alert memo contains (optional)",&mut c.monitoring.match_text);
                    });
                    ui.small("Quiet hours and memo filter apply to notifications and automatic focus. PTZ uses discrete, rate-limited movements only; no continuous motor command is sent.");
                }
                7=>{
                    ui.checkbox(&mut c.automation.cycling,"Enable camera cycling");
                    ui.horizontal(|ui|{ui.label("Dwell (seconds)");ui.add(egui::DragValue::new(&mut c.automation.interval).range(5..=3600));});
                    ui.small("No selected cameras means cycle through all visible main-window cameras.");
                    egui::ScrollArea::vertical().max_height(120.).show(ui,|ui|{for cam in cameras{let mut selected=c.automation.camera_ids.contains(&cam.id);if ui.checkbox(&mut selected,&cam.name).changed(){if selected{c.automation.camera_ids.push(cam.id.clone())}else{c.automation.camera_ids.retain(|id|id!=&cam.id);}}}});
                    ui.separator();ui.heading("Scheduled layout presets");
                    let preset_names:Vec<String>=c.presets.iter().map(|p|p.name.clone()).collect();let mut remove=None;
                    egui::ScrollArea::vertical().max_height(300.).show(ui,|ui|{
                        for (i,s) in c.automation.schedules.iter_mut().enumerate(){ui.push_id(i,|ui|{
                            ui.checkbox(&mut s.enabled,"Enabled");ui.horizontal(|ui|{ui.label("Preset");egui::ComboBox::from_id_salt("preset").selected_text(&s.preset).show_ui(ui,|ui|{for name in &preset_names{ui.selectable_value(&mut s.preset,name.clone(),name);}});if ui.small_button("Remove").clicked(){remove=Some(i);}});
                            ui.horizontal(|ui|{ui.label("From");ui.add(egui::TextEdit::singleline(&mut s.start).desired_width(54.));ui.label("To");ui.add(egui::TextEdit::singleline(&mut s.end).desired_width(54.));ui.label("Priority");ui.add(egui::DragValue::new(&mut s.priority));});
                            ui.horizontal_wrapped(|ui|{for(day,label)in ["Mon","Tue","Wed","Thu","Fri","Sat","Sun"].into_iter().enumerate(){let mut checked=s.days&(1<<day)!=0;if ui.checkbox(&mut checked,label).changed(){if checked{s.days|=1<<day}else{s.days&=!(1<<day)}}}});
                            ui.separator();
                        });}
                    });
                    if let Some(i)=remove{c.automation.schedules.remove(i);}
                    if ui.add_enabled(c.automation.schedules.len()<32,egui::Button::new("Add schedule")).clicked(){c.automation.schedules.push(crate::scheduler::Schedule::default());}
                    ui.small("Schedules use local time and apply a complete preset. Manual interaction pauses automation until Resume automation.");
                }
                _=>{
                    ui.horizontal(|ui|{ui.label("Persistent log level");egui::ComboBox::from_id_salt("log-level").selected_text(&c.log_level).show_ui(ui,|ui|{for level in ["error","warn","info","debug","trace"]{ui.selectable_value(&mut c.log_level,level.into(),level);}});});
                    if let Some(path)=crate::logging::directory(){ui.label(path.display().to_string());}
                    if ui.button("Refresh recent log").clicked(){self.log_text=crate::logging::recent();}
                    ui.checkbox(&mut self.confirm_clear_logs,"Confirm removal of all viewer logs");
                    if ui.add_enabled(self.confirm_clear_logs,egui::Button::new("Clear logs")).clicked(){self.diagnostics.logger.clear();self.log_text.clear();self.confirm_clear_logs=false;}
                    if ui.button("Export sanitized diagnostics").clicked(){self.settings_error=match self.diagnostics.export(){Ok(path)=>format!("Exported {}",path.display()),Err(_)=>"Diagnostic export failed.".into()};}
                    egui::ScrollArea::vertical().max_height(280.).show(ui,|ui|{ui.monospace(&self.log_text);});
                }
            }
            if !self.settings_error.is_empty(){ui.colored_label(Color32::from_rgb(226,180,124),&self.settings_error);}
            ui.separator();
            ui.horizontal(|ui|{if ui.button("Connect / Reconnect").clicked(){action=Some(true)}if ui.button("Save display").clicked(){action=Some(false)}if ui.button("Cancel").clicked(){self.settings=false;self.password.zeroize();self.extra_passwords.clear();}});
        });
        if !open{self.settings=false;self.password.zeroize();self.extra_passwords.clear();}
        if let Some((profile,password))=test{self.test_server(profile,password,ctx);}
        if let Some(reconnect)=action{self.apply(reconnect,ctx)}
    }
    fn test_server(&mut self,profile:Profile,password:Zeroizing<String>,ctx:&egui::Context){
        let (tx,rx)=std::sync::mpsc::sync_channel(1);self.test_receiver=Some(rx);self.test_message="Testing connection...".into();
        let base=self.draft.clone();let ctx=ctx.clone();
        self.rt.spawn(async move{
            let c=profile.config(&base);
            let password=if password.is_empty()&&profile.remember{
                let p=profile.clone();let b=base.clone();
                match tokio::task::spawn_blocking(move||if p.id==PRIMARY{crate::credentials::load(&p.config(&b))}else{crate::credentials::profile_load(&p,&b)}).await{
                    Ok(Ok(Some(p)))=>p,Ok(Ok(None))=>password,_=>{let _=tx.send("Credential store unavailable.".into());ctx.request_repaint();return;}
                }
            }else{password};
            let result=match crate::blueiris::Client::new(&c,password){
                Ok(client)=>match client.cameras().await{Ok((cams,_))=>format!("Connection successful: {} accessible cameras.",cams.len()),Err(_)=>"Connection or authentication failed.".into()},
                Err(_)=>"Invalid connection settings.".into()
            };
            let _=tx.send(result);ctx.request_repaint();
        });
    }
    fn poll_vault(&mut self,ctx:&egui::Context){
        while let Ok(reply)=self.vault.receive.try_recv(){match reply{
            Reply::Loaded(epoch,startup,result) if epoch==self.vault.current()=>match result{
                Ok(Some(password))=>self.connect_all(Some(password),!startup,startup,ctx),
                Ok(None) if !startup=>self.connect(Zeroizing::new(String::new()),true,ctx),
                Ok(None)=>{if self.config.servers.iter().any(|p|p.enabled&&p.auto_connect){self.connect_all(None,false,true,ctx);}else{self.open_settings();}},
                Err(e)=>{if startup&&self.config.servers.iter().any(|p|p.enabled&&p.auto_connect){self.connect_all(None,false,true,ctx);}else{self.open_settings();self.settings_error=e;self.message="Manual sign-in available.".into();}}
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
            let connected=s.servers.values().filter(|h|h.connected).count();
            self.message=format!("{connected}/{} servers connected · {} feeds retrying",s.servers.len(),s.errors.len());
            self.diagnostics.event(if connected==0{"No server connected"}else if connected<s.servers.len(){"Some servers unavailable"}else if !s.errors.is_empty(){"One or more feeds retrying"}else{"Connected"});
            if s.servers.get(PRIMARY).is_some_and(|h|h.connected){if let Some(password)=self.pending_password.take(){self.vault.save(self.config.clone(),password);}}
            else if s.servers.get(PRIMARY).is_some_and(|h|h.status.contains("failed")||h.status.contains("Invalid")){self.pending_password=None;}
            if let Some(message)=s.control_message.take(){self.diagnostics.event(if message.contains("accepted"){"PTZ command accepted"}else{"PTZ denied or failed"});self.settings_error=message;}
            if self.config.show_metrics{self.diagnostics.sample(s.count,s.network_bytes);}
            let frames=s.cameras.iter().filter(|c|!self.config.hidden.contains(&c.id)&&((self.config.second_window&&self.config.secondary_ids.contains(&c.id)&&self.secondary_focus.as_ref().is_none_or(|id|id==&c.id))||(!(self.config.second_window&&self.config.secondary_ids.contains(&c.id))&&self.focus.as_ref().is_none_or(|id|id==&c.id)))).filter_map(|c|{
                let f=if let Some(target)=target{s.history.at(&c.id,target)}else{s.latest.get(&c.id).cloned()};
                f.map(|f|(c.id.clone(),f))
            }).collect();
            return(s.cameras.clone(),s.aspect,available,frames,s.errors.clone(),s.count,s.history.bytes)
        }
        if self.config.show_metrics{self.diagnostics.sample(0,0);}
        (vec![],16./9.,0.,HashMap::new(),HashMap::new(),0,0)
    }
    fn wall(&mut self,ui:&mut egui::Ui,cameras:&[Camera],aspect:f32,frames:&HashMap<String,Frame>,errors:&HashMap<String,String>,secondary:bool)->HashMap<String,u32>{
        let area=ui.available_rect_before_wrap();ui.allocate_rect(area,Sense::hover());
        let focus=if secondary{self.secondary_focus.clone()}else{self.focus.clone()};
        let mut visible:Vec<_>=cameras.iter().filter(|c|(self.live_filter.is_empty()||c.server==self.live_filter)&&!self.config.hidden.contains(&c.id)&&((self.config.second_window&&self.config.secondary_ids.contains(&c.id))==secondary)&&focus.as_ref().is_none_or(|id|id==&c.id)).collect();
        visible.sort_by_key(|c|(if self.config.group_by_server{c.server.clone()}else{String::new()},layout::order_key(&self.config.camera_order,&c.id)));
        let mut widths=HashMap::new();
        if visible.is_empty(){ui.painter().text(area.center(),Align2::CENTER_CENTER,if cameras.is_empty(){"Open Settings to connect"}else{"All cameras are hidden"},FontId::proportional(18.),Color32::GRAY);}
        let cols=if self.config.columns==0{(visible.len() as f32).sqrt().ceil().max(1.) as usize}else{self.config.columns};
        let rows=self.config.rows.max(visible.len().div_ceil(cols)).max(1);
        let server=self.config.fit=="server" && self.config.arrangement=="grid" && focus.is_none() && visible.iter().all(|c|c.rect.is_some()&&c.server==PRIMARY)&&cameras.iter().all(|c|c.server==PRIMARY);
        let night=self.config.night&&is_night(&chrono::Local::now().format("%H:%M").to_string(),&self.config.night_start,&self.config.night_end);
        let red=if night{self.config.night_filter}else{self.config.day_filter};
        let brightness=if night{self.config.brightness}else{100};
        let level=((brightness as u32*255)/100) as u8;let gb=((level as u32*(100-red as u32))/100) as u8;
        let tint=Color32::from_rgb(level,gb,gb);
        let mut clicked=None;let mut hide=None;let mut refresh=None;let mut move_camera=None;let mut transform_change=None;
        for (i,camera) in visible.iter().enumerate(){
            let rect=if focus.is_some(){area}else if server{
                let w=area.width().min(area.height()*aspect);let h=w/aspect;let base=Rect::from_center_size(area.center(),Vec2::new(w,h));let r=camera.rect.unwrap();
                Rect::from_min_size(base.min+Vec2::new(w*r[0],h*r[1]),Vec2::new(w*r[2],h*r[3]))
            }else{layout::tile(area,i,visible.len(),cols,rows,&self.config.arrangement)};
            let gap=if focus.is_some(){0.}else{self.config.camera_gap as f32/2.};let rect=rect.shrink(gap);
            if rect.width()<5.||rect.height()<=self.config.header_height as f32+2.{continue}
            let header=Rect::from_min_max(rect.min,Pos2::new(rect.right(),(rect.top()+self.config.header_height as f32).min(rect.bottom())));
            let image_rect=Rect::from_min_max(Pos2::new(rect.left()+1.,header.bottom()),rect.max-Vec2::splat(1.));
            let painter=ui.painter_at(rect);
            painter.rect_filled(rect,2.,Color32::BLACK);painter.rect_filled(header,2.,Color32::from_gray(36));
            painter.rect_stroke(rect,2.,Stroke::new(1.,Color32::from_gray(62)),StrokeKind::Inside);
            let dpi=ui.ctx().pixels_per_point();let cap=servers::pixel_cap(&self.config,&camera.server,&camera.id);
            let width=match self.config.resolution.as_str(){"native"=>0,"wall"=>((area.width()*dpi) as u32).clamp(64,cap).min(camera.width),_=>((rect.width()*dpi) as u32).clamp(64,cap).min(camera.width)};
            widths.insert(camera.id.clone(),width);
            let transform=self.config.transforms.get(&camera.id).copied().unwrap_or_default();
            let zoom=self.zoom.entry(camera.id.clone()).or_default();
            let tile=self.tiles.entry(camera.id.clone()).or_default();
            let replay=self.paused.is_some()||self.delay>0.;
            let frame=frames.get(&camera.id);
            let status=if frame.is_none(){if replay{"No retained frame"}else{errors.get(&camera.id).map(String::as_str).unwrap_or("Waiting")}}else if replay{"REPLAY"}else{errors.get(&camera.id).map(String::as_str).unwrap_or_else(||if frame.unwrap().time.elapsed().as_secs()>camera_override(&self.config,&camera.server,&camera.id).0{"Stalled"}else{"LIVE"})};
            let status=if tile.bad && frame.is_some(){"Invalid JPEG"}else{status};
            let mut status_text=status.to_string();if let Some(f)=frame{if f.transport=="H264 HW"||f.transport=="JPEG fallback"{status_text.push_str(" · ");status_text.push_str(f.transport);}}if !replay{if camera.status.fresh(self.config.monitoring.metadata_seconds){if camera.status.motion==Some(true){status_text.push_str(" · MOTION");}if camera.status.recording==Some(true){status_text.push_str(" · REC");}if camera.status.alerting==Some(true){status_text.push_str(" · ALERT");}if camera.status.online==Some(false){status_text.push_str(" · OFFLINE");}if camera.status.motion.is_none()||camera.status.recording.is_none(){status_text.push_str(" · ?");}}else{status_text.push_str(" · ?");}}
            let color=match status{"LIVE"=>Color32::from_rgb(157,214,170),"REPLAY"=>Color32::from_rgb(184,204,230),_=>Color32::from_rgb(226,180,124)};
            let status_galley=painter.layout_no_wrap(status_text.clone(),FontId::proportional(12.),color);
            let name_rect=Rect::from_min_max(header.min,Pos2::new((header.right()-status_galley.size().x-14.).max(header.left()),header.bottom()));
            painter.with_clip_rect(name_rect).text(header.left_center()+Vec2::new(7.,0.),Align2::LEFT_CENTER,if self.config.monitoring.show_server{format!("{} · {}",server_name(&self.config,&camera.server),camera.name)}else{camera.name.clone()},FontId::proportional(13.),Color32::from_gray(237));
            painter.text(header.right_center()-Vec2::new(7.,0.),Align2::RIGHT_CENTER,status_text,FontId::proportional(12.),color);
            if let Some(frame)=frame{
                let pxw=image_rect.width().max(1.)*dpi;let pxh=image_rect.height().max(1.)*dpi;
                let scale=(cap as f32/pxw).min(1080./pxh).min(1.);
                let bucket=|v:f32,cap:u32|((v.max(1.) as u32).div_ceil(32)*32).min(cap).max(1);
                let sig=Signature{generation:self.generation,sequence:frame.sequence,width:bucket(pxw*scale,cap),height:bucket(pxh*scale,1080),fill:self.config.fit=="fill",scaled:camera_override(&self.config,&camera.server,&camera.id).1};
                if tile.shown!=Some(sig)&&tile.pending!=Some(sig){
                    if self.pool.submit(Job{id:camera.id.clone(),sig,data:frame.data.clone(),raw:frame.raw},focus.is_some()){tile.pending=Some(sig);}
                }
                if let Some(tex)=&tile.texture{
                    if !replay||tile.shown.is_some_and(|s|s.sequence==sig.sequence){
                        crate::transforms::paint(&painter,tex,image_rect,sig.fill,transform,*zoom,tint);
                    }
                }
            }else{tile.texture=None;tile.shown=None;tile.bad=false;}
            let response=ui.interact(rect,ui.id().with(&camera.id),if focus.as_deref()==Some(&camera.id){Sense::click_and_drag()}else{Sense::click()});
            if focus.as_deref()==Some(&camera.id){if response.hovered(){let wheel=ui.input(|i|i.smooth_scroll_delta.y);if wheel.abs()>0.1{zoom.change(wheel*0.003);ui.ctx().request_repaint();}}
                if response.dragged()&&zoom.factor>1.{zoom.pan(response.drag_delta(),image_rect.size(),transform);ui.ctx().request_repaint();}}
            if response.clicked(){clicked=Some(camera.id.clone())}
            response.context_menu(|ui|{
                if ui.button(if focus.is_some(){"Return to grid"}else{"Focus camera"}).clicked(){clicked=Some(camera.id.clone());ui.close_menu();}
                if ui.button("Hide camera").clicked(){hide=Some(camera.id.clone());ui.close_menu();}
                if ui.button(if secondary{"Move to main window"}else{"Move to monitor 2"}).clicked(){move_camera=Some(camera.id.clone());ui.close_menu();}
                if ui.button("Refresh displayed image").clicked(){refresh=Some(camera.id.clone());ui.close_menu();}
                ui.label(format!("Source: {} × {}",camera.width,camera.height));ui.label(format!("Status: {status}"));
                if ui.button("Reset digital zoom").clicked(){*zoom=Default::default();ui.close_menu();}
                if ui.button("Rotate 90°").clicked(){let mut t=transform;t.quarter_turns=(t.quarter_turns+1)%4;transform_change=Some((camera.id.clone(),t));ui.close_menu();}
                if ui.button("Mirror horizontally").clicked(){let mut t=transform;t.mirror=!t.mirror;transform_change=Some((camera.id.clone(),t));ui.close_menu();}
                if ui.button("Flip vertically").clicked(){let mut t=transform;t.flip=!t.flip;transform_change=Some((camera.id.clone(),t));ui.close_menu();}
                if ui.button("Reset orientation").clicked(){transform_change=Some((camera.id.clone(),Default::default()));ui.close_menu();}
                if focus.as_deref()==Some(&camera.id)&&!self.config.read_only&&camera.status.ptz&&camera.status.fresh(self.config.monitoring.metadata_seconds){
                    let enabled=if camera.server==PRIMARY{self.config.primary_ptz}else{self.config.servers.iter().find(|p|p.id==camera.server).is_some_and(|p|p.ptz)};
                    let permitted=self.engine.as_ref().is_some_and(|e|e.state.lock().unwrap().servers.get(&camera.server).is_some_and(|h|h.account_ptz));
                    if enabled&&permitted{ui.separator();ui.label("PTZ step controls");let commands=[("↖",Ptz::UpLeft),("↑",Ptz::Up),("↗",Ptz::UpRight),("←",Ptz::Left),("Stop",Ptz::Stop),("→",Ptz::Right),("↙",Ptz::DownLeft),("↓",Ptz::Down),("↘",Ptz::DownRight)];
                        egui::Grid::new("ptz").num_columns(3).show(ui,|ui|{for(i,(label,command))in commands.into_iter().enumerate(){if ui.small_button(label).clicked(){if let Some(e)=&self.engine{e.ptz(&camera.id,command);}}if i%3==2{ui.end_row();}}});
                        ui.horizontal(|ui|{for(label,command)in [("Zoom +",Ptz::ZoomIn),("Zoom −",Ptz::ZoomOut),("Home",Ptz::Home)]{if ui.small_button(label).clicked(){if let Some(e)=&self.engine{e.ptz(&camera.id,command);}}}});
                        ui.horizontal_wrapped(|ui|{for n in 1..=20{if ui.small_button(n.to_string()).clicked(){if let Some(e)=&self.engine{e.ptz(&camera.id,Ptz::Preset(n));}}}});
                    }
                }
            });
        }
        if let Some((id,t))=transform_change{self.config.transforms.insert(id,t);self.persist();}
        if hide.is_some()||move_camera.is_some()||clicked.is_some(){self.manual_layout();}
        if let Some(id)=refresh{self.tiles.remove(&id);self.invalidate_render();}
        if let Some(id)=hide{self.config.hidden.insert(id);self.focus=None;self.secondary_focus=None;self.invalidate_render();self.persist();}
        if let Some(id)=move_camera{if secondary{self.config.secondary_ids.remove(&id);}else{self.config.secondary_ids.insert(id);self.config.second_window=true;}self.focus=None;self.secondary_focus=None;self.invalidate_render();self.persist();}
        if let Some(id)=clicked{self.automatic_focus=None;let next=if focus.as_deref()==Some(&id){None}else{Some(id)};if secondary{self.secondary_focus=next}else{self.focus=next}self.invalidate_render();}
        widths
    }
    fn second_wall(&mut self,ctx:&egui::Context,cameras:&[Camera],aspect:f32,frames:&HashMap<String,Frame>,errors:&HashMap<String,String>)->HashMap<String,u32>{
        let (size,pos)=Config::parse_geometry(&self.config.secondary_geometry);
        let id=egui::ViewportId::from_hash_of("blueiris-secondary");
        let mut builder=egui::ViewportBuilder::default().with_title("Blue Iris Viewer — Monitor 2").with_inner_size(size).with_min_inner_size([320.,220.]).with_icon(crate::icon::load()).with_fullscreen(self.config.secondary_fullscreen);
        if let Some(pos)=pos{builder=builder.with_position(pos);}
        let mut widths=HashMap::new();let mut close=false;
        ctx.show_viewport_immediate(id,builder,|ctx,class|{
            let mut content=|ui:&mut egui::Ui|{
                ui.horizontal(|ui|{
                    if ui.small_button("Fullscreen").clicked(){self.config.secondary_fullscreen=!self.config.secondary_fullscreen;ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.config.secondary_fullscreen));}
                    if ui.small_button("Return cameras to main").clicked(){close=true;}
                    ui.label("Monitor 2 · shared live / replay controls");
                });
                ui.separator();widths=self.wall(ui,cameras,aspect,frames,errors,true);
            };
            if class==egui::ViewportClass::Embedded{egui::Window::new("Monitor 2").show(ctx,|ui|content(ui));}
            else{egui::CentralPanel::default().show(ctx,|ui|content(ui));}
            if class!=egui::ViewportClass::Embedded&&ctx.input(|i|i.viewport().close_requested()){close=true;}
            if !self.config.secondary_fullscreen&&class!=egui::ViewportClass::Embedded{
                if let Some((size,pos))=ctx.input(|i|{let v=i.viewport();if v.maximized.unwrap_or(false){None}else{Some((v.inner_rect?.size(),v.outer_rect?.min))}}){
                    self.config.secondary_geometry=format!("{}x{}{:+}{:+}",size.x as i32,size.y as i32,pos.x as i32,pos.y as i32);
                }
            }
        });
        if close{self.config.second_window=false;self.secondary_focus=None;self.focus=None;self.invalidate_render();self.persist();}
        widths
    }
    fn receive(&mut self,ctx:&egui::Context){
        let mut uploaded=0;
        while let Ok(frame)=self.pool.receive.try_recv(){
            if frame.sig.generation!=self.generation{continue}
            if let Some(tile)=self.tiles.get_mut(&frame.id){
                let Some(pending)=tile.pending else{continue};
                if pending.width!=frame.sig.width||pending.height!=frame.sig.height||pending.fill!=frame.sig.fill||pending.scaled!=frame.sig.scaled{continue}
                let replay=self.paused.is_some()||self.delay>0.;
                if (replay&&pending.sequence!=frame.sig.sequence)||(!replay&&tile.shown.is_some_and(|s|s.sequence>frame.sig.sequence)){continue}
                if pending==frame.sig{tile.pending=None;}
                tile.shown=Some(frame.sig);self.diagnostics.decoded(frame.decode_ms,frame.image.is_some());
                if let Some(engine)=&self.engine{if let Some(h)=engine.state.lock().unwrap().health.get_mut(&frame.id){h.decode_ms=if h.decode_ms==0.{frame.decode_ms}else{h.decode_ms*0.9+frame.decode_ms*0.1};if frame.image.is_some(){h.uploaded+=1;}}}
                if let Some(image)=frame.image{
                    let filter=if camera_override(&self.config,servers::split_camera(&frame.id).map(|x|x.0).unwrap_or(PRIMARY),&frame.id).2{egui::TextureOptions::NEAREST}else{egui::TextureOptions::LINEAR};
                    if let Some(tex)=tile.texture.as_mut(){tex.set(image,filter)}else{tile.texture=Some(ctx.load_texture(&frame.id,image,filter))}
                    uploaded+=1;
                    tile.bad=false;
                }else{tile.texture=None;tile.bad=true;}
            }
            if uploaded>=self.config.upload_budget{ctx.request_repaint_after(Duration::from_millis(8));break;}
        }
    }
    fn alert_tick(&mut self,ctx:&egui::Context){
        let Some(engine)=&self.engine else{return};
        let (mut events,thumbnail,known)={let mut state=engine.state.lock().unwrap();let known=state.cameras.iter().map(|c|c.id.clone()).collect::<HashSet<_>>();(state.alerts.new.drain(..).collect::<Vec<_>>(),state.thumbnail.take(),known)};
        events.sort_by(|a,b|b.date.cmp(&a.date).then_with(||a.key.cmp(&b.key)));
        if let Some((key,result))=thumbnail{if self.alert_selected.as_deref()==Some(&key){
            self.alert_image=None;self.alert_image_status="Alert image could not be decoded.".into();
            match result{Ok(bytes)=>{
                let reader=image::ImageReader::with_format(std::io::Cursor::new(bytes.as_ref()),image::ImageFormat::Jpeg);
                if reader.into_dimensions().ok().is_some_and(|(w,h)|u64::from(w)*u64::from(h)<=2_000_000){
                    if let Ok(img)=image::load_from_memory_with_format(&bytes,image::ImageFormat::Jpeg){
                        let img=img.thumbnail(320,240).into_rgb8();let color=egui::ColorImage::from_rgb([img.width()as usize,img.height()as usize],img.as_raw());
                        self.alert_image=Some(ctx.load_texture("selected-alert",color,egui::TextureOptions::LINEAR));self.alert_image_status.clear();
                    }
                }
            },Err(e)=>self.alert_image_status=e}
        }}
        if let Some((id,until,secondary))=self.automatic_focus.clone(){if Instant::now()>=until{
            let focus=if secondary{&mut self.secondary_focus}else{&mut self.focus};
            if focus.as_deref()==Some(&id){*focus=None;self.invalidate_render();}
            self.automatic_focus=None;
        }}
        if !self.config.monitoring.notifications&&!self.config.monitoring.auto_focus{return}
        let options=&self.config.monitoring;
        let now=chrono::Local::now().format("%H:%M").to_string();
        if is_night(&now,&options.quiet_start,&options.quiet_end){return}
        self.alerts_recent.retain(|_,t|t.elapsed()<Duration::from_secs(600));
        for alert in events{
            if self.config.muted_alerts.contains(&alert.camera)||!known.contains(&alert.camera){continue}
            if !options.match_text.is_empty()&&!alert.memo.to_lowercase().contains(&options.match_text.to_lowercase()){continue}
            if self.alerts_recent.get(&alert.camera).is_some_and(|t|t.elapsed()<Duration::from_secs(options.cooldown)){continue}
            self.alerts_recent.insert(alert.camera.clone(),Instant::now());
            if options.notifications&&self.focus.as_deref()!=Some(&alert.camera)&&self.secondary_focus.as_deref()!=Some(&alert.camera){
                self.notification_worker.send("Blue Iris Viewer".into(),"A new camera alert is available. Open the Alerts view for details.".into());
            }
            if options.auto_focus&&self.monitor_page==0&&(self.live_filter.is_empty()||self.live_filter==alert.server)&&!self.settings&&self.delay==0.&&self.paused.is_none()&&(self.focus.is_none()||self.focus==self.cycle_focus)&&self.secondary_focus.is_none()&&!self.config.hidden.contains(&alert.camera)&&self.last_auto.is_none_or(|t|t.elapsed()>=Duration::from_secs(options.cooldown)){
                let secondary=self.config.second_window&&self.config.secondary_ids.contains(&alert.camera);
                if secondary{self.secondary_focus=Some(alert.camera.clone());}else{self.focus=Some(alert.camera.clone());}self.cycle_focus=None;
                self.automatic_focus=Some((alert.camera,Instant::now()+Duration::from_secs(options.focus_seconds),secondary));self.last_auto=Some(Instant::now());break;
            }
        }
    }
    fn monitor_ui(&mut self,ui:&mut egui::Ui,cameras:&[Camera]){
        let Some(engine)=&self.engine else{ui.label("No connected servers.");return};
        let (health,servers,items)={let s=engine.state.lock().unwrap();(s.health.clone(),s.servers.clone(),s.alerts.items.clone())};let mut server_action=None;
        ui.horizontal(|ui|{ui.label("Filter");ui.text_edit_singleline(&mut self.filter);ui.label("Server");egui::ComboBox::from_id_salt("server-filter").selected_text(if self.server_filter.is_empty(){"All".into()}else{server_name(&self.config,&self.server_filter)}).show_ui(ui,|ui|{ui.selectable_value(&mut self.server_filter,String::new(),"All");for(id,h)in &servers{ui.selectable_value(&mut self.server_filter,id.clone(),&h.name);}});});
        if self.monitor_page==1{
            ui.heading("Recent alerts — local acknowledgment");
            ui.horizontal(|ui|{ui.label("Date (YYYY-MM-DD)");ui.add(egui::TextEdit::singleline(&mut self.date_filter).desired_width(110.));for(i,label)in ["All","Unacknowledged","Acknowledged"].into_iter().enumerate(){ui.selectable_value(&mut self.ack_filter,i,label);}});
            let filter=self.filter.to_lowercase();let mut selected=None;let mut focus=None;let mut ack=None;
            egui::ScrollArea::vertical().max_height((ui.available_height()*0.55).max(100.)).show(ui,|ui|{
                for a in items.iter().filter(|a|(self.server_filter.is_empty()||self.server_filter==a.server)&&(filter.is_empty()||a.memo.to_lowercase().contains(&filter)||a.camera.to_lowercase().contains(&filter))){
                    let label=cameras.iter().find(|c|c.id==a.camera).map(|c|c.name.as_str()).unwrap_or(a.camera.as_str());
                    let date=chrono::DateTime::<chrono::Utc>::from_timestamp(a.date,0).map(|d|d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default();
                    if (!self.date_filter.is_empty()&&!date.starts_with(&self.date_filter))||(self.ack_filter==1&&self.alert_ack.contains(&a.key))||(self.ack_filter==2&&!self.alert_ack.contains(&a.key)){continue}
                    ui.push_id(&a.key,|ui|{ui.horizontal_wrapped(|ui|{
                        if ui.selectable_label(self.alert_selected.as_deref()==Some(&a.key),format!("{date} · {} · {label}",server_name(&self.config,&a.server))).clicked(){selected=Some(a.clone());}
                        ui.label(if a.memo.is_empty(){"No AI memo available"}else{a.memo.as_str()});
                        if ui.small_button(if self.alert_ack.contains(&a.key){"Acknowledged"}else{"Acknowledge"}).clicked(){ack=Some(a.key.clone());}
                        if ui.small_button("Focus live").clicked(){focus=Some(a.camera.clone());}
                    });});ui.separator();
                }
            });
            if let Some(key)=ack{if self.alert_ack.len()>=500{self.alert_ack.clear();}self.alert_ack.insert(key);}
            if let Some(alert)=selected{self.alert_selected=Some(alert.key.clone());self.alert_image=None;self.alert_image_status=if engine.thumbnail(alert){"Loading thumbnail...".into()}else{"Thumbnail request unavailable.".into()};}
            if let Some(image)=&self.alert_image{ui.image((image.id(),image.size_vec2()));}else if !self.alert_image_status.is_empty(){ui.label(&self.alert_image_status);}
            if let Some(id)=focus{if cameras.iter().any(|c|c.id==id){self.manual_layout();self.monitor_page=0;self.live_filter.clear();self.config.hidden.remove(&id);if self.config.second_window&&self.config.secondary_ids.contains(&id){self.secondary_focus=Some(id)}else{self.focus=Some(id)}self.automatic_focus=None;self.invalidate_render();}}
        }else{
            ui.heading("Server health");
            let profiles=std::iter::once(servers::primary_profile(&self.config)).chain(self.config.servers.iter().cloned());
            for profile in profiles{if !self.server_filter.is_empty()&&self.server_filter!=profile.id{continue}
                let h=servers.get(&profile.id);
                ui.push_id(&profile.id,|ui|{ui.horizontal_wrapped(|ui|{
                    ui.label(format!("{} · {} · metadata {} ms · retries {} · online {} · last metadata {}",profile.name,h.map(|h|h.status.as_str()).unwrap_or("Disconnected"),h.map(|h|h.latency_ms).unwrap_or(0),h.map(|h|h.retries).unwrap_or(0),h.and_then(|h|h.connected_at).map(|t|format!("{} s",t.elapsed().as_secs())).unwrap_or("—".into()),h.and_then(|h|h.last_metadata).map(|t|format!("{} s ago",t.elapsed().as_secs())).unwrap_or("—".into())));
                    if ui.add_enabled(profile.enabled&&!profile.url.is_empty(),egui::Button::new("Connect").small()).clicked(){server_action=Some((profile.clone(),true));}
                    if ui.small_button("Disconnect").clicked(){server_action=Some((profile.clone(),false));}
                });});
            }
            ui.separator();ui.heading("Camera health");
            ui.horizontal(|ui|{ui.label("Sort");for(i,label)in ["Name","Errors","FPS","Bandwidth"].into_iter().enumerate(){ui.selectable_value(&mut self.health_sort,i,label);}});
            self.health_samples.retain(|id,_|health.contains_key(id));for(id,h)in &health{self.health_samples.entry(id.clone()).or_insert_with(||crate::monitor::Sample::new(h)).update(h);}
            let mut sorted:Vec<_>=cameras.iter().collect();sorted.sort_by(|a,b|match self.health_sort{1=>health.get(&b.id).map(|h|h.errors).cmp(&health.get(&a.id).map(|h|h.errors)),2=>self.health_samples.get(&b.id).map(|h|h.fps).unwrap_or(0.).total_cmp(&self.health_samples.get(&a.id).map(|h|h.fps).unwrap_or(0.)),3=>self.health_samples.get(&b.id).map(|h|h.mbps).unwrap_or(0.).total_cmp(&self.health_samples.get(&a.id).map(|h|h.mbps).unwrap_or(0.)),_=>a.name.cmp(&b.name)});
            egui::ScrollArea::both().show(ui,|ui|{egui::Grid::new("health").striped(true).show(ui,|ui|{
                for label in ["Server / camera","Metadata","Last frame","Capture / upload FPS","Payload Mb/s","Frame prep ms","Errors","Width","Transport"]{ui.strong(label);}ui.end_row();
                for c in sorted.into_iter().filter(|c|(self.server_filter.is_empty()||c.server==self.server_filter)&&(self.filter.is_empty()||c.name.to_lowercase().contains(&self.filter.to_lowercase()))){
                    let h=health.get(&c.id).cloned().unwrap_or_default();
                    ui.label(format!("{} / {}",server_name(&self.config,&c.server),c.name));
                    ui.label(if !c.status.fresh(self.config.monitoring.metadata_seconds){"Unknown"}else if c.status.online==Some(false){"Offline"}else if c.status.recording==Some(true){"Recording"}else if c.status.motion==Some(true){"Motion"}else{"Available"});
                    ui.label(h.last_frame.map(|t|format!("{} s",t.elapsed().as_secs())).unwrap_or("Never".into()));let rates=self.health_samples.get(&c.id);ui.label(format!("{:.1} / {:.1}",rates.map(|r|r.fps).unwrap_or(0.),rates.map(|r|r.texture_fps).unwrap_or(0.)));ui.label(format!("{:.2}",rates.map(|r|r.mbps).unwrap_or(0.)));ui.label(format!("{:.1}",h.decode_ms));ui.label(format!("{} ({} consecutive)",h.errors,h.consecutive));ui.label(if h.requested_width==0{"Native".into()}else{h.requested_width.to_string()});ui.label(h.transport).on_hover_text(&h.video_detail);ui.end_row();
                }
            });});
        }
        if let Some((profile,connect))=server_action{if let Some(engine)=self.engine.as_mut(){if connect{engine.start_server(&self.rt,&self.config,profile,None,ui.ctx().clone());}else{engine.stop_server(&profile.id);}}self.focus=None;self.secondary_focus=None;self.automatic_focus=None;self.invalidate_render();}
    }
    fn restore_schedule(&mut self){
        if let Some(base)=self.schedule_base.take(){base.apply(&mut self.config);self.active_schedule=None;self.focus=None;self.secondary_focus=None;self.invalidate_render();}
    }
    fn manual_layout(&mut self){
        self.automation_paused=true;self.automatic_focus=None;
        if self.cycle_focus.take().is_some(){self.focus=None;}
        self.restore_schedule();
    }
    fn automation_tick(&mut self,cameras:&[Camera],errors:&HashMap<String,String>){
        if self.automation_paused||self.settings||self.monitor_page!=0||self.paused.is_some()||self.delay>0.||self.automatic_focus.is_some(){return}
        let selected=crate::scheduler::selected(&self.config.automation.schedules).map(|s|s.preset.clone());
        if selected!=self.active_schedule{
            self.restore_schedule();
            if let Some(name)=selected.clone(){if let Some(preset)=self.config.presets.iter().find(|p|p.name==name).cloned(){
                if self.cycle_focus.take().is_some(){self.focus=None;}
                self.schedule_base=Some(LayoutPreset::from_config("baseline".into(),&self.config));preset.apply(&mut self.config);self.active_schedule=Some(name);self.focus=None;self.secondary_focus=None;self.invalidate_render();self.diagnostics.event("Scheduled layout activated");
            }}
        }
        if self.active_schedule.is_some(){return}
        if !self.config.automation.cycling{if let Some(old)=self.cycle_focus.take(){if self.focus.as_deref()==Some(&old){self.focus=None;self.invalidate_render();}}return}
        if self.focus.is_some()&&self.focus!=self.cycle_focus{return}
        if Instant::now()<self.cycle_due{return}
        let mut candidates:Vec<&Camera>=cameras.iter().filter(|c|(self.live_filter.is_empty()||c.server==self.live_filter)&&!self.config.hidden.contains(&c.id)&&!(self.config.second_window&&self.config.secondary_ids.contains(&c.id))&&!errors.contains_key(&c.id)&&(self.config.automation.camera_ids.is_empty()||self.config.automation.camera_ids.contains(&c.id))).collect();
        candidates.sort_by_key(|c|layout::order_key(&self.config.camera_order,&c.id));
        if candidates.is_empty(){return}
        let index=self.cycle_focus.as_ref().and_then(|id|candidates.iter().position(|c|&c.id==id)).map(|i|(i+1)%candidates.len()).unwrap_or(0);
        let id=candidates[index].id.clone();self.cycle_focus=Some(id.clone());self.focus=Some(id);self.cycle_due=Instant::now()+Duration::from_secs(self.config.automation.interval);self.invalidate_render();
    }
    fn geometry(&mut self,ctx:&egui::Context){
        if self.fullscreen||self.borderless{return}
        let g=ctx.input(|i|{let v=i.viewport();Some((v.inner_rect?.size(),v.outer_rect?.min,v.maximized.unwrap_or(false)))});
        if let Some((size,pos,false))=g{
            let value=format!("{}x{}{:+}{:+}",size.x as i32,size.y as i32,pos.x as i32,pos.y as i32);
            if value!=self.config.geometry{self.config.geometry=value;if self.settings{self.draft.geometry=self.config.geometry.clone();}}
        }
        if self.geometry_saved.elapsed()>Duration::from_secs(5){self.geometry_saved=Instant::now();if self.last_saved_geometry!=self.config.geometry||self.secondary_last_geometry!=self.config.secondary_geometry{self.persist();}}
    }
}
impl eframe::App for App{
    fn update(&mut self,ctx:&egui::Context,frame:&mut eframe::Frame){
        if !self.chrome_set&&!self.borderless{dark_chrome(frame);self.chrome_set=true;}
        self.poll_vault(ctx);self.alert_tick(ctx);
        if let Some(receiver)=&self.test_receiver{if let Ok(message)=receiver.try_recv(){self.test_message=message;self.test_receiver=None;}}
        if let Some(tray)=&self.tray{tray.poll(ctx);}
        if let Some(receiver)=&self.benchmark_result{if let Ok(result)=receiver.try_recv(){self.benchmark_text=result.unwrap_or_else(|e|e);self.benchmark_result=None;}}
        let minimized=ctx.input(|i|i.viewport().minimized.unwrap_or(false))&&!self.config.second_window;
        if let Some(engine)=&self.engine{engine.minimized(minimized);}
        if minimized!=self.was_minimized{self.was_minimized=minimized;self.invalidate_render();}
        if minimized{while self.pool.receive.try_recv().is_ok(){}ctx.request_repaint_after(Duration::from_secs(2));return}
        let replay=self.paused.is_some()||self.delay>0.;
        if replay!=self.render_replay{self.render_replay=replay;self.invalidate_render();}
        self.receive(ctx);let(mut cameras,mut aspect,available,mut frames,mut errors,count,bytes)=self.snapshot();
        let initial_generation=self.generation;self.automation_tick(&cameras,&errors);
        if self.generation!=initial_generation{let (c,ar,_,f,e,_,_)=self.snapshot();cameras=c;aspect=ar;frames=f;errors=e;}
        let before=self.generation;
        if ctx.input(|i|i.pointer.delta()!=Vec2::ZERO||i.pointer.any_pressed()||!i.events.is_empty()){self.last_activity=Instant::now();}
        let controls=self.settings||self.config.auto_hide_seconds==0||self.last_activity.elapsed()<Duration::from_secs(self.config.auto_hide_seconds.into());
        self.diagnostics.dropped=self.pool.dropped.load(std::sync::atomic::Ordering::Relaxed);
        if !self.settings&&!ctx.wants_keyboard_input(){
            let pressed=|k|ctx.input(|i|i.key_pressed(k));
            if pressed(Key::O){self.open_settings()}if pressed(Key::M){self.manual_layout();self.config.second_window=!self.config.second_window;self.focus=None;self.secondary_focus=None;self.invalidate_render();self.persist();}if pressed(Key::F){self.toggle_full(ctx)}if pressed(Key::L){self.live()}if pressed(Key::Space){self.pause(available)}if pressed(Key::ArrowLeft){self.step(1.,available)}if pressed(Key::ArrowRight){self.step(-1.,available)}
            if pressed(Key::Escape){if self.focus.is_some(){self.manual_layout();self.focus=None;self.invalidate_render();}else if self.fullscreen{self.toggle_full(ctx)}else if self.borderless{self.toggle_border(ctx)}}
        }
        if controls{egui::TopBottomPanel::top("toolbar").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                for (i,label) in ["Live","Alerts","Health"].into_iter().enumerate(){ui.selectable_value(&mut self.monitor_page,i,label);}
                if self.monitor_page==0{let old=self.live_filter.clone();egui::ComboBox::from_id_salt("live-server").selected_text(if self.live_filter.is_empty(){"All servers".into()}else{server_name(&self.config,&self.live_filter)}).show_ui(ui,|ui|{ui.selectable_value(&mut self.live_filter,String::new(),"All servers");ui.selectable_value(&mut self.live_filter,PRIMARY.into(),&self.config.primary_name);for p in &self.config.servers{ui.selectable_value(&mut self.live_filter,p.id.clone(),&p.name);}});if old!=self.live_filter{self.manual_layout();self.focus=None;self.secondary_focus=None;self.invalidate_render();}}
                if ui.small_button("Settings").on_hover_text("Settings (O)").clicked(){self.open_settings()}if ui.small_button("Disconnect").clicked(){self.disconnect()}if ui.small_button("Monitor 2").on_hover_text("Toggle second window (M)").clicked(){self.manual_layout();self.config.second_window=!self.config.second_window;self.focus=None;self.secondary_focus=None;self.invalidate_render();self.persist();}if ui.small_button("Full").on_hover_text("Fullscreen (F)").clicked(){self.toggle_full(ctx)}if ui.small_button("Border").on_hover_text("Toggle borderless mode").clicked(){self.toggle_border(ctx)}if ui.small_button("Live").on_hover_text("Return to live (L)").clicked(){self.live()}if ui.add_enabled(available>0.,egui::Button::new("Pause").small()).on_hover_text("Pause / resume (Space)").clicked(){self.pause(available)}
                if self.automation_paused&&(self.config.automation.cycling||self.config.automation.schedules.iter().any(|s|s.enabled)){if ui.small_button("Resume automation").clicked(){self.automation_paused=false;self.focus=None;self.secondary_focus=None;self.cycle_due=Instant::now();}}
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
        let mut widths=egui::CentralPanel::default().show(ctx,|ui|if self.monitor_page==0{self.wall(ui,&cameras,aspect,&frames,&errors,false)}else{self.monitor_ui(ui,&cameras);HashMap::new()}).inner;
        if self.config.second_window{widths.extend(self.second_wall(ctx,&cameras,aspect,&frames,&errors));}
        let ids:HashSet<&str>=widths.keys().map(String::as_str).collect();self.tiles.retain(|id,_|ids.contains(id.as_str()));self.pool.retain(&ids);
        if let Some(engine)=&self.engine{if self.monitor_page!=0{let previous=engine.state.lock().unwrap().view.widths.clone();for (id,w) in previous{widths.entry(id).or_insert(w);}}engine.view(View{hidden:self.config.hidden.clone(),focus:if self.config.second_window{None}else{self.focus.clone()},widths,minimized:false,ptz_focus:self.focus.iter().chain(self.secondary_focus.iter()).cloned().collect()});}
        if self.settings{self.settings_ui(ctx,&cameras)}
        self.geometry(ctx);
        // Network/decoder workers request repaint on new data. Timers cover heartbeat, stale labels, replay and controls.
        let ms=if self.delay>0.&&self.paused.is_none(){100}else if self.config.auto_hide_seconds>0||self.config.heartbeat||self.tray.is_some(){500}else{1000};
        ctx.request_repaint_after(Duration::from_millis(ms));
    }
}
impl Drop for App{fn drop(&mut self){self.diagnostics.event("Application stopped");self.vault.invalidate();self.pending_password=None;self.engine=None;let _=self.saveable_config().save();}}
fn new_server_id(c:&mut Config)->String{loop{let id=format!("s{}",c.next_server);c.next_server=c.next_server.wrapping_add(1);if !c.servers.iter().any(|p|p.id==id){return id}}}
fn server_name(c:&Config,id:&str)->String{if id==PRIMARY{c.primary_name.clone()}else{c.servers.iter().find(|p|p.id==id).map(|p|p.name.clone()).unwrap_or_else(||id.into())}}
fn camera_override(c:&Config,server:&str,key:&str)->(u64,bool,bool){
    let s=if server==PRIMARY{Some(&c.primary_performance)}else{c.servers.iter().find(|p|p.id==server).map(|p|&p.performance)};
    let p=c.camera_performance.get(key);
    let stall=p.and_then(|x|x.stall).or_else(||s.and_then(|x|x.stall)).unwrap_or(c.stall).clamp(1,600);
    let decoder=p.and_then(|x|x.decoder.as_deref()).or_else(||s.and_then(|x|x.decoder.as_deref())).unwrap_or(&c.decoder);
    let filter=p.and_then(|x|x.filter.as_deref()).or_else(||s.and_then(|x|x.filter.as_deref())).unwrap_or(&c.texture_filter);
    (stall,decoder=="scaled",filter=="nearest")
}
fn optional_number<T:egui::emath::Numeric+Copy>(ui:&mut egui::Ui,label:&str,v:&mut Option<T>,default:T,range:std::ops::RangeInclusive<T>){
    ui.horizontal(|ui|{let mut active=v.is_some();if ui.checkbox(&mut active,label).changed(){*v=if active{Some(default)}else{None};}if let Some(value)=v{ui.add(egui::DragValue::new(value).range(range));}});
}
fn optional_choice(ui:&mut egui::Ui,label:&str,value:&mut Option<String>,options:&[&str]){
    ui.horizontal(|ui|{ui.label(label);egui::ComboBox::from_id_salt(label).selected_text(value.as_deref().unwrap_or("Inherit")).show_ui(ui,|ui|{ui.selectable_value(value,None,"Inherit");for opt in options{ui.selectable_value(value,Some((*opt).into()),*opt);}});});
}
fn performance_ui(ui:&mut egui::Ui,p:&mut servers::Performance){
    optional_number(ui,"Grid FPS",&mut p.grid_fps,5,1..=30);optional_number(ui,"Focused FPS",&mut p.focus_fps,15,1..=30);optional_number(ui,"Background FPS",&mut p.background_fps,2,1..=30);
    optional_number(ui,"Resolution cap",&mut p.resolution,1280,320..=1920);optional_number(ui,"JPEG quality",&mut p.quality,80,0..=100);optional_number(ui,"Stall timeout",&mut p.stall,5,1..=600);
    optional_choice(ui,"Transport",&mut p.mode,&["jpeg","mjpeg","h264"]);optional_choice(ui,"Decoder",&mut p.decoder,&["standard","scaled"]);optional_choice(ui,"Filter",&mut p.filter,&["linear","nearest"]);
    ui.horizontal(|ui|{ui.label("Replay");egui::ComboBox::from_id_salt("replay-override").selected_text(match p.replay{Some(true)=>"Include",Some(false)=>"Exclude",None=>"Inherit"}).show_ui(ui,|ui|{ui.selectable_value(&mut p.replay,None,"Inherit");ui.selectable_value(&mut p.replay,Some(true),"Include");ui.selectable_value(&mut p.replay,Some(false),"Exclude");});});
}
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
