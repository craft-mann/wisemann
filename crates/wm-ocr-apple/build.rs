fn main() {
    println!("cargo:rerun-if-changed=src/vision.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    cc::Build::new()
        .file("src/vision.m")
        .flag("-fobjc-arc")
        .flag("-fmodules")
        .warnings(true)
        .compile("wm_vision");
    for f in ["Foundation", "CoreGraphics", "ImageIO", "Vision"] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
}
