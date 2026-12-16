use crate::{
    input::{self, TextInput},
    platform,
    player::{Command, Notice, Player},
    speech,
};
use anyhow::{Context as _, Result, ensure};
use gpui::{App, Context, Entity, FocusHandle, WindowHandle};
use siputar_desktop::{CHIMES, Config, Profile, Queue, Schedule, import_legacy, time_adjust};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Schedules,
    Edit,
    Speech,
    Settings,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tune {
    Stability,
    Similarity,
    Speed,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrackOp {
    Up,
    Down,
    Remove,
    More,
    Less,
    Louder,
    Softer,
    Preview,
    Replace,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Page(Page),
    New,
    Edit(usize),
    Duplicate(usize),
    Remove(usize),
    Enabled(usize),
    Play(usize),
    PauseClock,
    When(i64),
    Day(u8),
    Week,
    Daily,
    EnabledDraft,
    Repeat(i32),
    Forever,
    Reminder(i64),
    ClearReminders,
    Chime(usize),
    AddFiles,
    Track(usize, TrackOp),
    Preview,
    Save,
    Cancel,
    Pause,
    Restart,
    Next,
    Stop,
    Seek(i32),
    Dismiss,
    Retry,
    Theme(&'static str),
    Locale(&'static str),
    Startup,
    Import,
    Backup,
    OpenFolder,
    PickFolder,
    SetCredential,
    OldCredential,
    ForgetCredential,
    Refresh,
    Voice(i32),
    Language(&'static str),
    Model(&'static str),
    Tune(Tune, i32),
    Generate,
    RefreshLocal,
    PlayFile(usize),
    AddFile(usize),
    Remote,
    Retrieve(usize),
}

pub struct Desktop {
    pub model: Entity<Model>,
    pub main: Option<WindowHandle<Panel>>,
    pub mini: Option<WindowHandle<Panel>>,
    pub tray: tray_icon::TrayIcon,
}
impl gpui::Global for Desktop {}
pub struct Panel {
    pub model: Entity<Model>,
    pub mini: bool,
    pub focus: FocusHandle,
}
pub struct Model {
    pub profile: Profile,
    pub config: Config,
    pub player: Player,
    pub page: Page,
    pub draft: Schedule,
    pub name: Entity<TextInput>,
    pub time: Entity<TextInput>,
    pub now: Option<Queue>,
    pub paused: bool,
    pub progress: (u64, Option<u64>),
    pub feedback: Option<(String, bool)>,
    pub retry: Option<Schedule>,
    pub voices: Vec<speech::Voice>,
    pub quota: Option<speech::Usage>,
    pub phrase: Entity<TextInput>,
    pub recordings: Vec<PathBuf>,
    pub remote: Vec<speech::HistoryItem>,
    pub stability: i32,
    pub similarity: i32,
    pub speed: i32,
    pub busy: bool,
    pub speech_tx: async_channel::Sender<Result<speech::Response>>,
}
impl Model {
    pub fn new(
        profile: Profile,
        config: Config,
        player: Player,
        speech_tx: async_channel::Sender<Result<speech::Response>>,
        cx: &mut App,
    ) -> Self {
        let rec = speech::recordings(&speech::folder(&config.settings, &profile.root));
        Self {
            profile,
            config,
            player,
            page: Page::Schedules,
            draft: Schedule::default(),
            name: input::field("Nama jadwal / Schedule name", "", cx),
            time: input::field("HH:MM:SS", "08:00:00", cx),
            phrase: input::field("Teks pengumuman / Announcement text", "", cx),
            now: None,
            paused: false,
            progress: (0, None),
            feedback: None,
            retry: None,
            voices: Vec::new(),
            quota: None,
            recordings: rec,
            remote: vec![],
            stability: 50,
            similarity: 75,
            speed: 100,
            busy: false,
            speech_tx,
        }
    }
    pub fn id(&self) -> bool {
        self.config.settings.language != "en"
    }
    pub fn t(&self, id: &'static str, en: &'static str) -> &'static str {
        if self.id() { id } else { en }
    }
    pub fn voice(&self) -> Option<usize> {
        self.voices
            .iter()
            .position(|v| v.voice_id == self.config.settings.last_selected_voice_id)
    }
    pub fn feedback(&mut self, message: impl Into<String>, error: bool) {
        self.feedback = Some((message.into(), error));
    }
    pub fn on_notice(&mut self, status: Notice) {
        match status {
            Notice::Playing(q) => {
                platform::log(&self.profile.root, "playing", &q.schedule.id);
                self.retry = Some(q.schedule.clone());
                self.now = Some(q);
                self.paused = false;
                self.progress = (0, None);
            }
            Notice::Ended => {
                self.now = None;
                self.paused = false;
                self.progress = (0, None);
            }
            Notice::Position(elapsed, total) => self.progress = (elapsed, total),
            Notice::Paused(value) => self.paused = value,
            Notice::Error(e) => {
                platform::log(&self.profile.root, "failed", &e);
                self.feedback(e, true);
            }
            Notice::Reminder(title, minutes) => {
                self.feedback(format!("{} · {} min", title, minutes), false)
            }
            Notice::Decoded(_) => {}
        }
    }
    fn change(&mut self, edit: impl FnOnce(&mut Config) -> Result<()>) -> Result<()> {
        let mut next = self.config.clone();
        edit(&mut next)?;
        let startup = next.settings.run_on_startup != self.config.settings.run_on_startup;
        if startup {
            platform::startup(next.settings.run_on_startup)?;
        }
        if let Err(err) = self.profile.save(&next) {
            if startup {
                platform::startup(self.config.settings.run_on_startup)
                    .context("Restore Windows sign-in setting")?;
            }
            return Err(err);
        }
        self.config = next;
        self.player.sync(&self.config);
        Ok(())
    }
    fn edit(&mut self, plan: Schedule, cx: &mut App) {
        self.name = input::field(
            "Nama jadwal / Schedule name",
            plan.name.as_deref().unwrap_or_default(),
            cx,
        );
        self.time = input::field("HH:MM:SS", &plan.time, cx);
        self.draft = plan;
        self.page = Page::Edit;
    }
    fn edit_plan(&self, cx: &App) -> Schedule {
        let mut s = self.draft.clone();
        s.name = Some(self.name.read(cx).text().trim().to_owned());
        s.time = self.time.read(cx).text().trim().to_owned();
        if s.time.len() == 5 {
            s.time.push_str(":00");
        }
        s
    }
    fn play(&mut self, s: Schedule) -> Result<()> {
        ensure!(
            !s.media.is_empty(),
            "{}",
            self.t(
                "Pilih berkas audio atau video.",
                "Add an audio or video file."
            )
        );
        self.retry = Some(s.clone());
        self.player.send(Command::Play(s))
    }
    fn speak(&mut self, task: speech::Task) -> Result<()> {
        ensure!(!self.busy, "ElevenLabs request already running");
        let tx = self.speech_tx.clone();
        std::thread::Builder::new()
            .name("siputar-speech".into())
            .spawn(move || {
                let _ = tx.send_blocking(speech::run(task));
            })?;
        self.busy = true;
        Ok(())
    }
    pub fn reload_local(&mut self) {
        self.recordings =
            speech::recordings(&speech::folder(&self.config.settings, &self.profile.root));
    }
    pub fn response(&mut self, response: Result<speech::Response>) -> Result<()> {
        self.busy = false;
        match response? {
            speech::Response::Loaded(voices, usage) => {
                self.voices = voices;
                self.quota = usage;
                if self.voice().is_none() {
                    let id = self.voices.first().context("No voices")?.voice_id.clone();
                    self.change(|c| {
                        c.settings.last_selected_voice_id = id;
                        Ok(())
                    })?;
                }
                self.feedback(
                    self.t("Daftar suara diperbarui.", "Voices refreshed."),
                    false,
                );
            }
            speech::Response::Saved(path) => {
                self.reload_local();
                if !self.recordings.contains(&path) {
                    self.recordings.insert(0, path.clone());
                }
                self.feedback(
                    format!("{}: {}", self.t("Tersimpan", "Saved"), path.display()),
                    false,
                );
            }
            speech::Response::History(h) => self.remote = h,
        }
        Ok(())
    }
    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        if action != Action::Dismiss {
            self.feedback = None;
        }
        if let Err(e) = self.apply(action, cx) {
            self.feedback(format!("{e:#}"), true);
        }
        cx.notify();
    }
    fn apply(&mut self, action: Action, cx: &mut Context<Self>) -> Result<()> {
        use Action::*;
        let sched = |i: usize| {
            self.config
                .schedules
                .get(i)
                .cloned()
                .context("Schedule no longer available")
        };
        match action {
            Page(dest) => {
                if self.page == crate::desktop::Page::Edit
                    && dest != crate::desktop::Page::Edit
                    && !platform::confirm(
                        "SIPUTAR",
                        self.t(
                            "Buang perubahan yang belum disimpan?",
                            "Discard unsaved schedule changes?",
                        ),
                    )
                {
                    return Ok(());
                }
                self.page = dest;
                if self.page == crate::desktop::Page::Speech {
                    self.reload_local();
                }
            }
            New => self.edit(Schedule::default(), cx),
            Edit(i) => self.edit(sched(i)?, cx),
            Duplicate(i) => self.edit(sched(i)?.duplicate(), cx),
            Remove(i) => {
                let old = sched(i)?;
                if platform::confirm(
                    "SIPUTAR",
                    &format!("{} “{}”?", self.t("Hapus", "Delete"), old.title()),
                ) {
                    self.change(|c| {
                        c.schedules.remove(i);
                        Ok(())
                    })?;
                    self.feedback(self.t("Jadwal dihapus.", "Schedule removed."), false);
                }
            }
            Play(i) => self.play(sched(i)?)?,
            Enabled(i) => {
                let mut s = sched(i)?;
                s.enabled = !s.enabled;
                self.change(|c| c.save_schedule(s))?;
            }
            PauseClock => self.change(|c| {
                c.paused = !c.paused;
                Ok(())
            })?,
            When(seconds) => {
                let s = self.edit_plan(cx);
                s.at()?;
                let t = time_adjust(&s.time, seconds);
                self.time.update(cx, |field, cx| field.set(&t, cx));
            }
            Day(day) => {
                let days = &mut self.draft.active_days;
                if days.contains(&day) {
                    days.retain(|d| *d != day);
                } else {
                    days.push(day);
                    days.sort_unstable();
                }
            }
            Week => self.draft.active_days = (1..=5).collect(),
            Daily => self.draft.active_days = (1..=7).collect(),
            EnabledDraft => self.draft.enabled = !self.draft.enabled,
            Repeat(delta) => {
                self.draft.loop_count = self.draft.loop_count.saturating_add_signed(delta).max(1)
            }
            Forever => self.draft.loop_count = if self.draft.loop_count == 0 { 1 } else { 0 },
            Reminder(n) => {
                if self
                    .draft
                    .notifications
                    .iter()
                    .any(|v| v.offset_minutes == n)
                {
                    self.draft.notifications.retain(|v| v.offset_minutes != n);
                } else {
                    self.draft
                        .notifications
                        .push(siputar_desktop::Reminder { offset_minutes: n });
                }
            }
            ClearReminders => self.draft.notifications.clear(),
            Chime(n) => self.draft.media.push(siputar_desktop::Track::new(format!(
                "/media/{}",
                CHIMES[n].0
            ))),
            AddFiles => {
                if let Some(paths) = picker().pick_files() {
                    for path in paths {
                        self.draft.media.push(siputar_desktop::Track::new(
                            path.to_string_lossy().into_owned(),
                        ));
                    }
                }
            }
            Track(i, op) => {
                let media = &mut self.draft.media;
                let len = media.len();
                let t = media.get_mut(i).context("Invalid track")?;
                match op {
                    TrackOp::Up if i > 0 => media.swap(i, i - 1),
                    TrackOp::Down if i + 1 < len => media.swap(i, i + 1),
                    TrackOp::Up | TrackOp::Down => {}
                    TrackOp::Remove => {
                        media.remove(i);
                    }
                    TrackOp::More => t.loop_count = t.loop_count.saturating_add(1),
                    TrackOp::Less => t.loop_count = t.loop_count.saturating_sub(1).max(1),
                    TrackOp::Louder => t.volume = (t.volume + 0.05).min(1.0),
                    TrackOp::Softer => t.volume = (t.volume - 0.05).max(0.0),
                    TrackOp::Replace => {
                        if let Some(path) = picker().pick_file() {
                            t.path = path.to_string_lossy().into_owned();
                        }
                    }
                    TrackOp::Preview => {
                        let mut one = t.clone();
                        one.loop_count = 1;
                        self.play(Schedule {
                            media: vec![one],
                            name: Some("Preview".into()),
                            ..Default::default()
                        })?;
                    }
                }
            }
            Preview => self.play(self.edit_plan(cx))?,
            Save => {
                let schedule = self.edit_plan(cx);
                ensure!(
                    schedule.at().is_ok(),
                    "{}",
                    self.t(
                        "Gunakan format waktu 24 jam, misalnya 08:30:00.",
                        "Use a 24-hour time such as 08:30:00."
                    )
                );
                ensure!(
                    !schedule.enabled || !schedule.active_days.is_empty(),
                    "{}",
                    self.t("Pilih setidaknya satu hari.", "Select at least one day.")
                );
                ensure!(
                    !schedule.enabled || !schedule.media.is_empty(),
                    "{}",
                    self.t(
                        "Tambahkan media atau nonaktifkan jadwal.",
                        "Add media or disable this schedule."
                    )
                );
                self.change(|c| c.save_schedule(schedule))?;
                self.page = crate::desktop::Page::Schedules;
                self.feedback(self.t("Jadwal disimpan.", "Schedule saved."), false);
            }
            Cancel => self.page = crate::desktop::Page::Schedules,
            Restart => self.player.send(Command::Restart)?,
            Stop => self.player.send(Command::Stop)?,
            Pause => self.player.send(Command::Pause)?,
            Next => self.player.send(Command::Next)?,
            Seek(n) => self.player.send(Command::Seek(n))?,
            Dismiss => self.feedback = None,
            Retry => {
                if let Some(s) = self.retry.clone() {
                    self.play(s)?;
                }
            }
            Theme(t) => self.change(|c| {
                c.settings.theme = t.into();
                Ok(())
            })?,
            Locale(l) => self.change(|c| {
                c.settings.language = l.into();
                Ok(())
            })?,
            Startup => self.change(|c| {
                c.settings.run_on_startup = !c.settings.run_on_startup;
                Ok(())
            })?,
            Import => {
                let legacy = platform::legacy_path()?;
                let start = legacy
                    .parent()
                    .filter(|d| d.is_dir())
                    .unwrap_or(&self.profile.root);
                let Some(file) = rfd::FileDialog::new()
                    .set_directory(start)
                    .set_file_name("app-config.json")
                    .add_filter("SIPUTAR", &["json"])
                    .pick_file()
                else {
                    return Ok(());
                };
                let next = import_legacy(&file)?;
                let message=format!("{} {}. {}",next.schedules.len(),self.t("jadwal","schedules"),self.t(
                    "Ganti profil GPUI dan jeda penjadwal? Berkas asli tidak diubah. Tutup aplikasi lama sebelum mengaktifkan jadwal.",
                    "Replace the GPUI profile and pause scheduling? The original stays intact. Quit the old app before resuming."));
                if platform::confirm("SIPUTAR", &message) {
                    self.change(|c| {
                        *c = next;
                        Ok(())
                    })?;
                    self.player.send(Command::Stop)?;
                    self.page = crate::desktop::Page::Schedules;
                    self.feedback(
                        self.t(
                            "Data disalin. Tutup aplikasi lama lalu tekan Lanjutkan.",
                            "Data copied. Quit the old app, then resume scheduling.",
                        ),
                        false,
                    );
                }
            }
            Backup => {
                if let Some(dest) = rfd::FileDialog::new()
                    .set_file_name("SIPUTAR-backup.json")
                    .add_filter("SIPUTAR", &["json"])
                    .save_file()
                {
                    use std::io::Write;
                    let bytes =
                        serde_json::to_vec_pretty(&serde_json::json!({"config":self.config}))?;
                    let mut file = std::fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(&dest)
                        .context("Choose a new backup filename")?;
                    file.write_all(&bytes)?;
                    file.sync_all()?;
                    self.feedback(self.t("Cadangan tersimpan.", "Backup saved."), false);
                }
            }
            OpenFolder => {
                let path = speech::folder(&self.config.settings, &self.profile.root);
                ensure!(path.is_absolute(), "Choose a folder");
                std::fs::create_dir_all(&path)?;
                std::process::Command::new(
                    std::env::var_os("SystemRoot")
                        .map(PathBuf::from)
                        .context("Missing system root")?
                        .join("explorer.exe"),
                )
                .arg(path)
                .spawn()?;
            }
            PickFolder => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.change(|c| {
                        c.settings.tts_audio_folder = path.to_string_lossy().into_owned();
                        Ok(())
                    })?;
                    self.reload_local();
                }
            }
            SetCredential => {
                if speech::ask_key()? {
                    self.feedback(
                        self.t(
                            "Kunci disimpan di Windows.",
                            "Saved in Windows Credential Manager.",
                        ),
                        false,
                    );
                }
            }
            OldCredential => {
                if platform::confirm(
                    "SIPUTAR",
                    self.t(
                        "Salin kunci ElevenLabs dari SIPUTAR lama ke profil ini?",
                        "Copy the old SIPUTAR ElevenLabs key to this profile?",
                    ),
                ) {
                    speech::copy_old()?;
                    self.feedback(self.t("Kunci disalin.", "Key copied."), false);
                }
            }
            ForgetCredential => {
                if platform::confirm(
                    "SIPUTAR",
                    self.t(
                        "Hapus kunci profil ini saja?",
                        "Remove the API key from this profile only?",
                    ),
                ) {
                    speech::clear_key()?;
                    self.voices.clear();
                    self.remote.clear();
                    self.quota = None;
                }
            }
            Refresh => self.speak(speech::Task::Voices)?,
            Remote => self.speak(speech::Task::FetchHistory)?,
            Retrieve(i) => {
                let item = self
                    .remote
                    .get(i)
                    .context("Select a history item")?
                    .history_item_id
                    .clone();
                self.speak(speech::Task::Retrieve {
                    item,
                    folder: speech::folder(&self.config.settings, &self.profile.root),
                })?;
            }
            Voice(delta) => {
                ensure!(!self.voices.is_empty(), "Load voices first");
                let i = (self.voice().unwrap_or(0) as i32 + delta)
                    .rem_euclid(self.voices.len() as i32) as usize;
                let id = self.voices[i].voice_id.clone();
                self.change(|c| {
                    c.settings.last_selected_voice_id = id;
                    Ok(())
                })?;
            }
            Model(m) => self.change(|c| {
                c.settings.last_selected_model_id = m.into();
                Ok(())
            })?,
            Language(l) => self.change(|c| {
                c.settings.last_selected_language = l.into();
                Ok(())
            })?,
            Tune(option, delta) => match option {
                crate::desktop::Tune::Stability => {
                    self.stability = (self.stability + delta).clamp(0, 100)
                }
                crate::desktop::Tune::Similarity => {
                    self.similarity = (self.similarity + delta).clamp(0, 100)
                }
                crate::desktop::Tune::Speed => self.speed = (self.speed + delta).clamp(70, 120),
            },
            Generate => {
                let text = self.phrase.read(cx).text();
                ensure!(
                    !text.trim().is_empty() && text.chars().count() <= 5000,
                    "{}",
                    self.t("Masukkan 1–5000 karakter.", "Enter 1–5000 characters.")
                );
                let s = &self.config.settings;
                ensure!(
                    self.voice().is_some(),
                    "{}",
                    self.t("Muat daftar suara dahulu.", "Load voices first.")
                );
                let msg = format!(
                    "{} {} {}",
                    self.t("Kirim", "Send"),
                    text.chars().count(),
                    self.t(
                        "karakter ke ElevenLabs dan gunakan kredit akun?",
                        "characters to ElevenLabs and use account credits?"
                    )
                );
                if platform::confirm("SIPUTAR", &msg) {
                    self.speak(speech::Task::Generate {
                        text,
                        voice: s.last_selected_voice_id.clone(),
                        model: model(&s.last_selected_model_id).into(),
                        language: language(&s.last_selected_language).into(),
                        folder: speech::folder(s, &self.profile.root),
                        stability: self.stability as f64 / 100.,
                        similarity: self.similarity as f64 / 100.,
                        speed: self.speed as f64 / 100.,
                    })?;
                }
            }
            RefreshLocal => self.reload_local(),
            PlayFile(i) | AddFile(i) => {
                let path = self.recordings.get(i).context("Select a recording")?;
                let mut s = Schedule {
                    media: vec![siputar_desktop::Track::new(
                        path.to_string_lossy().into_owned(),
                    )],
                    ..Default::default()
                };
                s.name = Some(s.media[0].title().into());
                if matches!(action, PlayFile(_)) {
                    self.play(s)?;
                } else {
                    self.edit(s, cx);
                }
            }
        }
        Ok(())
    }
}
pub fn model(name: &str) -> &str {
    match name {
        "eleven_flash_v2_5" | "eleven_turbo_v2_5" => name,
        _ => "eleven_multilingual_v2",
    }
}
pub fn language(lang: &str) -> &str {
    if lang == "en" { "en" } else { "id" }
}
fn picker() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(
        "Audio / Video",
        &[
            "mp3", "wav", "flac", "ogg", "mp4", "m4v", "mov", "avi", "wmv", "mpg", "mpeg",
        ],
    )
}
