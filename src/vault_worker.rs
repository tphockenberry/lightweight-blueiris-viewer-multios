use crate::{config::Config,credentials};
use std::sync::{Arc,atomic::{AtomicU64,Ordering},mpsc::{self,Sender,Receiver}};
use zeroize::Zeroizing;
enum Request{Load(u64,Config,bool),Save(u64,Config,Zeroizing<String>),Forget}
pub enum Reply{Loaded(u64,bool,Result<Option<Zeroizing<String>>,String>),Saved(u64,Result<(),String>),Forgot(Result<(),String>)}
pub struct Vault{send:Sender<Request>,pub receive:Receiver<Reply>,epoch:Arc<AtomicU64>}
impl Vault{
    pub fn new(ctx:eframe::egui::Context)->Self{
        let (send,requests)=mpsc::channel();let(out,receive)=mpsc::channel();
        let epoch=Arc::new(AtomicU64::new(0));let active=epoch.clone();
        std::thread::spawn(move||while let Ok(request)=requests.recv(){
            let reply=match request{
                Request::Load(e,c,startup)=>{if active.load(Ordering::SeqCst)!=e{continue}Reply::Loaded(e,startup,credentials::load(&c))}
                Request::Save(e,c,password)=>{if active.load(Ordering::SeqCst)!=e{continue}Reply::Saved(e,credentials::save(&c,&password))}
                Request::Forget=>Reply::Forgot(credentials::forget()),
            };
            if out.send(reply).is_err(){return}ctx.request_repaint();
        });
        Self{send,receive,epoch}
    }
    pub fn invalidate(&self){self.epoch.fetch_add(1,Ordering::SeqCst);}
    pub fn current(&self)->u64{self.epoch.load(Ordering::SeqCst)}
    pub fn load(&self,c:Config,startup:bool){let _=self.send.send(Request::Load(self.current(),c,startup));}
    pub fn save(&self,c:Config,password:Zeroizing<String>){let _=self.send.send(Request::Save(self.current(),c,password));}
    pub fn forget(&self){let _=self.send.send(Request::Forget);}
}
