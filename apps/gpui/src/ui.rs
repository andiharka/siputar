use crate::desktop::{Action as A, Model, Page, Panel, TrackOp, Tune, language, model};
use crate::speech;
use chrono::Local;
use gpui::{
    App, Context, Div, FontWeight, KeyBinding, Stateful, Window, WindowAppearance, div, prelude::*,
    px, relative, rgb,
};
use siputar_desktop::{CHIMES, next_occurrence};
gpui::actions!(
    siputar,
    [
        FocusNext,
        FocusPrevious,
        NewSchedule,
        SaveSchedule,
        ReturnToList,
        StopPlayback
    ]
);
pub fn bindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        KeyBinding::new("ctrl-n", NewSchedule, None),
        KeyBinding::new("ctrl-s", SaveSchedule, None),
        KeyBinding::new("escape", ReturnToList, None),
        KeyBinding::new("ctrl-.", StopPlayback, None),
    ]);
}
struct Ink {
    bg: u32,
    card: u32,
    fg: u32,
    muted: u32,
    border: u32,
    surface: u32,
    hover: u32,
    accent: u32,
    alarm: u32,
}
impl Ink {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x101923,
                card: 0x192532,
                fg: 0xf0f6fb,
                muted: 0xb2c4d4,
                border: 0x35475b,
                surface: 0x283a4c,
                hover: 0x3e5368,
                accent: 0x76dfc8,
                alarm: 0xffb4ad,
            }
        } else {
            Self {
                bg: 0xf2f5f8,
                card: 0xffffff,
                fg: 0x122538,
                muted: 0x506277,
                border: 0xd7e0e8,
                surface: 0xe9eff4,
                hover: 0xd6e4ec,
                accent: 0x006653,
                alarm: 0xa02b2e,
            }
        }
    }
}
fn line() -> Div {
    div().flex().items_center().gap_2().flex_wrap()
}
fn stack() -> Div {
    div().flex().flex_col().gap_3().min_w(px(0.))
}
fn flex() -> Div {
    div().flex_1().min_w(px(0.))
}
fn stamp(ms: u64) -> String {
    let sec = ms / 1000;
    format!("{:02}:{:02}", sec / 60, sec % 60)
}
struct Ui<'a, 'b> {
    m: &'a Model,
    cx: &'a Context<'b, Panel>,
    ink: Ink,
}
impl Ui<'_, '_> {
    fn t(&self, id: &'static str, en: &'static str) -> &'static str {
        self.m.t(id, en)
    }
    fn days(&self) -> [&'static str; 7] {
        if self.m.id() {
            ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"]
        } else {
            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        }
    }
    fn card(&self) -> Div {
        stack()
            .p_4()
            .rounded_lg()
            .bg(rgb(self.ink.card))
            .border_1()
            .border_color(rgb(self.ink.border))
            .flex_shrink_0()
    }
    fn note(&self, s: impl Into<String>) -> Div {
        div()
            .text_sm()
            .text_color(rgb(self.ink.muted))
            .child(s.into())
    }
    fn title(&self, s: impl Into<String>) -> Div {
        div()
            .text_lg()
            .font_weight(FontWeight::SEMIBOLD)
            .child(s.into())
    }
    fn button(&self, label: impl Into<String>, action: A, primary: bool) -> Stateful<Div> {
        let label = label.into();
        let background = if primary { 0x087565 } else { self.ink.surface };
        let hover = if primary { 0x005b50 } else { self.ink.hover };
        let danger = matches!(
            action,
            A::Remove(_) | A::Track(_, TrackOp::Remove) | A::ForgetCredential | A::Stop
        );
        let ink = if primary {
            0xffffff
        } else if danger {
            self.ink.alarm
        } else {
            self.ink.fg
        };
        let aria = match action {
            A::Track(i, _) => format!("{} · {}", label, self.m.draft.media[i].title()),
            A::Edit(i) | A::Duplicate(i) | A::Remove(i) | A::Enabled(i) | A::Play(i) => {
                format!("{} · {}", label, self.m.config.schedules[i].title())
            }
            _ => label.clone(),
        };
        div()
            .id(format!("{action:?}"))
            .role(gpui::Role::Button)
            .aria_label(aria)
            .tab_index(0)
            .cursor_pointer()
            .flex_none()
            .whitespace_nowrap()
            .rounded_md()
            .px_2()
            .py_1()
            .border_2()
            .border_color(rgb(background))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(ink))
            .bg(rgb(background))
            .hover(move |s| s.bg(rgb(hover)))
            .focus_visible(|s| s.border_color(rgb(0xf59e0b)))
            .child(label)
            .on_click(
                self.cx
                    .listener(move |p, _, _, cx| p.model.update(cx, |m, cx| m.act(action, cx))),
            )
    }
    fn header(&self) -> Div {
        let m = self.m;
        let mut r = line()
            .justify_between()
            .p_3()
            .bg(rgb(self.ink.card))
            .border_b_1()
            .border_color(rgb(self.ink.border))
            .flex_none()
            .child(
                line()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(self.ink.accent))
                            .child("SIPUTAR"),
                    )
                    .child(self.button(
                        self.t("Jadwal", "Schedules"),
                        A::Page(Page::Schedules),
                        matches!(m.page, Page::Schedules | Page::Edit),
                    ))
                    .child(self.button(
                        self.t("Suara", "Speech"),
                        A::Page(Page::Speech),
                        m.page == Page::Speech,
                    ))
                    .child(self.button(
                        self.t("Pengaturan", "Settings"),
                        A::Page(Page::Settings),
                        m.page == Page::Settings,
                    )),
            );
        let status = if m.config.paused {
            self.t("Dijeda", "Paused")
        } else {
            self.t("Aktif", "Active")
        };
        r = r.child(
            line()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(if m.config.paused {
                            self.ink.alarm
                        } else {
                            self.ink.accent
                        }))
                        .child(status),
                )
                .child(self.button(
                    if m.config.paused {
                        self.t("Lanjutkan", "Resume schedules")
                    } else {
                        self.t("Jeda jadwal", "Pause schedules")
                    },
                    A::PauseClock,
                    false,
                )),
        );
        r
    }
    fn feedback(&self) -> Div {
        let mut r = div().flex_none();
        if let Some((message, failed)) = &self.m.feedback {
            r = r.child(
                line()
                    .px_3()
                    .py_2()
                    .bg(rgb(self.ink.card))
                    .child(
                        flex()
                            .text_sm()
                            .line_clamp(3)
                            .text_color(rgb(if *failed {
                                self.ink.alarm
                            } else {
                                self.ink.accent
                            }))
                            .child(message.clone()),
                    )
                    .when(
                        *failed && self.m.retry.is_some() && self.m.now.is_none(),
                        |r| r.child(self.button(self.t("Ulangi", "Retry"), A::Retry, false)),
                    )
                    .child(self.button(self.t("Tutup", "Dismiss"), A::Dismiss, false)),
            );
        }
        r
    }
    fn scheduled(&self) -> Div {
        let cfg = &self.m.config;
        let now = Local::now();
        let first = cfg
            .schedules
            .iter()
            .filter_map(|s| next_occurrence(&now, s).map(|date| (date, s)))
            .min_by_key(|(d, _)| *d);
        let next = if cfg.paused {
            self.t("Jadwal sedang dijeda", "Scheduling paused")
                .to_string()
        } else if let Some((date, s)) = first {
            format!(
                "{}   {}   ·   {}",
                date.format("%d/%m"),
                date.format("%H:%M:%S"),
                s.title()
            )
        } else {
            self.t("Belum ada jadwal aktif", "No active schedules")
                .into()
        };
        let active = cfg.schedules.iter().filter(|s| s.enabled).count();
        let mut root = stack()
            .p_5()
            .child(
                line()
                    .justify_between()
                    .child(self.title(self.t("Jadwal pemutaran", "Playback schedules")))
                    .child(self.button(self.t("+ Buat jadwal", "+ New schedule"), A::New, true)),
            )
            .child(
                line()
                    .p_4()
                    .bg(rgb(0x15344a))
                    .rounded_lg()
                    .text_color(rgb(0xf1f7fa))
                    .child(
                        flex()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x89e1ce))
                                    .child(self.t("BERIKUTNYA", "UP NEXT")),
                            )
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(next),
                            ),
                    )
                    .child(div().text_sm().child(format!(
                        "{active}/{} {}",
                        cfg.schedules.len(),
                        self.t("aktif", "enabled")
                    ))),
            );
        if cfg.schedules.is_empty() {
            root=root.child(self.card().child(self.title(self.t("Mulai dengan satu pengumuman","Start with one announcement")))
                .child(self.note(self.t("Pilih waktu, hari, dan bunyi bawaan atau media lokal. Untuk jadwal lama, impor salinan profil SIPUTAR.",
                "Choose the time and days, then a built-in chime or local file. Already using SIPUTAR? Import a copy of your profile.")))
                .child(line().child(self.button(self.t("Impor jadwal lama","Import existing schedules"),A::Import,false))));
        }
        for (i, s) in cfg.schedules.iter().enumerate() {
            let days = if s.active_days.len() == 7 {
                self.t("Setiap hari", "Every day").to_string()
            } else {
                s.active_days
                    .iter()
                    .filter_map(|n| self.days().get(n.saturating_sub(1) as usize).copied())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let repeats = if s.loop_count == 0 {
                "∞".to_owned()
            } else {
                s.loop_count.to_string()
            };
            let detail = format!(
                "{}   ·   {} {}   ·   ×{}",
                days,
                s.media.len(),
                self.t("berkas", "files"),
                repeats
            );
            let active = self.m.now.as_ref().is_some_and(|q| q.schedule.id == s.id);
            let mut card = self
                .card()
                .when(active, |d| d.border_color(rgb(self.ink.accent)))
                .child(
                    line()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(s.time.clone()),
                        )
                        .child(
                            flex()
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(s.title().to_owned()),
                                )
                                .child(self.note(detail)),
                        )
                        .child(self.button(
                            if s.enabled {
                                self.t("Aktif", "Enabled")
                            } else {
                                self.t("Nonaktif", "Disabled")
                            },
                            A::Enabled(i),
                            s.enabled,
                        )),
                );
            card = card.child(
                line()
                    .child(
                        flex()
                            .truncate()
                            .text_sm()
                            .text_color(rgb(self.ink.muted))
                            .child(
                                s.media
                                    .iter()
                                    .take(5)
                                    .map(|v| v.title())
                                    .collect::<Vec<_>>()
                                    .join("  ›  "),
                            ),
                    )
                    .when(!s.media.is_empty(), |r| {
                        r.child(self.button(self.t("Putar", "Play"), A::Play(i), false))
                    })
                    .child(self.button(self.t("Ubah", "Edit"), A::Edit(i), false))
                    .child(self.button(self.t("Salin", "Duplicate"), A::Duplicate(i), false))
                    .child(self.button(self.t("Hapus", "Delete"), A::Remove(i), false)),
            );
            root = root.child(card);
        }
        root.child(self.note(self.t("Ctrl+N: buat jadwal    ·    Ctrl+S: simpan    ·    Ctrl+.: hentikan    ·    Tutup jendela untuk tetap berjalan di tray.",
            "Ctrl+N: new    ·    Ctrl+S: save    ·    Ctrl+.: stop    ·    Closing this window leaves SIPUTAR in the tray.")))
    }
    fn editor(&self) -> Div {
        let d = &self.m.draft;
        let mut days = line();
        for (i, name) in self.days().iter().enumerate() {
            let n = i as u8 + 1;
            days = days.child(
                self.button(*name, A::Day(n), d.active_days.contains(&n))
                    .aria_selected(d.active_days.contains(&n)),
            );
        }
        days = days
            .child(self.button(self.t("Sen–Jum", "Weekdays"), A::Week, false))
            .child(self.button(self.t("Semua", "All days"), A::Daily, false));
        let mut reminders = line().child(self.note(self.t("Ingatkan sebelum", "Remind before")));
        for n in [1, 5, 10, 15, 30] {
            reminders = reminders.child(self.button(
                format!("{n} min"),
                A::Reminder(n),
                d.notifications.iter().any(|x| x.offset_minutes == n),
            ));
        }
        if !d.notifications.is_empty() {
            reminders = reminders.child(self.button(
                self.t("Kosongkan", "Clear"),
                A::ClearReminders,
                false,
            ));
        }
        let mut root = stack()
            .p_5()
            .child(
                line()
                    .justify_between()
                    .child(self.title(self.t("Rincian jadwal", "Schedule details")))
                    .child(self.button(
                        if d.enabled {
                            self.t("Aktif", "Enabled")
                        } else {
                            self.t("Nonaktif", "Disabled")
                        },
                        A::EnabledDraft,
                        d.enabled,
                    )),
            )
            .child(
                self.card()
                    .child(
                        line()
                            .child(
                                flex()
                                    .child(self.note(self.t("Nama", "Name")))
                                    .child(self.m.name.clone()),
                            )
                            .child(
                                div()
                                    .w(px(144.))
                                    .child(self.note(self.t("Waktu lokal", "Local time")))
                                    .child(self.m.time.clone()),
                            )
                            .child(self.button("− 1 min", A::When(-60), false))
                            .child(self.button("+ 1 min", A::When(60), false)),
                    )
                    .child(days)
                    .child(reminders),
            );
        let count = if d.loop_count == 0 {
            "∞".into()
        } else {
            d.loop_count.to_string()
        };
        root = root.child(
            line()
                .justify_between()
                .child(self.title(self.t("Daftar putar", "Playlist")))
                .child(
                    line()
                        .child(self.note(self.t("Putar daftar", "Playlist passes")))
                        .child(self.button("−1", A::Repeat(-1), false))
                        .child(count)
                        .child(self.button("+1", A::Repeat(1), false))
                        .child(self.button(
                            self.t("Terus-menerus", "Repeat forever"),
                            A::Forever,
                            d.loop_count == 0,
                        )),
                ),
        );
        let mut chimes = line().child(self.button(
            self.t("+ Pilih berkas", "+ Choose files"),
            A::AddFiles,
            true,
        ));
        for (i, (name, _)) in CHIMES.iter().enumerate() {
            chimes = chimes.child(self.button(name.trim_end_matches(".mp3"), A::Chime(i), false));
        }
        root = root.child(
            self.card()
                .child(self.note(self.t(
                    "Tambahkan media atau bunyi bawaan",
                    "Add local media or a built-in chime",
                )))
                .child(chimes),
        );
        if d.media.is_empty() {
            root = root.child(self.note(self.t(
                "Tambahkan satu berkas untuk mengaktifkan jadwal.",
                "Add a track to enable this schedule.",
            )));
        }
        for (i, t) in d.media.iter().enumerate() {
            let act = |op| A::Track(i, op);
            root = root.child(
                self.card()
                    .child(
                        line()
                            .child(
                                flex()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(format!("{:02}    {}", i + 1, t.title())),
                                    )
                                    .child(self.note(t.path.clone()).truncate()),
                            )
                            .child(self.button(
                                self.t("Dengar", "Preview"),
                                act(TrackOp::Preview),
                                false,
                            ))
                            .child(self.button(
                                self.t("Ganti", "Replace"),
                                act(TrackOp::Replace),
                                false,
                            ))
                            .child(self.button(
                                self.t("Hapus", "Remove"),
                                act(TrackOp::Remove),
                                false,
                            )),
                    )
                    .child(
                        line()
                            .child(self.button("−5%", act(TrackOp::Softer), false))
                            .child(format!("{}%", (t.volume * 100.).round() as u32))
                            .child(self.button("+5%", act(TrackOp::Louder), false))
                            .child(self.note(self.t("Ulang", "Repeat")))
                            .child(self.button("−1", act(TrackOp::Less), false))
                            .child(format!("{}×", t.loop_count.max(1)))
                            .child(self.button("+1", act(TrackOp::More), false))
                            .when(i > 0, |r| {
                                r.child(self.button(
                                    self.t("Naik", "Move up"),
                                    act(TrackOp::Up),
                                    false,
                                ))
                            })
                            .when(i + 1 < d.media.len(), |r| {
                                r.child(self.button(
                                    self.t("Turun", "Move down"),
                                    act(TrackOp::Down),
                                    false,
                                ))
                            }),
                    ),
            );
        }
        root
    }
    fn settings(&self) -> Div {
        let s = &self.m.config.settings;
        let theme = self.t("Tampilan", "Appearance");
        stack().p_5().child(self.title(self.t("Pengaturan","Settings")))
            .child(self.card().child(self.note(theme))
                .child(line().child(self.button(self.t("Sistem","System"),A::Theme("auto"),s.theme=="auto"))
                    .child(self.button(self.t("Terang","Light"),A::Theme("light"),s.theme=="light"))
                    .child(self.button(self.t("Gelap","Dark"),A::Theme("dark"),s.theme=="dark")))
                .child(self.note(self.t("Bahasa","Language")))
                .child(line().child(self.button("Bahasa Indonesia",A::Locale("id"),self.m.id()))
                    .child(self.button("English",A::Locale("en"),!self.m.id()))))
            .child(self.card().child(self.title(self.t("Saat masuk Windows","Windows sign-in")))
                .child(self.note(self.t("Nonaktifkan penjadwal di aplikasi lama agar tidak memutar dua kali.",
                    "Disable the old app’s scheduler first so each announcement plays once.")))
                .child(line().child(self.button(if s.run_on_startup{self.t("Mulai di tray: ya","Start in tray: on")}else{self.t("Mulai di tray: tidak","Start in tray: off")},A::Startup,s.run_on_startup))))
            .child(self.card().child(self.title(self.t("Profil dan cadangan","Profile and backups")))
                .child(self.note(self.m.profile.root.display().to_string()))
                .child(self.note(self.t("Impor menyalin jadwal dan pengaturan, bukan berkas media atau kunci API. Data lama tetap utuh.",
                    "Import copies schedules and settings, not media files or credentials. The old profile remains untouched.")))
                .child(line().child(self.button(self.t("Impor JSON","Import JSON"),A::Import,false))
                    .child(self.button(self.t("Cadangkan JSON","Export backup"),A::Backup,false))))
            .child(self.card().child(self.title("ElevenLabs"))
                .child(self.note(self.t("Kunci disimpan di Windows Credential Manager.","Keys stay in Windows Credential Manager.")))
                .child(line().child(self.button(self.t("Atur kunci","Set API key"),A::SetCredential,false))
                    .child(self.button(self.t("Salin kunci lama","Copy old key"),A::OldCredential,false))
                    .child(self.button(self.t("Hapus kunci","Remove key"),A::ForgetCredential,false)))
                .child(self.note(speech::folder(s,&self.m.profile.root).display().to_string()))
                .child(line().child(self.button(self.t("Pilih folder","Choose folder"),A::PickFolder,false)).child(self.button(self.t("Buka folder","Open folder"),A::OpenFolder,false))))
            .child(self.note(format!("SIPUTAR Native   ·   {}   ·   Windows x64",env!("CARGO_PKG_VERSION"))))
    }
    fn speech(&self) -> Div {
        let m = self.m;
        let s = &m.config.settings;
        let mut root = stack()
            .p_5()
            .child(self.title(self.t("Buat pengumuman", "Create an announcement")));
        let mut panel = self
            .card()
            .child(self.note(self.t(
                "Atur kunci ElevenLabs di Pengaturan. Teks hanya dikirim setelah konfirmasi.",
                "Set your ElevenLabs key in Settings. Text is sent only after you confirm.",
            )))
            .child(m.phrase.clone());
        let mut voices = line();
        if m.busy {
            voices = voices.child(self.note(self.t("Memproses…", "Working…")));
        } else {
            voices =
                voices.child(self.button(self.t("Muat suara", "Load voices"), A::Refresh, false));
            if let Some(i) = m.voice() {
                voices = voices
                    .child(self.button(self.t("Sebelumnya", "Previous"), A::Voice(-1), false))
                    .child(format!(
                        "{}  ·  {}/{}",
                        m.voices[i].name,
                        i + 1,
                        m.voices.len()
                    ))
                    .child(self.button(self.t("Berikutnya", "Next"), A::Voice(1), false));
            }
        }
        if let Some(ref q) = m.quota {
            voices = voices.child(self.note(format!(
                "{} / {} {}",
                q.character_count,
                q.character_limit,
                self.t("karakter", "characters")
            )));
        }
        panel = panel.child(voices);
        let mut controls = line();
        for (name, key) in [
            ("Multilingual v2", "eleven_multilingual_v2"),
            ("Turbo v2.5", "eleven_turbo_v2_5"),
            ("Flash v2.5", "eleven_flash_v2_5"),
        ] {
            controls = controls.child(self.button(
                name,
                A::Model(key),
                model(&s.last_selected_model_id) == key,
            ));
        }
        for key in ["id", "en"] {
            controls = controls.child(self.button(
                key.to_uppercase(),
                A::Language(key),
                language(&s.last_selected_language) == key,
            ));
        }
        panel = panel.child(controls);
        let mut tuning = line();
        for (name, key, v) in [
            (
                self.t("Stabilitas", "Stability"),
                Tune::Stability,
                m.stability,
            ),
            (
                self.t("Kemiripan", "Similarity"),
                Tune::Similarity,
                m.similarity,
            ),
            (self.t("Kecepatan", "Speed"), Tune::Speed, m.speed),
        ] {
            tuning = tuning.child(
                line()
                    .child(self.note(name))
                    .child(
                        self.button("−", A::Tune(key, -5), false)
                            .aria_label(format!("{name} −5%")),
                    )
                    .child(format!("{v}%"))
                    .child(
                        self.button("+", A::Tune(key, 5), false)
                            .aria_label(format!("{name} +5%")),
                    ),
            );
        }
        panel = panel.child(tuning);
        if !m.busy {
            panel = panel.child(
                line()
                    .when(m.voice().is_some(), |r| {
                        r.child(self.button(
                            self.t("Buat audio", "Generate audio"),
                            A::Generate,
                            true,
                        ))
                    })
                    .child(self.button(
                        self.t("Riwayat ElevenLabs", "ElevenLabs history"),
                        A::Remote,
                        false,
                    )),
            );
        }
        root = root.child(panel).child(
            line()
                .justify_between()
                .child(self.title(self.t("Rekaman lokal", "Local recordings")))
                .child(
                    line()
                        .child(self.button(self.t("Segarkan", "Refresh"), A::RefreshLocal, false))
                        .child(self.button(
                            self.t("Buka folder", "Open folder"),
                            A::OpenFolder,
                            false,
                        )),
                ),
        );
        if m.recordings.is_empty() {
            root = root.child(self.note(self.t(
                "Belum ada MP3 di folder rekaman.",
                "No MP3 files in your recordings folder yet.",
            )));
        }
        for (i, path) in m.recordings.iter().take(100).enumerate() {
            root = root.child(
                line()
                    .p_2()
                    .rounded_md()
                    .bg(rgb(self.ink.card))
                    .child(
                        flex().truncate().child(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                        ),
                    )
                    .child(self.button(self.t("Putar", "Play"), A::PlayFile(i), false))
                    .child(self.button(self.t("+ Jadwalkan", "+ Schedule"), A::AddFile(i), false)),
            );
        }
        if !m.remote.is_empty() {
            root = root.child(self.title(self.t("Riwayat ElevenLabs", "ElevenLabs history")));
        }
        for (i, item) in m.remote.iter().enumerate() {
            root = root.child(
                line()
                    .p_2()
                    .rounded_md()
                    .bg(rgb(self.ink.card))
                    .child(
                        flex()
                            .truncate()
                            .child(format!("{}   ·   {}", item.voice_name, item.text)),
                    )
                    .when(!m.busy, |r| {
                        r.child(self.button(self.t("Unduh", "Download"), A::Retrieve(i), false))
                    }),
            );
        }
        root
    }
    fn transport(&self, mini: bool) -> Div {
        let mut panel = stack()
            .bg(rgb(self.ink.card))
            .p_3()
            .flex_none()
            .border_t_1()
            .border_color(rgb(self.ink.border));
        let Some(q) = self.m.now.as_ref() else {
            return panel.child(self.note(self.t("Tidak ada pemutaran", "Nothing playing")));
        };
        let (ms, total) = self.m.progress;
        let time = format!(
            "{}  /  {}",
            stamp(ms),
            total.map(stamp).unwrap_or_else(|| "--:--".into())
        );
        let reps = if q.schedule.loop_count == 0 {
            "∞".into()
        } else {
            q.schedule.loop_count.to_string()
        };
        let detail = format!(
            "{}   ·   {}/{}   ·   {}×   ·   {}/{}",
            q.schedule.title(),
            q.index + 1,
            q.schedule.media.len(),
            q.iteration,
            q.pass,
            reps
        );
        panel = panel.child(
            line()
                .child(
                    flex()
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(q.track().title().to_owned()),
                        )
                        .child(self.note(detail).truncate()),
                )
                .child(self.note(time)),
        );
        if let Some(total) = total.filter(|v| *v > 0) {
            panel = panel.child(
                div()
                    .w_full()
                    .h(px(5.))
                    .rounded_full()
                    .bg(rgb(self.ink.surface))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(rgb(self.ink.accent))
                            .w(relative((ms as f32 / total as f32).min(1.))),
                    ),
            );
        }
        panel = panel.child(
            line()
                .child(self.button("−5 s", A::Seek(-5), false))
                .child(self.button(
                    if self.m.paused {
                        self.t("Lanjut", "Resume")
                    } else {
                        self.t("Jeda", "Pause")
                    },
                    A::Pause,
                    true,
                ))
                .child(self.button("+5 s", A::Seek(5), false))
                .child(self.button(self.t("Ulang", "Restart"), A::Restart, false))
                .child(self.button(self.t("Lewati", "Skip"), A::Next, false))
                .child(self.button(self.t("Stop", "Stop"), A::Stop, false)),
        );
        if mini {
            panel = panel.child(self.note(self.t("Daftar putar", "Playlist")));
        }
        panel
    }
    fn mini(&self) -> Div {
        let mut list = stack().p_3();
        if let Some(q) = &self.m.now {
            for (i, item) in q.schedule.media.iter().enumerate() {
                list = list.child(
                    div()
                        .rounded_md()
                        .p_2()
                        .truncate()
                        .when(i == q.index, |s| {
                            s.bg(rgb(self.ink.surface)).text_color(rgb(self.ink.accent))
                        })
                        .child(format!(
                            "{} {:02}   {}   ×{}",
                            if i == q.index { "▶" } else { " " },
                            i + 1,
                            item.title(),
                            item.loop_count.max(1)
                        )),
                );
            }
        } else {
            list = list.child(self.note(self.t(
                "Gunakan menu tray untuk membuka jadwal.",
                "Open your schedules from the tray menu.",
            )));
        }
        stack()
            .flex_1()
            .min_h(px(0.))
            .child(self.transport(true))
            .child(
                div()
                    .id("queue")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(list),
            )
    }
}
impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = self.model.read(cx);
        let dark = match m.config.settings.theme.as_str() {
            "light" => false,
            "dark" => true,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        let ui = Ui {
            m,
            cx,
            ink: Ink::new(dark),
        };
        let mut base = div()
            .id("main-panel")
            .track_focus(&self.focus)
            .tab_group()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(ui.ink.bg))
            .text_color(rgb(ui.ink.fg))
            .text_size(px(15.))
            .on_action(cx.listener(|_, _: &FocusNext, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|p, _: &NewSchedule, _, cx| {
                if !p.mini && p.model.read(cx).page != Page::Edit {
                    p.model.update(cx, |m, cx| m.act(A::New, cx));
                }
            }))
            .on_action(cx.listener(|p, _: &SaveSchedule, _, cx| {
                if !p.mini && p.model.read(cx).page == Page::Edit {
                    p.model.update(cx, |m, cx| m.act(A::Save, cx));
                }
            }))
            .on_action(cx.listener(|p, _: &ReturnToList, _, cx| {
                if !p.mini && p.model.read(cx).page == Page::Edit {
                    p.model
                        .update(cx, |m, cx| m.act(A::Page(Page::Schedules), cx));
                }
            }))
            .on_action(cx.listener(|p, _: &StopPlayback, _, cx| {
                p.model.update(cx, |m, cx| m.act(A::Stop, cx))
            }));
        if self.mini {
            return base.child(ui.feedback()).child(ui.mini());
        }
        let content = match m.page {
            Page::Schedules => ui.scheduled(),
            Page::Edit => ui.editor(),
            Page::Speech => ui.speech(),
            Page::Settings => ui.settings(),
        };
        base = base.child(ui.header()).child(ui.feedback()).child(
            div()
                .id(format!("body-{:?}", m.page))
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(content),
        );
        if m.page == Page::Edit {
            base = base.child(
                line()
                    .flex_none()
                    .justify_between()
                    .p_3()
                    .bg(rgb(ui.ink.card))
                    .border_t_1()
                    .border_color(rgb(ui.ink.border))
                    .child(ui.button(ui.t("Batal", "Cancel"), A::Cancel, false))
                    .child(
                        line()
                            .when(!m.draft.media.is_empty(), |r| {
                                r.child(ui.button(
                                    ui.t("Pratinjau", "Preview playlist"),
                                    A::Preview,
                                    false,
                                ))
                            })
                            .child(ui.button(
                                ui.t("Simpan jadwal", "Save schedule"),
                                A::Save,
                                true,
                            )),
                    ),
            );
        }
        if m.now.is_some() {
            base = base.child(ui.transport(false));
        }
        base
    }
}
