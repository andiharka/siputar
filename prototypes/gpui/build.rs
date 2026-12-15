fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // GPUI uses ICU for its optional taskbar jump list, which SIPUTAR never updates.
        // Older Windows releases can start the app without loading that system DLL.
        println!("cargo:rustc-link-arg-bin=siputar-gpui-prototype=/DELAYLOAD:icuuc.dll");
        println!("cargo:rustc-link-arg-bin=siputar-gpui-prototype=delayimp.lib");
    }
}
