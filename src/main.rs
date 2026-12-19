#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod blueiris;
mod config;
mod credentials;
mod decoder;
mod engine;
mod replay;
mod diagnostics;
mod vault_worker;
mod layout;
mod benchmark;
mod icon;
mod desktop;
mod servers;
mod security;
mod alerts;
mod monitor;
mod notifications;
mod logging;
mod scheduler;
mod transforms;
mod video;
use eframe::egui;
fn main()->eframe::Result {
    let (config,warning)=config::Config::load();
    let (size,pos)=config.window_geometry();
    let mut viewport=egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size([400.,260.]).with_icon(icon::load()).with_app_id("blueirisviewer");
    if let Some(pos)=pos{viewport=viewport.with_position(pos)}
    let title=format!("{} {}",config.title,env!("CARGO_PKG_VERSION"));
    let glow=std::env::args().any(|a|a=="--glow");
    let viewport=viewport.with_fullscreen(config.startup_fullscreen);
    let options=eframe::NativeOptions{viewport,renderer:if glow{eframe::Renderer::Glow}else{eframe::Renderer::Wgpu},..Default::default()};
    let result=eframe::run_native(&title,options,Box::new(move|cc|Ok(Box::new(app::App::new(cc,config,warning)))));
    if result.is_err()&&!glow{
        // Start a new process because a native event loop cannot reliably be recreated.
        if let Ok(exe)=std::env::current_exe(){
            if std::process::Command::new(exe).arg("--glow").spawn().is_ok(){return Ok(())}
        }
    }
    result
}
