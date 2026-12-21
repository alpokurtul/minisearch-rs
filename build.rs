//! Windows'ta derlenen tüm programların (CLI, GUI, tarayıcı) exe dosyasına
//! logo simgesini ve program bilgilerini yazar. Görev yöneticisinde ve dosya
//! özelliklerinde bu bilgiler görünür.

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set_language(0x041f); // Türkçe
        res.set("ProductName", "Mini Search Rust");
        res.set("FileDescription", "Mini Search Rust");
        res.set("CompanyName", "alpokurtul");
        res.set("LegalCopyright", "MIT");
        res.compile().expect("exe simgesi eklenemedi");
    }
}
