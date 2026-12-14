use std::sync::mpsc::{self,SyncSender};
pub struct Worker{send:SyncSender<(String,String)>}
impl Worker{
    pub fn new()->Self{
        let (send,rx)=mpsc::sync_channel::<(String,String)>(8);
        std::thread::spawn(move||while let Ok((title,body))=rx.recv(){
            let _=notify_rust::Notification::new().summary(&title).body(&body).show();
        });
        Self{send}
    }
    pub fn send(&self,title:String,body:String){let _=self.send.try_send((title,body));}
}
