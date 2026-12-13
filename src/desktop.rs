#[cfg(windows)]
pub struct Tray{_icon:tray_icon::TrayIcon,show:tray_icon::menu::MenuId,hide:tray_icon::menu::MenuId,quit:tray_icon::menu::MenuId}
#[cfg(windows)]
impl Tray{
    pub fn new(ctx:&eframe::egui::Context)->Result<Self,String>{
        use tray_icon::{TrayIconBuilder,Icon,menu::{Menu,MenuItem}};
        let image=crate::icon::load();
        let icon=Icon::from_rgba(image.rgba,image.width,image.height).map_err(|_|"Tray icon unavailable.")?;
        let menu=Menu::new();
        let show=MenuItem::new("Show viewer",true,None);let hide=MenuItem::new("Minimize viewer",true,None);let quit=MenuItem::new("Exit",true,None);
        menu.append_items(&[&show,&hide,&quit]).map_err(|_|"Tray menu unavailable.")?;
        let _icon=TrayIconBuilder::new().with_tooltip("Lightweight Blue Iris Viewer").with_menu(Box::new(menu)).with_icon(icon).build().map_err(|_|"Windows tray unavailable.")?;
        ctx.request_repaint();
        Ok(Self{_icon,show:show.id().clone(),hide:hide.id().clone(),quit:quit.id().clone()})
    }
    pub fn poll(&self,ctx:&eframe::egui::Context){
        use tray_icon::menu::MenuEvent;
        while let Ok(event)=MenuEvent::receiver().try_recv(){
            if event.id==self.show{ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(false));ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);}
            else if event.id==self.hide{ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(true));}
            else if event.id==self.quit{ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);}
        }
    }
}
#[cfg(not(windows))] pub struct Tray;
#[cfg(not(windows))] impl Tray{pub fn new(_: &eframe::egui::Context)->Result<Self,String>{Err("Tray integration is currently Windows-only.".into())}pub fn poll(&self,_:&eframe::egui::Context){}}
