//! Device-independent SIPUTAR state. The desktop and CI use the same code.
mod clock;
mod playlist;
mod storage;
pub use clock::*;
pub use playlist::*;
pub use storage::*;

use anyhow::{Result, ensure};
use chrono::NaiveTime;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

pub const CHIMES: &[(&str, &[u8])] = &[
    (
        "Tritone Chime.mp3",
        include_bytes!("../../../static/media/Tritone Chime.mp3"),
    ),
    (
        "Airport Start.mp3",
        include_bytes!("../../../static/media/Airport Start.mp3"),
    ),
    (
        "Airport End.mp3",
        include_bytes!("../../../static/media/Airport End.mp3"),
    ),
    (
        "Alarm.mp3",
        include_bytes!("../../../static/media/Alarm.mp3"),
    ),
    (
        "Bengbong.mp3",
        include_bytes!("../../../static/media/Bengbong.mp3"),
    ),
    (
        "Do Re Mi Fa So.mp3",
        include_bytes!("../../../static/media/Do Re Mi Fa So.mp3"),
    ),
    (
        "Blank 1s.mp3",
        include_bytes!("../../../static/media/Blank 1s.mp3"),
    ),
];
pub fn chime(path: &str) -> Option<&'static [u8]> {
    let name = path.strip_prefix("/media/")?;
    CHIMES.iter().find(|(n, _)| name == *n).map(|(_, b)| *b)
}
fn one() -> u32 {
    1
}
fn full() -> f32 {
    1.0
}
fn id() -> String {
    Uuid::new_v4().to_string()
}
type Extras = BTreeMap<String, serde_json::Value>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub path: String,
    #[serde(default = "one")]
    pub loop_count: u32,
    #[serde(default = "full")]
    pub volume: f32,
    #[serde(flatten)]
    pub extra: Extras,
}
impl Track {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            id: id(),
            path: path.into(),
            loop_count: 1,
            volume: 1.,
            extra: Extras::new(),
        }
    }
    pub fn title(&self) -> &str {
        self.path.rsplit(['/', '\\']).next().unwrap_or(&self.path)
    }
    pub fn is_video(&self) -> bool {
        self.path.rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp4" | "m4v" | "mov" | "avi" | "wmv" | "webm" | "mkv" | "mpeg" | "mpg"
            )
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub offset_minutes: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub time: String,
    pub active_days: Vec<u8>,
    #[serde(default)]
    pub notifications: Vec<Reminder>,
    pub enabled: bool,
    #[serde(default = "one")]
    pub loop_count: u32,
    pub media: Vec<Track>,
    #[serde(flatten)]
    pub extra: Extras,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            id: id(),
            name: None,
            time: "08:00:00".into(),
            active_days: (1..=7).collect(),
            notifications: Vec::new(),
            enabled: true,
            loop_count: 1,
            media: vec![],
            extra: Extras::new(),
        }
    }
}
impl Schedule {
    pub fn title(&self) -> &str {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .unwrap_or(&self.time)
    }
    pub fn duplicate(&self) -> Self {
        let mut s = self.clone();
        s.id = id();
        s.name = Some(format!("{} (2)", self.title()));
        s.enabled = false;
        for track in &mut s.media {
            track.id = id();
        }
        s
    }
    pub fn at(&self) -> Result<NaiveTime> {
        let t = NaiveTime::parse_from_str(&self.time, "%H:%M:%S")?;
        ensure!(
            t.format("%H:%M:%S").to_string() == self.time,
            "Use HH:MM:SS"
        );
        Ok(t)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.id.trim().is_empty(), "Missing schedule ID");
        self.at()?;
        ensure!(
            self.active_days.iter().all(|d| (1..=7).contains(d)),
            "Invalid weekday"
        );
        ensure!(
            !self.enabled || !self.active_days.is_empty(),
            "Choose at least one day"
        );
        ensure!(
            !self.enabled || !self.media.is_empty(),
            "Add a media file before enabling"
        );
        ensure!(
            self.notifications
                .iter()
                .all(|n| (1..=10080).contains(&n.offset_minutes)),
            "Invalid reminder"
        );
        for track in &self.media {
            ensure!(
                !track.path.trim().is_empty() && !track.path.contains('\0'),
                "Missing or invalid file path"
            );
            ensure!((0.0..=1.0).contains(&track.volume), "Volume must be 0–100%");
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub language: String,
    pub run_on_startup: bool,
    pub tts_audio_folder: String,
    pub last_selected_voice_id: String,
    pub last_selected_model_id: String,
    pub last_selected_language: String,
    #[serde(flatten)]
    pub extra: Extras,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "auto".into(),
            language: "id".into(),
            run_on_startup: false,
            tts_audio_folder: String::new(),
            last_selected_voice_id: String::new(),
            last_selected_model_id: "eleven_multilingual_v2".into(),
            last_selected_language: "id".into(),
            extra: Extras::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub settings: Settings,
    pub schedules: Vec<Schedule>,
    #[serde(default)]
    pub paused: bool,
    #[serde(flatten)]
    pub extra: Extras,
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        let mut ids = HashSet::new();
        for s in &self.schedules {
            ensure!(ids.insert(&s.id), "Duplicate schedule ID");
            s.validate()?;
        }
        Ok(())
    }
    pub fn save_schedule(&mut self, mut schedule: Schedule) -> Result<()> {
        schedule.active_days.sort_unstable();
        schedule.active_days.dedup();
        schedule.validate()?;
        if let Some(old) = self.schedules.iter_mut().find(|s| s.id == schedule.id) {
            *old = schedule;
        } else {
            self.schedules.push(schedule);
        }
        self.schedules.sort_by(|a, b| a.time.cmp(&b.time));
        Ok(())
    }
}
