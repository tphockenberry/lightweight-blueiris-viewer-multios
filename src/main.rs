#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod blueiris;
mod config;
mod credentials;
mod decoder;
mod engine;
mod replay;
use eframe::egui;
fn main()->eframe::Result {
    let (config,warning)=config::Config::load();
    let (size,pos)=config.window_geometry();
    let mut viewport=egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size([400.,260.]);
    if let Some(pos)=pos{viewport=viewport.with_position(pos)}
    let title=format!("{} {}",config.title,env!("CARGO_PKG_VERSION"));
    let options=eframe::NativeOptions{viewport,renderer:eframe::Renderer::Wgpu,..Default::default()};
    eframe::run_native(&title,options,Box::new(move|cc|Ok(Box::new(app::App::new(cc,config,warning)))))
}
