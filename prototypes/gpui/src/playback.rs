use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};

const CHIME: &[u8] = include_bytes!("../../../static/media/Tritone Chime.mp3");
const PLAYBACK_POLL: Duration = Duration::from_millis(100);

#[derive(Clone, Copy)]
pub enum Command {
    Start,
    Schedule(Duration),
    TogglePause,
    Stop,
}

pub enum Status {
    Idle,
    Scheduled(Duration),
    Started,
    Paused,
    Resumed,
    Finished,
    Stopped,
    Failed(String),
}

struct Playback {
    sink: Sink,
    _output: OutputStream,
}

pub fn spawn(
    path: Option<PathBuf>,
    events: async_channel::Sender<Status>,
) -> std::io::Result<Sender<Command>> {
    let (commands, inbox) = mpsc::channel();
    std::thread::Builder::new()
        .name("siputar-playback".into())
        .spawn(move || run(path, &inbox, &events))?;
    Ok(commands)
}

fn run(path: Option<PathBuf>, inbox: &Receiver<Command>, events: &async_channel::Sender<Status>) {
    let mut deadline: Option<Instant> = None;
    let mut active: Option<Playback> = None;

    loop {
        let command = if let Some(due) = deadline {
            inbox.recv_timeout(due.saturating_duration_since(Instant::now()))
        } else if active.is_some() {
            inbox.recv_timeout(PLAYBACK_POLL)
        } else {
            inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };

        let status = match command {
            Ok(Command::Start) => {
                deadline = None;
                start(&mut active, path.as_deref())
            }
            Ok(Command::Schedule(delay)) => {
                active = None;
                deadline = Some(Instant::now() + delay);
                Status::Scheduled(delay)
            }
            Ok(Command::Stop) => {
                deadline = None;
                active = None;
                Status::Stopped
            }
            Ok(Command::TogglePause) => {
                let Some(playback) = &active else { continue };
                if playback.sink.is_paused() {
                    playback.sink.play();
                    Status::Resumed
                } else {
                    playback.sink.pause();
                    Status::Paused
                }
            }
            Err(RecvTimeoutError::Timeout) if deadline.take().is_some() => {
                start(&mut active, path.as_deref())
            }
            Err(RecvTimeoutError::Timeout) => {
                if active
                    .as_ref()
                    .is_some_and(|playback| playback.sink.empty())
                {
                    active = None;
                    Status::Finished
                } else {
                    continue;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };

        if events.send_blocking(status).is_err() {
            break;
        }
    }
}

fn start(active: &mut Option<Playback>, path: Option<&Path>) -> Status {
    *active = None;
    match open(path) {
        Ok(playback) => {
            *active = Some(playback);
            Status::Started
        }
        Err(error) => Status::Failed(format!("{error:#}")),
    }
}

fn open(path: Option<&Path>) -> Result<Playback> {
    let mut output =
        OutputStreamBuilder::open_default_stream().context("Opening default audio device")?;
    output.log_on_drop(false);
    let sink = Sink::connect_new(output.mixer());
    if let Some(path) = path {
        let file = File::open(path).with_context(|| format!("Opening {}", path.display()))?;
        sink.append(
            Decoder::try_from(file).with_context(|| format!("Decoding {}", path.display()))?,
        );
    } else {
        sink.append(Decoder::try_from(Cursor::new(CHIME)).context("Decoding bundled chime")?);
    }
    Ok(Playback {
        sink,
        _output: output,
    })
}
