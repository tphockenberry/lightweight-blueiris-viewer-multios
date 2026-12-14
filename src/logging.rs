use std::{io::{Read,Write,Seek,SeekFrom},path::{Path,PathBuf},sync::mpsc::{self,SyncSender}};
const LIMIT:u64=5*1024*1024;
const FILES:usize=5;
#[derive(Clone)]
pub struct Logger{send:SyncSender<Command>}
enum Command{Line(String),Clear}
pub fn directory()->Option<PathBuf>{Some(crate::config::Config::path().ok()?.parent()?.join("logs"))}
fn file(dir:&Path,i:usize)->PathBuf{dir.join(if i==0{"viewer.log".into()}else{format!("viewer.{i}.log")})}
fn write_line(dir:&Path,line:&str)->std::io::Result<()>{
    std::fs::create_dir_all(dir)?;
    let current=file(dir,0);let size=std::fs::metadata(&current).map(|m|m.len()).unwrap_or(0);
    if size+line.len()as u64+1>LIMIT{
        let _=std::fs::remove_file(file(dir,FILES-1));
        for i in (0..FILES-1).rev(){let from=file(dir,i);if from.exists(){std::fs::rename(from,file(dir,i+1))?;}}
    }
    let mut f=std::fs::OpenOptions::new().create(true).append(true).open(current)?;writeln!(f,"{line}")
}
impl Logger{
    pub fn new()->Self{
        let (send,rx)=mpsc::sync_channel::<Command>(128);
        std::thread::spawn(move||while let Ok(command)=rx.recv(){if let Some(dir)=directory(){match command{
            Command::Line(line)=>{let _=write_line(&dir,&line);}
            Command::Clear=>{for i in 0..FILES{let _=std::fs::remove_file(file(&dir,i));}}
        }}});
        Self{send}
    }
    pub fn line(&self,line:String){let _=self.send.try_send(Command::Line(line.chars().take(512).collect()));}
    pub fn clear(&self){let _=self.send.try_send(Command::Clear);}
}
pub fn recent()->String{
    let Some(dir)=directory()else{return String::new()};
    let Ok(mut f)=std::fs::File::open(file(&dir,0))else{return String::new()};
    let len=f.metadata().map(|m|m.len()).unwrap_or(0);let _=f.seek(SeekFrom::Start(len.saturating_sub(64*1024)));
    let mut bytes=Vec::new();let _=f.take(64*1024).read_to_end(&mut bytes);String::from_utf8_lossy(&bytes).into_owned()
}
#[cfg(test)]mod tests{use super::*;#[test]fn rotation(){let temp=tempfile::tempdir().unwrap();let dir=temp.path();std::fs::File::create(file(dir,0)).unwrap().set_len(LIMIT).unwrap();write_line(dir,"safe").unwrap();assert_eq!(std::fs::read_to_string(file(dir,0)).unwrap().trim(),"safe");assert_eq!(std::fs::metadata(file(dir,1)).unwrap().len(),LIMIT);}}
