//! Windows x64 için EXE kaynaklarını hazırlar ve diğer hedefleri reddeder.

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_os != "windows" || target_arch != "x86_64" {
        panic!("minisearch-rs yalnızca Windows x64 hedefini destekler.");
    }

    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/app.ico");
    res.set_language(0x041f); // Türkçe
    res.set("ProductName", "Mini Search Rust");
    res.set("FileDescription", "Mini Search Rust");
    res.set("CompanyName", "alpokurtul");
    res.set("LegalCopyright", "MIT");
    res.compile().expect("exe simgesi eklenemedi");
}
