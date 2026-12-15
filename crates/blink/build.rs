fn main() {
    println!("cargo:rerun-if-changed=../../assets/blinkim-windows.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("../../assets/blinkim-windows.ico");
        resource.set("ProductName", "BlinkIM");
        resource.set("FileDescription", "BlinkIM");
        resource.set("OriginalFilename", "BlinkIM.exe");
        resource.compile().expect("compile Windows icon resource");
    }
}
