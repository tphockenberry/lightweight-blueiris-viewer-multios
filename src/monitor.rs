use serde::{Serialize,Deserialize};
use std::collections::HashMap;
use std::time::{Instant,Duration};
#[derive(Clone,Debug,Default)]
pub struct Status{pub motion:Option<bool>,pub recording:Option<bool>,pub alerting:Option<bool>,pub online:Option<bool>,pub ptz:bool,pub updated:Option<Instant>}
impl Status{
    pub fn from_json(v:&serde_json::Value)->Self{Self{motion:v["isMotion"].as_bool(),recording:v["isRecording"].as_bool(),alerting:v["isAlerting"].as_bool(),online:v["isOnline"].as_bool(),ptz:v["ptz"].as_bool()==Some(true),updated:Some(Instant::now())}}
    pub fn fresh(&self,seconds:u64)->bool{self.updated.is_some_and(|t|t.elapsed()<Duration::from_secs(seconds.saturating_mul(3).max(6)))}
}
#[derive(Clone,Debug,Default)]
pub struct ServerHealth{pub name:String,pub status:String,pub connected:bool,pub last_metadata:Option<Instant>,pub connected_at:Option<Instant>,pub retries:u64,pub latency_ms:u64,pub account_ptz:bool}
#[derive(Clone,Debug,Default)]
pub struct CameraHealth{pub frames:u64,pub bytes:u64,pub last_frame:Option<Instant>,pub errors:u64,pub consecutive:u32,pub requested_width:u32,pub uploaded:u64,pub decode_ms:f32,pub transport:&'static str,pub video_detail:String}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Options{pub metadata_seconds:u64,pub alerts_seconds:u64,pub alerts_enabled:bool,pub notifications:bool,pub auto_focus:bool,pub focus_seconds:u64,pub cooldown:u64,pub quiet_start:String,pub quiet_end:String,pub match_text:String,pub show_server:bool}
impl Default for Options{fn default()->Self{Self{metadata_seconds:2,alerts_seconds:5,alerts_enabled:true,notifications:false,auto_focus:false,focus_seconds:15,cooldown:30,quiet_start:"00:00".into(),quiet_end:"00:00".into(),match_text:String::new(),show_server:true}}}
pub type Health=HashMap<String,CameraHealth>;

pub struct Sample{at:Instant,frames:u64,uploads:u64,bytes:u64,pub fps:f32,pub texture_fps:f32,pub mbps:f32}
impl Sample{
    pub fn new(h:&CameraHealth)->Self{Self{at:Instant::now(),frames:h.frames,uploads:h.uploaded,bytes:h.bytes,fps:0.,texture_fps:0.,mbps:0.}}
    pub fn update(&mut self,h:&CameraHealth){let secs=self.at.elapsed().as_secs_f32();if secs<2.{return}self.fps=h.frames.saturating_sub(self.frames)as f32/secs;self.texture_fps=h.uploaded.saturating_sub(self.uploads)as f32/secs;self.mbps=h.bytes.saturating_sub(self.bytes)as f32*8./1_000_000./secs;self.at=Instant::now();self.frames=h.frames;self.uploads=h.uploaded;self.bytes=h.bytes;}
}
