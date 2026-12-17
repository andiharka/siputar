use crate::desktop::{
    Action as A, Model, Page, Panel, ScheduleTimeEditor, TrackOp, Tune, language, model,
};
use crate::speech;
use chrono::Local;
use gpui::{
    App, Context, Div, FontWeight, KeyBinding, Stateful, Window, WindowAppearance, div, prelude::*,
    px, relative, rgb, svg,
};

use gpui_kit::component::{
    form::{Form, field, v_form},
    time_field::TimeField,
};
pub struct Assets;
impl gpui::AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok((path == "icons/tabler-clock.svg")
            .then(|| std::borrow::Cow::Borrowed(&include_bytes!("../assets/tabler-clock.svg")[..])))
    }
    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        Ok(if path == "icons" {
            vec!["icons/tabler-clock.svg".into()]
        } else {
            vec![]
        })
    }
}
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
    // Initialize the Kit's native component state and TimeField key context
    // without swapping out SIPUTAR's root, menus, or overlays.
    gpui_kit::component::theme::init(cx);
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-n", NewSchedule, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-s", SaveSchedule, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-.", StopPlayback, None),
        KeyBinding::new("ctrl-n", NewSchedule, None),
        KeyBinding::new("ctrl-s", SaveSchedule, None),
        KeyBinding::new("escape", ReturnToList, None),
        KeyBinding::new("ctrl-.", StopPlayback, None),
    ]);
    // Prioritize the TimeField segment bindings over the global Tab fallback.
    gpui_kit::base::init(cx);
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
    focus: u32,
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
                focus: 0xb6d7ff,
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
                focus: 0x264b81,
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
    schedule_time: Option<&'a ScheduleTimeEditor>,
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
    fn badge(&self, label: impl Into<String>, highlighted: bool) -> Div {
        div()
            .flex_none()
            .rounded_md()
            .px_2()
            .py_1()
            .bg(rgb(self.ink.surface))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if highlighted {
                self.ink.accent
            } else {
                self.ink.muted
            }))
            .child(label.into())
    }
    fn button(&self, label: impl Into<String>, action: A, primary: bool) -> Stateful<Div> {
        self.control(label, action, primary, true)
    }
    fn control(
        &self,
        label: impl Into<String>,
        action: A,
        primary: bool,
        available: bool,
    ) -> Stateful<Div> {
        let label = label.into();
        let background = if primary { 0x087565 } else { self.ink.surface };
        let hover = if primary { 0x005b50 } else { self.ink.hover };
        let danger = matches!(
            action,
            A::Remove(_) | A::Track(_, TrackOp::Remove) | A::ForgetCredential | A::Stop
        );
        let ink = if !available {
            self.ink.muted
        } else if primary {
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
        let focus = if primary { 0xffffff } else { self.ink.focus };
        let mut control = div()
            .id(format!("{action:?}"))
            .flex_none()
            .whitespace_nowrap()
            .rounded_md()
            .px_2()
            .py_1()
            .border_2()
            .border_color(rgb(if available {
                background
            } else {
                self.ink.border
            }))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(ink))
            .bg(rgb(if available { background } else { self.ink.card }))
            .child(label);
        if available {
            control = control
                .role(gpui::Role::Button)
                .aria_label(aria)
                .tab_index(0)
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(hover)))
                .focus_visible(move |s| s.border_color(rgb(focus)))
                .on_click(
                    self.cx
                        .listener(move |p, _, _, cx| p.model.update(cx, |m, cx| m.act(action, cx))),
                );
        } else {
            control = control.role(gpui::Role::Label).aria_label(format!(
                "{} · {}",
                aria,
                self.t("Tidak tersedia", "Unavailable")
            ));
        }
        control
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
            self.t("Jadwal dijeda", "Scheduling paused")
        } else {
            self.t("Jadwal berjalan", "Scheduling on")
        };
        r = r.child(
            line()
                .child(self.badge(status, !m.config.paused))
                .child(self.button(
                    if m.config.paused {
                        self.t("Lanjutkan jadwal", "Resume schedules")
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
        let modifier = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        };
        let mut root = stack().p_5().child(
            line()
                .justify_between()
                .child(
                    stack()
                        .gap_1()
                        .child(self.title(self.t("Jadwal pemutaran", "Playback schedules")))
                        .child(self.note(self.t(
                            "Pengumuman berulang menurut waktu setempat.",
                            "Recurring announcements in local time.",
                        ))),
                )
                .when(!cfg.schedules.is_empty(), |r| {
                    r.child(
                        self.button(self.t("Buat jadwal", "New schedule"), A::New, true)
                            .aria_keyshortcuts(if cfg!(target_os = "macos") {
                                "Meta+N"
                            } else {
                                "Control+N"
                            }),
                    )
                }),
        );
        if cfg.schedules.is_empty() {
            root = root.child(self.card()
                .child(self.title(self.t("Belum ada jadwal", "No schedules yet")))
                .child(self.note(self.t(
                    "Pilih waktu, hari, dan media untuk pengumuman pertama, atau impor jadwal SIPUTAR lama.",
                    "Choose the time, days, and media for your first announcement, or import an existing SIPUTAR schedule.")))
                .child(line()
                    .child(self.button(self.t("Buat jadwal", "New schedule"), A::New, true))
                    .child(self.button(self.t("Impor jadwal lama", "Import existing schedules"), A::Import, false))));
        } else {
            let active = cfg.schedules.iter().filter(|s| s.enabled).count();
            let next = if cfg.paused {
                self.t("Jadwal sedang dijeda", "Scheduling is paused")
                    .to_owned()
            } else if let Some((_, s)) = first {
                s.title().to_owned()
            } else {
                self.t("Tidak ada jadwal aktif", "No enabled schedules")
                    .to_owned()
            };
            let when = if cfg.paused {
                Some(
                    self.t(
                        "Lanjutkan jadwal untuk menjalankan pengumuman otomatis.",
                        "Resume scheduling to run automatic announcements.",
                    )
                    .to_owned(),
                )
            } else {
                first.map(|(date, _)| {
                    format!(
                        "{} · {} {}",
                        date.format("%d/%m"),
                        date.format("%H:%M:%S"),
                        self.t("waktu setempat", "local time")
                    )
                })
            };
            root = root.child(
                self.card()
                    .gap_2()
                    .child(
                        line()
                            .justify_between()
                            .child(self.note(self.t("Pemutaran berikutnya", "Up next")))
                            .child(self.badge(
                                format!(
                                    "{active}/{} {}",
                                    cfg.schedules.len(),
                                    self.t("aktif", "enabled")
                                ),
                                false,
                            )),
                    )
                    .child(self.title(next).line_clamp(2))
                    .when_some(when, |r, text| r.child(self.note(text))),
            );
        }
        for (i, s) in cfg.schedules.iter().enumerate() {
            let days = if s.active_days.is_empty() {
                self.t("Belum memilih hari", "No days selected").to_owned()
            } else if s.active_days.len() == 7 {
                self.t("Setiap hari", "Every day").to_owned()
            } else {
                s.active_days
                    .iter()
                    .filter_map(|n| self.days().get(n.saturating_sub(1) as usize).copied())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let playlist = if s.media.is_empty() {
                self.t("Tidak ada media", "No media").to_owned()
            } else {
                let names = s
                    .media
                    .iter()
                    .take(2)
                    .map(|v| v.title())
                    .collect::<Vec<_>>()
                    .join(" · ");
                if s.media.len() > 2 {
                    format!("{names}  +{}", s.media.len() - 2)
                } else {
                    names
                }
            };
            let playing = self.m.now.as_ref().is_some_and(|q| q.schedule.id == s.id);
            let status = if s.enabled {
                self.t("Aktif", "Enabled")
            } else {
                self.t("Nonaktif", "Disabled")
            };
            root = root.child(
                self.card()
                    .when(playing, |r| r.border_color(rgb(self.ink.accent)))
                    .child(
                        line()
                            .items_start()
                            .child(
                                flex()
                                    .child(self.title(s.title().to_owned()).line_clamp(2))
                                    .child(self.note(days)),
                            )
                            .child(self.badge(s.time.clone(), false))
                            .child(self.badge(status, s.enabled))
                            .when(playing, |r| {
                                r.child(self.badge(
                                    if self.m.paused {
                                        self.t("Pemutaran dijeda", "Playback paused")
                                    } else {
                                        self.t("Sedang diputar", "Now playing")
                                    },
                                    !self.m.paused,
                                ))
                            }),
                    )
                    .child(self.note(playlist).line_clamp(2))
                    .child(
                        line()
                            .child(self.button(self.t("Ubah", "Edit"), A::Edit(i), false))
                            .child(self.control(
                                self.t("Putar sekarang", "Play now"),
                                A::Play(i),
                                false,
                                !s.media.is_empty(),
                            ))
                            .child(self.control(
                                if s.enabled {
                                    self.t("Nonaktifkan", "Disable")
                                } else {
                                    self.t("Aktifkan", "Enable")
                                },
                                A::Enabled(i),
                                false,
                                s.enabled || (!s.media.is_empty() && !s.active_days.is_empty()),
                            ))
                            .child(self.button(
                                self.t("Salin", "Duplicate"),
                                A::Duplicate(i),
                                false,
                            ))
                            .child(self.button(self.t("Hapus", "Delete"), A::Remove(i), false)),
                    ),
            );
        }
        root.child(self.note(format!(
            "{modifier}N: {}   ·   {modifier}.: {}   ·   {}",
            self.t("buat jadwal", "new schedule"),
            self.t("hentikan pemutaran", "stop playback"),
            if cfg!(target_os = "macos") {
                self.t(
                    "Tutup jendela untuk tetap berjalan di bar menu.",
                    "Closing this window leaves SIPUTAR running in the menu bar.",
                )
            } else {
                self.t(
                    "Tutup jendela untuk tetap berjalan di tray sistem.",
                    "Closing this window leaves SIPUTAR running in the system tray.",
                )
            }
        )))
    }
    fn timing_form(&self) -> Form {
        let mut time = stack().gap_1();
        let mut label = self.t("Waktu setempat (24 jam)", "Local time (24-hour)");
        if let Some(editor) = self.schedule_time {
            if editor.shows_seconds {
                label = self.t("Waktu setempat (dengan detik)", "Local time (with seconds)");
            }
            time = time
                .child(
                    line()
                        .id("schedule-time-control")
                        .role(gpui::Role::Group)
                        .aria_label(label)
                        .child(
                            svg()
                                .path("icons/tabler-clock.svg")
                                .size(px(17.))
                                .flex_none()
                                .text_color(rgb(self.ink.muted)),
                        )
                        .child(TimeField::new(&editor.field).w(px(if editor.shows_seconds {
                            136.
                        } else {
                            102.
                        }))),
                )
                .child(self.note(self.t(
                    "Ketik angka, atau gunakan tombol panah.",
                    "Type digits or use the arrow keys.",
                )));
        } else {
            time = time.child(self.note(&self.m.draft.time));
        }
        v_form()
            .columns(2)
            .child(
                field()
                    .label(self.t("Nama jadwal (opsional)", "Schedule name (optional)"))
                    .child(self.m.name.clone()),
            )
            .child(field().label(label).child(time))
    }
    fn editor(&self) -> Div {
        let d = &self.m.draft;
        let mut days = line();
        let day_names = if self.m.id() {
            [
                "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
            ]
        } else {
            [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ]
        };
        for (i, name) in self.days().iter().enumerate() {
            let n = i as u8 + 1;
            let selected = d.active_days.contains(&n);
            days = days.child(
                self.button(*name, A::Day(n), selected)
                    .aria_label(day_names[i])
                    .aria_toggled(if selected {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    }),
            );
        }
        days = days
            .child(self.button(self.t("Sen–Jum", "Weekdays"), A::Week, false))
            .child(self.button(self.t("Semua", "All days"), A::Daily, false));
        let mut reminders = line();
        for n in [1, 5, 10, 15, 30] {
            let selected = d.notifications.iter().any(|x| x.offset_minutes == n);
            reminders = reminders.child(
                self.button(
                    format!("{n} {}", self.t("mnt", "min")),
                    A::Reminder(n),
                    selected,
                )
                .aria_toggled(if selected {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                }),
            );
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
                    .child(
                        stack()
                            .gap_1()
                            .child(self.title(
                                if self.m.config.schedules.iter().any(|s| s.id == d.id) {
                                    self.t("Ubah jadwal", "Edit schedule")
                                } else {
                                    self.t("Buat jadwal", "New schedule")
                                },
                            ))
                            .child(self.note(self.t(
                                "Atur waktu pemutaran dan pilih media yang akan diputar.",
                                "Set when the announcement runs and which media it plays.",
                            ))),
                    )
                    .child(
                        line()
                            .child(self.badge(
                                if d.enabled {
                                    self.t("Aktif", "Enabled")
                                } else {
                                    self.t("Nonaktif", "Disabled")
                                },
                                d.enabled,
                            ))
                            .child(self.button(
                                if d.enabled {
                                    self.t("Nonaktifkan", "Disable")
                                } else {
                                    self.t("Aktifkan", "Enable")
                                },
                                A::EnabledDraft,
                                false,
                            )),
                    ),
            )
            .child(
                self.card()
                    .child(
                        self.title(self.t("1. Waktu dan pengulangan", "1. Timing and recurrence")),
                    )
                    .child(self.timing_form())
                    .child(
                        stack()
                            .gap_1()
                            .child(self.note(self.t("Hari pemutaran", "Days to play")))
                            .child(days),
                    )
                    .child(
                        stack()
                            .gap_1()
                            .child(self.note(self.t(
                                "Ingatkan sebelum pemutaran (opsional)",
                                "Remind before playback (optional)",
                            )))
                            .child(reminders),
                    )
                    .when(d.enabled && d.active_days.is_empty(), |r| {
                        r.child(
                            self.note(self.t(
                                "Pilih minimal satu hari untuk jadwal aktif.",
                                "Choose at least one day for an enabled schedule.",
                            ))
                            .text_color(rgb(self.ink.alarm)),
                        )
                    }),
            );
        let count = if d.loop_count == 0 {
            "∞".into()
        } else {
            d.loop_count.to_string()
        };
        root = root.child(
            line()
                .justify_between()
                .child(self.title(self.t("2. Daftar putar", "2. Playlist")))
                .child(
                    line()
                        .child(self.note(self.t("Putar daftar", "Playlist passes")))
                        .child(
                            self.control("−1", A::Repeat(-1), false, d.loop_count > 1)
                                .aria_label(
                                    self.t("Kurangi pengulangan daftar", "Fewer playlist passes"),
                                ),
                        )
                        .child(self.badge(count, false))
                        .child(
                            self.control("+1", A::Repeat(1), false, d.loop_count > 0)
                                .aria_label(
                                    self.t("Tambah pengulangan daftar", "More playlist passes"),
                                ),
                        )
                        .child(self.button(
                            self.t("Terus-menerus", "Repeat forever"),
                            A::Forever,
                            d.loop_count == 0,
                        )),
                ),
        );
        let mut chimes = line();
        for (i, (name, _)) in CHIMES.iter().enumerate() {
            chimes = chimes.child(self.button(name.trim_end_matches(".mp3"), A::Chime(i), false));
        }
        root = root.child(self.card()
            .child(if d.media.is_empty() {
                self.title(self.t("Daftar putar masih kosong", "Your playlist is empty"))
            } else {
                self.title(self.t("Tambahkan media", "Add media"))
            })
            .child(self.note(if d.media.is_empty() {
                self.t(
                    "Pilih berkas audio atau video, atau tambahkan bunyi bawaan. Jadwal aktif memerlukan setidaknya satu media.",
                    "Choose audio or video files, or add a built-in chime. An enabled schedule needs at least one track."
                )
            } else {
                self.t("Media akan diputar sesuai urutan di bawah.", "Media plays in the order shown below.")
            }))
            .child(line().child(self.button(
                self.t("Pilih berkas…", "Choose files…"), A::AddFiles, false)))
            .child(stack().gap_1()
                .child(self.note(self.t("Bunyi bawaan", "Built-in chimes")))
                .child(chimes)));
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
                                    .child(
                                        self.note(if t.path.starts_with("/media/") {
                                            self.t("Bunyi bawaan", "Built-in chime").to_owned()
                                        } else {
                                            t.path.clone()
                                        })
                                        .line_clamp(2),
                                    ),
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
                            .child(self.note(self.t("Volume", "Volume")))
                            .child(
                                self.control("−5%", act(TrackOp::Softer), false, t.volume > 0.)
                                    .aria_label(format!(
                                        "{} · {}",
                                        self.t("Kurangi volume", "Lower volume"),
                                        t.title()
                                    )),
                            )
                            .child(
                                self.badge(format!("{}%", (t.volume * 100.).round() as u32), false),
                            )
                            .child(
                                self.control("+5%", act(TrackOp::Louder), false, t.volume < 1.)
                                    .aria_label(format!(
                                        "{} · {}",
                                        self.t("Tambah volume", "Raise volume"),
                                        t.title()
                                    )),
                            )
                            .child(self.note(self.t("Pengulangan", "Repeats")))
                            .child(
                                self.control("−1", act(TrackOp::Less), false, t.loop_count > 1)
                                    .aria_label(format!(
                                        "{} · {}",
                                        self.t("Kurangi pengulangan", "Fewer repeats"),
                                        t.title()
                                    )),
                            )
                            .child(self.badge(format!("{}×", t.loop_count.max(1)), false))
                            .child(self.button("+1", act(TrackOp::More), false).aria_label(
                                format!(
                                    "{} · {}",
                                    self.t("Tambah pengulangan", "More repeats"),
                                    t.title()
                                ),
                            ))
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
    #[cfg(target_os = "macos")]
    fn startup_card(&self) -> Div {
        self.card().child(self.title(self.t("Versi uji Mac","Mac test build")))
            .child(self.note(self.t(
            "Profil ini terpisah. Tutup jendela agar jadwal tetap berjalan di bar menu. Tekan ⌘Q untuk keluar. Buka SIPUTAR secara manual setelah masuk.",
            "This build uses a separate profile. Close the window to keep schedules active in the menu bar. Press ⌘Q to quit. Open SIPUTAR manually after signing in."
            )))
    }
    #[cfg(windows)]
    fn startup_card(&self) -> Div {
        let s = &self.m.config.settings;
        self.card()
            .child(self.title(self.t("Saat masuk Windows", "Windows sign-in")))
            .child(self.note(self.t(
                "Nonaktifkan penjadwal di aplikasi lama agar tidak memutar dua kali.",
                "Disable the old app’s scheduler first so each announcement plays once.",
            )))
            .child(line().child(self.button(
                if s.run_on_startup {
                    self.t("Mulai di tray: ya", "Start in tray: on")
                } else {
                    self.t("Mulai di tray: tidak", "Start in tray: off")
                },
                A::Startup,
                s.run_on_startup,
            )))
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
            .child(self.startup_card())
            .child(self.card().child(self.title(self.t("Profil dan cadangan","Profile and backups")))
                .child(self.note(self.m.profile.root.display().to_string()))
                .child(self.note(self.t("Impor menyalin jadwal dan pengaturan, bukan berkas media atau kunci API. Data lama tetap utuh.",
                    "Import copies schedules and settings, not media files or credentials. The old profile remains untouched.")))
                .child(line().child(self.button(self.t("Impor JSON","Import JSON"),A::Import,false))
                    .child(self.button(self.t("Cadangkan JSON","Export backup"),A::Backup,false))))
            .child(self.card().child(self.title("ElevenLabs"))
                .child(self.note(if cfg!(target_os="macos"){self.t("Kunci disimpan di Rantai Kunci Mac.","Keys stay in macOS Keychain.")}else{self.t("Kunci disimpan di Windows Credential Manager.","Keys stay in Windows Credential Manager.")}))
                .child(line().child(self.button(self.t("Atur kunci","Set API key"),A::SetCredential,false))
                    .child(self.button(self.t("Salin kunci lama","Copy old key"),A::OldCredential,false))
                    .child(self.button(self.t("Hapus kunci","Remove key"),A::ForgetCredential,false)))
                .child(self.note(speech::folder(s,&self.m.profile.root).display().to_string()))
                .child(line().child(self.button(self.t("Pilih folder","Choose folder"),A::PickFolder,false)).child(self.button(self.t("Buka folder","Open folder"),A::OpenFolder,false))))
            .child(self.note(format!("SIPUTAR Native   ·   {}   ·   {}",env!("CARGO_PKG_VERSION"), if cfg!(target_os="macos") { "macOS · Apple Silicon" } else { "Windows x64" })))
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
                .child(self.badge(
                    if self.m.paused {
                        self.t("Dijeda", "Paused")
                    } else {
                        self.t("Memutar", "Playing")
                    },
                    !self.m.paused,
                ))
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
                .child(
                    self.button("−5 s", A::Seek(-5), false)
                        .aria_label(self.t("Mundur lima detik", "Back five seconds")),
                )
                .child(self.button(
                    if self.m.paused {
                        self.t("Lanjut", "Resume")
                    } else {
                        self.t("Jeda", "Pause")
                    },
                    A::Pause,
                    true,
                ))
                .child(
                    self.button("+5 s", A::Seek(5), false)
                        .aria_label(self.t("Maju lima detik", "Forward five seconds")),
                )
                .child(self.button(self.t("Ulang", "Restart"), A::Restart, false))
                .child(self.button(self.t("Lewati", "Skip"), A::Next, false))
                .child(
                    self.button(self.t("Hentikan", "Stop"), A::Stop, false)
                        .aria_keyshortcuts(if cfg!(target_os = "macos") {
                            "Meta+."
                        } else {
                            "Control+."
                        }),
                ),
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
            list = list.child(self.note(if cfg!(target_os = "macos") {
                self.t(
                    "Buka jadwal dari bar menu.",
                    "Open your schedules from the menu bar.",
                )
            } else {
                self.t(
                    "Gunakan menu tray untuk membuka jadwal.",
                    "Open your schedules from the tray menu.",
                )
            }));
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
            schedule_time: self.schedule_time.as_ref(),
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
                            .child(ui.control(
                                ui.t("Pratinjau daftar putar", "Preview playlist"),
                                A::Preview,
                                false,
                                !m.draft.media.is_empty(),
                            ))
                            .child(
                                ui.button(ui.t("Simpan jadwal", "Save schedule"), A::Save, true)
                                    .aria_keyshortcuts(if cfg!(target_os = "macos") {
                                        "Meta+S"
                                    } else {
                                        "Control+S"
                                    }),
                            ),
                    ),
            );
        }
        if m.now.is_some() {
            base = base.child(ui.transport(false));
        }
        base
    }
}
