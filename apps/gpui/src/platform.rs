use anyhow::{Context, Result};
use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_WRITE},
};
pub fn reduce_motion() -> bool {
    // Preserve the pre-existing policy for the playback equalizer.
    motion_preference().unwrap_or(false)
}

pub fn motion_preference() -> Option<bool> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animate = 1_i32;
    // SAFETY: this read-only system query writes one Win32 BOOL to our local.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animate as *mut i32).cast(),
            0,
        )
    };
    (ok != 0).then_some(animate == 0)
}

pub fn app_data() -> Result<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .context("APPDATA is missing")
}
pub fn native_data() -> Result<PathBuf> {
    Ok(app_data()?.join("com.disperpusip.siputar.gpui"))
}
pub fn legacy_path() -> Result<PathBuf> {
    Ok(app_data()?
        .join("com.disperpusip.siputar")
        .join("app-config.json"))
}
pub fn startup(enabled: bool) -> Result<()> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_WRITE)?;
    const VALUE: &str = "SIPUTAR Native";
    if enabled {
        let path = std::env::current_exe()?;
        key.set_value(VALUE, &format!("\"{}\" --tray", path.display()))?;
    } else if let Err(e) = key.delete_value(VALUE)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e.into());
    }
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
