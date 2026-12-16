#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod platform;
#[cfg(any(windows, test))]
mod player;
#[cfg(windows)]
mod speech;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod windows_app;
#[cfg(windows)]
fn main() {
    if let Err(err) = windows_app::start() {
        eprintln!("SIPUTAR: {err:#}");
        if !std::env::args_os().any(|a| a == "--smoke-test" || a == "--smoke-device") {
            platform::error(&format!("{err:#}"));
        }
        std::process::exit(1);
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!(
        "The native desktop currently requires Windows x64. The scheduler and storage tests are portable."
    );
    std::process::exit(2);
}
