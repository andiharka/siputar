fn main() {
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/apple.m");
        cc::Build::new()
            .file("src/apple.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("siputar_appkit");
        for framework in [
            "AppKit",
            "AVFoundation",
            "AVKit",
            "CoreMedia",
            "CoreGraphics",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
