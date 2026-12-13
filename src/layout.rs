use serde::{Serialize,Deserialize};
use std::collections::HashSet;
use crate::config::Config;
use eframe::egui::{Rect,Vec2};
#[derive(Clone,Default,Serialize,Deserialize)]
#[serde(default)]
pub struct LayoutPreset{
    pub name:String,pub arrangement:String,pub fit:String,pub columns:usize,pub rows:usize,
    pub order:Vec<String>,pub hidden:HashSet<String>,pub secondary:HashSet<String>,pub second_window:bool,
}
impl LayoutPreset{
    pub fn clamp(&mut self){self.name=self.name.chars().take(64).collect();self.columns=self.columns.min(64);self.rows=self.rows.min(64);self.order.truncate(64);
        if !matches!(self.arrangement.as_str(),"grid"|"featured"|"horizontal"|"vertical"){self.arrangement="grid".into()}
        if !matches!(self.fit.as_str(),"grid"|"server"|"fill"){self.fit="grid".into()}
    }
    pub fn from_config(name:String,c:&Config)->Self{Self{name,arrangement:c.arrangement.clone(),fit:c.fit.clone(),columns:c.columns,rows:c.rows,order:c.camera_order.clone(),hidden:c.hidden.clone(),secondary:c.secondary_ids.clone(),second_window:c.second_window}}
    pub fn apply(&self,c:&mut Config){c.arrangement=self.arrangement.clone();c.fit=self.fit.clone();c.columns=self.columns;c.rows=self.rows;c.camera_order=self.order.clone();c.hidden=self.hidden.clone();c.secondary_ids=self.secondary.clone();c.second_window=self.second_window;}
}
pub fn order_key(order:&[String],id:&str)->usize{order.iter().position(|v|v==id).unwrap_or(usize::MAX)}
pub fn tile(area:Rect,i:usize,count:usize,columns:usize,rows:usize,arrangement:&str)->Rect{
    if count<=1{return area}
    if arrangement=="featured"{
        let big=area.width()*0.65;
        if i==0{return Rect::from_min_size(area.min,Vec2::new(big,area.height()))}
        let n=count-1;let cols=if n>5{2}else{1};let rows=n.div_ceil(cols);
        let w=(area.width()-big)/cols as f32;let h=area.height()/rows as f32;let j=i-1;
        return Rect::from_min_size(area.min+Vec2::new(big+(j%cols)as f32*w,(j/cols)as f32*h),Vec2::new(w,h))
    }
    let (cols,rows)=match arrangement{"horizontal"=>(count,1),"vertical"=>(1,count),_=>(columns.max(1),rows.max(1))};
    let w=area.width()/cols as f32;let h=area.height()/rows as f32;
    Rect::from_min_size(area.min+Vec2::new((i%cols)as f32*w,(i/cols)as f32*h),Vec2::new(w,h))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn featured_fits(){let a=Rect::from_min_size(eframe::egui::Pos2::ZERO,Vec2::new(1000.,600.));for i in 0..10{let r=tile(a,i,10,3,4,"featured");assert!(r.left()>=a.left()&&r.right()<=a.right()+0.1&&r.bottom()<=a.bottom()+0.1);}assert_eq!(tile(a,0,10,3,4,"featured").width(),650.);}
    #[test]fn config_backup(){let dir=tempfile::tempdir().unwrap();let path=dir.path().join("backup.json");let mut c=Config::default();c.url="http://example.test/".into();c.arrangement="featured".into();c.remember_credentials=true;c.export(&path).unwrap();assert!(c.export(&path).is_err());let copy=Config::import(&path).unwrap();assert_eq!(copy.arrangement,"featured");assert!(!copy.remember_credentials);assert!(!copy.start_with_windows);}
}
