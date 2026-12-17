//! Only the worker thread owns audio sinks, codecs, and the physical device.
//! A separate clock keeps ticking while a native picker or modal dialog is open.
#![cfg_attr(all(not(any(windows, target_os = "macos")), test), allow(dead_code))]
#[cfg(target_os = "macos")]
use crate::mac_video::Video;
#[cfg(not(target_os = "macos"))]
use anyhow::bail;
use anyhow::{Context, Result, ensure};
use chrono::Local;
use rodio::{Decoder, Sink, Source};
#[cfg(any(windows, target_os = "macos"))]
use rodio::{OutputStream, OutputStreamBuilder};
use siputar_desktop::{Config, Event, Queue, Schedule, Scheduler, Track, chime};
use std::{
    collections::VecDeque,
    fs::File,
    io::Cursor,
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub enum Command {
    Play(Schedule),
    Scheduled(Schedule),
    Pause,
    Stop,
    Restart,
    Seek(i32),
    Next,
    Shutdown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndReason {
    Drained,
    Stopped,
    Failed,
}

pub enum Notice {
    Playing(Queue),
    Paused(bool),
    Position(u64, Option<u64>),
    Ended { epoch: u64, reason: EndReason },
    Error(String),
    Reminder(String, i64),
    Decoded(usize),
}
pub struct Player {
    tx: Sender<(u64, Command)>,
    generation: Arc<AtomicU64>,
    saved: Arc<RwLock<Config>>,
}
impl Player {
    pub fn new(
        initial: Config,
        notice: async_channel::Sender<Notice>,
        offline: bool,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let saved = Arc::new(RwLock::new(initial));
        let generation = Arc::new(AtomicU64::new(0));
        let epoch = generation.clone();
        let nt = notice.clone();
        thread::Builder::new()
            .name("siputar-output".into())
            .spawn(move || worker(rx, nt, epoch, offline))?;
        let config = saved.clone();
        let epoch = generation.clone();
        let sender = tx.clone();
        let mut clock = Scheduler::new(Local::now());
        thread::Builder::new()
            .name("siputar-clock".into())
            .spawn(move || {
                let mut prev = 0;
                while !notice.is_closed() {
                    thread::sleep(Duration::from_millis(180));
                    let now = Local::now();
                    if prev == now.timestamp() {
                        continue;
                    }
                    prev = now.timestamp();
                    let current = epoch.load(Ordering::SeqCst);
                    let due = clock.tick(now, &config.read().unwrap_or_else(|e| e.into_inner()));
                    for event in due {
                        match event {
                            Event::Play(s) => {
                                if sender.send((current, Command::Scheduled(s))).is_err() {
                                    return;
                                }
                            }
                            Event::Remind { title, minutes } => {
                                let _ = notice.try_send(Notice::Reminder(title, minutes));
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            tx,
            generation,
            saved,
        })
    }
    pub fn is_current(&self, epoch: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == epoch
    }
    pub fn sync(&self, config: &Config) {
        *self.saved.write().unwrap_or_else(|e| e.into_inner()) = config.clone();
    }
    pub fn send(&self, cmd: Command) -> Result<()> {
        let epoch = if matches!(cmd, Command::Stop | Command::Play(_) | Command::Shutdown) {
            self.generation.fetch_add(1, Ordering::SeqCst) + 1
        } else {
            self.generation.load(Ordering::SeqCst)
        };
        self.tx
            .send((epoch, cmd))
            .map_err(|_| anyhow::anyhow!("Playback worker unavailable"))
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.send(Command::Shutdown);
    }
}

enum Media {
    #[cfg(any(windows, target_os = "macos"))]
    Sound {
        sink: Sink,
        _device: OutputStream,
        duration: Option<u64>,
    },
    #[cfg(any(windows, target_os = "macos"))]
    Film(Video),
    Test {
        source: rodio::mixer::MixerSource,
        paused: bool,
    },
}
fn append(sink: &Sink, t: &Track) -> Result<Option<u64>> {
    let duration = if let Some(bytes) = chime(&t.path) {
        let decoder = Decoder::try_from(Cursor::new(bytes))?;
        let duration = decoder.total_duration();
        sink.append(decoder);
        duration
    } else {
        ensure!(!t.path.starts_with("/media/"), "Unknown bundled chime");
        let file = File::open(&t.path).with_context(|| format!("Open {}", t.title()))?;
        let decoder = Decoder::try_from(file).context("Unsupported or damaged audio")?;
        let duration = decoder.total_duration();
        sink.append(decoder);
        duration
    };
    Ok(duration.map(|v| v.as_millis() as u64))
}
impl Media {
    fn open(track: &Track, offline: bool, epoch: u64, generation: &AtomicU64) -> Result<Self> {
        #[cfg(any(windows, target_os = "macos"))]
        if track.is_video() {
            ensure!(!offline, "Offline mixer does not play video");
            return Ok(Self::Film(Video::open(track, epoch, generation)?));
        }
        if offline {
            let (mixer, source) = rodio::mixer::mixer(2, 44100);
            let sink = Sink::connect_new(&mixer);
            sink.set_volume(track.volume);
            append(&sink, track)?;
            sink.detach();
            return Ok(Self::Test {
                source,
                paused: false,
            });
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = (epoch, generation);
            bail!("Device output requires Windows or macOS");
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            let mut output = OutputStreamBuilder::open_default_stream()
                .context("No default audio output. Reconnect a speaker and retry")?;
            output.log_on_drop(false);
            let sink = Sink::connect_new(output.mixer());
            sink.pause();
            sink.set_volume(track.volume);
            let duration = append(&sink, track)?;
            ensure!(
                generation.load(Ordering::SeqCst) == epoch,
                "Playback cancelled"
            );
            sink.play();
            Ok(Self::Sound {
                sink,
                _device: output,
                duration,
            })
        }
    }
    fn poll(&mut self, tx: &async_channel::Sender<Notice>) -> Result<bool> {
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let Self::Test { source, paused } = self;
            if *paused {
                Ok(false)
            } else {
                Self::verify(source, tx)
            }
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            let (position, total, done) = match self {
                #[cfg(any(windows, target_os = "macos"))]
                Self::Sound { sink, duration, .. } => {
                    (sink.get_pos().as_millis() as u64, *duration, sink.empty())
                }
                #[cfg(any(windows, target_os = "macos"))]
                Self::Film(video) => video.poll()?,
                Self::Test { source, paused } => {
                    return if *paused {
                        Ok(false)
                    } else {
                        Self::verify(source, tx)
                    };
                }
            };
            let _ = tx.try_send(Notice::Position(position, total));
            Ok(done)
        }
    }
    fn verify(
        source: &mut rodio::mixer::MixerSource,
        tx: &async_channel::Sender<Notice>,
    ) -> Result<bool> {
        let mut audible = 0;
        for sample in source.take(44_100 * 2 * 15) {
            if sample.abs() > 0.0001 {
                audible += 1;
            }
        }
        ensure!(audible > 128, "Decoded stream has no signal");
        let _ = tx.try_send(Notice::Decoded(audible));
        Ok(true)
    }
    fn pause(&mut self, paused: bool) -> Result<()> {
        match self {
            #[cfg(any(windows, target_os = "macos"))]
            Self::Sound { sink, .. } => {
                if paused {
                    sink.pause()
                } else {
                    sink.play()
                }
            }
            #[cfg(target_os = "macos")]
            Self::Film(video) => video.pause(paused)?,
            #[cfg(windows)]
            Self::Film(_) => {
                mci(if paused {
                    "pause siputar_video"
                } else {
                    "resume siputar_video"
                })?;
            }
            Self::Test { paused: state, .. } => *state = paused,
        }
        Ok(())
    }
    fn seek(&self, delta: i32, paused: bool) -> Result<()> {
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = (delta, paused);
        #[cfg(any(windows, target_os = "macos"))]
        let bounded = |p: u64, total: Option<u64>| {
            p.saturating_add_signed(delta as i64 * 1000)
                .min(total.unwrap_or(u64::MAX).saturating_sub(1))
        };
        match self {
            #[cfg(any(windows, target_os = "macos"))]
            Self::Sound { sink, duration, .. } => sink
                .try_seek(Duration::from_millis(bounded(
                    sink.get_pos().as_millis() as u64,
                    *duration,
                )))
                .map_err(|e| anyhow::anyhow!("Seek: {e}"))?,
            #[cfg(target_os = "macos")]
            Self::Film(video) => video.seek(delta, paused)?,
            #[cfg(windows)]
            Self::Film(video) => {
                let pos = bounded(video.position()?, Some(video.length));
                mci(&format!("seek siputar_video to {pos}"))?;
                mci("play siputar_video")?;
                if paused {
                    mci("pause siputar_video")?;
                }
            }
            Self::Test { .. } => {}
        }
        Ok(())
    }
}

/// Keep video in a native Windows playback window. No command shell, browser,
/// or executable chosen by the media path is involved.
#[cfg(windows)]
struct Video {
    length: u64,
}
#[cfg(windows)]
fn mci(command: &str) -> Result<String> {
    use windows_sys::Win32::Media::Multimedia::{mciGetErrorStringW, mciSendStringW};
    let wide: Vec<u16> = command.encode_utf16().chain(Some(0)).collect();
    let mut out = [0u16; 512];
    // SAFETY: command is NUL-terminated, the return buffer is sized in UTF-16
    // units and valid for this synchronous call. We do not register a callback.
    let err = unsafe {
        mciSendStringW(
            wide.as_ptr(),
            out.as_mut_ptr(),
            out.len() as _,
            std::ptr::null_mut(),
        )
    };
    if err != 0 {
        unsafe {
            mciGetErrorStringW(err, out.as_mut_ptr(), out.len() as _);
        }
        bail!(
            "Windows video error {err}: {}",
            String::from_utf16_lossy(&out).trim_end_matches('\0')
        );
    }
    Ok(String::from_utf16_lossy(&out)
        .trim_end_matches('\0')
        .to_owned())
}
#[cfg(windows)]
impl Video {
    fn open(t: &Track, epoch: u64, generation: &AtomicU64) -> Result<Self> {
        ensure!(
            !t.path.contains(['"', '\0', '\r', '\n'])
                && std::path::Path::new(&t.path).is_absolute(),
            "Choose an absolute video path"
        );
        ensure!(
            std::path::Path::new(&t.path).is_file(),
            "Video file not found"
        );
        mci(&format!(
            "open \"{}\" type mpegvideo alias siputar_video",
            t.path
        ))?;
        let mut v = Self { length: 0 };
        mci("set siputar_video time format milliseconds")?;
        v.length = mci("status siputar_video length")?.parse()?;
        ensure!(v.length > 0, "No video frames");
        mci(&format!(
            "setaudio siputar_video volume to {}",
            (t.volume * 1000.).round() as u32
        ))?;
        ensure!(
            generation.load(Ordering::SeqCst) == epoch,
            "Playback cancelled"
        );
        mci("window siputar_video state show")?;
        mci("play siputar_video")?;
        Ok(v)
    }
    fn position(&self) -> Result<u64> {
        Ok(mci("status siputar_video position")?.parse()?)
    }
    fn poll(&self) -> Result<(u64, Option<u64>, bool)> {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        // SAFETY: Dispatch only messages queued on this dedicated playback thread.
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if m.message == WM_QUIT {
                    bail!("Video window closed");
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        Ok((
            self.position()?,
            Some(self.length),
            mci("status siputar_video mode")? == "stopped",
        ))
    }
}
#[cfg(windows)]
impl Drop for Video {
    fn drop(&mut self) {
        let _ = mci("close siputar_video");
    }
}

fn worker(
    rx: Receiver<(u64, Command)>,
    tx: async_channel::Sender<Notice>,
    generation: Arc<AtomicU64>,
    offline: bool,
) {
    let tell = |event| {
        let _ = tx.try_send(event);
    };
    let mut queue: Option<Queue> = None;
    let mut pending = VecDeque::new();
    let mut media: Option<Media> = None;
    let mut paused = false;
    let mut epoch = 0;
    let mut polled = Instant::now();
    loop {
        let wait = if queue.is_none() {
            Duration::from_secs(2)
        } else if media.is_none() {
            Duration::ZERO
        } else {
            Duration::from_millis(80)
        };
        let mut reason = EndReason::Drained;
        match rx.recv_timeout(wait) {
            Ok((id, command)) => {
                if id != generation.load(Ordering::SeqCst) {
                    continue;
                }
                match command {
                    Command::Shutdown => break,
                    Command::Play(s) => {
                        epoch = id;
                        pending.clear();
                        media = None;
                        queue = Queue::new(s);
                        paused = false;
                    }
                    Command::Scheduled(s) => {
                        if id != epoch {
                            continue;
                        }
                        if queue.as_ref().is_some_and(|q| q.schedule.loop_count != 0) {
                            pending.push_back(s);
                            continue;
                        }
                        media = None;
                        queue = Queue::new(s);
                        paused = false;
                    }
                    Command::Stop => {
                        epoch = id;
                        pending.clear();
                        media = None;
                        queue = None;
                        paused = false;
                        tell(Notice::Ended {
                            epoch,
                            reason: EndReason::Stopped,
                        });
                        continue;
                    }
                    Command::Restart => {
                        if let Some(q) = queue.take() {
                            media = None;
                            queue = Queue::new(q.schedule);
                            paused = false;
                        }
                    }
                    Command::Pause => {
                        if let Some(audio) = media.as_mut() {
                            match audio.pause(!paused) {
                                Ok(()) => {
                                    paused = !paused;
                                    tell(Notice::Paused(paused));
                                }
                                Err(e) => tell(Notice::Error(format!("{e:#}"))),
                            }
                        }
                    }
                    Command::Seek(delta) => {
                        if let Some(audio) = media.as_ref()
                            && let Err(e) = audio.seek(delta, paused)
                        {
                            tell(Notice::Error(format!("{e:#}")));
                        }
                    }
                    Command::Next => {
                        if let Some(q) = queue.as_mut() {
                            media = None;
                            paused = false;
                            q.iteration = q.track().loop_count.max(1);
                            if !q.advance(true) {
                                queue = None;
                            }
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if epoch != generation.load(Ordering::SeqCst) {
            continue;
        }
        if let Some(active) = &mut media {
            if polled.elapsed() < Duration::from_millis(160) {
                continue;
            }
            polled = Instant::now();
            let ok = match active.poll(&tx) {
                Ok(false) => continue,
                Ok(true) => true,
                Err(e) => {
                    tell(Notice::Error(format!("{e:#}")));
                    reason = EndReason::Failed;
                    false
                }
            };
            media = None;
            paused = false;
            if let Some(q) = queue.as_mut()
                && !q.advance(ok)
            {
                queue = None;
            }
        }
        if queue.is_none() {
            if let Some(next) = pending.pop_front() {
                queue = Queue::new(next);
            } else {
                if !wait.is_zero() && wait >= Duration::from_secs(1) {
                    continue;
                }
                tell(Notice::Ended { epoch, reason });
                continue;
            }
        }
        if let Some(q) = queue.as_mut() {
            match Media::open(q.track(), offline, epoch, &generation) {
                Ok(m) => {
                    media = Some(m);
                    paused = false;
                    polled = Instant::now();
                    tell(Notice::Playing(q.clone()));
                }
                Err(e) => {
                    if epoch != generation.load(Ordering::SeqCst) {
                        continue;
                    }
                    tell(Notice::Error(format!("{}: {e:#}", q.track().title())));
                    if !q.advance(false) {
                        queue = pending.pop_front().and_then(Queue::new);
                        if queue.is_none() {
                            tell(Notice::Ended {
                                epoch,
                                reason: EndReason::Failed,
                            });
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use siputar_desktop::CHIMES;
    fn plan() -> Schedule {
        Schedule {
            media: vec![Track::new("/media/Tritone Chime.mp3")],
            ..Default::default()
        }
    }
    fn receive(rx: &async_channel::Receiver<Notice>) -> Notice {
        let before = Instant::now();
        loop {
            if let Ok(v) = rx.try_recv() {
                return v;
            }
            assert!(
                before.elapsed() < Duration::from_secs(8),
                "worker timed out"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn every_embedded_file_decodes_and_chime_has_signal() {
        for (name, data) in CHIMES {
            let decoder = Decoder::try_from(Cursor::new(*data)).unwrap();
            assert!(decoder.take(1000).count() > 0, "{name}");
        }
        let (tx, rx) = async_channel::unbounded();
        let mut m = Media::open(&plan().media[0], true, 0, &AtomicU64::new(0)).unwrap();
        assert!(m.poll(&tx).unwrap());
        assert!(matches!(receive(&rx),Notice::Decoded(n) if n>128));
    }
    #[test]
    fn muted_stream_does_not_falsely_pass_smoke() {
        let mut t = plan().media[0].clone();
        t.volume = 0.0;
        let (tx, rx) = async_channel::unbounded();
        let mut m = Media::open(&t, true, 0, &AtomicU64::new(0)).unwrap();
        assert!(m.poll(&tx).is_err());
        assert!(rx.is_empty());
    }
    #[test]
    fn worker_recovers_after_missing_track_and_stops_after_two_repeats() {
        let (tx, rx) = async_channel::unbounded();
        let p = Player::new(Config::default(), tx, true).unwrap();
        let mut s = plan();
        s.media[0].loop_count = 2;
        s.media.insert(0, Track::new("/media/missing.mp3"));
        p.send(Command::Play(s)).unwrap();
        assert!(matches!(receive(&rx),Notice::Error(e) if e.contains("missing.mp3")));
        for repeat in 1..=2 {
            assert!(matches!(receive(&rx),Notice::Playing(q) if q.index==1&&q.iteration==repeat));
            assert!(matches!(receive(&rx),Notice::Decoded(n) if n>128));
        }
        assert!(matches!(
            receive(&rx),
            Notice::Ended {
                reason: EndReason::Drained,
                ..
            }
        ));
        assert!(rx.is_empty());
    }
    #[test]
    fn clock_worker_plays_once_from_saved_profile_in_background() {
        let (tx, rx) = async_channel::unbounded();
        let p = Player::new(Config::default(), tx, true).unwrap();
        let mut s = plan();
        s.time = (Local::now() + chrono::Duration::seconds(2))
            .format("%H:%M:%S")
            .to_string();
        let cfg = Config {
            schedules: vec![s.clone()],
            ..Default::default()
        };
        p.sync(&cfg);
        assert!(matches!(receive(&rx),Notice::Playing(q) if q.schedule.id==s.id));
        p.sync(&cfg);
        assert!(matches!(receive(&rx),Notice::Decoded(n) if n>128));
        assert!(matches!(
            receive(&rx),
            Notice::Ended {
                reason: EndReason::Drained,
                ..
            }
        ));
        std::thread::sleep(Duration::from_millis(350));
        assert!(rx.is_empty());
    }
    #[test]
    fn old_completion_cannot_dismiss_a_new_session() {
        let (tx, rx) = async_channel::unbounded();
        let p = Player::new(Config::default(), tx, true).unwrap();
        p.send(Command::Play(plan())).unwrap();
        assert!(matches!(receive(&rx), Notice::Playing(_)));
        p.send(Command::Pause).unwrap();
        assert!(matches!(receive(&rx), Notice::Paused(true)));
        std::thread::sleep(Duration::from_millis(230));
        assert!(rx.is_empty());
        p.send(Command::Stop).unwrap();
        let Notice::Ended {
            epoch,
            reason: EndReason::Stopped,
        } = receive(&rx)
        else {
            panic!("Stop must publish an empty queue");
        };
        assert!(p.is_current(epoch));
        p.send(Command::Play(plan())).unwrap();
        assert!(!p.is_current(epoch));
        assert!(matches!(receive(&rx), Notice::Playing(_)));
    }
    #[test]
    fn queued_schedule_does_not_publish_end_between_tracks() {
        let (commands, rx) = mpsc::channel();
        let (tx, notices) = async_channel::unbounded();
        let epoch = Arc::new(AtomicU64::new(1));
        let runner = std::thread::spawn(move || worker(rx, tx, epoch, true));
        let first = plan();
        let second = plan();
        commands.send((1, Command::Play(first.clone()))).unwrap();
        assert!(matches!(receive(&notices),Notice::Playing(q) if q.schedule.id == first.id));
        commands
            .send((1, Command::Scheduled(second.clone())))
            .unwrap();
        assert!(matches!(receive(&notices), Notice::Decoded(_)));
        assert!(matches!(receive(&notices),Notice::Playing(q) if q.schedule.id == second.id));
        assert!(matches!(receive(&notices), Notice::Decoded(_)));
        assert!(matches!(
            receive(&notices),
            Notice::Ended {
                epoch: 1,
                reason: EndReason::Drained
            }
        ));
        commands.send((1, Command::Shutdown)).unwrap();
        runner.join().unwrap();
    }
    #[test]
    fn queued_old_play_is_ignored_after_stop() {
        let (commands, rx) = mpsc::channel();
        let (tx, notices) = async_channel::unbounded();
        let epoch = Arc::new(AtomicU64::new(2));
        commands.send((1, Command::Play(plan()))).unwrap();
        commands.send((2, Command::Stop)).unwrap();
        drop(commands);
        worker(rx, tx, epoch, true);
        assert!(matches!(
            receive(&notices),
            Notice::Ended {
                epoch: 2,
                reason: EndReason::Stopped
            }
        ));
        assert!(notices.is_empty());
    }
}
