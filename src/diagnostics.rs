use std::{collections::VecDeque,time::{Duration,Instant}};
use sysinfo::{System,ProcessesToUpdate};
pub struct Diagnostics{
    sys:System,pid:Option<sysinfo::Pid>,last:Instant,last_frames:u64,last_bytes:u64,last_uploads:u64,
    pub cpu:f32,pub ram:u64,pub fps:f32,pub presented:f32,pub mbps:f32,pub decode_ms:f32,pub uploads:u64,
    pub dropped:u64,pub started:Instant,events:VecDeque<String>,previous_status:String,pub logger:crate::logging::Logger,pub level:String,
}
impl Diagnostics{
    pub fn new()->Self{Self{sys:System::new(),pid:sysinfo::get_current_pid().ok(),last:Instant::now(),last_frames:0,last_bytes:0,last_uploads:0,cpu:0.,ram:0,fps:0.,presented:0.,mbps:0.,decode_ms:0.,uploads:0,dropped:0,started:Instant::now(),events:VecDeque::new(),previous_status:String::new(),logger:crate::logging::Logger::new(),level:"info".into()}}
    pub fn sample(&mut self,frames:u64,bytes:u64){
        let elapsed=self.last.elapsed().as_secs_f32();if elapsed<2.{return}
        self.fps=frames.saturating_sub(self.last_frames) as f32/elapsed;
        self.presented=self.uploads.saturating_sub(self.last_uploads) as f32/elapsed;
        self.mbps=bytes.saturating_sub(self.last_bytes) as f32*8./1_000_000./elapsed;
        self.last_frames=frames;self.last_bytes=bytes;self.last_uploads=self.uploads;self.last=Instant::now();
        if let Some(pid)=self.pid{self.sys.refresh_processes(ProcessesToUpdate::Some(&[pid]),true);if let Some(p)=self.sys.process(pid){
            self.cpu=p.cpu_usage()/std::thread::available_parallelism().map(|v|v.get()).unwrap_or(1) as f32;self.ram=p.memory();
        }}
    }
    pub fn decoded(&mut self,ms:f32,ok:bool){self.decode_ms=if self.decode_ms==0.{ms}else{self.decode_ms*0.9+ms*0.1};if ok{self.uploads+=1}}
    pub fn event(&mut self,event:&str){
        // Callers supply fixed status labels only, never URLs, usernames, raw errors or tokens.
        if self.previous_status==event{return}self.previous_status=event.into();
        if self.events.len()>=200{self.events.pop_front();}
        let error=event.contains("failed")||event.contains("denied");let warning=event.contains("unavailable")||event.contains("retrying")||event.contains("No server");
        let entry=format!("{} {} {}",chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),if error{"ERROR"}else if warning{"WARN"}else{"INFO"},event);
        if error||(warning&&self.level!="error")||matches!(self.level.as_str(),"info"|"debug"|"trace"){self.logger.line(entry.clone());}self.events.push_back(entry);
    }
    pub fn summary(&self)->String{
        let uptime=self.started.elapsed().as_secs();
        format!("CPU {:.1}% · RAM {:.1} MiB · Payload {:.2} Mb/s · capture {:.1} / texture {:.1} FPS · frame prep {:.1} ms · superseded {} · uptime {}h {:02}m",
            self.cpu,self.ram as f64/1048576.,self.mbps,self.fps,self.presented,self.decode_ms,self.dropped,uptime/3600,(uptime/60)%60)
    }
    pub fn export(&self)->Result<std::path::PathBuf,String>{
        let path=crate::config::Config::path()?.with_file_name("diagnostics.txt");
        if let Some(dir)=path.parent(){std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;}
        let mut text=format!("Blue Iris Viewer {}\n{}\nGPU utilization: unavailable (no portable measurement)\nRates aggregate across cameras; Stream payload excludes protocol overhead.\n\n",env!("CARGO_PKG_VERSION"),self.summary());
        for e in &self.events{text.push_str(e);text.push('\n');}
        std::fs::write(&path,text).map_err(|e|e.to_string())?;Ok(path)
    }
}
pub fn set_autostart(enabled:bool)->Result<(),String>{
    #[cfg(windows)]{
        use std::os::windows::process::CommandExt;
        let key=r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let name="LightweightBlueIrisViewer";
        let mut cmd=std::process::Command::new("reg.exe");cmd.creation_flags(0x08000000);
        if enabled{
            let path=std::env::current_exe().map_err(|_|"Cannot resolve viewer executable.")?;
            let value=format!("\"{}\"",path.display());
            cmd.args(["add",key,"/v",name,"/t","REG_SZ","/d",&value,"/f"]);
        }else{
            let exists=std::process::Command::new("reg.exe").creation_flags(0x08000000).args(["query",key,"/v",name]).output().map_err(|_|"Cannot query Windows startup.")?;
            if !exists.status.success(){return Ok(())}
            cmd.args(["delete",key,"/v",name,"/f"]);
        }
        if cmd.output().map_err(|_|"Cannot update Windows startup.")?.status.success(){Ok(())}else{Err("Windows startup registration failed.".into())}
    }
    #[cfg(not(windows))]{let _=enabled;Ok(())}
}
