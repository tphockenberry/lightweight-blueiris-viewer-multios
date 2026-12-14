use serde::{Serialize,Deserialize};
use eframe::egui::{self,Pos2,Vec2,Rect,Color32,TextureHandle};
#[derive(Clone,Copy,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Transform{pub quarter_turns:u8,pub mirror:bool,pub flip:bool}
#[derive(Clone,Copy,Debug)]
pub struct Zoom{pub factor:f32,pub center:Pos2}
impl Default for Zoom{fn default()->Self{Self{factor:1.,center:Pos2::new(0.5,0.5)}}}
impl Zoom{
    fn clamp(&mut self){self.factor=self.factor.clamp(1.,8.);let edge=0.5/self.factor;self.center.x=self.center.x.clamp(edge,1.-edge);self.center.y=self.center.y.clamp(edge,1.-edge);}
    pub fn change(&mut self,delta:f32){self.factor*=delta.exp();self.clamp();}
    pub fn pan(&mut self,delta:Vec2,size:Vec2,t:Transform){
        let d=Vec2::new(delta.x/size.x.max(1.),delta.y/size.y.max(1.))/self.factor;
        let d=map_vector(d,t);self.center-=d;self.clamp();
    }
}
fn map_vector(mut v:Vec2,t:Transform)->Vec2{
    v=match t.quarter_turns%4{1=>Vec2::new(v.y,-v.x),2=>-v,3=>Vec2::new(-v.y,v.x),_=>v};
    if t.mirror{v.x=-v.x;}if t.flip{v.y=-v.y;}v
}
pub fn destination(area:Rect,size:Vec2,fill:bool,t:Transform)->Rect{
    let size=if t.quarter_turns%2==1{Vec2::new(size.y,size.x)}else{size};
    if fill{area}else{let scale=(area.width()/size.x.max(1.)).min(area.height()/size.y.max(1.));Rect::from_center_size(area.center(),size*scale)}
}
pub fn paint(painter:&egui::Painter,tex:&TextureHandle,area:Rect,fill:bool,t:Transform,z:Zoom,tint:Color32){
    let rect=destination(area,tex.size_vec2(),fill,t);
    let mut mesh=egui::Mesh::with_texture(tex.id());
    for (pos,corner) in [(rect.left_top(),Vec2::new(-0.5,-0.5)),(rect.right_top(),Vec2::new(0.5,-0.5)),(rect.right_bottom(),Vec2::new(0.5,0.5)),(rect.left_bottom(),Vec2::new(-0.5,0.5))]{
        let uv=z.center+map_vector(corner,t)/z.factor;
        mesh.vertices.push(egui::epaint::Vertex{pos,uv,color:tint});
    }
    mesh.indices.extend_from_slice(&[0,1,2,0,2,3]);painter.with_clip_rect(area).add(egui::Shape::mesh(mesh));
}
#[cfg(test)]mod tests{use super::*;#[test]fn bounded_zoom(){let mut z=Zoom::default();z.change(100.);assert_eq!(z.factor,8.);z.pan(Vec2::new(10000.,10000.),Vec2::new(100.,100.),Transform::default());assert!(z.center.x>=0.0625&&z.center.y>=0.0625);assert_eq!(map_vector(Vec2::new(1.,0.),Transform{quarter_turns:1,mirror:false,flip:false}),Vec2::new(0.,-1.));}}
