use crate::desktop::{
    Action as A, Model, Page, Panel, ScheduleTimeEditor, TrackOp, Tune, language, model,
};
use crate::schedule_workspace::{ScheduleState, schedule_state, selected_index, use_split_view};
use crate::speech;
use chrono::Local;
use gpui::{
    App, Context, Div, FontWeight, KeyBinding, Stateful, Window, WindowAppearance, div, prelude::*,
    px, relative, rgb, svg,
};

use gpui_kit::component::{
    Disableable, Icon, Selectable, Sizable, Theme, ThemeMode,
    button::{Button, ButtonVariants},
    form::{Form, field, v_form},
    time_field::TimeField,
};
const TABLER_ASSETS: &[(&str, &[u8])] = &[
    (
        "icons/tabler-clock.svg",
        include_bytes!("../assets/tabler-clock.svg"),
    ),
    (
        "icons/tabler-calendar-event.svg",
        include_bytes!("../assets/tabler-calendar-event.svg"),
    ),
    (
        "icons/tabler-wave-sine.svg",
        include_bytes!("../assets/tabler-wave-sine.svg"),
    ),
    (
        "icons/tabler-settings.svg",
        include_bytes!("../assets/tabler-settings.svg"),
    ),
    (
        "icons/tabler-plus.svg",
        include_bytes!("../assets/tabler-plus.svg"),
    ),
    (
        "icons/tabler-folder-open.svg",
        include_bytes!("../assets/tabler-folder-open.svg"),
    ),
    (
        "icons/tabler-player-play.svg",
        include_bytes!("../assets/tabler-player-play.svg"),
    ),
    (
        "icons/tabler-player-pause.svg",
        include_bytes!("../assets/tabler-player-pause.svg"),
    ),
    (
        "icons/tabler-player-stop.svg",
        include_bytes!("../assets/tabler-player-stop.svg"),
    ),
    (
        "icons/tabler-player-skip-forward.svg",
        include_bytes!("../assets/tabler-player-skip-forward.svg"),
    ),
    (
        "icons/tabler-rotate-clockwise.svg",
        include_bytes!("../assets/tabler-rotate-clockwise.svg"),
    ),
    (
        "icons/tabler-rewind-backward-5.svg",
        include_bytes!("../assets/tabler-rewind-backward-5.svg"),
    ),
    (
        "icons/tabler-rewind-forward-5.svg",
        include_bytes!("../assets/tabler-rewind-forward-5.svg"),
    ),
];
pub struct Assets;
impl gpui::AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok(TABLER_ASSETS
            .iter()
            .find(|(name, _)| path == *name)
            .map(|(_, bytes)| std::borrow::Cow::Borrowed(*bytes)))
    }
    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        Ok(TABLER_ASSETS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| (*name).into())
            .collect())
    }
}
fn tabler(path: &'static str) -> Icon {
    Icon::default().path(path)
}
use siputar_desktop::{CHIMES, Schedule, next_occurrence};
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
const PRIMARY: u32 = 0x295f49;
const PRIMARY_HOVER: u32 = 0x214d3a;
const PRIMARY_ACTIVE: u32 = 0x193c2e;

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
                bg: 0x191b1c,
                card: 0x202324,
                fg: 0xf0f1ef,
                muted: 0xb8bfbb,
                border: 0x3d4541,
                surface: 0x2a312e,
                hover: 0x38413d,
                accent: 0x90d6b5,
                alarm: 0xffb4ad,
                focus: 0xaecfff,
            }
        } else {
            Self {
                bg: 0xf6f7f3,
                card: 0xffffff,
                fg: 0x191d1a,
                muted: 0x505b55,
                border: 0xd3dbd5,
                surface: 0xebf0ea,
                hover: 0xdfe8e1,
                accent: 0x24624c,
                alarm: 0xa02b2e,
                focus: 0x294b86,
            }
        }
    }
}
// Project the app palette onto Kit tokens; controls retain Kit interaction,
// accessibility, focus, hover, disabled and pressed behavior in both themes.
pub(crate) fn sync_kit_theme(dark: bool, cx: &mut App) {
    let theme = Theme::global(cx);
    let mode_changed = theme.is_dark() != dark;
    if !mode_changed && theme.button_primary == rgb(PRIMARY).into() {
        return;
    }
    if mode_changed {
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
    }
    let ink = Ink::new(dark);
    Theme::update(cx, |theme| {
        let c = &mut theme.colors;
        c.background = rgb(ink.card).into();
        c.foreground = rgb(ink.fg).into();
        c.border = rgb(ink.border).into();
        c.input = rgb(ink.border).into();
        c.ring = rgb(ink.focus).into();
        c.caret = rgb(ink.accent).into();
        c.accent = rgb(ink.hover).into();
        c.accent_foreground = rgb(ink.fg).into();
        c.muted_foreground = rgb(ink.muted).into();
        c.primary = rgb(PRIMARY).into();
        c.primary_hover = rgb(PRIMARY_HOVER).into();
        c.primary_active = rgb(PRIMARY_ACTIVE).into();
        c.primary_foreground = rgb(0xffffff).into();
        c.button_primary = c.primary;
        c.button_primary_foreground = c.primary_foreground;
        c.button_primary_hover = c.primary_hover;
        c.button_primary_active = c.primary_active;
        c.button = rgb(ink.card).into();
        c.button_foreground = rgb(ink.fg).into();
        c.button_hover = rgb(ink.surface).into();
        c.button_active = rgb(ink.hover).into();
        c.secondary = rgb(ink.surface).into();
        c.secondary_foreground = rgb(ink.fg).into();
        c.secondary_hover = rgb(ink.hover).into();
        c.secondary_active = rgb(ink.hover).into();
        c.button_danger = rgb(if dark { 0x452b34 } else { 0xf7e3e4 }).into();
        c.button_danger_foreground = rgb(ink.alarm).into();
        c.button_danger_hover = rgb(if dark { 0x59363c } else { 0xf1cdd0 }).into();
        c.button_danger_active = c.button_danger_hover;
    });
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
fn scroll(id: impl Into<gpui::ElementId>, content: Div) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .overflow_y_scroll()
        .child(content)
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
    fn section(&self) -> Div {
        stack()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(rgb(self.ink.border))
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
        let background = if primary { PRIMARY } else { self.ink.surface };
        let hover = if primary {
            PRIMARY_HOVER
        } else {
            self.ink.hover
        };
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
    fn body_title(&self, text: impl Into<String>) -> Div {
        div()
            .text_size(px(24.))
            .line_height(relative(1.18))
            .font_weight(FontWeight::SEMIBOLD)
            .line_clamp(2)
            .child(text.into())
    }
    fn mono(&self, text: impl Into<String>) -> Div {
        div()
            .font_family(Theme::global(self.cx).mono_font_family.clone())
            .text_size(px(13.))
            .whitespace_nowrap()
            .child(text.into())
    }
    fn rule(&self) -> Div {
        div()
            .w_full()
            .h(px(1.))
            .flex_none()
            .bg(rgb(self.ink.border))
    }
    fn workspace_nav(&self, name: &'static str, icon: &'static str, dest: Page) -> Stateful<Div> {
        let selected =
            dest == self.m.page || (dest == Page::Schedules && self.m.page == Page::Edit);
        let focus = self.ink.focus;
        let hover = self.ink.surface;
        div()
            .id(format!("workspace-{dest:?}"))
            .role(gpui::Role::Button)
            .aria_label(name)
            .aria_selected(selected)
            .tab_index(0)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .h(px(40.))
            .px_3()
            .border_b_2()
            .border_color(rgb(if selected {
                self.ink.accent
            } else {
                self.ink.card
            }))
            .text_sm()
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(rgb(if selected {
                self.ink.fg
            } else {
                self.ink.muted
            }))
            .hover(move |style| style.bg(rgb(hover)))
            .focus_visible(move |style| style.border_color(rgb(focus)))
            .child(
                svg()
                    .path(icon)
                    .size(px(16.))
                    .flex_none()
                    .text_color(rgb(if selected {
                        self.ink.fg
                    } else {
                        self.ink.muted
                    })),
            )
            .child(name)
            .on_click(
                self.cx.listener(move |p, _, _, cx| {
                    p.model.update(cx, |m, cx| m.act(A::Page(dest), cx))
                }),
            )
    }
    fn header(&self) -> Div {
        let paused = self.m.config.paused;
        line()
            .justify_between()
            .px_3()
            .gap_3()
            .bg(rgb(self.ink.card))
            .border_b_1()
            .border_color(rgb(self.ink.border))
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(self.workspace_nav(
                        self.t("Jadwal", "Schedules"),
                        "icons/tabler-calendar-event.svg",
                        Page::Schedules,
                    ))
                    .child(self.workspace_nav(
                        self.t("Suara", "Speech"),
                        "icons/tabler-wave-sine.svg",
                        Page::Speech,
                    ))
                    .child(self.workspace_nav(
                        self.t("Pengaturan", "Settings"),
                        "icons/tabler-settings.svg",
                        Page::Settings,
                    )),
            )
            .child(
                line()
                    .when(paused, |r| {
                        r.child(self.note(self.t("Jadwal dijeda", "Scheduling paused")))
                    })
                    .child(
                        self.command(
                            "clock-switch",
                            if paused {
                                self.t("Lanjutkan jadwal", "Resume schedules")
                            } else {
                                self.t("Jeda jadwal", "Pause schedules")
                            },
                            A::PauseClock,
                            true,
                        )
                        .icon(tabler("icons/tabler-clock.svg"))
                        .ghost(),
                    ),
            )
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
                            .child(if *failed {
                                format!(
                                    "{}: {message}",
                                    self.t("Perlu perhatian", "Attention needed")
                                )
                            } else {
                                message.clone()
                            }),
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
    fn command(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<gpui::SharedString>,
        action: A,
        available: bool,
    ) -> Button {
        Button::new(id)
            .small()
            .label(label)
            .disabled(!available)
            .tab_stop(available)
            .on_click(
                self.cx
                    .listener(move |p, _, _, cx| p.model.update(cx, |m, cx| m.act(action, cx))),
            )
    }

    fn state(&self, schedule: &Schedule) -> (&'static str, bool) {
        let playing = self.m.now.as_ref().filter(|q| q.schedule.id == schedule.id);
        match schedule_state(
            schedule.enabled,
            self.m.config.paused,
            playing.map(|_| self.m.paused),
        ) {
            ScheduleState::Playing => (self.t("Sedang diputar", "Playing"), true),
            ScheduleState::PlaybackPaused => (self.t("Pemutaran dijeda", "Playback paused"), true),
            ScheduleState::SchedulingPaused => {
                (self.t("Jadwal dijeda", "Scheduling paused"), false)
            }
            ScheduleState::Disabled => (self.t("Nonaktif", "Disabled"), false),
            ScheduleState::Ready => (self.t("Aktif", "Enabled"), false),
        }
    }

    fn days_text(&self, schedule: &Schedule) -> String {
        if schedule.active_days.is_empty() {
            self.t("Belum memilih hari", "No days selected").to_owned()
        } else if schedule.active_days.len() == 7 {
            self.t("Setiap hari", "Every day").to_owned()
        } else {
            schedule
                .active_days
                .iter()
                .filter_map(|day| self.days().get(day.saturating_sub(1) as usize).copied())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }

    fn schedule_status(&self, schedule: &Schedule) -> Div {
        let (status, live) = self.state(schedule);
        self.note(status)
            .when(live, |label| label.text_color(rgb(self.ink.accent)))
    }
    fn schedules_sidebar(&self, current: Option<usize>) -> Div {
        let editing = self.m.page == Page::Edit;
        let schedules = &self.m.config.schedules;
        let mut items = stack().gap_0().pb_2();
        for (i, schedule) in schedules.iter().enumerate() {
            let selected = Some(i) == current;
            let id = schedule.id.clone();
            let (status, live) = self.state(schedule);
            let background = if selected {
                self.ink.surface
            } else {
                self.ink.card
            };
            let edge = self.ink.accent;
            let focus = self.ink.focus;
            let hover = self.ink.hover;
            let mut row = div()
                .id(format!("schedule-row-{id}"))
                .flex()
                .items_start()
                .gap_3()
                .px_3()
                .py_2()
                .relative()
                .border_b_1()
                .border_color(rgb(self.ink.border))
                .bg(rgb(background))
                .when(selected, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_2()
                            .bottom_2()
                            .w(px(2.))
                            .bg(rgb(edge)),
                    )
                })
                .child(
                    self.mono(schedule.time.clone())
                        .w(px(65.))
                        .flex_none()
                        .text_color(rgb(if selected {
                            self.ink.accent
                        } else {
                            self.ink.muted
                        })),
                )
                .child(
                    flex()
                        .child(
                            div()
                                .truncate()
                                .font_weight(if selected {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .child(schedule.title().to_owned()),
                        )
                        .child(self.note(self.days_text(schedule)).truncate())
                        .when(live || !schedule.enabled, |r| {
                            r.child(self.schedule_status(schedule))
                        }),
                );
            if !editing {
                row = row
                    .role(gpui::Role::Button)
                    .aria_selected(selected)
                    .aria_label(format!(
                        "{} · {} · {} · {}",
                        schedule.title(),
                        schedule.time,
                        self.days_text(schedule),
                        status
                    ))
                    .tab_index(0)
                    .cursor_pointer()
                    .hover(move |style| style.bg(rgb(hover)))
                    .focus_visible(move |style| style.border_color(rgb(focus)))
                    .on_click(self.cx.listener(move |p, _, _, cx| {
                        p.model.update(cx, |m, cx| m.inspect(&id, cx))
                    }));
            }
            items = items.child(row);
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(286.))
            .min_h(px(0.))
            .bg(rgb(self.ink.card))
            .border_r_1()
            .border_color(rgb(self.ink.border))
            .child(
                stack()
                    .gap_1()
                    .p_3()
                    .border_b_1()
                    .border_color(rgb(self.ink.border))
                    .child(
                        line()
                            .justify_between()
                            .child(
                                self.command(
                                    "sidebar-new",
                                    self.t("Buat jadwal", "New schedule"),
                                    A::New,
                                    !editing,
                                )
                                .icon(tabler("icons/tabler-plus.svg")),
                            )
                            .when(!schedules.is_empty(), |r| {
                                r.child(self.note(if schedules.len() == 1 {
                                    self.t("1 jadwal", "1 schedule").to_owned()
                                } else {
                                    format!("{} {}", schedules.len(), self.t("jadwal", "schedules"))
                                }))
                            }),
                    )
                    .when(editing, |row| {
                        row.child(self.note(self.t(
                            "Simpan atau batalkan sebelum memilih jadwal lain.",
                            "Save or cancel before selecting another schedule.",
                        )))
                    }),
            )
            .child(scroll("schedule-sidebar-list", items))
    }
    fn next_schedule(&self) -> Div {
        let cfg = &self.m.config;
        let local = Local::now();
        let next = cfg
            .schedules
            .iter()
            .filter_map(|schedule| next_occurrence(&local, schedule).map(|date| (date, schedule)))
            .min_by_key(|(date, _)| *date);
        let text = if cfg.paused {
            self.t("Jadwal dijeda", "Scheduling paused").to_owned()
        } else if let Some((date, schedule)) = next {
            format!(
                "{} · {} · {}",
                date.format("%d/%m"),
                date.format("%H:%M:%S"),
                schedule.title()
            )
        } else {
            self.t("Tidak ada jadwal aktif", "No enabled schedules")
                .to_owned()
        };
        line()
            .gap_2()
            .child(
                svg()
                    .path("icons/tabler-clock.svg")
                    .size(px(15.))
                    .flex_none()
                    .text_color(rgb(self.ink.muted)),
            )
            .child(
                self.note(self.t("Berikutnya", "Next"))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(flex().truncate().text_sm().child(text))
    }
    fn schedule_commands(&self, index: usize, schedule: &Schedule, detail: bool) -> Stateful<Div> {
        let can_enable =
            schedule.enabled || (!schedule.media.is_empty() && !schedule.active_days.is_empty());
        line()
            .id(format!("schedule-commands-{}", schedule.id))
            .child(self.command("row-edit", self.t("Ubah", "Edit"), A::Edit(index), true))
            .child(
                self.command(
                    "row-play",
                    self.t("Putar sekarang", "Play now"),
                    A::Play(index),
                    !schedule.media.is_empty(),
                )
                .when(detail, |button| {
                    button.icon(tabler("icons/tabler-player-play.svg"))
                })
                .ghost(),
            )
            .child(
                self.command(
                    "row-toggle",
                    if schedule.enabled {
                        self.t("Nonaktifkan", "Disable")
                    } else {
                        self.t("Aktifkan", "Enable")
                    },
                    A::Enabled(index),
                    can_enable,
                )
                .ghost(),
            )
            .child(
                self.command(
                    "row-copy",
                    self.t("Salin", "Duplicate"),
                    A::Duplicate(index),
                    true,
                )
                .ghost(),
            )
            .child(
                self.command(
                    "row-delete",
                    self.t("Hapus", "Delete"),
                    A::Remove(index),
                    true,
                )
                .ghost(),
            )
    }
    fn schedule_detail(&self, current: Option<usize>) -> Div {
        let Some((index, schedule)) =
            current.and_then(|i| self.m.config.schedules.get(i).map(|schedule| (i, schedule)))
        else {
            return stack()
                .gap_3()
                .p_5()
                .child(self.body_title(self.t("Belum ada jadwal", "No schedules yet")))
                .child(self.note(self.t(
                    "Pilih waktu, hari, dan media untuk pengumuman pertama.",
                    "Choose when an announcement plays and which media to use.",
                )))
                .child(
                    line().child(
                        self.command(
                            "wide-import",
                            self.t("Impor jadwal lama…", "Import existing schedules…"),
                            A::Import,
                            true,
                        )
                        .icon(tabler("icons/tabler-folder-open.svg")),
                    ),
                );
        };
        let repeat = match schedule.loop_count {
            0 => self.t("Terus-menerus", "Repeat forever").to_owned(),
            1 => self.t("Sekali per jadwal", "Once per schedule").to_owned(),
            count => format!("{count}×"),
        };
        let mut root = stack()
            .gap_4()
            .p_5()
            .child(self.next_schedule())
            .child(self.rule())
            .child(
                line()
                    .justify_between()
                    .items_start()
                    .child(flex().child(self.body_title(schedule.title().to_owned())))
                    .child(self.schedule_status(schedule)),
            )
            .child(self.schedule_commands(index, schedule, true))
            .child(self.rule())
            .child(
                line()
                    .gap_4()
                    .items_start()
                    .child(
                        stack()
                            .gap_1()
                            .min_w(px(112.))
                            .child(self.note(self.t("Waktu setempat", "Local time")))
                            .child(
                                self.mono(schedule.time.clone())
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                    )
                    .child(
                        stack()
                            .gap_1()
                            .min_w(px(110.))
                            .child(self.note(self.t("Hari", "Days")))
                            .child(self.days_text(schedule)),
                    )
                    .child(
                        stack()
                            .gap_1()
                            .child(self.note(self.t("Ulang daftar putar", "Playlist repeat")))
                            .child(repeat),
                    ),
            );
        if !schedule.notifications.is_empty() {
            root = root.child(self.note(format!(
                    "{}: {}",
                    self.t("Ingatkan sebelumnya", "Remind before"),
                    schedule
                        .notifications
                        .iter()
                        .map(|notice| format!("{} {}", notice.offset_minutes, self.t("mnt", "min")))
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
        }
        let mut playlist = stack().gap_0().child(
            line()
                .justify_between()
                .py_2()
                .child(self.title(self.t("Daftar putar", "Playlist")))
                .child(self.note(match schedule.media.len() {
                    1 => self.t("1 media", "1 track").to_owned(),
                    n => format!("{n} {}", self.t("media", "tracks")),
                })),
        );
        if schedule.media.is_empty() {
            return root
                .child(self.rule())
                .child(playlist.child(self.note(self.t(
                    "Tidak ada media. Ubah jadwal untuk menambahkan berkas.",
                    "No media. Edit the schedule to add a track.",
                ))));
        }
        playlist = playlist.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .py_2()
                .border_t_1()
                .border_b_1()
                .border_color(rgb(self.ink.border))
                .child(self.note("#").w(px(30.)).flex_none())
                .child(flex().child(self.note(self.t("Media", "Track"))))
                .child(
                    self.note(self.t("Volume", "Volume"))
                        .w(px(60.))
                        .flex_none()
                        .text_right(),
                )
                .child(
                    self.note(self.t("Ulang", "Repeat"))
                        .w(px(52.))
                        .flex_none()
                        .text_right(),
                ),
        );
        let active = self
            .m
            .now
            .as_ref()
            .filter(|queue| queue.schedule.id == schedule.id)
            .map(|queue| queue.track());
        for (i, track) in schedule.media.iter().enumerate() {
            let playing = active.is_some_and(|t| t.id == track.id && t.path == track.path);
            let info = if playing {
                self.t(
                    if self.m.paused {
                        "Dijeda"
                    } else {
                        "Sedang diputar"
                    },
                    if self.m.paused { "Paused" } else { "Playing" },
                )
                .to_owned()
            } else if track.path.starts_with("/media/") {
                self.t("Bunyi bawaan", "Built-in chime").to_owned()
            } else {
                track.path.clone()
            };
            playlist = playlist.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(self.ink.border))
                    .child(
                        self.mono(format!("{:02}", i + 1))
                            .w(px(30.))
                            .flex_none()
                            .text_color(rgb(if playing {
                                self.ink.accent
                            } else {
                                self.ink.muted
                            })),
                    )
                    .child(
                        flex()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(track.title().to_owned()),
                            )
                            .child(self.note(info).truncate()),
                    )
                    .child(
                        self.mono(format!("{}%", (track.volume * 100.).round() as u32))
                            .w(px(60.))
                            .flex_none()
                            .text_right(),
                    )
                    .child(
                        self.mono(format!("{}×", track.loop_count.max(1)))
                            .w(px(52.))
                            .flex_none()
                            .text_right(),
                    ),
            );
        }
        root.child(playlist)
    }

    fn editor_footer(&self) -> Div {
        let available = !self.m.draft.media.is_empty();
        line()
            .flex_none()
            .justify_between()
            .px_5()
            .py_2()
            .bg(rgb(self.ink.card))
            .border_t_1()
            .border_color(rgb(self.ink.border))
            .child(
                self.command("edit-cancel", self.t("Batal", "Cancel"), A::Cancel, true)
                    .ghost(),
            )
            .child(
                line()
                    .child(self.command(
                        "edit-preview",
                        self.t("Pratinjau daftar putar", "Preview playlist"),
                        A::Preview,
                        available,
                    ))
                    .child(
                        self.command(
                            "edit-save",
                            self.t("Simpan jadwal", "Save schedule"),
                            A::Save,
                            true,
                        )
                        .primary(),
                    ),
            )
    }

    fn transport_command(
        &self,
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        action: A,
    ) -> Stateful<Div> {
        let button = Button::new(id)
            .small()
            .icon(tabler(icon))
            .accessibility_label(label)
            .when(!matches!(action, A::Pause), |button| button.ghost())
            .on_click(
                self.cx
                    .listener(move |p, _, _, cx| p.model.update(cx, |m, cx| m.act(action, cx))),
            );
        // This app deliberately retains its own root. Use GPUI's per-window
        // tooltip host: Kit Button's managed hints require a Kit Root overlay.
        div()
            .id(format!("{id}-hint"))
            .flex_none()
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(label).build(window, cx)
            })
            .child(button)
    }
    fn main_transport(&self) -> Div {
        let mut dock = stack()
            .gap_1()
            .px_3()
            .py_2()
            .flex_none()
            .bg(rgb(self.ink.card))
            .border_t_1()
            .border_color(rgb(self.ink.border));
        let Some(q) = self.m.now.as_ref() else {
            return dock.child(self.note(self.t("Tidak ada pemutaran", "Nothing playing")));
        };
        let (position, duration) = self.m.progress;
        let paused = self.m.paused;
        let status = if paused {
            self.t("Dijeda", "Paused")
        } else {
            self.t("Memutar", "Playing")
        };
        let controls = line()
            .gap_1()
            .flex_none()
            .child(self.transport_command(
                "dock-restart",
                self.t("Mulai ulang", "Restart track"),
                "icons/tabler-rotate-clockwise.svg",
                A::Restart,
            ))
            .child(self.transport_command(
                "dock-back",
                self.t("Mundur lima detik", "Back five seconds"),
                "icons/tabler-rewind-backward-5.svg",
                A::Seek(-5),
            ))
            .child(self.transport_command(
                "dock-play-pause",
                if paused {
                    self.t("Lanjutkan", "Resume")
                } else {
                    self.t("Jeda", "Pause")
                },
                if paused {
                    "icons/tabler-player-play.svg"
                } else {
                    "icons/tabler-player-pause.svg"
                },
                A::Pause,
            ))
            .child(self.transport_command(
                "dock-forward",
                self.t("Maju lima detik", "Forward five seconds"),
                "icons/tabler-rewind-forward-5.svg",
                A::Seek(5),
            ))
            .child(self.transport_command(
                "dock-next",
                self.t("Lewati media", "Skip track"),
                "icons/tabler-player-skip-forward.svg",
                A::Next,
            ))
            .child(self.transport_command(
                "dock-stop",
                self.t("Hentikan", "Stop"),
                "icons/tabler-player-stop.svg",
                A::Stop,
            ));
        dock = dock.child(
            line()
                .gap_3()
                .child(
                    flex()
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(q.track().title().to_owned()),
                        )
                        .child(
                            self.note(format!(
                                "{status} · {} · {}/{}",
                                q.schedule.title(),
                                q.index + 1,
                                q.schedule.media.len()
                            ))
                            .truncate(),
                        ),
                )
                .child(controls)
                .child(
                    self.mono(format!(
                        "{} / {}",
                        stamp(position),
                        duration.map(stamp).unwrap_or_else(|| "—".into())
                    ))
                    .flex_none()
                    .text_color(rgb(self.ink.muted)),
                ),
        );
        if let Some(duration) = duration.filter(|value| *value > 0) {
            dock = dock.child(
                div().w_full().h(px(2.)).bg(rgb(self.ink.surface)).child(
                    div()
                        .h_full()
                        .bg(rgb(self.ink.accent))
                        .w(relative((position as f32 / duration as f32).min(1.))),
                ),
            );
        }
        dock
    }

    fn scheduled(&self) -> Div {
        let schedules = &self.m.config.schedules;
        let mut root = stack().gap_3().p_5().child(
            line()
                .justify_between()
                .child(self.body_title(self.t("Jadwal", "Schedules")))
                .child(
                    self.command(
                        "narrow-new",
                        self.t("Buat jadwal", "New schedule"),
                        A::New,
                        true,
                    )
                    .icon(tabler("icons/tabler-plus.svg")),
                ),
        );
        if schedules.is_empty() {
            return root.child(self.rule()).child(self.note(self.t(
                "Belum ada jadwal. Pilih waktu, hari, dan media, atau impor jadwal lama.",
                "No schedules yet. Choose the time, days and media, or import an existing schedule."
            ))).child(line().child(self.command("narrow-import", self.t("Impor jadwal lama…", "Import existing schedules…"),
                A::Import, true).icon(tabler("icons/tabler-folder-open.svg"))));
        }
        root = root.child(self.next_schedule());
        let mut rows = stack().gap_0().child(self.rule());
        for (i, schedule) in schedules.iter().enumerate() {
            let media = if schedule.media.is_empty() {
                self.t("Tidak ada media", "No media").to_owned()
            } else if schedule.media.len() == 1 {
                schedule.media[0].title().to_owned()
            } else {
                format!(
                    "{} +{}",
                    schedule.media[0].title(),
                    schedule.media.len() - 1
                )
            };
            rows = rows.child(
                stack()
                    .gap_1()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(self.ink.border))
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .items_start()
                            .child(
                                self.mono(schedule.time.clone())
                                    .w(px(70.))
                                    .flex_none()
                                    .text_color(rgb(self.ink.muted)),
                            )
                            .child(
                                flex()
                                    .child(
                                        div()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(schedule.title().to_owned()),
                                    )
                                    .child(
                                        self.note(format!(
                                            "{} · {media}",
                                            self.days_text(schedule)
                                        ))
                                        .truncate(),
                                    ),
                            )
                            .child(self.schedule_status(schedule)),
                    )
                    .child(
                        div()
                            .pl(px(82.))
                            .child(self.schedule_commands(i, schedule, false)),
                    ),
            );
        }
        root.child(rows)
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
            let day = i as u8 + 1;
            let selected = d.active_days.contains(&day);
            days = days.child(
                self.command(("schedule-day", i), *name, A::Day(day), true)
                    .accessibility_label(day_names[i])
                    .selected(selected)
                    .toggled(selected),
            );
        }
        days = days
            .child(
                self.command(
                    "weekday-preset",
                    self.t("Sen–Jum", "Weekdays"),
                    A::Week,
                    true,
                )
                .ghost(),
            )
            .child(
                self.command(
                    "allday-preset",
                    self.t("Semua hari", "All days"),
                    A::Daily,
                    true,
                )
                .ghost(),
            );
        let mut reminders = line();
        for n in [1, 5, 10, 15, 30] {
            let selected = d.notifications.iter().any(|x| x.offset_minutes == n);
            reminders = reminders.child(
                self.command(
                    ("remind-minutes", n as u64),
                    format!("{n} {}", self.t("mnt", "min")),
                    A::Reminder(n),
                    true,
                )
                .selected(selected)
                .toggled(selected),
            );
        }
        if !d.notifications.is_empty() {
            reminders = reminders.child(
                self.command(
                    "clear-reminders",
                    self.t("Hapus pengingat", "Clear reminders"),
                    A::ClearReminders,
                    true,
                )
                .ghost(),
            );
        }
        let mut root = stack()
            .p_5()
            .child(
                line()
                    .justify_between()
                    .child(
                        stack()
                            .gap_1()
                            .child(self.body_title(
                                if self.m.config.schedules.iter().any(|s| s.id == d.id) {
                                    self.t("Ubah jadwal", "Edit schedule")
                                } else {
                                    self.t("Buat jadwal", "New schedule")
                                },
                            ))
                            .child(self.note(self.t(
                                "Perubahan berlaku setelah disimpan.",
                                "Changes take effect after saving.",
                            ))),
                    )
                    .child(
                        line()
                            .child(self.note(if d.enabled {
                                self.t("Aktif", "Enabled")
                            } else {
                                self.t("Nonaktif", "Disabled")
                            }))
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
                stack()
                    .gap_2()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(self.ink.border))
                    .child(self.title(self.t("Waktu dan hari", "Timing and days")))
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
                .pt_3()
                .border_t_1()
                .border_color(rgb(self.ink.border))
                .child(self.title(self.t("Daftar putar", "Playlist")))
                .child(
                    line()
                        .child(self.note(self.t("Putar daftar", "Playlist passes")))
                        .child(
                            self.control("−1", A::Repeat(-1), false, d.loop_count > 1)
                                .aria_label(
                                    self.t("Kurangi pengulangan daftar", "Fewer playlist passes"),
                                ),
                        )
                        .child(self.mono(count))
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
        root = root.child(
            stack()
                .gap_2()
                .child(
                    line()
                        .child(
                            self.command(
                                "playlist-add-files",
                                self.t("Pilih berkas…", "Choose files…"),
                                A::AddFiles,
                                true,
                            )
                            .icon(tabler("icons/tabler-folder-open.svg")),
                        )
                        .when(d.media.is_empty(), |row| {
                            row.child(self.note(self.t(
                                "Daftar putar kosong. Tambahkan media untuk mengaktifkan jadwal.",
                                "The playlist is empty. Add a track to enable the schedule.",
                            )))
                        }),
                )
                .child(
                    line()
                        .child(self.note(self.t("Bunyi bawaan", "Built-in chimes")))
                        .child(chimes),
                ),
        );
        for (i, t) in d.media.iter().enumerate() {
            let act = |op| A::Track(i, op);
            root = root.child(
                stack()
                    .gap_2()
                    .py_2()
                    .border_t_1()
                    .border_color(rgb(self.ink.border))
                    .child(
                        line()
                            .child(
                                self.mono(format!("{:02}", i + 1))
                                    .w(px(29.))
                                    .flex_none()
                                    .text_color(rgb(self.ink.muted)),
                            )
                            .child(
                                flex()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(t.title().to_owned()),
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
                            .child(self.mono(format!("{}%", (t.volume * 100.).round() as u32)))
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
                            .child(self.mono(format!("{}×", t.loop_count.max(1))))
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
        self.section().child(self.title(self.t("Versi uji Mac","Mac test build")))
            .child(self.note(self.t(
            "Profil ini terpisah. Tutup jendela agar jadwal tetap berjalan di bar menu. Tekan ⌘Q untuk keluar. Buka SIPUTAR secara manual setelah masuk.",
            "This build uses a separate profile. Close the window to keep schedules active in the menu bar. Press ⌘Q to quit. Open SIPUTAR manually after signing in."
            )))
    }
    #[cfg(windows)]
    fn startup_card(&self) -> Div {
        let s = &self.m.config.settings;
        self.section()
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
        stack().p_5().child(self.body_title(self.t("Pengaturan","Settings")))
            .child(self.section().child(self.note(theme))
                .child(line().child(self.button(self.t("Sistem","System"),A::Theme("auto"),s.theme=="auto"))
                    .child(self.button(self.t("Terang","Light"),A::Theme("light"),s.theme=="light"))
                    .child(self.button(self.t("Gelap","Dark"),A::Theme("dark"),s.theme=="dark")))
                .child(self.note(self.t("Bahasa","Language")))
                .child(line().child(self.button("Bahasa Indonesia",A::Locale("id"),self.m.id()))
                    .child(self.button("English",A::Locale("en"),!self.m.id()))))
            .child(self.startup_card())
            .child(self.section().child(self.title(self.t("Profil dan cadangan","Profile and backups")))
                .child(self.note(self.m.profile.root.display().to_string()))
                .child(self.note(self.t("Impor menyalin jadwal dan pengaturan, bukan berkas media atau kunci API. Data lama tetap utuh.",
                    "Import copies schedules and settings, not media files or credentials. The old profile remains untouched.")))
                .child(line().child(self.button(self.t("Impor JSON","Import JSON"),A::Import,false))
                    .child(self.button(self.t("Cadangkan JSON","Export backup"),A::Backup,false))))
            .child(self.section().child(self.title("ElevenLabs"))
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
            .child(self.body_title(self.t("Buat pengumuman", "Create an announcement")));
        let mut panel = self
            .section()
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
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(self.ink.border))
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
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(self.ink.border))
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
        let base = div()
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
        let split = use_split_view(f32::from(window.viewport_size().width))
            && matches!(m.page, Page::Schedules | Page::Edit);
        let editing = m.page == Page::Edit;
        let body = if split {
            let current = if editing {
                m.config
                    .schedules
                    .iter()
                    .position(|schedule| schedule.id == m.draft.id)
            } else {
                selected_index(&m.config.schedules, m.inspected.as_deref())
            };
            let details = if editing {
                ui.editor()
            } else {
                ui.schedule_detail(current)
            };
            div()
                .flex()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .child(ui.schedules_sidebar(current))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(0.))
                        .child(scroll(
                            if editing {
                                "schedule-editor"
                            } else {
                                "schedule-detail"
                            },
                            details,
                        ))
                        .when(editing, |r| r.child(ui.editor_footer())),
                )
        } else {
            let content = match m.page {
                Page::Schedules => ui.scheduled(),
                Page::Edit => ui.editor(),
                Page::Speech => ui.speech(),
                Page::Settings => ui.settings(),
            };
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .child(scroll(format!("body-{:?}", m.page), content))
                .when(editing, |r| r.child(ui.editor_footer()))
        };
        base.child(ui.header())
            .child(ui.feedback())
            .child(body)
            .child(ui.main_transport())
    }
}
