//! The opaque token is retained once by AppKit, owned by one worker, and
//! released once by Drop. No borrowed pointer survives a synchronous FFI call.
use anyhow::{Result, bail, ensure};
use siputar_desktop::Track;
use std::{
    ffi::{CString, c_char, c_void},
    ptr::NonNull,
    sync::atomic::{AtomicU64, Ordering},
};
unsafe extern "C" {
    fn siputar_video_open(path: *const c_char, volume: f32) -> *mut c_void;
    fn siputar_video_status(token: *mut c_void, elapsed: *mut i64, duration: *mut i64) -> i32;
    fn siputar_video_pause(token: *mut c_void, paused: i32);
    fn siputar_video_seek(token: *mut c_void, delta: i32, paused: i32);
    fn siputar_video_close(token: *mut c_void);
}

pub(crate) struct Video(NonNull<c_void>);
impl Video {
    pub fn open(t: &Track, epoch: u64, generation: &AtomicU64) -> Result<Self> {
        let path = std::path::Path::new(&t.path);
        ensure!(
            path.is_absolute() && path.is_file(),
            "Select an existing local video file"
        );
        let path = CString::new(t.path.as_str())?;
        ensure!(
            generation.load(Ordering::SeqCst) == epoch,
            "Playback cancelled"
        );
        // SAFETY: path is a valid C string until the synchronous call returns.
        let raw = unsafe { siputar_video_open(path.as_ptr(), t.volume) };
        let owned =
            Self(NonNull::new(raw).ok_or_else(|| anyhow::anyhow!("Cannot open video in AVKit"))?);
        ensure!(
            generation.load(Ordering::SeqCst) == epoch,
            "Playback cancelled"
        );
        Ok(owned)
    }
    pub fn poll(&self) -> Result<(u64, Option<u64>, bool)> {
        let mut current = 0;
        let mut total = 0;
        // SAFETY: token owned by self and both output references live through the call.
        match unsafe { siputar_video_status(self.0.as_ptr(), &mut current, &mut total) } {
            -1 => bail!("macOS could not decode this video. Try an H.264 MP4 or MOV."),
            -2 => bail!("Video playback stalled for 20 seconds"),
            status => Ok((
                current.max(0) as u64,
                (total > 0).then_some(total as u64),
                status == 1,
            )),
        }
    }
    pub fn pause(&self, paused: bool) -> Result<()> {
        // SAFETY: the token is retained for the lifetime of self.
        unsafe { siputar_video_pause(self.0.as_ptr(), paused.into()) };
        Ok(())
    }
    pub fn seek(&self, delta: i32, paused: bool) -> Result<()> {
        // SAFETY: the token is retained for the lifetime of self.
        unsafe { siputar_video_seek(self.0.as_ptr(), delta, paused.into()) };
        Ok(())
    }
}
impl Drop for Video {
    fn drop(&mut self) {
        // SAFETY: the non-cloneable handle owns exactly one retain.
        unsafe { siputar_video_close(self.0.as_ptr()) }
    }
}
