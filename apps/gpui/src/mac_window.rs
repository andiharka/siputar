//! Grow an ordinary GPUI view into an AppKit-owned, non-activating mini-player.
use anyhow::{Result, ensure};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::c_void;

unsafe extern "C" {
    fn siputar_present_miniplayer(view: *mut c_void, focus: bool, initial: bool) -> bool;
    fn siputar_hide_miniplayer(view: *mut c_void) -> bool;
    fn siputar_miniplayer_hidden(view: *mut c_void, expected_front: i32) -> bool;
    fn siputar_foreground_pid() -> i32;
    fn siputar_miniplayer_test_flags(view: *mut c_void, expected_front: i32) -> u32;
}

fn with_view<T>(window: &Window, run: impl FnOnce(*mut c_void) -> T) -> Result<T> {
    let handle = HasWindowHandle::window_handle(window).map_err(|e| anyhow::anyhow!("{e}"))?;
    let RawWindowHandle::AppKit(native) = handle.as_raw() else {
        anyhow::bail!("Expected an AppKit window");
    };
    Ok(run(native.ns_view.as_ptr()))
}

pub fn present(window: &Window, focus: bool, initial: bool) -> Result<()> {
    // SAFETY: Runs in a GPUI window update on AppKit's UI thread. The
    // platform handle keeps the NSView alive through this synchronous call.
    ensure!(
        with_view(window, |view| unsafe {
            siputar_present_miniplayer(view, focus, initial)
        })?,
        "Could not show the non-activating Mac mini-player"
    );
    Ok(())
}

pub fn foreground() -> i32 {
    // SAFETY: Test calls on AppKit's UI thread.
    unsafe { siputar_foreground_pid() }
}

pub fn check_visibility(window: &Window, expected_front: i32) -> Result<()> {
    // SAFETY: same borrowed NSView contract as in present.
    let flags = with_view(window, |view| unsafe {
        siputar_miniplayer_test_flags(view, expected_front)
    })?;
    ensure!(
        flags & 7 == 7,
        "Mini-player was not visible without taking focus (test flags {flags})"
    );
    ensure!(
        flags & 8 == 0 || flags & 16 != 0,
        "Mini-player did not appear above the foreground window"
    );
    if flags & 16 != 0 {
        println!("WindowServer confirmed mini-player above another app without stealing focus");
    } else {
        println!(
            "WindowServer confirmed visible mini-player and unchanged foreground app (no normal foreground window to compare)"
        );
    }
    Ok(())
}

pub fn hide(window: &Window) -> Result<()> {
    // SAFETY: the borrowed NSView lives through the call on AppKit's UI thread.
    ensure!(
        with_view(window, |view| unsafe { siputar_hide_miniplayer(view) })?,
        "Could not hide inactive mini-player"
    );
    Ok(())
}

pub fn check_hidden(window: &Window, foreground: i32) -> Result<()> {
    // SAFETY: same borrowed NSView contract as in present.
    ensure!(
        with_view(window, |view| unsafe {
            siputar_miniplayer_hidden(view, foreground)
        })?,
        "Mini-player remained onscreen after playback or the foreground app changed"
    );
    Ok(())
}
