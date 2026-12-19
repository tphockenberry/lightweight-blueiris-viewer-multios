use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf, io::Write};
use reqwest::Url;
use crate::layout::LayoutPreset;
use crate::{servers::{self,Profile,Performance},monitor::Options};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub url: String, pub username: String, pub ca_file: String, pub title: String,
    pub remember_credentials: bool, pub mode: String, pub interval: u64, pub quality: u32,
    pub replay: bool, pub memory: usize, pub minutes: u64, pub columns: usize, pub rows: usize,
    pub fit: String, pub resolution: String, pub stall: u64, pub day_filter: u8, pub night_filter: u8,
    pub night: bool, pub night_start: String, pub night_end: String, pub brightness: u8,
    pub heartbeat: bool, pub hidden: HashSet<String>, pub geometry: String,
    pub profile: String, pub grid_fps: u32, pub focus_fps: u32, pub background_fps: u32,
    pub resolution_cap: u32, pub pause_minimized: bool, pub auto_hide_seconds: u32,
    pub camera_gap: u32, pub header_height: u32, pub show_metrics: bool,
    pub always_on_top: bool, pub startup_fullscreen: bool, pub start_with_windows: bool,
    pub arrangement: String, pub camera_order: Vec<String>, pub presets: Vec<LayoutPreset>,
    pub second_window: bool, pub secondary_ids: HashSet<String>, pub secondary_geometry: String,
    pub secondary_fullscreen: bool, pub decoder: String, pub upload_budget: u32,
    pub texture_filter: String, pub tray_enabled: bool,
    pub schema_version:u32,pub primary_name:String,pub primary_enabled:bool,pub primary_ptz:bool,pub primary_performance:Performance,
    pub servers:Vec<Profile>,pub camera_performance:std::collections::HashMap<String,Performance>,pub next_server:u64,pub read_only:bool,pub monitoring:Options,
    pub transforms:std::collections::HashMap<String,crate::transforms::Transform>,pub automation:crate::scheduler::Options,pub log_level:String,pub muted_alerts:HashSet<String>,pub group_by_server:bool,
}
impl Default for Config {
    fn default() -> Self {
        Self { url: String::new(), username: String::new(), ca_file: String::new(),
            title: "Lightweight Blue Iris Viewer".into(), remember_credentials: true,
            mode: "jpeg".into(), interval: 450, quality: 0, replay: false, memory: 128,
            minutes: 5, columns: 0, rows: 0, fit: "grid".into(), resolution: "auto".into(),
            stall: 5, day_filter: 0, night_filter: 100, night: false, night_start: "20:00".into(),
            night_end: "06:00".into(), brightness: 50, heartbeat: true,
            hidden: HashSet::new(), geometry: "1000x700".into(),
            profile: "legacy".into(), grid_fps: 5, focus_fps: 15, background_fps: 2,
            resolution_cap: 1920, pause_minimized: true, auto_hide_seconds: 0,
            camera_gap: 4, header_height: 25, show_metrics: false,
            always_on_top: false, startup_fullscreen: false, start_with_windows: false,
            arrangement:"grid".into(),camera_order:vec![],presets:vec![],second_window:false,
            secondary_ids:HashSet::new(),secondary_geometry:"960x640".into(),secondary_fullscreen:false,
            decoder:"standard".into(),upload_budget:4,texture_filter:"linear".into(),tray_enabled:false,
            schema_version:0,primary_name:"Primary".into(),primary_enabled:true,primary_ptz:false,primary_performance:Performance::default(),servers:vec![],camera_performance:Default::default(),next_server:1,read_only:true,monitoring:Options::default(),transforms:Default::default(),automation:Default::default(),log_level:"info".into(),muted_alerts:HashSet::new(),group_by_server:false }
    }
}
pub fn server_url(value: &str) -> Result<Url, String> {
    let mut u = Url::parse(value.trim()).map_err(|_| "Enter a valid HTTP(S) server URL.")?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() ||
        !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        return Err("Use HTTP(S), without embedded credentials, query or fragment.".into());
    }
    if !u.path().ends_with('/') {
        let path = format!("{}/", u.path());
        u.set_path(&path);
    }
    Ok(u)
}
pub fn valid_time(s: &str) -> bool {
    s.len() == 5 && chrono::NaiveTime::parse_from_str(s, "%H:%M").is_ok()
}
pub fn is_night(now: &str, start: &str, end: &str) -> bool {
    if start == end { false } else if start < end { start <= now && now < end } else { now >= start || now < end }
}
impl Config {
    pub fn path() -> Result<PathBuf, String> {
        Ok(dirs::config_dir().ok_or("No user configuration directory.")?.join("lightweight-blueiris-viewer/settings.json"))
    }
    pub fn load() -> (Self, Option<String>) {
        let result = Self::path().and_then(|p| match std::fs::read(&p) {
            Ok(raw) => serde_json::from_slice::<Self>(&raw).map_err(|_| "Settings could not be parsed; defaults loaded.".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("Settings could not be read; defaults loaded.".into()),
        });
        match result { Ok(mut c) => { c.clamp(); (c, None) }, Err(e) => (Self::default(), Some(e)) }
    }
    pub fn clamp(&mut self) {
        if self.schema_version<2 {
            let key=|s:&str|servers::camera_key(servers::PRIMARY,s);
            self.hidden=self.hidden.iter().map(|s|key(s)).collect();self.secondary_ids=self.secondary_ids.iter().map(|s|key(s)).collect();
            self.camera_order=self.camera_order.iter().map(|s|key(s)).collect();
            for p in &mut self.presets{p.hidden=p.hidden.iter().map(|s|key(s)).collect();p.secondary=p.secondary.iter().map(|s|key(s)).collect();p.order=p.order.iter().map(|s|key(s)).collect();}
            self.schema_version=2;
        }
        let mut ids=HashSet::new();self.servers.retain(|p|!p.id.is_empty()&&p.id.len()<=32&&p.id!="primary"&&p.id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-')&&ids.insert(p.id.clone()));
        self.servers.truncate(servers::MAX_SERVERS-1);
        self.muted_alerts.retain(|key|key.len()<=300);if self.muted_alerts.len()>512{self.muted_alerts.clear();}
        self.automation.interval=self.automation.interval.clamp(5,3600);self.automation.camera_ids.truncate(64);self.automation.schedules.truncate(32);if self.transforms.len()>512{self.transforms.clear();}
        if !matches!(self.log_level.as_str(),"error"|"warn"|"info"|"debug"|"trace"){self.log_level="info".into();}
        self.monitoring.metadata_seconds=self.monitoring.metadata_seconds.clamp(2,120);self.monitoring.alerts_seconds=self.monitoring.alerts_seconds.clamp(5,120);
        self.monitoring.focus_seconds=self.monitoring.focus_seconds.clamp(1,120);self.monitoring.cooldown=self.monitoring.cooldown.clamp(5,600);
        self.camera_performance.retain(|k,_|k.len()<=300);if self.camera_performance.len()>512{self.camera_performance.clear();}
        if !valid_time(&self.monitoring.quiet_start){self.monitoring.quiet_start="00:00".into();}
        if !valid_time(&self.monitoring.quiet_end){self.monitoring.quiet_end="00:00".into();}

        self.interval = self.interval.clamp(50, 60000); self.quality = self.quality.min(100);
        self.memory = self.memory.clamp(16,512); self.minutes = self.minutes.clamp(1,60);
        self.columns = self.columns.min(64); self.rows = self.rows.min(64); self.stall = self.stall.clamp(1,600);
        self.day_filter = self.day_filter.min(100); self.night_filter = self.night_filter.min(100);
        self.brightness = self.brightness.min(100);
        self.upload_budget=self.upload_budget.clamp(1,16);
        if !matches!(self.arrangement.as_str(),"grid"|"featured"|"horizontal"|"vertical"){self.arrangement="grid".into();}
        if !matches!(self.decoder.as_str(),"standard"|"scaled"){self.decoder="standard".into();}
        if !matches!(self.texture_filter.as_str(),"linear"|"nearest"){self.texture_filter="linear".into();}
        self.camera_order.truncate(64);self.presets.truncate(32);
        for p in &mut self.presets{p.clamp();}
        self.grid_fps=self.grid_fps.clamp(1,30); self.focus_fps=self.focus_fps.clamp(1,30);
        self.background_fps=self.background_fps.clamp(1,30); self.resolution_cap=self.resolution_cap.clamp(320,1920);
        self.auto_hide_seconds=self.auto_hide_seconds.min(120); self.camera_gap=self.camera_gap.min(24); self.header_height=self.header_height.clamp(18,48);
        if !matches!(self.profile.as_str(),"legacy"|"eco"|"balanced"|"performance"|"custom"){self.profile="legacy".into();}
        if !matches!(self.mode.as_str(),"jpeg"|"mjpeg"|"h264"){self.mode="jpeg".into();}
        if !matches!(self.fit.as_str(),"grid"|"server"|"fill"){self.fit="grid".into();}
        if !matches!(self.resolution.as_str(),"auto"|"wall"|"native"){self.resolution="auto".into();}
        if !valid_time(&self.night_start){self.night_start="20:00".into();}
        if !valid_time(&self.night_end){self.night_end="06:00".into();}
    }
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path()?;
        let dir = path.parent().ok_or("Invalid settings path.")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        if let Ok(raw)=std::fs::read(&path){let schema=serde_json::from_slice::<serde_json::Value>(&raw).ok().and_then(|v|v["schema_version"].as_u64()).unwrap_or(0);if schema<2{let backup=path.with_file_name("settings.pre-v020.json");if !backup.exists(){let mut copy=tempfile::NamedTempFile::new_in(dir).map_err(|_|"Cannot back up existing settings.")?;copy.write_all(&raw).map_err(|_|"Cannot back up existing settings.")?;copy.persist_noclobber(backup).map_err(|_|"Cannot preserve existing settings.")?;}}}
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(tmp.as_file_mut(), self).map_err(|e| e.to_string())?;
        tmp.flush().map_err(|e| e.to_string())?;
        tmp.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn export(&self,path:&std::path::Path)->Result<(),String>{
        let mut copy=self.clone();
        if !copy.url.is_empty(){copy.url=server_url(&copy.url)?.to_string();}
        for p in &mut copy.servers{if !p.url.is_empty(){p.url=server_url(&p.url)?.to_string();}}
        let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
        let mut tmp=tempfile::NamedTempFile::new_in(parent).map_err(|_|"Cannot create export file.")?;
        serde_json::to_writer_pretty(tmp.as_file_mut(),&copy).map_err(|_|"Cannot encode settings.")?;
        tmp.flush().map_err(|_|"Cannot write settings.")?;
        tmp.persist_noclobber(path).map_err(|_|"Cannot export: destination exists or is unavailable.")?;
        Ok(())
    }
    pub fn import(path:&std::path::Path)->Result<Self,String>{
        use std::io::Read;
        let file=std::fs::File::open(path).map_err(|_|"Cannot open configuration.")?;
        let mut bytes=Vec::new();
        file.take(1024*1024+1).read_to_end(&mut bytes).map_err(|_|"Cannot read configuration.")?;
        if bytes.len()>1024*1024{return Err("Configuration exceeds 1 MiB.".into())}
        let value:serde_json::Value=serde_json::from_slice(&bytes).map_err(|_|"Invalid JSON configuration.")?;
        if !value.is_object()||!value.get("url").is_some_and(|v|v.is_string()){return Err("Not a viewer settings file.".into())}
        let mut config:Self=serde_json::from_value(value).map_err(|_|"Invalid viewer settings.")?;
        if !config.url.is_empty(){config.url=server_url(&config.url)?.to_string();}
        config.clamp();
        config.start_with_windows=false;config.remember_credentials=false;config.read_only=true;config.primary_ptz=false;config.monitoring.notifications=false;config.monitoring.auto_focus=false;config.automation.cycling=false;for schedule in &mut config.automation.schedules{schedule.enabled=false;}
        for p in &mut config.servers{p.auto_connect=false;p.remember=false;p.ptz=false;if !p.url.is_empty(){p.url=server_url(&p.url)?.to_string();}}
        Ok(config)
    }
    pub fn same_capture(&self, b: &Self) -> bool {
        self.url == b.url && self.username == b.username && self.ca_file == b.ca_file &&
        self.mode == b.mode && self.interval == b.interval && self.quality == b.quality &&
        self.replay == b.replay && self.memory == b.memory && self.minutes == b.minutes &&
        self.remember_credentials == b.remember_credentials && self.profile == b.profile &&
        self.grid_fps == b.grid_fps && self.focus_fps == b.focus_fps && self.background_fps == b.background_fps &&
        self.resolution_cap == b.resolution_cap && self.pause_minimized == b.pause_minimized && self.servers==b.servers && self.primary_enabled==b.primary_enabled && self.primary_name==b.primary_name && self.primary_performance==b.primary_performance && self.camera_performance==b.camera_performance && self.read_only==b.read_only && self.primary_ptz==b.primary_ptz && self.monitoring==b.monitoring
    }
    pub fn capture_interval(&self, focused: bool, background: bool) -> std::time::Duration {
        if self.profile == "legacy" {
            return std::time::Duration::from_millis(self.interval + if background {1000} else {0});
        }
        let (grid,focus,bg)=match self.profile.as_str(){
            "eco"=>(2,10,1), "balanced"=>(5,15,2), "performance"=>(15,30,5),
            _=>(self.grid_fps,self.focus_fps,self.background_fps),
        };
        std::time::Duration::from_millis(1000 / u64::from(if focused{focus}else if background{bg}else{grid}).max(1))
    }
    pub fn pixel_cap(&self)->u32{
        match self.profile.as_str(){"eco"=>1280,"performance"|"balanced"=>1920,"custom"=>self.resolution_cap,_=>1920}
    }
    pub fn window_geometry(&self) -> ([f32;2], Option<[f32;2]>) {Self::parse_geometry(&self.geometry)}
    pub fn parse_geometry(geometry:&str) -> ([f32;2], Option<[f32;2]>) {
        let g = geometry.trim();
        let Some((w, rest)) = g.split_once('x') else { return ([1000.,700.],None) };
        let end = rest.find(['+','-']).unwrap_or(rest.len());
        let size = [w.parse::<f32>().unwrap_or(1000.).clamp(400.,10000.),
            rest[..end].parse::<f32>().unwrap_or(700.).clamp(260.,10000.)];
        let pos = &rest[end..];
        let xy = pos.get(1..).and_then(|s| s.find(['+','-'])).and_then(|i| {
            let (x,y) = pos.split_at(i+1);
            Some([x.parse::<f32>().ok()?,y.parse::<f32>().ok()?])
        });
        (size,xy)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn legacy_settings() {
        let c: Config = serde_json::from_str(r#"{"url":"https://example.test/bi","username":"viewer","hidden":["a"],"geometry":"900x600-10+20","password":"do not retain"}"#).unwrap();
        assert_eq!(c.window_geometry(),([900.,600.],Some([-10.,20.])));
        assert!(c.hidden.contains("a")); assert!(c.remember_credentials);
        assert!(!serde_json::to_string(&c).unwrap().contains("password"));
        assert_eq!(server_url(&c.url).unwrap().as_str(),"https://example.test/bi/");
        assert!(server_url("http://a:b@example.test/").is_err());
        assert!(is_night("23:00","20:00","06:00"));
        assert_eq!(c.capture_interval(false,false).as_millis(),450);
        let mut c=c;c.profile="balanced".into();assert_eq!(c.capture_interval(true,false).as_millis(),66);assert_eq!(c.capture_interval(false,true).as_millis(),500);
    }
}
