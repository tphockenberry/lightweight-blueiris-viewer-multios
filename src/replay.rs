use bytes::Bytes;
use std::{collections::VecDeque,time::{Duration,Instant}};
#[derive(Clone)]
pub struct Frame {pub sequence:u64,pub time:Instant,pub data:Bytes,pub raw:Option<[u32;2]>,pub transport:&'static str}
pub struct History{entries:VecDeque<(String,Frame)>,pub bytes:usize,limit:usize,duration:Duration}
impl History{
    pub fn new(limit:usize,duration:Duration)->Self{Self{entries:VecDeque::new(),bytes:0,limit,duration}}
    pub fn prune(&mut self,now:Instant){
        while self.entries.front().is_some_and(|(_,f)|self.bytes>self.limit || now.saturating_duration_since(f.time)>self.duration){
            if let Some((_,f))=self.entries.pop_front(){self.bytes-=f.data.len()}
        }
    }
    pub fn add(&mut self,id:&str,frame:Frame){
        let time=frame.time;
        if !self.duration.is_zero() && frame.data.len()<=self.limit{
            self.bytes+=frame.data.len();self.entries.push_back((id.into(),frame));
        }
        self.prune(time);
    }
    pub fn at(&self,id:&str,time:Instant)->Option<Frame>{
        self.entries.iter().rev().find(|(i,f)|i==id && f.time<=time).map(|(_,f)|f.clone())
    }
    pub fn oldest(&self)->Option<Instant>{self.entries.front().map(|(_,f)|f.time)}
}
#[cfg(test)] mod tests{use super::*;#[test]fn bounded_history(){let start=Instant::now();let mut h=History::new(4,Duration::from_secs(5));for i in 0..3{h.add("a",Frame{sequence:i,time:start+Duration::from_secs(i),data:Bytes::from_static(b"xx"),raw:None,transport:"JPEG"});}assert_eq!(h.bytes,4);assert!(h.at("a",start).is_none());assert_eq!(h.at("a",start+Duration::from_secs(1)).unwrap().sequence,1);h.prune(start+Duration::from_secs(8));assert_eq!(h.bytes,0);}}
