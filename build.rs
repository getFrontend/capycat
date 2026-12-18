fn main() {
    // Embed the icon and version info only when targeting Windows.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::path::Path::new("assets/capycat.ico").exists()
    {
        embed_resource::compile("assets/capycat.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
    println!("cargo:rerun-if-changed=assets/capycat.rc");
    println!("cargo:rerun-if-changed=assets/capycat.ico");
    println!("cargo:rerun-if-changed=assets/capycat.manifest");
}
