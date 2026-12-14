use chrono::{Datelike,Local,Timelike};
use serde::{Serialize,Deserialize};
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Schedule{pub enabled:bool,pub preset:String,pub start:String,pub end:String,pub days:u8,pub priority:u8}
impl Default for Schedule{fn default()->Self{Self{enabled:false,preset:String::new(),start:"08:00".into(),end:"18:00".into(),days:127,priority:0}}}
pub fn active(s:&Schedule,day:u32,minute:u32)->bool{
    fn minutes(v:&str)->Option<u32>{let t=chrono::NaiveTime::parse_from_str(v,"%H:%M").ok()?;Some(t.hour()*60+t.minute())}
    let (Some(start),Some(end))=(minutes(&s.start),minutes(&s.end))else{return false};
    if !s.enabled||s.preset.is_empty()||start==end{return false}
    let weekday=if start>end&&minute<end{(day+6)%7}else{day};
    if (s.days&(1u8<<weekday))==0{return false}
    if start<end{minute>=start&&minute<end}else{minute>=start||minute<end}
}
pub fn selected(schedules:&[Schedule])->Option<&Schedule>{
    let now=Local::now();let day=now.weekday().num_days_from_monday();let minute=now.hour()*60+now.minute();
    schedules.iter().enumerate().filter(|(_,s)|active(s,day,minute)).max_by_key(|(i,s)|(s.priority,std::cmp::Reverse(*i))).map(|(_,s)|s)
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Options{pub cycling:bool,pub interval:u64,pub camera_ids:Vec<String>,pub schedules:Vec<Schedule>}
impl Default for Options{fn default()->Self{Self{cycling:false,interval:15,camera_ids:vec![],schedules:vec![]}}}
#[cfg(test)]mod tests{use super::*;#[test]fn overnight_previous_day(){let s=Schedule{enabled:true,preset:"Night".into(),start:"22:00".into(),end:"06:00".into(),days:1,priority:0};assert!(active(&s,0,23*60));assert!(active(&s,1,3*60));assert!(!active(&s,1,23*60));}}
