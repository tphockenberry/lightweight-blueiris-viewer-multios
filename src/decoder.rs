use bytes::Bytes;
use eframe::egui::{ColorImage,Context};
use std::{collections::VecDeque,io::Cursor,sync::{Arc,Mutex,Condvar,atomic::{AtomicU64,Ordering},mpsc::{self,Receiver}},time::Instant};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Signature {pub generation:u64,pub sequence:u64,pub width:u32,pub height:u32,pub fill:bool,pub scaled:bool}
pub struct Job {pub id:String,pub sig:Signature,pub data:Bytes,pub raw:Option<[u32;2]>}
pub struct ResultFrame {pub id:String,pub sig:Signature,pub image:Option<ColorImage>,pub decode_ms:f32}
#[derive(Default)]
struct Queue{jobs:VecDeque<Job>,closed:bool}
pub struct Pool{queue:Arc<(Mutex<Queue>,Condvar)>,pub receive:Receiver<ResultFrame>,pub dropped:AtomicU64}
pub fn decode(job:&Job)->Option<ColorImage>{
    if let Some(size)=job.raw{
        if crate::video::raw_len(size)?!=job.data.len(){return None}
        // FFmpeg already sized the RGB frame. The GPU handles final fit/zoom/rotation.
        return Some(ColorImage::from_rgb([size[0] as usize,size[1] as usize],&job.data));
    }
    let reader=image::ImageReader::with_format(Cursor::new(job.data.as_ref()),image::ImageFormat::Jpeg);
    let (w,h)=reader.into_dimensions().ok()?;
    if w==0||h==0||u64::from(w)*u64::from(h)>32_000_000{return None}
    let image=if job.sig.scaled{
        decode_scaled(job).or_else(||image::ImageReader::with_format(Cursor::new(job.data.as_ref()),image::ImageFormat::Jpeg).decode().ok())?
    }else{image::ImageReader::with_format(Cursor::new(job.data.as_ref()),image::ImageFormat::Jpeg).decode().ok()?};
    let image=if job.sig.fill{image.resize_exact(job.sig.width,job.sig.height,image::imageops::FilterType::Triangle)}
        else{image.resize(job.sig.width,job.sig.height,image::imageops::FilterType::Triangle)};
    let image=image.into_rgb8();
    Some(ColorImage::from_rgb([image.width() as usize,image.height() as usize],image.as_raw()))
}
fn decode_scaled(job:&Job)->Option<image::DynamicImage>{
    let mut decoder=jpeg_decoder::Decoder::new(Cursor::new(job.data.as_ref()));
    decoder.read_info().ok()?;
    let info=decoder.info()?;
    if u64::from(info.width)*u64::from(info.height)>32_000_000{return None}
    decoder.scale(job.sig.width.clamp(1,u16::MAX as u32) as u16,job.sig.height.clamp(1,u16::MAX as u32) as u16).ok()?;
    let pixels=decoder.decode().ok()?;let info=decoder.info()?;
    let(w,h)=(info.width as u32,info.height as u32);
    match info.pixel_format{
        jpeg_decoder::PixelFormat::RGB24=>image::RgbImage::from_raw(w,h,pixels).map(image::DynamicImage::ImageRgb8),
        jpeg_decoder::PixelFormat::L8=>image::GrayImage::from_raw(w,h,pixels).map(image::DynamicImage::ImageLuma8),
        _=>None
    }
}
fn enqueue(q:&mut Queue,job:Job,priority:bool)->(bool,bool){
    if q.closed{return(false,false)}
    if let Some(i)=q.jobs.iter().position(|old|old.id==job.id){
        if priority{q.jobs.remove(i);q.jobs.push_front(job)}else{q.jobs[i]=job}
        return(true,true)
    }
    if q.jobs.len()>=8{
        if !priority{return(false,false)}
        q.jobs.pop_back();q.jobs.push_front(job);return(true,true)
    }
    if priority{q.jobs.push_front(job)}else{q.jobs.push_back(job)}
    (true,false)
}
impl Pool{
    pub fn new(ctx:Context)->Self{
        let (out,receive)=mpsc::sync_channel::<ResultFrame>(8);
        let queue=Arc::new((Mutex::new(Queue::default()),Condvar::new()));
        let workers=std::thread::available_parallelism().map(|n|n.get()).unwrap_or(2).clamp(2,4);
        for _ in 0..workers{
            let (queue,out,ctx)=(queue.clone(),out.clone(),ctx.clone());
            std::thread::spawn(move||loop{
                let job={let mut q=queue.0.lock().unwrap();while !q.closed&&q.jobs.is_empty(){q=queue.1.wait(q).unwrap()}if q.closed{return}q.jobs.pop_front().unwrap()};
                let start=Instant::now();let image=decode(&job);
                if out.send(ResultFrame{id:job.id,sig:job.sig,image,decode_ms:start.elapsed().as_secs_f32()*1000.}).is_err(){return}
                ctx.request_repaint();
            });
        }
        Self{queue,receive,dropped:AtomicU64::new(0)}
    }
    pub fn submit(&self,job:Job,priority:bool)->bool{
        let (accepted,dropped)=enqueue(&mut self.queue.0.lock().unwrap(),job,priority);
        if dropped{self.dropped.fetch_add(1,Ordering::Relaxed);}
        if accepted{self.queue.1.notify_one()}accepted
    }
    pub fn clear(&self){
        let mut q=self.queue.0.lock().unwrap();self.dropped.fetch_add(q.jobs.len() as u64,Ordering::Relaxed);q.jobs.clear();
    }
    pub fn retain(&self,ids:&std::collections::HashSet<&str>){
        let mut q=self.queue.0.lock().unwrap();let old=q.jobs.len();q.jobs.retain(|job|ids.contains(job.id.as_str()));self.dropped.fetch_add((old-q.jobs.len())as u64,Ordering::Relaxed);
    }
}
impl Drop for Pool{fn drop(&mut self){let mut q=self.queue.0.lock().unwrap();q.closed=true;q.jobs.clear();self.queue.1.notify_all();}}
#[cfg(test)]
mod tests{
    use super::*;
    fn job(id:&str,sequence:u64)->Job{Job{id:id.into(),sig:Signature{generation:0,sequence,width:20,height:20,fill:false,scaled:false},data:Bytes::from_static(b"bad"),raw:None}}
    #[test]fn invalid_jpeg(){assert!(decode(&job("a",1)).is_none())}
    #[test]fn raw_video_frames(){
        let mut j=job("camera",1);j.raw=Some([2,2]);j.data=Bytes::from_static(&[255,0,0,0,255,0,0,0,255,255,255,255]);
        let img=decode(&j).unwrap();assert_eq!(img.size,[2,2]);assert_eq!(img.pixels[0],eframe::egui::Color32::RED);
        j.data=Bytes::from_static(b"short");assert!(decode(&j).is_none());
        j.raw=Some([99999,99999]);assert!(decode(&j).is_none());
    }
    #[test]fn latest_replaces_waiting_and_focus_first(){
        let mut q=Queue::default();assert_eq!(enqueue(&mut q,job("a",1),false),(true,false));enqueue(&mut q,job("b",1),false);
        assert_eq!(enqueue(&mut q,job("a",2),false),(true,true));assert_eq!(q.jobs[0].sig.sequence,2);
        enqueue(&mut q,job("b",2),true);assert_eq!(q.jobs[0].id,"b");assert_eq!(q.jobs.len(),2);
    }
}
