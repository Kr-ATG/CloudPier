fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/app.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set_manifest_file("app.manifest")
            .set("ProductName", "CloudPier")
            .set(
                "FileDescription",
                "CloudPier 云渡 — 本地服务与 Cloudflare Tunnel 管理器",
            )
            .set("CompanyName", "Kr-ATG")
            .set("LegalCopyright", "Copyright (c) 2026 Kr-ATG")
            .set("FileVersion", "1.0.0.0")
            .set("ProductVersion", "1.0.0.0");
        res.compile().expect("failed to compile Windows resources");
    }
}
