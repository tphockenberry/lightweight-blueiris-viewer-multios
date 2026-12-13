pub fn load()->eframe::egui::IconData{
    let image=image::load_from_memory(include_bytes!("../packaging/blueirisviewer.png")).expect("embedded application icon").into_rgba8();
    eframe::egui::IconData{width:image.width(),height:image.height(),rgba:image.into_raw()}
}
#[cfg(test)] mod tests{#[test]fn icon_is_valid(){let icon=super::load();assert_eq!(icon.rgba.len(),(icon.width*icon.height*4)as usize);}}
