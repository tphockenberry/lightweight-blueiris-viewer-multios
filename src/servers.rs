use serde::{Serialize,Deserialize};
use crate::config::Config;
use std::collections::HashMap;

pub const PRIMARY:&str="primary";
pub const MAX_SERVERS:usize=8;
pub const MAX_CAMERAS:usize=64;
pub fn camera_key(server:&str,camera:&str)->String{format!("{server}:{camera}")}
pub fn split_camera(key:&str)->Option<(&str,&str)>{key.split_once(':')}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Profile{
    pub id:String,pub name:String,pub url:String,pub username:String,pub ca_file:String,
    pub enabled:bool,pub auto_connect:bool,pub remember:bool,pub ptz:bool,pub alerts:bool,
    pub performance:Performance,
}
impl Default for Profile{fn default()->Self{Self{id:String::new(),name:"Blue Iris server".into(),url:String::new(),username:String::new(),ca_file:String::new(),enabled:true,auto_connect:true,remember:true,ptz:false,alerts:true,performance:Performance::default()}}}
impl Profile{
    pub fn config(&self,base:&Config)->Config{
        let mut c=base.clone();c.url=self.url.clone();c.username=self.username.clone();c.ca_file=self.ca_file.clone();c.remember_credentials=self.remember;
        self.performance.apply(&mut c);c
    }
}
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Performance{
    pub grid_fps:Option<u32>,pub focus_fps:Option<u32>,pub background_fps:Option<u32>,
    pub resolution:Option<u32>,pub quality:Option<u32>,pub mode:Option<String>,pub decoder:Option<String>,
    pub stall:Option<u64>,pub replay:Option<bool>,pub filter:Option<String>,
}
impl Performance{
    pub fn apply(&self,c:&mut Config){
        if self.grid_fps.is_some()||self.focus_fps.is_some()||self.background_fps.is_some(){
            let rate=|focus,bg|{let ms=c.capture_interval(focus,bg).as_millis().max(1);(1000/ms).clamp(1,30) as u32};
            let(grid,focus,bg)=(rate(false,false),rate(true,false),rate(false,true));
            c.profile="custom".into();c.grid_fps=self.grid_fps.unwrap_or(grid).clamp(1,30);c.focus_fps=self.focus_fps.unwrap_or(focus).clamp(1,30);c.background_fps=self.background_fps.unwrap_or(bg).clamp(1,30);
        }
        if let Some(v)=self.quality{c.quality=v.min(100)}
        if let Some(ref v)=self.mode{if matches!(v.as_str(),"jpeg"|"mjpeg"|"h264"){c.mode=v.clone()}}
        if let Some(v)=self.stall{c.stall=v.clamp(1,600)}
        if let Some(v)=self.replay{c.replay=v}
        if let Some(ref v)=self.decoder{if matches!(v.as_str(),"standard"|"scaled"){c.decoder=v.clone()}}
        if let Some(ref v)=self.filter{if matches!(v.as_str(),"linear"|"nearest"){c.texture_filter=v.clone()}}
    }
}
pub fn effective(base:&Config,server:&str,key:&str)->Config{
    let mut c=base.clone();
    if server==PRIMARY{base.primary_performance.apply(&mut c);}else if let Some(p)=base.servers.iter().find(|p|p.id==server){p.performance.apply(&mut c);}
    if let Some(p)=base.camera_performance.get(key){p.apply(&mut c);}
    c.replay=base.replay&&c.replay;c
}
pub fn pixel_cap(base:&Config,server:&str,key:&str)->u32{
    let default=base.pixel_cap();
    let server_cap=if server==PRIMARY{base.primary_performance.resolution}else{base.servers.iter().find(|p|p.id==server).and_then(|p|p.performance.resolution)};
    base.camera_performance.get(key).and_then(|p|p.resolution).or(server_cap).unwrap_or(default).clamp(320,1920)
}
pub fn primary_profile(c:&Config)->Profile{Profile{id:PRIMARY.into(),name:c.primary_name.clone(),url:c.url.clone(),username:c.username.clone(),ca_file:c.ca_file.clone(),enabled:c.primary_enabled,auto_connect:c.remember_credentials,remember:c.remember_credentials,ptz:c.primary_ptz,alerts:true,performance:c.primary_performance.clone()}}
pub type Passwords=HashMap<String,zeroize::Zeroizing<String>>;
#[cfg(test)]mod tests{use super::*;#[test]fn isolation(){assert_ne!(camera_key("s1","a:b"),camera_key("s2","a:b"));assert_eq!(split_camera("s1:a:b"),Some(("s1","a:b")));}}
