fn main(){
    println!("cargo:rerun-if-changed=packaging/blueirisviewer.png");
    #[cfg(windows)] {
        let generated=std::path::Path::new("packaging/generated/blueirisviewer.ico");
        let path=if generated.exists(){generated.to_path_buf()}else{
            let out=std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("viewer.ico");
            image::open("packaging/blueirisviewer.png").expect("source icon").save_with_format(&out,image::ImageFormat::Ico).expect("write ICO");out
        };
        winresource::WindowsResource::new().set_icon(path.to_str().unwrap()).compile().expect("Windows icon resource");
    }
}
