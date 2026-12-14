#[derive(Clone,Copy)]
pub struct Policy{pub read_only:bool,pub server_ptz:bool,pub account_ptz:bool,pub camera_ptz:bool}
#[derive(Clone,Copy,Debug)]
pub enum Ptz{Left,Right,Up,Down,Home,ZoomIn,ZoomOut,UpLeft,UpRight,DownLeft,DownRight,Stop,Preset(u8)}
impl Ptz{
    pub fn button(self)->Option<i32>{Some(match self{Self::Left=>0,Self::Right=>1,Self::Up=>2,Self::Down=>3,Self::Home=>4,Self::ZoomIn=>5,Self::ZoomOut=>6,Self::UpLeft=>59,Self::UpRight=>60,Self::DownLeft=>61,Self::DownRight=>62,Self::Stop=>64,Self::Preset(n @ 1..=20)=>100+i32::from(n),Self::Preset(_)=>return None})}
}
pub fn authorize(p:Policy,command:Ptz)->Option<i32>{if p.read_only||!p.server_ptz||!p.account_ptz||!p.camera_ptz{None}else{command.button()}}
#[cfg(test)]mod tests{use super::*;#[test]fn deny_by_default(){let mut p=Policy{read_only:true,server_ptz:true,account_ptz:true,camera_ptz:true};assert!(authorize(p,Ptz::Left).is_none());p.read_only=false;assert_eq!(authorize(p,Ptz::Preset(20)),Some(120));assert!(authorize(p,Ptz::Preset(21)).is_none());p.account_ptz=false;assert!(authorize(p,Ptz::Stop).is_none());}}
