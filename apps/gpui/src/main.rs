#[cfg(any(windows, target_os = "macos", test))]
mod audio_seek;
#[cfg(any(windows, target_os = "macos", test))]
mod audio_workspace;
#[cfg(any(windows, target_os = "macos", test))]
mod dashboard_layout;
#[cfg(any(windows, target_os = "macos"))]
mod desktop;
#[cfg(any(windows, target_os = "macos", test))]
mod feedback_motion;
#[cfg(any(windows, target_os = "macos"))]
mod input;
#[cfg(target_os = "macos")]
mod mac_video;
#[cfg(target_os = "macos")]
mod mac_window;
#[cfg(windows)]
mod platform;
#[cfg(target_os = "macos")]
#[path = "mac_platform.rs"]
mod platform;
#[cfg(any(windows, target_os = "macos", test))]
mod player;
#[cfg(any(windows, target_os = "macos", test))]
mod schedule_workspace;
#[cfg(any(windows, target_os = "macos"))]
mod speech;
#[cfg(any(windows, target_os = "macos", test))]
mod speech_protocol;
#[cfg(any(windows, target_os = "macos"))]
mod ui;
#[cfg(any(windows, target_os = "macos"))]
mod windows_app;
#[cfg(any(windows, target_os = "macos"))]
fn main() {
    if let Err(err) = windows_app::start() {
        eprintln!("SIPUTAR: {err:#}");
        if !std::env::args_os()
            .any(|a| a == "--smoke-test" || a == "--smoke-device" || a == "--smoke-dialog")
        {
            platform::error(&format!("{err:#}"));
        }
        std::process::exit(1);
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!(
        "The native desktop currently requires Windows x64 or macOS. The scheduler and storage tests are portable."
    );
    std::process::exit(2);
}
