use bytes::Bytes;
use eframe::egui::{ColorImage,Context};
use std::{io::Cursor,sync::{Arc,Mutex,mpsc::{self,SyncSender,Receiver}}};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Signature {pub generation:u64,pub sequence:u64,pub width:u32,pub height:u32,pub fill:bool}
pub struct Job {pub id:String,pub sig:Signature,pub data:Bytes}
pub struct ResultFrame {pub id:String,pub sig:Signature,pub image:Option<ColorImage>}
pub struct Pool{pub send:SyncSender<Job>,pub receive:Receiver<ResultFrame>}
fn decode(job:&Job)->Option<ColorImage>{
    let reader=image::ImageReader::with_format(Cursor::new(job.data.as_ref()),image::ImageFormat::Jpeg);
    let (w,h)=reader.into_dimensions().ok()?;
    if w==0||h==0||u64::from(w)*u64::from(h)>32_000_000{return None}
    let image=image::ImageReader::with_format(Cursor::new(job.data.as_ref()),image::ImageFormat::Jpeg).decode().ok()?;
    let image=if job.sig.fill{image.resize_exact(job.sig.width,job.sig.height,image::imageops::FilterType::Triangle)}
        else{image.resize(job.sig.width,job.sig.height,image::imageops::FilterType::Triangle)};
    let image=image.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([image.width() as usize,image.height() as usize],image.as_raw()))
}
impl Pool{
    pub fn new(ctx:Context)->Self{
        let (send,jobs)=mpsc::sync_channel::<Job>(8);
        let (out,receive)=mpsc::sync_channel::<ResultFrame>(8);
        let jobs=Arc::new(Mutex::new(jobs));
        let workers=std::thread::available_parallelism().map(|n|n.get()).unwrap_or(2).clamp(2,4);
        for _ in 0..workers{
            let (jobs,out,ctx)=(jobs.clone(),out.clone(),ctx.clone());
            std::thread::spawn(move||loop{
                let job=match jobs.lock().unwrap().recv(){Ok(job)=>job,Err(_)=>return};
                let image=decode(&job);
                if out.send(ResultFrame{id:job.id,sig:job.sig,image}).is_err(){return}
                ctx.request_repaint();
            });
        }
        Self{send,receive}
    }
}
#[cfg(test)] mod tests{use super::*;#[test]fn invalid_jpeg(){assert!(decode(&Job{id:"a".into(),sig:Signature{generation:0,sequence:1,width:20,height:20,fill:false},data:Bytes::from_static(b"bad")}).is_none());}}
