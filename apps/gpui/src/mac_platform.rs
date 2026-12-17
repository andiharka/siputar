use anyhow::{Context, Result};
use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
};

pub fn reduce_motion() -> bool {
    unsafe extern "C" {
        fn siputar_reduce_motion() -> bool;
    }
    // SAFETY: called on the GPUI/AppKit main thread, read only.
    unsafe { siputar_reduce_motion() }
}

pub fn motion_preference() -> Option<bool> {
    // AppKit provides this preference on every supported version of macOS.
    Some(reduce_motion())
}

pub fn app_data() -> Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("Missing macOS home")?;
    anyhow::ensure!(home.is_absolute(), "Invalid home directory");
    Ok(home.join("Library/Application Support"))
}
pub fn native_data() -> Result<PathBuf> {
    Ok(app_data()?.join("com.disperpusip.siputar.gpui.mac-test"))
}
pub fn legacy_path() -> Result<PathBuf> {
    Ok(app_data()?
        .join("com.disperpusip.siputar")
        .join("app-config.json"))
}
// A portable test build must never change the user's login items.
pub fn startup(enabled: bool) -> Result<()> {
    anyhow::ensure!(!enabled, "Login items are not managed by this test build");
    Ok(())
}
pub fn log(root: &Path, kind: &str, message: &str) {
    let path = root.join("activity.jsonl");
    if path.metadata().is_ok_and(|m| m.len() > 2_000_000) {
        let _ = std::fs::rename(&path, root.join("activity.previous.jsonl"));
    }
    if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(path) {
        let event = serde_json::json!({"at":chrono::Local::now().to_rfc3339(),"type":kind,"message":message});
        let _ = writeln!(file, "{event}");
    }
}
pub fn confirm(title: &str, msg: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(msg)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
pub fn error(msg: &str) {
    rfd::MessageDialog::new()
        .set_title("SIPUTAR")
        .set_level(rfd::MessageLevel::Error)
        .set_description(msg)
        .show();
}
