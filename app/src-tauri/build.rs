fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/quit.m");
        cc::Build::new()
            .file("src/quit.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("hp_quit");
    }
    tauri_build::build()
}
