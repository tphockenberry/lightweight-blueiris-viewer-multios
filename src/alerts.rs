use serde_json::Value;
use std::collections::{HashSet,VecDeque};
use crate::servers::camera_key;
#[derive(Clone,Debug)]
pub struct Alert{pub server:String,pub key:String,pub camera:String,pub path:String,pub date:i64,pub memo:String}
pub fn parse(server:&str,v:&Value)->Vec<Alert>{
    v.as_array().into_iter().flatten().filter_map(|x|{
        let camera=x["camera"].as_str()?;let path=x["path"].as_str()?;
        let date=x["date"].as_i64()?;
        if camera.is_empty()||camera.len()>256||path.len()>256||!path.starts_with('@')||!path.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'@'|'.'|'_'|'-')){return None}
        Some(Alert{server:server.into(),key:format!("{server}:{path}:{date}"),camera:camera_key(server,camera),path:path.into(),date,memo:x["memo"].as_str().unwrap_or("").chars().take(512).collect()})
    }).take(500).collect()
}
#[derive(Default)]
pub struct Store{pub items:Vec<Alert>,seen:HashSet<String>,order:VecDeque<String>,pub new:VecDeque<Alert>}
impl Store{
    pub fn merge(&mut self,mut entries:Vec<Alert>,notify:bool){
        entries.sort_by_key(|e|e.date);
        for e in entries{
            if let Some(old)=self.items.iter_mut().find(|a|a.key==e.key){*old=e.clone();}
            else{self.items.push(e.clone());}
            if self.seen.insert(e.key.clone()){
                self.order.push_back(e.key.clone());
                if notify{if self.new.len()>=64{self.new.pop_front();}self.new.push_back(e);}
            }
        }
        self.items.sort_by(|a,b|b.date.cmp(&a.date).then_with(||a.key.cmp(&b.key)));self.items.truncate(500);
        while self.order.len()>4096{if let Some(k)=self.order.pop_front(){self.seen.remove(&k);}}
    }
}
#[cfg(test)]mod tests{use super::*;#[test]fn scoped_dedup(){let v=serde_json::json!([{"camera":"front","path":"@1.bvr","date":100,"memo":"person"}]);let mut s=Store::default();s.merge(parse("a",&v),false);s.merge(parse("a",&v),true);s.merge(parse("b",&v),true);assert_eq!(s.items.len(),2);assert_eq!(s.new.len(),1);}}
