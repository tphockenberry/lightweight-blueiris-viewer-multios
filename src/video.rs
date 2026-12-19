//! Optional FFmpeg hardware decoder. Network authentication and TLS remain in Client.
//! No URL, cookie, password, shell or network protocol is passed to FFmpeg.
use crate::blueiris::Error;
use std::{path::{Path,PathBuf},process::Stdio,time::Duration};
use tokio::{io::{AsyncReadExt,AsyncWriteExt},process::{Child,ChildStdin,ChildStdout,Command},sync::Semaphore,time::timeout};

pub const MAX_STREAMS:usize=4;
pub static SLOTS:Semaphore=Semaphore::const_new(MAX_STREAMS);
pub const RETRY:Duration=Duration::from_secs(60);
pub const MAX_WIDTH:u32=1920;
pub const MAX_HEIGHT:u32=1080;

pub fn failure(message:&str)->Error{Error{auth:false,message:message.into()}}
pub fn size(source:[u32;2],requested:u32,cap:u32)->[u32;2]{
    let sw=source[0].max(1) as f64;
    let sh=source[1].max(1) as f64;
    let width=if requested==0{cap}else{requested.min(cap)}.clamp(2,MAX_WIDTH);
    let scale=(width as f64/sw).min(MAX_HEIGHT as f64/sh).min(1.);
    let even=|v:f64| ((v.floor() as u32)/2*2).max(2);
    [even(sw*scale),even(sh*scale)]
}
pub fn raw_len([w,h]:[u32;2])->Option<usize>{
    if w==0||h==0||w>MAX_WIDTH||h>MAX_HEIGHT{return None}
    (w as usize).checked_mul(h as usize)?.checked_mul(3)
}
fn backend()->(&'static str,&'static str){
    #[cfg(windows)] {("d3d11va","d3d11")}
    #[cfg(target_os="macos")] {("videotoolbox","videotoolbox_vld")}
    #[cfg(target_os="linux")] {("vaapi","vaapi")}
    #[cfg(not(any(windows,target_os="macos",target_os="linux")))] {("unsupported","unsupported")}
}
pub fn backend_name()->&'static str{backend().0}
fn executable()->Option<PathBuf>{
    let name=if cfg!(windows){"ffmpeg.exe"}else{"ffmpeg"};
    // An explicit process environment setting is trusted; imported JSON cannot choose executable paths.
    if let Some(path)=std::env::var_os("BLUEIRIS_FFMPEG").map(PathBuf::from){
        return (path.is_absolute()&&path.is_file()).then_some(path)
    }
    if let Ok(path)=std::env::current_exe(){
        if let Some(dir)=path.parent(){let p=dir.join(name);if p.is_file(){return Some(p)}}
    }
    if let Some(paths)=std::env::var_os("PATH"){
        for dir in std::env::split_paths(&paths){if dir.is_absolute(){let p=dir.join(name);if p.is_file(){return Some(p)}}}
    }
    if !cfg!(windows){
        for dir in ["/opt/homebrew/bin","/usr/local/bin","/usr/bin"]{
            let p=Path::new(dir).join(name);if p.is_file(){return Some(p)}
        }
    }
    None
}
fn arguments([w,h]:[u32;2])->Vec<String>{
    let (hw,surface)=backend();
    // Explicit hardware surfaces + hwdownload mean a software-decoded frame cannot
    // silently be labeled hardware decoded. NV12 is the normal 8-bit H.264 surface.
    let filter=format!("hwdownload,format=nv12,scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=rgb24");
    let mut args=["-hide_banner","-loglevel","error","-nostdin","-max_alloc","67108864",
        "-protocol_whitelist","pipe","-probesize","524288","-analyzeduration","1000000",
        "-f","mpegts","-threads","1","-hwaccel",hw,"-hwaccel_output_format",surface,
        "-c:v","h264","-i","pipe:0","-map","0:v:0","-an","-sn","-dn",
        "-filter_threads","1","-vf"].into_iter().map(String::from).collect::<Vec<_>>();
    args.push(filter);
    args.extend(["-vsync","0","-threads","1","-pix_fmt","rgb24","-f","rawvideo","pipe:1"].into_iter().map(String::from));
    args
}
pub struct Decoder{
    child:Child,input:ChildStdin,output:ChildStdout,len:usize,
}
impl Decoder{
    pub fn start(size:[u32;2])->Result<Self,Error>{
        let len=raw_len(size).ok_or_else(||failure("Invalid video output size."))?;
        if backend_name()=="unsupported"{return Err(failure("Hardware video backend unavailable."))}
        let path=executable().ok_or_else(||failure("FFmpeg executable not found."))?;
        let mut cmd=Command::new(path);
        cmd.args(arguments(size)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
        #[cfg(windows)] {cmd.creation_flags(0x08000000);}
        let mut child=cmd.spawn().map_err(|_|failure("Cannot start FFmpeg."))?;
        let input=child.stdin.take().ok_or_else(||failure("Cannot open decoder input."))?;
        let output=child.stdout.take().ok_or_else(||failure("Cannot open decoder output."))?;
        Ok(Self{child,input,output,len})
    }
    // Both pipes are driven concurrently, with OS backpressure and one reusable output
    // buffer. Dropping this future on hide/disconnect kills and reaps the child.
    pub async fn run(mut self,mut response:reqwest::Response,mut received:impl FnMut(usize),mut frame:impl FnMut(&[u8])->bool)->Result<(),Error>{
        let mut input=self.input;
        let mut output=self.output;
        let len=self.len;
        let pump=async{
            while let Some(chunk)=response.chunk().await?{
                received(chunk.len());
                input.write_all(&chunk).await.map_err(|_|failure("Hardware decoder input closed."))?;
            }
            Err::<(),Error>(failure("H.264 stream ended."))
        };
        let read=async{
            let mut buffer=vec![0u8;len];
            loop{
                timeout(Duration::from_secs(20),output.read_exact(&mut buffer)).await
                    .map_err(|_|failure("Hardware decoder frame timeout."))?
                    .map_err(|_|failure("Hardware decoder unavailable or stream unsupported."))?;
                if !frame(&buffer){return Ok(())}
            }
        };
        let result=tokio::select!{r=pump=>r,r=read=>r};
        let _=self.child.kill().await;
        result
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn bounded_dimensions(){
        assert_eq!(size([1920,1080],640,1920),[640,360]);
        assert_eq!(size([3840,2160],0,1920),[1920,1080]);
        let [w,h]=size([1080,1920],0,1920);assert!(w<=1920&&h<=1080&&w%2==0&&h%2==0);
        assert_eq!(raw_len([1920,1080]),Some(6_220_800));
        assert_eq!(raw_len([1921,1080]),None);
        assert_eq!(raw_len([0,1]),None);
    }
    #[test]fn hardware_only_pipe_arguments(){
        let a=arguments([640,360]);let (hw,surface)=backend();
        assert!(a.windows(2).any(|v|v[0]=="-hwaccel"&&v[1]==hw));
        assert!(a.windows(2).any(|v|v[0]=="-hwaccel_output_format"&&v[1]==surface));
        assert!(a.windows(2).any(|v|v[0]=="-protocol_whitelist"&&v[1]=="pipe"));
        assert!(a.iter().any(|v|v.starts_with("hwdownload,format=nv12,")));
        assert_eq!(a.last().map(String::as_str),Some("pipe:1"));
    }
}
