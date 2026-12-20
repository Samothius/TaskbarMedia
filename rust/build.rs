fn main() {
    println!("cargo:rerun-if-changed=../app.ico");
    let mut res = winres::WindowsResource::new();
    res.set_icon("../app.ico")
        .set("FileDescription", "Taskbar Media")
        .set("ProductName", "Taskbar Media")
        .set("CompanyName", "Samothius")
        .set("FileVersion", "3.4.0.0")
        .set("ProductVersion", "3.4.0")
        .set("OriginalFilename", "TaskbarMedia.exe")
        .set("LegalCopyright", "Copyright (c) 2026 Samothius")
        .set_manifest_file("../app.manifest");
    if let Err(e) = res.compile() {
        eprintln!("winres: could not embed icon/version: {e}");
    }
}
