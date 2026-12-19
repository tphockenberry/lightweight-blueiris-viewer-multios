use crate::config::{Config,server_url};
use bytes::{Bytes,BytesMut,Buf};
use futures_util::StreamExt;
use reqwest::{Client as Http,Response,Url};
use serde_json::{Value,json};
use std::{collections::HashSet,time::Duration};
use tokio::sync::{Mutex,RwLock};
use zeroize::Zeroizing;
pub const MAX_FRAME: usize = 8*1024*1024;
const MAX_JSON: usize = 1024*1024;
const MAX_HEADER: usize = 16384;
#[derive(Debug,Clone)]
pub struct Camera { pub id:String, pub name:String, pub width:u32, pub height:u32, pub rect:Option<[f32;4]>,pub server:String,pub remote:String,pub status:crate::monitor::Status }
#[derive(Debug,Clone)]
pub struct Error { pub auth: bool, pub message: String }
impl Error {
    fn new(s: &str) -> Self { Self { auth:false,message:s.into() } }
}
impl From<reqwest::Error> for Error {
    fn from(_:reqwest::Error)->Self { Self::new("Blue Iris network or TLS request failed.") }
}
pub fn cameras_from(data:&Value)->Result<(Vec<Camera>,f32),Error> {
    let list=data.as_array().ok_or(Error::new("Invalid camera list."))?;
    let group=list.iter().find(|c|c["group"].is_array());
    let defs:Vec<_>=list.iter().filter(|c|!c["group"].is_array() && c["optionValue"].is_string()).collect();
    let ids:Vec<&str>=match group {
        Some(g)=>g["group"].as_array().unwrap().iter().filter_map(Value::as_str).collect(),
        None=>defs.iter().filter_map(|c|c["optionValue"].as_str()).collect(),
    };
    let dimensions=group.and_then(|g|Some((g["width"].as_f64()?,g["height"].as_f64()?))).filter(|(w,h)|*w>0. && *h>0.);
    let mut seen=HashSet::new(); let mut cameras=Vec::new();
    // Keep group index alignment even if malformed entries precede a valid camera.
    let indexed:Vec<(usize,&str)>=if let Some(g)=group {
        g["group"].as_array().unwrap().iter().enumerate().filter_map(|(i,v)|Some((i,v.as_str()?))).collect()
    } else {ids.into_iter().enumerate().collect()};
    for (i,id) in indexed {
        if id.is_empty() || id.len()>256 || !seen.insert(id) {continue}
        let d=defs.iter().find(|d|d["optionValue"].as_str()==Some(id));
        let name=d.and_then(|d|d["optionDisplay"].as_str().or(d["display"].as_str())).unwrap_or(id);
        let rect=group.and_then(|g|{
            let (w,h)=dimensions?;
            let r=g["rects"].as_array()?.get(i)?.as_array()?;
            if r.len()!=4 {return None}
            let (x,y,x2,y2)=(r[0].as_f64()?,r[1].as_f64()?,r[2].as_f64()?,r[3].as_f64()?);
            (x>=0. && y>=0. && x2>x && y2>y && x2<=w && y2<=h).then_some([ (x/w) as f32,(y/h) as f32,((x2-x)/w) as f32,((y2-y)/h) as f32 ])
        });
        let dimension=|k:&str,default:u32|d.and_then(|v|v[k].as_u64()).unwrap_or(default as u64).clamp(1,16384) as u32;
        cameras.push(Camera{id:id.into(),name:name.into(),width:dimension("width",1920),height:dimension("height",1080),rect,server:String::new(),remote:id.into(),status:d.map(|v|crate::monitor::Status::from_json(v)).unwrap_or_default()});
        if cameras.len()==64 {break}
    }
    Ok((cameras,dimensions.map(|(w,h)|(w/h) as f32).unwrap_or(16./9.)))
}
pub fn check_jpeg(b:&[u8])->Result<(),Error> {
    if b.len()<4 || b.len()>MAX_FRAME || !b.starts_with(&[255,216]) || !b.ends_with(&[255,217]) {Err(Error::new("Incomplete or oversized JPEG."))} else {Ok(())}
}
async fn bounded(mut r:Response, limit:usize)->Result<Bytes,Error> {
    if r.content_length().is_some_and(|n|n>limit as u64) {return Err(Error::new("Response exceeds size limit."))}
    let mut out=BytesMut::new();
    while let Some(chunk)=r.chunk().await? {
        if chunk.len()>limit.saturating_sub(out.len()) {return Err(Error::new("Response exceeds size limit."))}
        out.extend_from_slice(&chunk);
    }
    Ok(out.freeze())
}
pub struct Client { base:Url,http:Http,user:String,password:Zeroizing<String>,session:RwLock<String>,login_lock:Mutex<()>,account_ptz:std::sync::atomic::AtomicBool }
impl Client {
    pub fn new(c:&Config,password:Zeroizing<String>)->Result<Self,Error> {
        let base=server_url(&c.url).map_err(|message|Error{auth:false,message})?;
        let mut builder=Http::builder().redirect(reqwest::redirect::Policy::none()).no_proxy()
            .connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(15))
            .user_agent(concat!("Lightweight-BlueIris-Viewer/",env!("CARGO_PKG_VERSION")));
        if !c.ca_file.is_empty() {
            let pem=std::fs::read(&c.ca_file).map_err(|_|Error::new("Cannot read CA PEM file."))?;
            let certs=reqwest::Certificate::from_pem_bundle(&pem).map_err(|_|Error::new("Invalid CA PEM file."))?;
            if certs.is_empty(){return Err(Error::new("CA PEM file contains no certificates."))}
            for cert in certs {builder=builder.add_root_certificate(cert)}
        }
        Ok(Self{base,http:builder.build()?,user:c.username.clone(),password,session:RwLock::new(String::new()),login_lock:Mutex::new(()),account_ptz:std::sync::atomic::AtomicBool::new(false)})
    }
    fn endpoint(&self,parts:&[&str])->Result<Url,Error>{
        let mut u=self.base.clone();
        u.path_segments_mut().map_err(|_|Error::new("Invalid server path."))?.pop_if_empty().extend(parts.iter().copied());
        Ok(u)
    }
    pub async fn session(&self)->String {self.session.read().await.clone()}
    async fn request(&self,u:Url,body:Option<Value>,timeout:Duration)->Result<Response,Error>{
        let session=self.session().await;
        let mut r=if let Some(body)=body {self.http.post(u).json(&body)}else{self.http.get(u)};
        if !session.is_empty(){r=r.header("Cookie",format!("session={session}"))}
        let response=r.timeout(timeout).send().await?;
        let status=response.status();
        if !status.is_success(){return Err(Error{auth:status.is_redirection() || matches!(status.as_u16(),401|403),message:format!("Blue Iris HTTP {status}.")})}
        Ok(response)
    }
    async fn json(&self,body:Value)->Result<Value,Error>{
        let b=bounded(self.request(self.endpoint(&["json"])?,Some(body),Duration::from_secs(15)).await?,MAX_JSON).await?;
        serde_json::from_slice(&b).map_err(|_|Error::new("Invalid Blue Iris JSON response."))
    }
    pub async fn login(&self,expired:Option<&str>)->Result<(),Error>{
        let _guard=self.login_lock.lock().await;
        let current=self.session().await;
        if expired.is_some_and(|old|!current.is_empty() && current!=old){return Ok(())}
        *self.session.write().await=String::new();self.account_ptz.store(false,std::sync::atomic::Ordering::SeqCst);
        let challenge=self.json(json!({"cmd":"login"})).await?;
        let session=challenge["session"].as_str().filter(|s|valid_session(s)).ok_or(Error::new("Invalid login challenge."))?;
        let secret=Zeroizing::new(format!("{}:{}:{}",self.user,session,self.password.as_str()));
        let digest=format!("{:x}",md5::compute(secret.as_bytes()));
        let answer=self.json(json!({"cmd":"login","session":session,"response":digest})).await?;
        if answer["result"]!="success" {return Err(Error::new("Blue Iris login failed. Check credentials."))}
        let session=answer["session"].as_str().unwrap_or(session);
        if !valid_session(session){return Err(Error::new("Invalid session."))}
        *self.session.write().await=session.into(); self.account_ptz.store(answer["data"]["ptz"].as_bool()==Some(true),std::sync::atomic::Ordering::SeqCst);Ok(())
    }
    pub async fn cameras(&self)->Result<(Vec<Camera>,f32),Error>{
        let first=self.json(json!({"cmd":"camlist","session":self.session().await})).await;
        let result=match first{
            Ok(v) if v["result"]=="success"=>v,
            Err(e) if !e.auth=>return Err(e),
            _=>{self.login(None).await?;self.json(json!({"cmd":"camlist","session":self.session().await})).await?}
        };
        if result["result"]!="success"{return Err(Error::new("Camera access denied."))}
        cameras_from(&result["data"])
    }
    pub fn account_ptz(&self)->bool{self.account_ptz.load(std::sync::atomic::Ordering::SeqCst)}
    pub async fn alert_list(&self,server:&str,since:i64)->Result<Vec<crate::alerts::Alert>,Error>{
        let response=self.json(json!({"cmd":"alertlist","session":self.session().await,"startdate":since,"enddate":chrono::Utc::now().timestamp()})).await?;
        if response["result"]!="success"{return Err(Error::new("Alert access unavailable."))}
        Ok(crate::alerts::parse(server,&response["data"]))
    }
    pub async fn thumbnail(&self,path:&str)->Result<Bytes,Error>{
        if !path.starts_with('@')||path.len()>256||!path.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'@'|b'.'|b'_'|b'-')){return Err(Error::new("Invalid alert identifier."))}
        let mut u=self.endpoint(&["alerts",path])?;u.query_pairs_mut().append_pair("w","320");
        let data=bounded(self.request(u,None,Duration::from_secs(10)).await?,512*1024).await?;
        check_jpeg(&data)?;Ok(data)
    }
    pub async fn ptz_step(&self,camera:&str,command:crate::security::Ptz,read_only:bool,enabled:bool,camera_ptz:bool)->Result<(),Error>{
        let _guard=self.login_lock.lock().await;
        let policy=crate::security::Policy{read_only,server_ptz:enabled,account_ptz:self.account_ptz(),camera_ptz};
        let button=crate::security::authorize(policy,command).ok_or(Error::new("PTZ authorization denied."))?;
        let response=self.json(json!({"cmd":"ptz","session":self.session().await,"camera":camera,"button":button,"updown":0})).await?;
        if response["result"]!="success"{return Err(Error::new("PTZ command rejected."))}
        Ok(())
    }
    pub async fn jpeg(&self,id:&str,width:u32,quality:u32)->Result<Bytes,Error>{
        let mut u=self.endpoint(&["image",id])?;
        if width>0 {u.query_pairs_mut().append_pair("w",&width.to_string());}
        if quality>0 {u.query_pairs_mut().append_pair("q",&quality.to_string());}
        let data=bounded(self.request(u,None,Duration::from_secs(15)).await?,MAX_FRAME).await?;
        check_jpeg(&data)?;Ok(data)
    }
    pub async fn h264(&self,id:&str)->Result<Response,Error>{
        let response=self.request(self.endpoint(&["h264",id,"temp.ts"])?,None,Duration::from_secs(3600)).await?;
        if response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v|v.to_str().ok()).is_some_and(|v|v.starts_with("text/")||v.starts_with("application/json")){
            return Err(Error::new("Server did not return H.264 video."));
        }
        Ok(response)
    }
    pub async fn mjpeg(&self,id:&str)->Result<Mjpeg,Error>{
        let response=self.request(self.endpoint(&["mjpg",id,"video.mjpg"])?,None,Duration::from_secs(300)).await?;
        Ok(Mjpeg{stream:Box::pin(response.bytes_stream()),parser:Parser::default(),pending:Bytes::new()})
    }
}
fn valid_session(s:&str)->bool{!s.is_empty() && s.len()<=256 && s.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'-'))}
#[derive(Default)]
struct Parser{buffer:BytesMut,length:Option<usize>}
impl Parser{
    fn next(&mut self,input:&mut Bytes)->Result<Option<Bytes>,Error>{
        loop{
            if let Some(n)=self.length{
                let take=(n-self.buffer.len()).min(input.len());
                self.buffer.extend_from_slice(&input.split_to(take));
                if self.buffer.len()<n {return Ok(None)}
                self.length=None; let data=self.buffer.split().freeze();check_jpeg(&data)?;return Ok(Some(data))
            }
            // Read only until the multipart header delimiter, not the image payload.
            while !input.is_empty() && !self.buffer.ends_with(b"\r\n\r\n") {
                self.buffer.extend_from_slice(&[input[0]]);input.advance(1);
                if self.buffer.len()>MAX_HEADER{return Err(Error::new("MJPEG header too large."))}
            }
            if !self.buffer.ends_with(b"\r\n\r\n"){return Ok(None)}
            let header=String::from_utf8_lossy(&self.buffer);
            let n=header.lines().find_map(|line|{
                let (k,v)=line.split_once(':')?;
                if k.trim().eq_ignore_ascii_case("content-length"){v.trim().parse::<usize>().ok()}else{None}
            }).filter(|n|(4..=MAX_FRAME).contains(n)).ok_or(Error::new("Unsupported MJPEG Content-Length."))?;
            self.buffer.clear();self.length=Some(n);
        }
    }
}
pub struct Mjpeg{
    stream:std::pin::Pin<Box<dyn futures_util::Stream<Item=Result<Bytes,reqwest::Error>>+Send>>,
    parser:Parser,pending:Bytes
}
impl Mjpeg{
    pub async fn next(&mut self)->Result<Bytes,Error>{
        loop{
            if let Some(frame)=self.parser.next(&mut self.pending)?{return Ok(frame)}
            self.pending=self.stream.next().await.ok_or(Error::new("MJPEG stream ended."))??;
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn camera_layout(){let (c,a)=cameras_from(&json!([{"group":["a",null,"b"],"width":100,"height":50,"rects":[[0,0,50,50],null,[50,0,100,50]]},{"optionValue":"a","optionDisplay":"Front"}])).unwrap();assert_eq!(c.len(),2);assert_eq!(c[0].name,"Front");assert_eq!(c[1].rect,Some([0.5,0.,0.5,1.]));assert_eq!(a,2.);}
    #[test] fn multipart_chunks(){let raw=b"--x\r\nContent-Length: 5\r\n\r\n\xff\xd8x\xff\xd9\r\n--x\r\nContent-Length: 5\r\n\r\n\xff\xd8y\xff\xd9";let mut p=Parser::default();let mut out=vec![];for b in raw.chunks(3){let mut b=Bytes::copy_from_slice(b);while let Some(f)=p.next(&mut b).unwrap(){out.push(f)}}assert_eq!(out.len(),2);assert_eq!(&out[1][..],b"\xff\xd8y\xff\xd9");}
    #[tokio::test]
    async fn mock_discovery_and_read_only(){
        use std::io::{Read,Write};
        let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address=listener.local_addr().unwrap();
        let thread=std::thread::spawn(move||{
            let (mut stream,_)=listener.accept().unwrap();stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut bytes=Vec::new();let mut buf=[0u8;1024];
            loop{let n=stream.read(&mut buf).unwrap();if n==0{break}bytes.extend_from_slice(&buf[..n]);if let Some(i)=bytes.windows(4).position(|w|w==b"\r\n\r\n"){let header=String::from_utf8_lossy(&bytes[..i]);let content=header.lines().find_map(|l|{let(k,v)=l.split_once(':')?;if k.eq_ignore_ascii_case("content-length"){v.trim().parse::<usize>().ok()}else{None}}).unwrap_or(0);if bytes.len()>=i+4+content{break}}}
            assert!(String::from_utf8_lossy(&bytes).contains("camlist"));
            let body=r#"{"result":"success","data":[{"optionValue":"front","optionDisplay":"Front","isMotion":true,"isRecording":false,"ptz":true}]}"#;
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
        });
        let mut config=Config::default();config.url=format!("http://{address}/");
        let client=Client::new(&config,Zeroizing::new(String::new())).unwrap();
        let (cams,_)=client.cameras().await.unwrap();assert_eq!(cams[0].status.motion,Some(true));assert_eq!(cams[0].status.recording,Some(false));
        thread.join().unwrap();assert!(client.ptz_step("front",crate::security::Ptz::Left,true,true,true).await.is_err());
    }
    #[test] fn rejects_bad_frames(){assert!(check_jpeg(b"bad").is_err());let mut p=Parser::default();assert!(p.next(&mut Bytes::from_static(b"--x\r\nContent-Length: 99999999\r\n\r\n")).is_err());}
}
