use crate::dashboard_layout::DashboardLayout;
use crate::desktop::{
    Action as A, DiscardFor, Model, Page, Panel, PanelKind, PlaylistFeedback, PlaylistFocus,
    PopupKind, ScheduleTimeEditor, ScheduleView, TrackOp, TrackVolumeEditor, Tune,
    VoicePickerState, language,
};
use crate::feedback_motion::{self, FeedbackPulse};
use crate::schedule_workspace::{
    PlaybackActivity, ScheduleScope, ScheduleState, dashboard_time_parts, playback_bar_height,
    volume_percent,
};
use crate::{platform, speech, speech_protocol};
use chrono::Local;
use gpui::{
    Animation, AnimationExt, App, Context, Div, ExternalPaths, FocusHandle, FontWeight, KeyBinding,
    ScrollHandle, Stateful, Window, WindowAppearance, div, img, prelude::*, px, relative, rgb,
    rgba, svg,
};

use gpui_kit::base::ElementExt as _;
use gpui_kit::component::{
    Disableable, Icon, Selectable, Sizable, Theme, ThemeMode,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{Textarea, TextareaState},
    scroll::Scrollbar,
    select::Select,
    slider::Slider,
    time_field::TimeField,
};
const TABLER_ASSETS: &[(&str, &[u8])] = &[
    // Kit's search control and selection check use its standard asset names.
    (
        "icons/search.svg",
        include_bytes!("../assets/tabler-search.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../assets/tabler-check.svg"),
    ),
    ("icons/x.svg", include_bytes!("../assets/tabler-x.svg")),
    (
        "icons/tabler-device-desktop.svg",
        include_bytes!("../assets/tabler-device-desktop.svg"),
    ),
    (
        "icons/tabler-database.svg",
        include_bytes!("../assets/tabler-database.svg"),
    ),
    (
        "icons/tabler-language.svg",
        include_bytes!("../assets/tabler-language.svg"),
    ),
    (
        "icons/tabler-list-details.svg",
        include_bytes!("../assets/tabler-list-details.svg"),
    ),
    (
        "icons/tabler-moon.svg",
        include_bytes!("../assets/tabler-moon.svg"),
    ),
    (
        "icons/tabler-sun.svg",
        include_bytes!("../assets/tabler-sun.svg"),
    ),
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
    (
        "icons/tabler-bell-ringing.svg",
        include_bytes!("../assets/tabler-bell-ringing.svg"),
    ),
    (
        "icons/tabler-bell-off.svg",
        include_bytes!("../assets/tabler-bell-off.svg"),
    ),
    (
        "icons/tabler-music.svg",
        include_bytes!("../assets/tabler-music.svg"),
    ),
    (
        "icons/tabler-pencil.svg",
        include_bytes!("../assets/tabler-pencil.svg"),
    ),
    (
        "icons/tabler-repeat.svg",
        include_bytes!("../assets/tabler-repeat.svg"),
    ),
    (
        "icons/tabler-chevron-up.svg",
        include_bytes!("../assets/tabler-chevron-up.svg"),
    ),
    (
        "icons/tabler-chevron-down.svg",
        include_bytes!("../assets/tabler-chevron-down.svg"),
    ),
    (
        "icons/tabler-copy.svg",
        include_bytes!("../assets/tabler-copy.svg"),
    ),
    (
        "icons/tabler-trash.svg",
        include_bytes!("../assets/tabler-trash.svg"),
    ),
    (
        "icons/tabler-disc.svg",
        include_bytes!("../assets/tabler-disc.svg"),
    ),
    (
        "brand/siputar.png",
        include_bytes!("../../../static/app-icon.png"),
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
use siputar_desktop::{CHIMES, Queue, Schedule, Track, next_occurrence};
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
    // Kit Select's searchable menu embeds a virtualized List. Register only
    // those actions rather than replacing SIPUTAR's other platform bindings.
    use gpui_kit::base::actions::{Cancel, Confirm, SelectDown, SelectUp};
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some("List")),
        KeyBinding::new("enter", Confirm { secondary: false }, Some("List")),
        KeyBinding::new("up", SelectUp, Some("List")),
        KeyBinding::new("down", SelectDown, Some("List")),
    ]);
}
const PRIMARY: u32 = 0xa32ec0;
const PRIMARY_HOVER: u32 = 0x7b2b8d;
const PRIMARY_ACTIVE: u32 = 0x631f76;
const SCHEDULE_ROW_TITLE_HEIGHT: f32 = 28.;

#[derive(Clone, Copy)]
struct FileChooserInk {
    bg: u32,
    hover: u32,
    pressed: u32,
    border: u32,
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
    running_fg: u32,
    running_bg: u32,
    paused_fg: u32,
    paused_bg: u32,
    file_chooser: FileChooserInk,
}
impl Ink {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x111827,
                card: 0x1f2937,
                fg: 0xf9fafb,
                muted: 0xb6bed0,
                border: 0x3b465a,
                surface: 0x30273e,
                hover: 0x40354d,
                accent: 0xe081f8,
                alarm: 0xffb4ad,
                focus: 0xeac7f7,
                running_fg: 0xa5eabb,
                running_bg: 0x1b4030,
                paused_fg: 0xffdb9c,
                paused_bg: 0x47351f,
                file_chooser: FileChooserInk {
                    bg: 0x343434,
                    hover: 0x404040,
                    pressed: 0x484848,
                    border: 0x898989,
                },
            }
        } else {
            Self {
                bg: 0xf5f5f5,
                card: 0xffffff,
                fg: 0x1a1a1a,
                muted: 0x556070,
                border: 0xdfdde2,
                surface: 0xf9ecfc,
                hover: 0xf1dff7,
                accent: 0x8b219f,
                alarm: 0xa02b2e,
                focus: 0x822396,
                running_fg: 0x17643a,
                running_bg: 0xddf7e5,
                paused_fg: 0x864500,
                paused_bg: 0xffefc9,
                file_chooser: FileChooserInk {
                    bg: 0xf0f0f0,
                    hover: 0xe8e8e8,
                    pressed: 0xdfdfdf,
                    border: 0x7d7d7d,
                },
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
fn dashboard_page(layout: DashboardLayout) -> Div {
    stack()
        .w_full()
        .px(px(layout.inset()))
        .pt_5()
        .pb_6()
        .gap_4()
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
// A decorative canvas is never focusable or hit-testable and doesn't size
// the surrounding layout. The normal row/card is rendered in the same frame.
fn feedback_tint(
    pulse: FeedbackPulse,
    duration: std::time::Duration,
    accent: u32,
    radius: f32,
    opacity: f32,
) -> impl IntoElement {
    feedback_paint(pulse, duration, move |bounds, strength, window| {
        let tint = gpui::Hsla::from(rgb(accent)).opacity(strength * opacity);
        window.paint_quad(gpui::fill(bounds, tint).corner_radii(px(radius)));
    })
}

// The leading colored marker contracts upward after a removal and from
// both ends following a move. Keep the controls stationary and clickable.
fn playlist_transition(pulse: FeedbackPulse, accent: u32, removal: bool) -> impl IntoElement {
    feedback_paint(
        pulse,
        feedback_motion::PLAYLIST_DURATION,
        move |bounds, strength, window| {
            let tint = gpui::Hsla::from(rgb(accent));
            window.paint_quad(
                gpui::fill(bounds, tint.opacity(strength.sqrt() * 0.24)).corner_radii(px(4.)),
            );
            let height = bounds.size.height * (0.3 + strength * 0.7);
            let origin = gpui::point(
                bounds.origin.x,
                if removal {
                    bounds.origin.y
                } else {
                    bounds.origin.y + (bounds.size.height - height) / 2.
                },
            );
            let marker = gpui::Bounds::new(origin, gpui::size(px(4.), height));
            window
                .paint_quad(gpui::fill(marker, tint.opacity(strength.sqrt())).corner_radii(px(2.)));
        },
    )
}

fn feedback_paint(
    pulse: FeedbackPulse,
    duration: std::time::Duration,
    paint: impl Fn(gpui::Bounds<gpui::Pixels>, f32, &mut gpui::Window) + 'static,
) -> impl IntoElement {
    gpui::canvas(
        move |bounds, window, cx| {
            let visible =
                window.is_visible() && !bounds.intersect(&window.content_mask().bounds).is_empty();
            pulse.strength(
                cx.background_executor().now(),
                duration,
                visible && feedback_motion::permits_feedback(platform::motion_preference()),
            )
        },
        move |bounds, strength, window, _| {
            if let Some(strength) = strength {
                paint(bounds, strength, window);
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .top(px(1.))
    .bottom(px(1.))
    .left(px(1.))
    .right(px(1.))
}
fn credit_ring(
    bounds: gpui::Bounds<gpui::Pixels>,
    fraction: f32,
    color: gpui::Hsla,
    window: &mut Window,
) {
    if fraction <= 0. {
        return;
    }
    let center = bounds.center();
    let radius = bounds.size.width.min(bounds.size.height) / 2. - px(3.);
    let sweep = fraction * std::f32::consts::TAU;
    let segments = (fraction * 48.).ceil() as u32;
    let mut path = gpui::PathBuilder::stroke(px(2.5));
    path.move_to(gpui::point(center.x, center.y - radius));
    for i in 1..=segments {
        let angle = sweep * i as f32 / segments as f32;
        path.line_to(gpui::point(
            center.x + radius * angle.sin(),
            center.y - radius * angle.cos(),
        ));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn stamp(ms: u64) -> String {
    let sec = ms / 1000;
    format!("{:02}:{:02}", sec / 60, sec % 60)
}
struct Ui<'a, 'b> {
    m: &'a Model,
    cx: &'a Context<'b, Panel>,
    schedule_time: Option<&'a ScheduleTimeEditor>,
    track_volume: Option<&'a TrackVolumeEditor>,
    speech_input: Option<&'a gpui::Entity<TextareaState>>,
    voice_picker: Option<&'a gpui::Entity<VoicePickerState>>,
    row_focus: &'a std::collections::HashMap<String, FocusHandle>,
    list_scroll: &'a ScrollHandle,
    media_queue_scroll: &'a ScrollHandle,
    mini_queue_scroll: &'a ScrollHandle,
    feedback_pulse: &'a FeedbackPulse,
    recording_feedback: Option<&'a std::path::Path>,
    credit_focus: &'a FocusHandle,
    credit_focused: bool,
    recording_focus: &'a FocusHandle,
    recording_focus_target: Option<&'a std::path::Path>,
    recording_reveal_serial: Option<u64>,
    playlist_pulse: &'a FeedbackPulse,
    playlist_cue: Option<PlaylistFeedback>,
    playlist_focus: &'a std::collections::HashMap<u64, PlaylistFocus>,
    add_media_focus: &'a FocusHandle,
    controls_enabled: bool,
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
            A::Details(i) | A::Duplicate(i) | A::Remove(i) | A::Play(i) => {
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
    fn workspace_nav(
        &self,
        name: &'static str,
        icon: &'static str,
        dest: Page,
        compact: bool,
    ) -> Stateful<Div> {
        let selected = dest == self.m.page;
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
            .gap(px(if compact { 4. } else { 8. }))
            .h(px(40.))
            .px(px(if compact { 7. } else { 12. }))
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
                self.ink.accent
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
                        self.ink.accent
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
    fn brand(&self, expanded: bool) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .child(img("brand/siputar.png").size(px(30.)).flex_none())
            .child(
                stack()
                    .gap_0()
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .whitespace_nowrap()
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("SIPUTAR"),
                            )
                            .child(
                                self.note(concat!("v", env!("CARGO_PKG_VERSION")))
                                    .text_size(px(11.)),
                            ),
                    )
                    .when(expanded, |brand| {
                        brand.child(
                            self.note(self.t(
                                "Sistem Informasi Pemutaran Terjadwal",
                                "Scheduled announcement player",
                            ))
                            .text_size(px(10.)),
                        )
                    }),
            )
    }

    fn semantic_pill(&self, active: bool, label: &'static str, icon: &'static str) -> Div {
        let (fill, ink) = if active {
            (self.ink.running_bg, self.ink.running_fg)
        } else {
            (self.ink.paused_bg, self.ink.paused_fg)
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .flex_none()
            .rounded_md()
            .bg(rgb(fill))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(ink))
            .whitespace_nowrap()
            .child(
                svg()
                    .path(icon)
                    .size(px(13.))
                    .text_color(rgb(ink))
                    .flex_none(),
            )
            .child(label)
    }

    fn header(&self, layout: DashboardLayout) -> Div {
        let compact = layout.width() < 850.;
        let paused = self.m.config.paused;
        let hint = if paused {
            self.t("Lanjutkan pemutaran otomatis", "Resume automatic playback")
        } else {
            self.t("Jeda pemutaran otomatis", "Pause automatic playback")
        };
        let scheduler_label = if paused {
            self.t("Jadwal dijeda", "Scheduling paused")
        } else {
            self.t("Jadwal aktif", "Scheduling active")
        };
        let focus = self.ink.focus;
        let scheduler = div()
            .id("clock-switch")
            .role(gpui::Role::Button)
            .aria_label(format!("{scheduler_label} · {hint}"))
            .tab_index(0)
            .cursor_pointer()
            .rounded_md()
            .border_2()
            .border_color(rgb(self.ink.card))
            .hover(move |s| s.border_color(rgb(focus)))
            .focus_visible(move |s| s.border_color(rgb(focus)))
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(hint).build(window, cx)
            })
            .child(self.semantic_pill(
                !paused,
                scheduler_label,
                if paused {
                    "icons/tabler-player-pause.svg"
                } else {
                    "icons/tabler-player-play.svg"
                },
            ))
            .on_click(self.cx.listener(|p, _, _, cx| {
                p.model.update(cx, |m, cx| m.act(A::PauseClock, cx));
            }));
        let mini = Button::new("toolbar-mini")
            .small()
            .icon(tabler("icons/tabler-disc.svg"))
            .label(self.t("Pemutar Mini", "Mini Player"))
            .on_click(|_, _, cx| crate::windows_app::open_mini_from_dashboard(cx));
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(layout.inset()))
            .gap(px(if compact { 4. } else { 8. }))
            .h(px(if compact { 48. } else { 52. }))
            .bg(rgb(self.ink.card))
            .border_b_1()
            .border_color(rgb(self.ink.border))
            .flex_none()
            .child(self.brand(layout.width() >= 950.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(self.workspace_nav(
                        if compact {
                            self.t("Jadwal", "Schedules")
                        } else {
                            self.t("Daftar Jadwal", "Schedules")
                        },
                        "icons/tabler-calendar-event.svg",
                        Page::Schedules,
                        compact,
                    ))
                    .child(self.workspace_nav(
                        self.t("Buat Audio", "Create Audio"),
                        "icons/tabler-wave-sine.svg",
                        Page::Speech,
                        compact,
                    ))
                    .child(self.workspace_nav(
                        self.t("Pengaturan", "Settings"),
                        "icons/tabler-settings.svg",
                        Page::Settings,
                        compact,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(if compact { 4. } else { 8. }))
                    .flex_none()
                    .child(mini)
                    .child(scheduler),
            )
    }
    fn feedback(&self) -> Div {
        self.feedback_with_inset(12.)
    }
    fn feedback_with_inset(&self, inset: f32) -> Div {
        self.feedback_bar(inset, false)
    }
    fn feedback_bar(&self, inset: f32, compact: bool) -> Div {
        let mut r = div().flex_none();
        if let Some((message, failed)) = &self.m.feedback {
            let message = if *failed {
                format!(
                    "{}: {message}",
                    self.t("Perlu perhatian", "Attention needed")
                )
            } else {
                message.clone()
            };
            let retry = *failed && self.m.retry.is_some() && self.m.now.is_none();
            let stack_actions = compact && retry;
            r = r.child(
                line()
                    .px(px(inset))
                    .py_2()
                    .bg(rgb(self.ink.card))
                    .when(stack_actions, |bar| bar.flex_col().items_stretch())
                    .child(
                        flex()
                            .id("playback-feedback-message")
                            .when(stack_actions, |message| message.flex_none())
                            .text_sm()
                            .line_clamp(if compact && !stack_actions { 2 } else { 3 })
                            .when(compact, |message| message.text_ellipsis())
                            .text_color(rgb(if *failed {
                                self.ink.alarm
                            } else {
                                self.ink.accent
                            }))
                            .when(compact, |text| {
                                let full = message.clone();
                                text.aria_label(full.clone()).tooltip(move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(full.clone())
                                        .build(window, cx)
                                })
                            })
                            .child(message),
                    )
                    .child(
                        line()
                            .flex_none()
                            .flex_nowrap()
                            .when(stack_actions, |actions| actions.justify_end())
                            .when(retry, |r| {
                                r.child(self.button(self.t("Ulangi", "Retry"), A::Retry, false))
                            })
                            .child(self.button(self.t("Tutup", "Dismiss"), A::Dismiss, false)),
                    ),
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
        let available = available && self.controls_enabled;
        Button::new(id)
            .small()
            .label(label)
            .disabled(!available)
            .tab_stop(available)
            .on_click(self.cx.listener(move |p, _, _, cx| {
                if matches!(action, A::AddFiles | A::Track(_, TrackOp::Replace)) {
                    let model = p.model.clone();
                    // Release the current window before borrowing it as picker parent.
                    cx.defer(move |cx| model.update(cx, |m, cx| m.act(action, cx)));
                } else {
                    p.model.update(cx, |m, cx| m.act(action, cx));
                }
            }))
    }

    fn schedule_state(&self, schedule: &Schedule) -> ScheduleState {
        ScheduleState::for_row(
            schedule,
            self.m.now.as_ref().map(|q| q.schedule.id.as_str()),
            self.m.paused,
        )
    }

    fn playback_status(&self, activity: PlaybackActivity) -> Stateful<Div> {
        let caption = self.t("Pemutaran", "Playback");
        let state = if activity.active() {
            self.t("Aktif", "Active")
        } else {
            self.t("Nonaktif", "Inactive")
        };
        let access_state = match activity {
            PlaybackActivity::Paused => {
                self.t("Pemutaran: Nonaktif, dijeda", "Playback: Inactive, paused")
            }
            PlaybackActivity::Idle => self.t(
                "Pemutaran: Nonaktif, tidak ada media berjalan",
                "Playback: Inactive, no media playing",
            ),
            PlaybackActivity::Playing => self.t("Pemutaran: Aktif", "Playback: Active"),
        };
        div()
            .id("playback-activity")
            .role(gpui::Role::Group)
            .aria_label(access_state)
            .flex()
            .items_center()
            .gap_1()
            .flex_none()
            .whitespace_nowrap()
            .child(self.note(format!("{caption}:")).text_size(px(12.)))
            .when(activity.active(), |row| {
                row.child(self.playback_equalizer())
            })
            .child(
                self.note(state)
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if activity.active() {
                        self.ink.accent
                    } else {
                        self.ink.muted
                    })),
            )
    }

    fn playback_equalizer(&self) -> Div {
        let mut meter = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .w(px(13.))
            .h(px(12.))
            .flex_none();
        for index in 0..3 {
            let bar = div()
                .w(px(3.))
                .h(px(playback_bar_height(index, 0.)))
                .rounded_full()
                .bg(rgb(self.ink.accent));
            meter = if self.cx.reduce_motion() {
                meter.child(bar)
            } else {
                meter.child(
                    bar.with_animation(
                        ("playback-wave", index as u64),
                        Animation::new(std::time::Duration::from_millis(890))
                            .repeat_synced()
                            .with_max_fps(20.),
                        move |bar, phase| bar.h(px(playback_bar_height(index, phase))),
                    ),
                )
            };
        }
        meter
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
        let playback = self.schedule_state(schedule).playback();
        line()
            .gap_1()
            .child(self.semantic_pill(
                schedule.enabled,
                if schedule.enabled {
                    self.t("Aktif", "On")
                } else {
                    self.t("Nonaktif", "Off")
                },
                if schedule.enabled {
                    "icons/tabler-bell-ringing.svg"
                } else {
                    "icons/tabler-bell-off.svg"
                },
            ))
            .when_some(playback, |row, activity| {
                row.child(self.playback_status(activity))
            })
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
            .flex_nowrap()
            .border_t_1()
            .border_color(rgb(self.ink.border))
            .pt_2()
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
    fn dashboard_schedule_actions(&self, index: usize, schedule: &Schedule) -> Stateful<Div> {
        let play = self.t("Putar sekarang", "Play now");
        let icon_button = |id, label, icon, action| {
            self.icon_action_button(id, label, icon, action)
                .accessibility_label(format!("{label} · {}", schedule.title()))
                .small()
                .w_full()
        };
        let duplicate = self.t("Duplikat", "Duplicate");
        let delete = self.t("Hapus", "Delete");
        stack()
            .id(format!("schedule-commands-{}", schedule.id))
            .flex_none()
            .w(px(146.))
            .gap_1()
            .child(
                self.command("row-play", play, A::Play(index), !schedule.media.is_empty())
                    .accessibility_label(format!("{play} · {}", schedule.title()))
                    .icon(tabler("icons/tabler-player-play.svg"))
                    .custom(
                        ButtonCustomVariant::new(self.cx)
                            .color(rgb(self.ink.accent).into())
                            .foreground(rgb(self.ink.accent).into())
                            .hover(rgb(self.ink.hover).into())
                            .active(rgb(self.ink.surface).into()),
                    )
                    .w_full()
                    .h(px(SCHEDULE_ROW_TITLE_HEIGHT)),
            )
            .child(
                line()
                    .flex_nowrap()
                    .gap_1()
                    .child(
                        flex().child(
                            self.button_hint(
                                "row-copy",
                                duplicate,
                                icon_button(
                                    "copy",
                                    duplicate,
                                    "icons/tabler-copy.svg",
                                    A::Duplicate(index),
                                )
                                .outline(),
                            )
                            .w_full(),
                        ),
                    )
                    .child(
                        flex().child(
                            self.button_hint(
                                "row-delete",
                                delete,
                                icon_button(
                                    "delete",
                                    delete,
                                    "icons/tabler-trash.svg",
                                    A::Remove(index),
                                )
                                .danger(),
                            )
                            .w_full(),
                        ),
                    ),
            )
    }

    fn dashboard_state_label(&self, state: ScheduleState) -> &'static str {
        match state {
            ScheduleState::Playing => self.t("Sedang diputar", "Playing"),
            ScheduleState::PlaybackPaused => self.t("Pemutaran dijeda", "Playback paused"),
            ScheduleState::Enabled => self.t("Aktif", "Active"),
            ScheduleState::Disabled => self.t("Nonaktif", "Inactive"),
        }
    }

    fn dashboard_schedule_clock(&self, schedule: &Schedule, state: ScheduleState) -> Div {
        let (minutes, seconds) = dashboard_time_parts(&schedule.time);
        let color = match state {
            ScheduleState::Enabled => self.ink.running_fg,
            ScheduleState::Disabled | ScheduleState::PlaybackPaused => self.ink.paused_fg,
            ScheduleState::Playing => self.ink.accent,
        };
        stack()
            .gap_0()
            .w(px(124.))
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_0()
                    .h(px(SCHEDULE_ROW_TITLE_HEIGHT))
                    .whitespace_nowrap()
                    .child(
                        self.mono(minutes)
                            .text_size(px(SCHEDULE_ROW_TITLE_HEIGHT))
                            .line_height(relative(1.0))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        self.mono(seconds)
                            .text_size(px(15.))
                            .line_height(relative(1.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(self.ink.muted)),
                    ),
            )
            .child(
                div()
                    .id("schedule-clock-status")
                    .flex()
                    .items_center()
                    .gap_1()
                    .whitespace_nowrap()
                    .child(
                        self.note(self.dashboard_state_label(state))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(color)),
                    )
                    .when(state == ScheduleState::Playing, |row| {
                        row.child(self.playback_equalizer())
                    }),
            )
    }

    fn schedule_repeat_text(&self, schedule: &Schedule) -> String {
        match schedule.loop_count {
            0 => self.t("Terus-menerus", "Repeat forever").to_owned(),
            1 => self.t("Sekali per jadwal", "Once per schedule").to_owned(),
            count => format!("{count}× {}", self.t("per jadwal", "per schedule")),
        }
    }

    fn icon_command(
        &self,
        id: &'static str,
        name: impl Into<gpui::SharedString>,
        icon: &'static str,
        action: A,
        enabled: bool,
    ) -> Button {
        let name = name.into();
        let enabled = enabled && self.controls_enabled;
        Button::new(id)
            .small()
            .ghost()
            .icon(tabler(icon))
            .accessibility_label(name.clone())
            .tooltip(name)
            .disabled(!enabled)
            .tab_stop(enabled)
            .on_click(self.cx.listener(move |p, _, _, cx| {
                p.model.update(cx, |m, cx| m.act(action, cx));
            }))
    }

    fn summary_icon(&self, path: &'static str) -> gpui::Svg {
        svg()
            .path(path)
            .size(px(15.))
            .flex_none()
            .text_color(rgb(self.ink.muted))
    }

    fn summary_attribute(
        &self,
        id: &'static str,
        label: &'static str,
        value: String,
        icon: &'static str,
        attribute: PopupKind,
    ) -> Stateful<Div> {
        let hover = self.ink.hover;
        let focus = self.ink.focus;
        let accessible = format!("{label} · {value}");
        let tooltip = accessible.clone();
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(accessible)
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.ink.border))
            .bg(rgb(self.ink.card))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .min_w(px(0.))
                    .child(self.summary_icon(icon))
                    .child(self.note(label).text_size(px(12.)).truncate()),
            )
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(value),
            )
            .when(self.controls_enabled, |el| {
                el.tab_index(0)
                    .cursor_pointer()
                    .hover(move |style| style.bg(rgb(hover)))
                    .focus_visible(move |style| style.border_color(rgb(focus)))
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(w, cx)
                    })
                    .on_click(self.cx.listener(move |p, _, _, cx| {
                        p.model
                            .update(cx, |m, cx| m.act(A::OpenPopup(attribute), cx))
                    }))
            })
    }

    fn schedule_summary(&self, width: f32) -> Div {
        let schedule = self.m.draft_for_summary(self.cx);
        let existing = self.m.config.schedules.iter().any(|s| s.id == schedule.id);
        let title = if existing
            || schedule
                .name
                .as_deref()
                .is_some_and(|name| !name.trim().is_empty())
        {
            schedule.title().to_owned()
        } else {
            self.t("Jadwal baru", "New schedule").to_owned()
        };
        let time = self.summary_attribute(
            "summary-time",
            self.t("Waktu", "Time"),
            schedule.time.clone(),
            "icons/tabler-clock.svg",
            PopupKind::Time,
        );
        let days = self.summary_attribute(
            "summary-days",
            self.t("Hari", "Days"),
            self.days_text(&schedule),
            "icons/tabler-calendar-event.svg",
            PopupKind::Days,
        );
        let repeat = self.summary_attribute(
            "summary-repeat",
            self.t("Ulang daftar putar", "Playlist repeat"),
            self.schedule_repeat_text(&schedule),
            "icons/tabler-repeat.svg",
            PopupKind::Repeat,
        );
        let mut offsets = schedule
            .notifications
            .iter()
            .map(|n| n.offset_minutes)
            .collect::<Vec<_>>();
        offsets.sort_unstable();
        let reminders = if offsets.is_empty() {
            self.t("Tidak ada", "None").to_owned()
        } else {
            format!(
                "{} {}",
                offsets
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                self.t("mnt sebelum", "min before")
            )
        };
        let notify = self.summary_attribute(
            "summary-reminders",
            self.t("Pengingat", "Reminders"),
            reminders,
            "icons/tabler-bell-ringing.svg",
            PopupKind::Reminders,
        );
        let attributes = if width < 680. {
            stack()
                .gap_2()
                .child(line().flex_nowrap().child(time).child(days))
                .child(line().flex_nowrap().child(repeat).child(notify))
        } else {
            line()
                .flex_nowrap()
                .child(time)
                .child(days)
                .child(repeat)
                .child(notify)
        };
        let status_hint = if schedule.enabled {
            self.t("Status jadwal · Aktif", "Schedule status · On")
        } else {
            self.t("Status jadwal · Nonaktif", "Schedule status · Off")
        };
        let hover = self.ink.hover;
        let focus = self.ink.focus;
        let status = div()
            .id("summary-status")
            .role(gpui::Role::Button)
            .aria_label(status_hint)
            .rounded_md()
            .flex_none()
            .border_1()
            .border_color(rgb(self.ink.bg))
            .child(self.schedule_status(&schedule))
            .when(self.controls_enabled, |el| {
                el.tab_index(0)
                    .cursor_pointer()
                    .hover(move |style| style.border_color(rgb(hover)))
                    .focus_visible(move |style| style.border_color(rgb(focus)))
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(status_hint).build(w, cx)
                    })
                    .on_click(self.cx.listener(|p, _, _, cx| {
                        p.model
                            .update(cx, |m, cx| m.act(A::OpenPopup(PopupKind::Status), cx))
                    }))
            });
        let name_button = Button::new("summary-name")
            .small()
            .icon(tabler("icons/tabler-pencil.svg"))
            .ghost()
            .accessibility_label(self.t("Ubah nama jadwal", "Edit schedule name"))
            .tooltip(self.t("Ubah nama jadwal", "Edit schedule name"))
            .disabled(!self.controls_enabled)
            .tab_stop(self.controls_enabled)
            .on_click(self.cx.listener(|p, _, _, cx| {
                p.model
                    .update(cx, |m, cx| m.act(A::OpenPopup(PopupKind::Name), cx))
            }));
        let body = stack()
            .p_5()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        stack()
                            .gap_1()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w(px(0.))
                                    .child(self.body_title(title).truncate())
                                    .child(name_button),
                            )
                            .child(self.note(if existing {
                                self.t(
                                    "Simpan jadwal untuk menerapkan perubahan.",
                                    "Save the schedule to apply changes.",
                                )
                            } else {
                                self.t(
                                    "Atur waktu dan tambah media, lalu simpan.",
                                    "Set the time and add media, then save.",
                                )
                            })),
                    )
                    .child(status),
            )
            .child(attributes);
        let mut rows = stack()
            .id("schedule-media-list")
            .role(gpui::Role::List)
            .aria_label(self.t(
                "Daftar media. Seret baris atau gunakan panah naik dan turun.",
                "Media list. Drag a row or use its up and down arrows.",
            ))
            .gap_0();
        if schedule.media.is_empty() {
            rows = rows.child(
                div()
                    .relative()
                    .py_2()
                    .when(
                        self.playlist_pulse.is_active()
                            && matches!(
                                self.playlist_cue,
                                Some(PlaylistFeedback::Removed { neighbor: None, .. })
                            ),
                        |empty| {
                            empty.child(playlist_transition(
                                self.playlist_pulse.clone(),
                                self.ink.accent,
                                true,
                            ))
                        },
                    )
                    .child(self.note(self.t(
                        "Belum ada media. Tambah berkas atau bunyi bawaan.",
                        "No media yet. Add a file or a built-in chime.",
                    ))),
            );
        } else {
            rows = rows.border_t_1().border_color(rgb(self.ink.border));
        }
        for (i, item) in schedule.media.iter().enumerate() {
            let Some(&key) = self.m.playlist_keys.get(i) else {
                continue;
            };
            let revision = self.m.playlist_revision;
            let track_focus = self.playlist_focus.get(&key);
            let hover = self.ink.hover;
            let accent = self.ink.accent;
            let surface = self.ink.surface;
            let payload = DraggedTrack {
                key,
                revision,
                title: item.title().to_owned(),
                background: self.ink.card,
                foreground: self.ink.fg,
                accent,
            };
            let media_role = self.t("media", "track");
            let accessible =
                |name: &str| format!("{name} · {media_role} {} · {}", i + 1, item.title());
            let body_drag = div()
                .id(("media-row-surface", key))
                .flex_1()
                .min_w(px(0.))
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_2()
                .child(
                    self.mono(format!("{:02}", i + 1))
                        .text_color(rgb(self.ink.muted))
                        .flex_none(),
                )
                .child(
                    flex()
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(item.title().to_owned()),
                        )
                        .child(
                            self.note(format!(
                                "{}% · {}×{}",
                                volume_percent(item.volume),
                                item.loop_count.max(1),
                                if item.path.starts_with("/media/") {
                                    self.t(" · Bunyi bawaan", " · Built-in chime")
                                } else {
                                    ""
                                },
                            ))
                            .text_size(px(12.))
                            .truncate(),
                        ),
                )
                .when(self.controls_enabled, |el| {
                    el.cursor_grab()
                        .hover(move |style| style.bg(rgb(hover)))
                        .on_drag(payload, |data, _, _, cx| cx.new(|_| data.clone()))
                });
            rows = rows.child(
                div()
                    .id(("playlist-row", key))
                    .role(gpui::Role::ListItem)
                    .flex()
                    .items_stretch()
                    .min_w(px(0.))
                    .border_b_1()
                    .border_color(rgb(self.ink.border))
                    .when(self.controls_enabled, |row| {
                        row.drag_over(move |style, data: &DraggedTrack, _, _| {
                            if data.key != key && data.revision == revision {
                                style.border_color(rgb(accent)).bg(rgb(surface))
                            } else {
                                style
                            }
                        })
                        .on_drop(self.cx.listener(
                            move |p, data: &DraggedTrack, _, cx| {
                                p.model.update(cx, |m, cx| {
                                    m.move_from_drop(data.revision, data.key, key, cx)
                                });
                            },
                        ))
                    })
                    .child(
                        stack()
                            .gap_0()
                            .justify_center()
                            .flex_none()
                            .child(
                                self.icon_command(
                                    "track-up",
                                    accessible(self.t("Naik", "Move up")),
                                    "icons/tabler-chevron-up.svg",
                                    A::Track(i, TrackOp::Up),
                                    i > 0,
                                )
                                .when_some(track_focus, |button, focus| {
                                    button.track_focus(&focus.up)
                                }),
                            )
                            .child(
                                self.icon_command(
                                    "track-down",
                                    accessible(self.t("Turun", "Move down")),
                                    "icons/tabler-chevron-down.svg",
                                    A::Track(i, TrackOp::Down),
                                    i + 1 < schedule.media.len(),
                                )
                                .when_some(track_focus, |button, focus| {
                                    button.track_focus(&focus.down)
                                }),
                            ),
                    )
                    .child(body_drag)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .flex_none()
                            .child(
                                self.icon_command(
                                    "track-edit",
                                    accessible(self.t("Atur media", "Edit track")),
                                    "icons/tabler-settings.svg",
                                    A::OpenPopup(PopupKind::Track(i)),
                                    true,
                                )
                                .when_some(track_focus, |button, focus| {
                                    button.track_focus(&focus.edit)
                                }),
                            )
                            .child(
                                self.icon_command(
                                    "track-remove",
                                    accessible(self.t("Hapus media", "Remove track")),
                                    "icons/tabler-trash.svg",
                                    A::Track(i, TrackOp::Remove),
                                    true,
                                )
                                .when_some(track_focus, |button, focus| {
                                    button.track_focus(&focus.remove)
                                }),
                            ),
                    )
                    .when(
                        self.playlist_pulse.is_active()
                            && self.playlist_cue.and_then(PlaylistFeedback::target) == Some(key),
                        |row| {
                            row.relative().child(playlist_transition(
                                self.playlist_pulse.clone(),
                                self.ink.accent,
                                matches!(self.playlist_cue, Some(PlaylistFeedback::Removed { .. })),
                            ))
                        },
                    ),
            );
        }
        body.child(
            stack().gap_2().child(rows).child(
                line().child(
                    self.command(
                        "open-add-media",
                        self.t("Tambah Media", "Add Media"),
                        A::OpenPopup(PopupKind::Media),
                        true,
                    )
                    .icon(tabler("icons/tabler-plus.svg"))
                    .track_focus(self.add_media_focus),
                ),
            ),
        )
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
                self.command("edit-cancel", self.t("Tutup", "Close"), A::Cancel, true)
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

    fn icon_action_button(
        &self,
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        action: A,
    ) -> Button {
        Button::new(id)
            .icon(tabler(icon))
            .accessibility_label(label)
            .on_click(
                self.cx
                    .listener(move |p, _, _, cx| p.model.update(cx, |m, cx| m.act(action, cx))),
            )
    }

    fn button_hint(&self, id: &'static str, label: &'static str, button: Button) -> Stateful<Div> {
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

    fn transport_command(
        &self,
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        action: A,
    ) -> Stateful<Div> {
        let button = self
            .icon_action_button(id, label, icon, action)
            .small()
            .when(!matches!(action, A::Pause), |button| button.ghost());
        self.button_hint(id, label, button)
    }
    fn main_transport(&self, layout: DashboardLayout) -> Div {
        let mut dock = stack()
            .gap_1()
            .px(px(layout.inset()))
            .py_2()
            .flex_none()
            .bg(rgb(self.ink.card))
            .border_t_1()
            .border_color(rgb(self.ink.border));
        let activity = PlaybackActivity::from_queue(self.m.now.is_some(), self.m.paused);
        let Some(q) = self.m.now.as_ref() else {
            return dock.child(self.playback_status(activity));
        };
        let (position, duration) = self.m.progress;
        let paused = self.m.paused;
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
                            line()
                                .gap_1()
                                .flex_nowrap()
                                .child(self.playback_status(activity))
                                .child(
                                    self.note(format!(
                                        "· {} · {}/{}",
                                        q.schedule.title(),
                                        q.index + 1,
                                        q.schedule.media.len()
                                    ))
                                    .truncate(),
                                ),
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

    fn dashboard_heading(
        &self,
        title: &'static str,
        context: impl Into<String>,
        action: Option<Button>,
    ) -> Stateful<Div> {
        self.dashboard_heading_with(title, context, action.map(IntoElement::into_any_element))
    }

    fn dashboard_heading_with(
        &self,
        title: &'static str,
        context: impl Into<String>,
        action: Option<gpui::AnyElement>,
    ) -> Stateful<Div> {
        line()
            .id("dashboard-page-header")
            .justify_between()
            .gap_3()
            .child(
                stack()
                    .gap_1()
                    .child(
                        div()
                            .id("dashboard-page-title")
                            .role(gpui::Role::Heading)
                            .aria_level(1)
                            .child(self.body_title(title)),
                    )
                    .child(self.note(context)),
            )
            .when_some(action, |header, button| header.child(button))
    }

    fn schedule_scope_control(&self) -> Stateful<Div> {
        use ScheduleScope::{AllDays, Today};
        let segment = |scope, label: &'static str, id| {
            let selected = self.m.schedule_scope == scope;
            let focus = self.ink.focus;
            let hover = self.ink.hover;
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_toggled(if selected {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .tab_index(0)
                .cursor_pointer()
                .rounded_md()
                .border_1()
                .border_color(rgb(if selected {
                    self.ink.border
                } else {
                    self.ink.surface
                }))
                .bg(rgb(if selected {
                    self.ink.card
                } else {
                    self.ink.surface
                }))
                .text_color(rgb(if selected {
                    self.ink.accent
                } else {
                    self.ink.muted
                }))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_sm()
                .px_3()
                .py_1()
                .hover(move |style| style.bg(rgb(hover)))
                .focus_visible(move |style| style.border_color(rgb(focus)))
                .child(label)
                .on_click(self.cx.listener(move |p, _, _, cx| {
                    if p.model.read(cx).schedule_scope != scope {
                        p.list_scroll.set_offset(gpui::point(px(0.), px(0.)));
                        p.model
                            .update(cx, |m, cx| m.act(A::ScheduleScope(scope), cx));
                    }
                }))
        };
        line()
            .id("schedule-scope")
            .role(gpui::Role::Group)
            .aria_label(self.t("Filter jadwal berdasarkan hari", "Filter schedules by day"))
            .flex_none()
            .child(
                line()
                    .flex_nowrap()
                    .p(px(2.))
                    .gap(px(2.))
                    .rounded_md()
                    .bg(rgb(self.ink.surface))
                    .border_1()
                    .border_color(rgb(self.ink.border))
                    .child(segment(
                        Today,
                        self.t("Hari ini", "Today"),
                        "schedule-scope-today",
                    ))
                    .child(segment(
                        AllDays,
                        self.t("Semua Hari", "All days"),
                        "schedule-scope-all",
                    )),
            )
    }

    fn scheduled(&self, layout: DashboardLayout) -> Stateful<Div> {
        let schedules = &self.m.config.schedules;
        // The OS-local date is read at render time. The existing dashboard
        // heartbeat refreshes this across midnight even while playback is idle.
        let date = Local::now().date_naive();
        let scope = self.m.schedule_scope;
        let visible = schedules
            .iter()
            .enumerate()
            .filter(|(_, s)| scope.includes(s, date));
        let count = visible.clone().count();
        let count_label = format!(
            "{count} {}",
            self.t("jadwal", if count == 1 { "schedule" } else { "schedules" })
        );
        let header_actions = line()
            .flex_none()
            .flex_nowrap()
            .gap_3()
            .child(self.schedule_scope_control())
            .child(
                self.command(
                    "list-new",
                    self.t("Tambah Jadwal", "Add Schedule"),
                    A::New,
                    true,
                )
                .icon(tabler("icons/tabler-plus.svg"))
                .primary()
                .h(px(38.)),
            );
        let mut root = dashboard_page(layout)
            .id("schedule-list")
            .track_scroll(self.list_scroll)
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(self.dashboard_heading_with(
                self.t("Jadwal", "Schedules"),
                count_label,
                Some(header_actions.into_any_element()),
            ))
            .child(self.next_schedule());
        if schedules.is_empty() {
            return root
                .child(self.rule())
                .child(self.note(self.t(
                    "Belum ada jadwal. Pilih waktu, hari, dan media, atau impor jadwal lama.",
                    "No schedules yet. Choose the time, days and media, or import an existing schedule.",
                )))
                .child(line().child(self.command(
                    "list-import", self.t("Impor jadwal lama…", "Import existing schedules…"),
                    A::Import, true,
                ).icon(tabler("icons/tabler-folder-open.svg"))));
        }
        if count == 0 {
            return root.child(self.rule()).child(self.note(self.t(
                "Tidak ada jadwal hari ini. Pilih Semua Hari untuk melihat jadwal lainnya.",
                "No schedules today. Choose All days to see your other schedules.",
            )));
        }
        for (i, schedule) in visible {
            let selected = self.m.inspected.as_deref() == Some(schedule.id.as_str());
            let count = schedule.media.len();
            let media = match count {
                0 => self.t("Tidak ada media", "No media").to_owned(),
                1 => format!(
                    "{} · {}",
                    self.t("1 media", "1 track"),
                    schedule.media[0].title()
                ),
                _ => format!(
                    "{count} {} · {} +{}",
                    self.t("media", "tracks"),
                    schedule.media[0].title(),
                    count - 1
                ),
            };
            let state = self.schedule_state(schedule);
            let hover = self.ink.hover;
            let focus = self.ink.focus;
            let meta = format!(
                "{} · {}",
                self.days_text(schedule),
                self.schedule_repeat_text(schedule)
            );
            let title = div()
                .id(format!("schedule-title-{}", schedule.id))
                .when_some(self.row_focus.get(&schedule.id), |row, focus| {
                    row.track_focus(focus)
                })
                .tab_index(0)
                .role(gpui::Role::Button)
                .aria_selected(selected)
                .aria_label(format!(
                    "{} · {} · {} · {} · {} · {}",
                    self.t("Rincian jadwal", "Schedule details"),
                    schedule.title(),
                    schedule.time,
                    meta,
                    media,
                    self.dashboard_state_label(state),
                ))
                .cursor_pointer()
                .flex()
                .flex_1()
                .items_start()
                .gap_3()
                .px_2()
                .py_1()
                .min_w(px(0.))
                .border_1()
                .rounded_md()
                .border_color(rgba(0x00000000))
                .hover(move |state| state.bg(rgb(hover)))
                .focus_visible(move |state| state.border_color(rgb(focus)))
                .child(self.dashboard_schedule_clock(schedule, state))
                .child(
                    stack()
                        .flex_1()
                        .gap_0()
                        .line_height(px(18.))
                        .child(
                            div()
                                .truncate()
                                .h(px(SCHEDULE_ROW_TITLE_HEIGHT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(16.))
                                .child(schedule.title().to_owned()),
                        )
                        .child(self.note(meta).truncate())
                        .child(self.note(media).truncate()),
                )
                .on_click(self.cx.listener(move |p, _, _, cx| {
                    p.model.update(cx, |m, cx| m.act(A::Details(i), cx))
                }));
            root = root.child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(if selected {
                        self.ink.accent
                    } else {
                        self.ink.border
                    }))
                    .bg(rgb(self.ink.card))
                    .child(title)
                    .child(
                        div()
                            .pt(px(5.))
                            .pr_1()
                            .flex_none()
                            .child(self.dashboard_schedule_actions(i, schedule)),
                    ),
            );
        }
        root
    }

    fn draft_exit(&self, intent: DiscardFor) -> Div {
        let (question, accept) = match intent {
            DiscardFor::Close => (
                self.t(
                    "Tutup jendela dan buang perubahan yang belum disimpan?",
                    "Close the window and discard unsaved changes?",
                ),
                self.t("Buang perubahan", "Discard changes"),
            ),
            DiscardFor::Quit => (
                self.t(
                    "Keluar dari SIPUTAR dan buang perubahan yang belum disimpan?",
                    "Quit SIPUTAR and discard unsaved changes?",
                ),
                self.t("Buang dan keluar", "Discard and quit"),
            ),
        };
        stack()
            .gap_2()
            .px_5()
            .py_3()
            .bg(rgb(self.ink.paused_bg))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(self.ink.paused_fg))
                    .child(question),
            )
            .child(
                line()
                    .child(
                        self.command(
                            "keep-draft",
                            self.t("Lanjutkan mengedit", "Keep editing"),
                            A::KeepEditing,
                            true,
                        )
                        .primary(),
                    )
                    .child(
                        self.command("discard-draft", accept, A::DiscardDraft, true)
                            .danger(),
                    ),
            )
    }

    fn time_popup(&self) -> Div {
        let mut time = stack().gap_2();
        if let Some(editor) = self.schedule_time {
            let label = self.t(
                "Waktu setempat (24 jam, dengan detik)",
                "Local time (24-hour, with seconds)",
            );
            time = time
                .child(self.note(label))
                .child(
                    line()
                        .id("schedule-time-control")
                        .role(gpui::Role::Group)
                        .aria_label(label)
                        .child(self.summary_icon("icons/tabler-clock.svg"))
                        .child(TimeField::new(&editor.field).w(px(136.))),
                )
                .child(self.note(self.t(
                    "Ketik angka, atau gunakan tombol panah.",
                    "Type digits or use the arrow keys.",
                )));
        }
        time
    }

    fn days_popup(&self) -> Div {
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

        stack()
            .gap_3()
            .child(self.note(self.t(
                "Pilih hari jadwal ini diputar.",
                "Choose which days this schedule runs.",
            )))
            .child(days)
    }

    fn reminders_popup(&self) -> Div {
        let mut reminders = line();
        for n in [1, 5, 10, 15, 30] {
            let selected = self
                .m
                .draft
                .notifications
                .iter()
                .any(|x| x.offset_minutes == n);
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
        if !self.m.draft.notifications.is_empty() {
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

        stack()
            .gap_3()
            .child(self.note(self.t(
                "Tampilkan pengingat sebelum pemutaran.",
                "Show a reminder before playback.",
            )))
            .child(reminders)
    }

    fn repeat_stepper(
        &self,
        value: String,
        track: bool,
        up: (A, bool),
        down: (A, bool),
    ) -> Stateful<Div> {
        let (name, more, fewer) = if track {
            (
                self.t("Ulang media", "Track repeat"),
                self.t("Tambah pengulangan media", "More track repeats"),
                self.t("Kurangi pengulangan media", "Fewer track repeats"),
            )
        } else {
            (
                self.t("Ulang daftar putar", "Playlist repeat"),
                self.t("Tambah pengulangan daftar", "More playlist passes"),
                self.t("Kurangi pengulangan daftar", "Fewer playlist passes"),
            )
        };
        stack()
            .id("repeat-stepper")
            .role(gpui::Role::Group)
            .aria_label(name)
            .items_center()
            .flex_none()
            .gap_0()
            .child(self.icon_command("repeat-up", more, "icons/tabler-chevron-up.svg", up.0, up.1))
            .child(
                self.mono(value)
                    .min_w(px(60.))
                    .py_2()
                    .px_2()
                    .text_center()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(self.ink.border))
                    .bg(rgb(self.ink.surface)),
            )
            .child(self.icon_command(
                "repeat-down",
                fewer,
                "icons/tabler-chevron-down.svg",
                down.0,
                down.1,
            ))
    }

    fn repeat_popup(&self) -> Div {
        let count = self.m.draft.loop_count;
        stack()
            .gap_3()
            .child(self.note(self.t(
                "Berapa kali seluruh daftar diputar setiap kali jadwal berjalan.",
                "How many times the whole playlist plays each time the schedule runs.",
            )))
            .child(
                line()
                    .gap_3()
                    .child(self.repeat_stepper(
                        if count == 0 {
                            "∞".to_owned()
                        } else {
                            format!("{count}×")
                        },
                        false,
                        (A::Repeat(1), count > 0 && count < u32::MAX),
                        (A::Repeat(-1), count > 1),
                    ))
                    .child(self.button(
                        if count == 0 {
                            self.t("Batasi pengulangan", "Use a repeat count")
                        } else {
                            self.t("Terus-menerus", "Repeat forever")
                        },
                        A::Forever,
                        count == 0,
                    )),
            )
    }

    fn status_popup(&self) -> Div {
        let enabled = self.m.draft.enabled;
        stack()
            .gap_3()
            .child(self.note(self.t(
                "Jadwal nonaktif tidak diputar otomatis. Pratinjau tetap bisa digunakan.",
                "An off schedule won't play automatically. You can still preview its playlist.",
            )))
            .child(
                line()
                    .child(
                        self.command(
                            "status-on",
                            self.t("Aktif", "On"),
                            A::SetDraftEnabled(true),
                            true,
                        )
                        .icon(tabler("icons/tabler-bell-ringing.svg"))
                        .selected(enabled)
                        .toggled(enabled),
                    )
                    .child(
                        self.command(
                            "status-off",
                            self.t("Nonaktif", "Off"),
                            A::SetDraftEnabled(false),
                            true,
                        )
                        .icon(tabler("icons/tabler-bell-off.svg"))
                        .selected(!enabled)
                        .toggled(!enabled),
                    ),
            )
    }

    fn media_drop_zone(&self) -> Button {
        let label = self.t("Pilih berkas…", "Choose files…");
        let hint = self.t(
            "atau seret berkas audio dan video ke sini",
            "or drop audio and video files here",
        );
        let neutral = self.ink.file_chooser;
        let accent = self.ink.accent;
        self.command("choose-local-media", label, A::AddFiles, true)
            .accessibility_label(format!("{label} {hint}"))
            .custom(
                ButtonCustomVariant::new(self.cx)
                    .color(rgb(neutral.border).into())
                    .foreground(rgb(self.ink.fg).into())
                    .hover(rgb(neutral.hover).into())
                    .active(rgb(neutral.pressed).into()),
            )
            .w_full()
            .h(px(82.))
            .border_1()
            .border_dashed()
            .bg(rgb(neutral.bg))
            .drag_over(move |style, _: &ExternalPaths, _, _| {
                style
                    .bg(rgb(neutral.hover))
                    .border_color(rgb(accent))
                    .border_2()
            })
            .on_drop(self.cx.listener(move |p, paths: &ExternalPaths, _, cx| {
                p.model.update(cx, |m, cx| {
                    m.stage_local_media(paths.paths().iter().cloned(), cx)
                });
            }))
            .icon(tabler("icons/tabler-folder-open.svg"))
            .label("")
            .child(
                stack()
                    .gap_1()
                    .items_start()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(self.ink.muted))
                            .child(hint),
                    ),
            )
    }

    fn media_popup(&self) -> Div {
        let mut choices = line();
        for (i, (name, _)) in CHIMES.iter().enumerate() {
            choices = choices.child(self.command(
                ("popup-chime", i),
                name.trim_end_matches(".mp3"),
                A::Chime(i),
                true,
            ));
        }
        stack().gap_3().child(self.media_drop_zone()).child(
            stack()
                .gap_1()
                .child(self.title(self.t("Bunyi bawaan", "Built-in chimes")))
                .child(choices),
        )
    }

    fn pending_media_count(&self, count: usize) -> String {
        format!(
            "{count} {}",
            self.t("media", if count == 1 { "item" } else { "items" })
        )
    }

    fn pending_media_queue(&self, pending: &[Track]) -> Div {
        let title = self.t("Siap ditambahkan", "Ready to add");
        let count = self.pending_media_count(pending.len());
        let focus = self.ink.focus;
        let listen_scroll = self.media_queue_scroll.clone();
        let scrollable = pending.len() > 3;
        let roster = div()
            .id("pending-media-list")
            .role(gpui::Role::List)
            .aria_label(self.t("Media yang siap ditambahkan", "Items ready to add"))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(self.media_queue_scroll)
            .max_h(px(69.))
            .pr(px(12.))
            .rounded_sm()
            .border_1()
            .border_color(rgba(0x00000000))
            .when(scrollable, |list| {
                list.tab_index(0)
                    .focus_visible(move |s| s.border_color(rgb(focus)))
                    .on_key_down(move |event, window, cx| {
                        let mut pos = listen_scroll.offset();
                        let limit = -listen_scroll.max_offset().y;
                        pos.y = match event.keystroke.key.as_str() {
                            "up" => (pos.y + px(22.)).min(px(0.)),
                            "down" => (pos.y - px(22.)).max(limit),
                            "home" => px(0.),
                            "end" => limit,
                            _ => return,
                        };
                        listen_scroll.set_offset(pos);
                        window.refresh();
                        cx.stop_propagation();
                    })
            })
            .children(pending.iter().enumerate().map(|(i, track)| {
                let name = track.title().to_owned();
                div()
                    .id(("pending-file", i))
                    .role(gpui::Role::ListItem)
                    .aria_label(name.clone())
                    .h(px(22.))
                    .flex_none()
                    .truncate()
                    .text_sm()
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(name.clone()).build(window, cx)
                    })
                    .child(track.title().to_owned())
            }));
        stack()
            .mx_4()
            .mb_3()
            .px_3()
            .py_2()
            .gap_1()
            .flex_none()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.ink.accent))
            .bg(rgb(self.ink.surface))
            .when(self.feedback_pulse.is_active(), |card| {
                card.relative().child(feedback_tint(
                    self.feedback_pulse.clone(),
                    feedback_motion::READY_DURATION,
                    self.ink.accent,
                    5.,
                    0.19,
                ))
            })
            .child(
                div()
                    .id("pending-media-status")
                    .role(gpui::Role::Status)
                    .aria_label(format!("{title} · {count}"))
                    .when(scrollable, |row| {
                        row.aria_description(self.t(
                            "Gulir daftar untuk melihat semua media.",
                            "Scroll the list to see all items.",
                        ))
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        line()
                            .flex_nowrap()
                            .child(
                                self.summary_icon("icons/tabler-list-details.svg")
                                    .text_color(rgb(self.ink.accent)),
                            )
                            .child(self.title(title).text_size(px(15.))),
                    )
                    .child(
                        self.note(count)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(self.ink.accent)),
                    ),
            )
            .child(div().relative().child(roster).when(scrollable, |row| {
                row.child(Scrollbar::vertical(self.media_queue_scroll).viewport_from_layout())
            }))
    }

    fn track_popup(&self, index: usize) -> Div {
        let Some(track) = self.m.draft.media.get(index) else {
            return stack();
        };
        let act = |op| A::Track(index, op);
        let volume_label = self.t("Volume media", "Track volume");
        stack()
            .gap_3()
            .child(self.note(track.title().to_owned()).truncate())
            .child(
                stack()
                    .gap_1()
                    .child(
                        line()
                            .justify_between()
                            .child(self.title(self.t("Volume", "Volume")))
                            .child(self.mono(format!("{}%", volume_percent(track.volume)))),
                    )
                    .when_some(self.track_volume, |body, editor| {
                        body.child(
                            div().px_2().child(
                                Slider::new(&editor.slider)
                                    .w_full()
                                    .bg(rgb(PRIMARY))
                                    .text_color(rgb(self.ink.accent))
                                    .accessibility_label(volume_label),
                            ),
                        )
                    }),
            )
            .child(
                stack()
                    .gap_1()
                    .child(self.title(self.t("Ulang media", "Track repeat")))
                    .child(self.repeat_stepper(
                        format!("{}×", track.loop_count.max(1)),
                        true,
                        (act(TrackOp::More), track.loop_count < u32::MAX),
                        (act(TrackOp::Less), track.loop_count > 1),
                    )),
            )
            .child(
                line()
                    .child(
                        self.command(
                            "replace-track",
                            self.t("Ganti berkas…", "Replace file…"),
                            act(TrackOp::Replace),
                            true,
                        )
                        .icon(tabler("icons/tabler-folder-open.svg")),
                    )
                    .child(
                        self.command(
                            "preview-track",
                            self.t("Pratinjau media", "Preview track"),
                            act(TrackOp::Preview),
                            true,
                        )
                        .ghost(),
                    ),
            )
    }

    fn popup_overlay(&self, focus: &FocusHandle, height: f32, scale: f32) -> Option<Stateful<Div>> {
        let mut media_queue = None;
        let (title, body, actions, width) = if let Some(intent) = self.m.discard_for {
            (
                self.t("Perubahan belum disimpan", "Unsaved changes"),
                self.draft_exit(intent),
                None,
                500.,
            )
        } else {
            let popup = self.m.popup.as_ref()?;
            let (title, body, width) = match popup.kind {
                PopupKind::Name => (
                    self.t("Nama jadwal", "Schedule name"),
                    stack()
                        .gap_2()
                        .child(self.note(self.t(
                            "Opsional. Biarkan kosong agar waktu tampil sebagai nama.",
                            "Optional. Leave it blank to show the time as the name.",
                        )))
                        .child(self.m.name.clone()),
                    425.,
                ),
                PopupKind::Time => (
                    self.t("Waktu pemutaran", "Playback time"),
                    self.time_popup(),
                    425.,
                ),
                PopupKind::Days => (
                    self.t("Hari pemutaran", "Days to play"),
                    self.days_popup(),
                    465.,
                ),
                PopupKind::Repeat => (
                    self.t("Ulang daftar putar", "Playlist repeat"),
                    self.repeat_popup(),
                    400.,
                ),
                PopupKind::Reminders => (
                    self.t("Pengingat", "Reminders"),
                    self.reminders_popup(),
                    410.,
                ),
                PopupKind::Status => (
                    self.t("Status jadwal", "Schedule status"),
                    self.status_popup(),
                    400.,
                ),
                PopupKind::Media => (
                    self.t("Tambah Media", "Add Media"),
                    self.media_popup(),
                    560.,
                ),
                PopupKind::Track(i) => (
                    self.t("Atur media", "Edit track"),
                    self.track_popup(i),
                    560.,
                ),
            };
            let pending = self
                .m
                .draft
                .media
                .get(popup.before.media.len()..)
                .unwrap_or_default();
            let is_media = popup.kind == PopupKind::Media;
            if is_media && !pending.is_empty() {
                media_queue = Some(self.pending_media_queue(pending));
            }
            let apply_label = if is_media {
                if pending.is_empty() {
                    self.t("Tambahkan media", "Add media").to_owned()
                } else {
                    format!(
                        "{} {}",
                        self.t("Tambahkan", "Add"),
                        self.pending_media_count(pending.len())
                    )
                }
            } else {
                self.t("Terapkan", "Apply").to_owned()
            };
            let show_hint = is_media && !pending.is_empty();
            let actions = line()
                .when(show_hint, |footer| footer.justify_between())
                .when(!show_hint, |footer| footer.justify_end())
                .flex_none()
                .p_3()
                .border_t_1()
                .border_color(rgb(self.ink.border))
                .when(show_hint, |footer| {
                    footer.child(
                        self.note(self.t(
                            "Simpan jadwal setelah menambahkan.",
                            "Save the schedule after adding.",
                        ))
                        .text_size(px(12.)),
                    )
                })
                .child(
                    line()
                        .flex_none()
                        .justify_end()
                        .child(
                            self.command(
                                "popup-cancel",
                                self.t("Batal", "Cancel"),
                                A::CancelPopup,
                                true,
                            )
                            .ghost(),
                        )
                        .child(
                            self.command(
                                "popup-apply",
                                apply_label,
                                A::ApplyPopup,
                                !is_media || !pending.is_empty(),
                            )
                            .primary()
                            .when(is_media, |button| {
                                button.icon(tabler("icons/tabler-plus.svg"))
                            }),
                        ),
                );
            (title, body, Some(actions), width)
        };
        let dismiss = if self.m.discard_for.is_some() {
            A::KeepEditing
        } else {
            A::CancelPopup
        };
        Some(
            div()
                .id("schedule-overlay")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .child(
                    div()
                        .id("schedule-modal-scrim")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(rgba(0x00000070))
                        .on_click(self.cx.listener(move |p, _, _, cx| {
                            p.model.update(cx, |m, cx| m.act(dismiss, cx));
                        })),
                )
                .child(
                    div()
                        .id("schedule-modal")
                        // A sibling backdrop handles outside clicks only. The
                        // card masks it, including blank space and file drops.
                        .occlude()
                        .track_focus(focus)
                        .tab_group()
                        .role(gpui::Role::Dialog)
                        .aria_label(title)
                        .w(relative(scale))
                        .max_w(px(width * scale))
                        .max_h(px((height - 34.).max(260.) * scale))
                        .flex()
                        .flex_col()
                        .rounded_lg()
                        .shadow_lg()
                        .border_1()
                        .border_color(rgb(self.ink.border))
                        .bg(rgb(self.ink.card))
                        .child(
                            div()
                                .p(px(16. * scale))
                                .flex_none()
                                .child(self.body_title(title)),
                        )
                        .when_some(media_queue, |dialog, queue| dialog.child(queue))
                        .child(
                            div()
                                .id("schedule-modal-body")
                                .min_h(px(0.))
                                .overflow_y_scroll()
                                .px(px(16. * scale))
                                .pb(px(12. * scale))
                                .child(body)
                                .child(self.feedback()),
                        )
                        .when_some(actions, |dialog, footer| dialog.child(footer)),
                ),
        )
    }

    fn settings_group(
        &self,
        id: &'static str,
        title: &'static str,
        glyph: &'static str,
        rows: impl IntoIterator<Item = Div>,
    ) -> Stateful<Div> {
        stack()
            .id(id)
            .gap_2()
            .role(gpui::Role::Group)
            .aria_label(title)
            .child(
                line()
                    .id("settings-heading")
                    .role(gpui::Role::Heading)
                    .aria_level(2)
                    .aria_label(title)
                    .gap_2()
                    .child(self.summary_icon(glyph).size(px(17.)))
                    .child(self.title(title).text_size(px(17.))),
            )
            .child(
                stack()
                    .gap_0()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(self.ink.border))
                    .bg(rgb(self.ink.card))
                    .children(rows.into_iter().enumerate().map(|(index, row)| {
                        row.when(index > 0, |row| {
                            row.border_t_1().border_color(rgb(self.ink.border))
                        })
                    })),
            )
    }

    fn settings_row(
        &self,
        caption: &'static str,
        detail: Option<Div>,
        actions: Option<Div>,
        compact: bool,
    ) -> Div {
        let information = stack()
            .gap_1()
            .flex_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(caption))
            .when_some(detail, |row, detail| row.child(detail.max_w(px(620.))));
        div()
            .flex()
            .px_4()
            .py_3()
            .min_w(px(0.))
            .when(compact, |row| row.flex_col().gap_2())
            .when(!compact, |row| row.items_center().gap_4())
            .child(information)
            .when_some(actions, |row, actions| {
                row.child(actions.when(!compact, |right| right.flex_none().max_w(px(380.))))
            })
    }

    fn settings_choice(
        &self,
        id: &'static str,
        label: &'static str,
        action: A,
        selected: bool,
        glyph: Option<&'static str>,
    ) -> Button {
        self.command(id, label, action, true)
            .ghost()
            .when(selected, |button| button.primary())
            .toggled(selected)
            .when_some(glyph, |button, path| button.icon(tabler(path)))
    }

    fn settings_path(&self, id: &'static str, path: String) -> Div {
        div().child(
            self.mono(path.clone())
                .id(id)
                .role(gpui::Role::Label)
                .aria_label(path.clone())
                .truncate()
                .text_size(px(12.))
                .text_color(rgb(self.ink.muted))
                .tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(path.clone()).build(window, cx)
                }),
        )
    }

    fn settings_background(&self, compact: bool) -> Div {
        #[cfg(target_os = "macos")]
        {
            self.settings_row(
                self.t("Bar menu Mac", "Mac menu bar"),
                Some(self.note(self.t(
                    "Tutup jendela untuk tetap menjalankan jadwal. Buka SIPUTAR secara manual setelah masuk, atau tekan ⌘Q untuk keluar.",
                    "Close the window to keep schedules running. Open SIPUTAR manually after signing in, or press ⌘Q to quit.",
                ))),
                None,
                compact,
            )
        }
        #[cfg(windows)]
        {
            let enabled = self.m.config.settings.run_on_startup;
            self.settings_row(
                self.t("Mulai saat masuk Windows", "Start at Windows sign-in"),
                Some(self.note(self.t(
                    "Mulai di tray. Jeda penjadwal di aplikasi lama agar tidak memutar dua kali.",
                    "Start in the tray. Pause scheduling in the old app to avoid playing announcements twice.",
                ))),
                Some(line().child(
                    self.command(
                        "settings-startup",
                        if enabled { self.t("Aktif", "On") } else { self.t("Nonaktif", "Off") },
                        A::Startup,
                        true,
                    )
                    .outline()
                    .accessibility_label(if enabled {
                        self.t("Mulai saat masuk Windows: aktif", "Start at Windows sign-in: on")
                    } else {
                        self.t("Mulai saat masuk Windows: nonaktif", "Start at Windows sign-in: off")
                    })
                    .toggled(enabled),
                )),
                compact,
            )
        }
    }

    fn settings(&self, layout: DashboardLayout) -> Div {
        let s = &self.m.config.settings;
        let compact = layout.settings_compact();
        let theme = |id, label, value, glyph| {
            self.settings_choice(id, label, A::Theme(value), s.theme == value, Some(glyph))
        };
        let locale = |id, label, value| {
            self.settings_choice(
                id,
                label,
                A::Locale(value),
                language(&s.language) == value,
                None,
            )
        };
        let choices = || {
            line()
                .gap_1()
                .p_1()
                .rounded_md()
                .border_1()
                .border_color(rgb(self.ink.border))
                .bg(rgb(self.ink.bg))
        };
        let appearance = self.settings_group(
            "settings-appearance",
            self.t("Tampilan dan bahasa", "Appearance and language"),
            "icons/tabler-language.svg",
            [
                self.settings_row(
                    self.t("Tema", "Theme"),
                    Some(self.note(self.t(
                        "Pilih tema aplikasi atau ikuti sistem.",
                        "Use an app theme or follow the system.",
                    ))),
                    Some(
                        choices()
                            .child(theme(
                                "settings-theme-auto",
                                self.t("Sistem", "System"),
                                "auto",
                                "icons/tabler-device-desktop.svg",
                            ))
                            .child(theme(
                                "settings-theme-light",
                                self.t("Terang", "Light"),
                                "light",
                                "icons/tabler-sun.svg",
                            ))
                            .child(theme(
                                "settings-theme-dark",
                                self.t("Gelap", "Dark"),
                                "dark",
                                "icons/tabler-moon.svg",
                            )),
                    ),
                    compact,
                ),
                self.settings_row(
                    self.t("Bahasa aplikasi", "App language"),
                    None,
                    Some(
                        choices()
                            .child(locale("settings-locale-id", "Bahasa Indonesia", "id"))
                            .child(locale("settings-locale-en", "English", "en")),
                    ),
                    compact,
                ),
            ],
        );
        let audio = self.settings_group(
            "settings-audio",
            self.t("Pembuatan audio", "Audio generation"),
            "icons/tabler-wave-sine.svg",
            [
                self.settings_row(
                    self.t("Kunci API ElevenLabs", "ElevenLabs API key"),
                    Some(self.note(if cfg!(target_os = "macos") {
                        self.t(
                            "Disimpan di Rantai Kunci macOS, tidak di cadangan.",
                            "Stored in macOS Keychain, not in backups.",
                        )
                    } else {
                        self.t(
                            "Disimpan di Windows Credential Manager, tidak di cadangan.",
                            "Stored in Windows Credential Manager, not in backups.",
                        )
                    })),
                    Some(
                        line()
                            .child(
                                self.command(
                                    "settings-set-key",
                                    self.t("Atur kunci…", "Set key…"),
                                    A::SetCredential,
                                    !self.m.busy,
                                )
                                .outline(),
                            )
                            .child(
                                self.command(
                                    "settings-copy-key",
                                    self.t("Salin kunci lama…", "Copy old key…"),
                                    A::OldCredential,
                                    !self.m.busy,
                                )
                                .ghost(),
                            )
                            .child(
                                self.command(
                                    "settings-remove-key",
                                    self.t("Hapus kunci…", "Remove key…"),
                                    A::ForgetCredential,
                                    !self.m.busy,
                                )
                                .danger()
                                .outline()
                                .text_color(rgb(self.ink.alarm)),
                            ),
                    ),
                    compact,
                ),
                self.settings_row(
                    self.t("Folder rekaman", "Recordings folder"),
                    Some(
                        self.settings_path(
                            "settings-recordings-path",
                            speech::folder(s, &self.m.profile.root)
                                .display()
                                .to_string(),
                        ),
                    ),
                    Some(
                        line()
                            .child(
                                self.command(
                                    "settings-choose-folder",
                                    self.t("Pilih folder…", "Choose folder…"),
                                    A::PickFolder,
                                    true,
                                )
                                .outline(),
                            )
                            .child(
                                self.command(
                                    "settings-open-folder",
                                    self.t("Buka folder", "Open folder"),
                                    A::OpenFolder,
                                    true,
                                )
                                .ghost(),
                            ),
                    ),
                    compact,
                ),
            ],
        );
        let backups = self.settings_group(
            "settings-data",
            self.t("Profil dan cadangan", "Profile and backups"),
            "icons/tabler-database.svg",
            [
                self.settings_row(
                    self.t("Folder profil", "Profile folder"),
                    Some(self.settings_path("settings-profile-path", self.m.profile.root.display().to_string())),
                    None,
                    compact,
                ),
                self.settings_row(
                    self.t("Jadwal dan pengaturan", "Schedules and preferences"),
                    Some(self.note(self.t(
                        "Termasuk dalam cadangan JSON. Berkas media dan kunci API tidak disalin; impor tidak mengubah berkas asal.",
                        "Included in JSON backups. Media files and API keys aren’t copied; importing leaves the source file untouched.",
                    ))),
                    Some(line()
                        .child(self.command("settings-import", self.t("Impor JSON…", "Import JSON…"), A::Import, true).outline())
                        .child(self.command("settings-export", self.t("Cadangkan JSON…", "Export backup…"), A::Backup, true).outline())),
                    compact,
                ),
            ],
        );
        dashboard_page(layout)
            .child(self.dashboard_heading(
                self.t("Pengaturan", "Settings"),
                self.t(
                    "Tampilan, audio, dan cadangan.",
                    "Appearance, audio, and backups.",
                ),
                None,
            ))
            .child(appearance)
            .child(self.settings_group(
                "settings-background",
                self.t("Latar belakang", "Background operation"),
                "icons/tabler-settings.svg",
                [self.settings_background(compact)],
            ))
            .child(audio)
            .child(backups)
            .child(self.note(format!(
                "SIPUTAR Native · {} · {}",
                env!("CARGO_PKG_VERSION"),
                if cfg!(target_os = "macos") {
                    "macOS · Apple Silicon"
                } else {
                    "Windows x64"
                }
            )))
    }

    fn speech_heading(&self, text: impl Into<String>) -> Div {
        self.title(text).text_size(px(15.))
    }

    fn speech_models(&self) -> Div {
        let m = self.m;
        let mut buttons = line().gap_1();
        for &(name, label) in speech_protocol::MODELS {
            let offered = m.speech_model(name).is_some();
            let checked = m.config.settings.last_selected_model_id == name;
            buttons = buttons.child(
                self.command(
                    gpui::SharedString::from(format!("speech-model-{name}")),
                    label,
                    A::Model(name),
                    offered && !m.busy,
                )
                .when(checked && offered, |button| button.primary())
                .when(!checked || !offered, |button| button.outline())
                .toggled(checked),
            );
        }
        stack()
            .gap_2()
            .child(self.speech_heading(self.t("Model", "Model")))
            .child(buttons)
            .child(
                self.note(self.t(
                    "Flash v2.5 biasanya memakai lebih sedikit kredit.",
                    "Flash v2.5 typically uses fewer credits.",
                ))
                .text_size(px(12.)),
            )
    }

    fn speech_voice(&self) -> Div {
        let m = self.m;
        let selected = m.selected_speech_model();
        let unsupported = m
            .voice()
            .is_some_and(|i| selected.is_some_and(|spec| !spec.supports_voice(&m.voices[i])));
        let placeholder = if m.voices.is_empty() {
            self.t("Belum ada suara", "No voices loaded")
        } else if m.config.settings.last_selected_voice_id.is_empty() {
            self.t("Pilih suara…", "Choose a voice…")
        } else {
            self.t("Suara tersimpan tidak tersedia", "Saved voice unavailable")
        };
        let no_matches = self.t("Tidak ada suara yang cocok.", "No matching voices.");
        let voice = stack()
            .gap_1()
            .min_w(px(0.))
            .when_some(self.voice_picker, |stack, picker| {
                stack.child(
                    Select::new(picker)
                        .id("speech-voice-picker")
                        .accessibility_label(self.t("Suara ElevenLabs", "ElevenLabs voice"))
                        .placeholder(placeholder)
                        .search_placeholder(
                            self.t("Cari nama atau ID suara…", "Search voice name or ID…"),
                        )
                        .icon(tabler("icons/tabler-chevron-down.svg"))
                        .menu_max_h(px(192.))
                        .highlight_matches(true)
                        .disabled(m.voices.is_empty() || m.busy)
                        .empty(move |_, _| div().px_3().py_2().text_sm().child(no_matches))
                        .w_full(),
                )
            })
            .when(unsupported, |stack| {
                stack.child(self.note(self.t(
                    "Model ini tidak mendukung suara terpilih.",
                    "The selected model doesn’t support this voice.",
                )))
            });

        let mut langs = line().gap_1();
        for (code, label) in [("id", "Bahasa Indonesia"), ("en", "English")] {
            let supported = selected.is_some_and(|spec| spec.supports_language(code));
            let checked = language(&m.config.settings.last_selected_language) == code;
            langs = langs.child(
                self.command(
                    gpui::SharedString::from(format!("speech-language-{code}")),
                    label,
                    A::Language(code),
                    supported && !m.busy,
                )
                .when(checked && supported, |button| button.primary())
                .when(!checked || !supported, |button| button.outline())
                .toggled(checked),
            );
        }
        stack()
            .gap_2()
            .child(self.speech_heading(self.t("Suara", "Voice")))
            .child(voice)
            .child(self.speech_heading(self.t("Bahasa suara", "Speech language")))
            .child(langs)
    }

    fn speech_tuning(&self) -> Option<Div> {
        let m = self.m;
        let selected = m.selected_speech_model()?;
        if !selected.can_tune() {
            return Some(
                self.note(self.t(
                    "Eleven v3 memakai setelan suara bawaannya.",
                    "Eleven v3 uses its own voice defaults.",
                ))
                .text_size(px(12.)),
            );
        }
        let mut row = line().gap_3();
        for (id, label, key, value) in [
            (
                "stability",
                self.t("Stabilitas", "Stability"),
                Tune::Stability,
                m.stability,
            ),
            (
                "similarity",
                self.t("Kemiripan", "Similarity"),
                Tune::Similarity,
                m.similarity,
            ),
            ("speed", self.t("Kecepatan", "Speed"), Tune::Speed, m.speed),
        ] {
            row = row.child(
                line()
                    .gap_1()
                    .child(self.note(label))
                    .child(
                        self.command(
                            gpui::SharedString::from(format!("speech-tuning-minus-{id}")),
                            "−",
                            A::Tune(key, -5),
                            !m.busy,
                        )
                        .outline()
                        .accessibility_label(format!("{label} −5%")),
                    )
                    .child(self.mono(format!("{value}%")).text_size(px(13.)))
                    .child(
                        self.command(
                            gpui::SharedString::from(format!("speech-tuning-plus-{id}")),
                            "+",
                            A::Tune(key, 5),
                            !m.busy,
                        )
                        .outline()
                        .accessibility_label(format!("{label} +5%")),
                    ),
            );
        }
        Some(row)
    }

    fn speech_setup(&self) -> Div {
        let m = self.m;
        line()
            .justify_between()
            .gap_3()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.ink.border))
            .bg(rgb(self.ink.card))
            .child(stack().gap_1()
                .child(self.speech_heading(self.t("Siapkan ElevenLabs", "Set up ElevenLabs")))
                .child(self.note(self.t(
                    "Simpan kunci API, lalu muat model dan suara. Jika sudah punya kunci, langsung muat katalog.",
                    "Set an API key, then load models and voices. If your key is already saved, just load the catalog.",
                )).text_size(px(13.))))
            .child(line()
                .child(self.command("speech-key-button", self.t("Atur kunci…", "Set API key…"), A::SetCredential, !m.busy).outline())
                .child(self.command(
                    "speech-load-catalog",
                    if m.busy {self.t("Memuat…", "Loading…")} else {self.t("Muat model & suara", "Load models & voices")},
                    A::Refresh, !m.busy,
                ).primary()))
    }

    fn speech_credit_balance(&self) -> impl IntoElement {
        let m = self.m;
        let title = self.t("Sisa kredit paket", "Included credits left");
        let (percentage, fraction, color, track, tooltip) = match &m.quota {
            Some(balance) => {
                let remaining = balance.remaining();
                let limit = balance.character_limit;
                let fraction = if limit == 0 {
                    0.
                } else {
                    remaining as f32 / limit as f32
                };
                let percent = balance.remaining_percent();
                let percentage = if remaining > 0 && u128::from(remaining) * 100 < u128::from(limit)
                {
                    "<1%".to_owned()
                } else {
                    format!("{percent}%")
                };
                let label = if remaining == 0 {
                    self.t("Kredit paket habis", "No included credits left")
                } else if balance.is_low() {
                    self.t("Kredit paket hampir habis", "Low included credits")
                } else {
                    title
                };
                let state = if m.quota_updating {
                    self.t(
                        "Saldo terakhir · sedang diperbarui…",
                        "Last known balance · updating…",
                    )
                    .into()
                } else {
                    let checked = m
                        .quota_checked
                        .map(|time| time.format("%H:%M").to_string())
                        .unwrap_or_default();
                    if m.quota_stale {
                        format!(
                            "{} · {checked}",
                            self.t(
                                "Saldo terakhir · pembaruan gagal",
                                "Last known balance · refresh unavailable"
                            )
                        )
                    } else {
                        format!("{} {checked}", self.t("Diperiksa", "Checked"))
                    }
                };
                let color = if balance.is_low() {
                    self.ink.alarm
                } else {
                    self.ink.accent
                };
                let track = if balance.is_low() {
                    gpui::Hsla::from(rgb(self.ink.alarm)).opacity(0.29)
                } else {
                    rgb(self.ink.border).into()
                };
                let tooltip = format!("{label}: {remaining} / {limit} ({percentage}) · {state}");
                (percentage, fraction, color, track, tooltip)
            }
            None => {
                let state = if m.quota_updating {
                    self.t("Memeriksa saldo…", "Checking balance…")
                } else {
                    self.t("Saldo tidak tersedia.", "Balance unavailable.")
                };
                (
                    "—".into(),
                    0.,
                    self.ink.muted,
                    rgb(self.ink.border).into(),
                    format!("{title} · {state}"),
                )
            }
        };
        let focus_color = self.ink.focus;
        let fill = gpui::Hsla::from(rgb(color));
        let focus_tip = div()
            .absolute()
            .top(px(47.))
            .right_0()
            .w(px(240.))
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.ink.border))
            .bg(rgb(self.ink.card))
            .text_color(rgb(self.ink.fg))
            .text_size(px(12.))
            .shadow_sm()
            .child(tooltip.clone());
        div()
            .id("speech-credit-balance")
            .role(gpui::Role::Status)
            .aria_label(tooltip.clone())
            .track_focus(self.credit_focus)
            .tab_index(0)
            .relative()
            .flex_none()
            .size(px(43.))
            .rounded_md()
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |d| d.border_color(rgb(focus_color)))
            .flex()
            .items_center()
            .justify_center()
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        credit_ring(bounds, 1., track, window);
                        credit_ring(bounds, fraction, fill, window);
                    },
                )
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0(),
            )
            .child(
                div()
                    .relative()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fill)
                    .child(percentage),
            )
            .when(self.credit_focused, |d| d.child(gpui::deferred(focus_tip)))
            .when(!self.credit_focused, |d| {
                d.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(window, cx)
                })
            })
    }

    fn speech_generation_status(&self) -> impl IntoElement {
        let label = self.t("Sedang membuat audio…", "Generating audio…");
        let details = self.t(
            "ElevenLabs sedang memproses naskah Anda.",
            "ElevenLabs is turning your script into audio.",
        );
        line()
            .id("speech-generation-status")
            .role(gpui::Role::Status)
            .aria_label(format!("{label} {details}"))
            .m_3()
            .mt_0()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.ink.accent))
            .bg(rgb(self.ink.surface))
            .child(
                svg()
                    .path("icons/tabler-wave-sine.svg")
                    .size(px(20.))
                    .text_color(rgb(self.ink.accent)),
            )
            .child(
                stack()
                    .gap_0()
                    .child(self.speech_heading(label))
                    .child(self.note(details)),
            )
    }

    fn speech_library(&self, wide: bool) -> Div {
        let m = self.m;
        let local_title = self.t("Rekaman lokal", "Local recordings");
        let archive_title = self.t("Riwayat ElevenLabs", "ElevenLabs history");
        let pane = |title| {
            stack()
                .gap_0()
                .rounded_md()
                .border_1()
                .border_color(rgb(self.ink.border))
                .bg(rgb(self.ink.card))
                .child(div().px_4().pt_3().child(self.speech_heading(title)))
        };
        let commands = |a: A, a_id, a_label, b: A, b_id, b_label| {
            line()
                .gap_1()
                .px_3()
                .py_2()
                .child(self.command(a_id, a_label, a, true).outline())
                .child(self.command(b_id, b_label, b, true).ghost())
        };
        let mut local = pane(local_title).child(commands(
            A::RefreshLocal,
            "speech-refresh-local",
            self.t("Segarkan", "Refresh"),
            A::OpenFolder,
            "speech-open-recordings",
            self.t("Buka folder", "Open folder"),
        ));
        if m.recordings.is_empty() {
            local = local.child(
                self.note(self.t(
                    "Rekaman MP3 yang disimpan akan muncul di sini.",
                    "Saved MP3 recordings appear here.",
                ))
                .px_4()
                .pb_3(),
            );
        }
        for (i, path) in m.recordings.iter().take(100).enumerate() {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let is_target = self.recording_focus_target == Some(path.as_path());
            let row = line()
                .id(("speech-recording", i))
                .flex_nowrap()
                .min_w(px(0.))
                .px_3()
                .py_2()
                .border_t_1()
                .border_color(rgb(self.ink.border))
                .when(is_target, |row| {
                    let focus = self.ink.focus;
                    let surface = self.ink.surface;
                    row.track_focus(self.recording_focus)
                        .tab_index(0)
                        .role(gpui::Role::Group)
                        .aria_label(format!(
                            "{}: {}",
                            self.t("Rekaman tersimpan", "Saved recording"),
                            m.recording_excerpts.get(path).unwrap_or(&name)
                        ))
                        .focus(move |d| d.bg(rgb(surface)).border_color(rgb(focus)))
                })
                .when(
                    self.feedback_pulse.is_active()
                        && self.recording_feedback == Some(path.as_path()),
                    |row| {
                        row.relative().child(feedback_tint(
                            self.feedback_pulse.clone(),
                            feedback_motion::RECORDING_DURATION,
                            self.ink.accent,
                            3.,
                            0.16,
                        ))
                    },
                )
                .child({
                    let excerpt = m.recording_excerpts.get(path);
                    let fallback = self.t("Teks tidak tersimpan", "No saved script");
                    let title = excerpt.cloned().unwrap_or_else(|| name.clone());
                    let detail = if excerpt.is_some() {
                        name
                    } else {
                        fallback.into()
                    };
                    stack()
                        .flex_1()
                        .min_w(px(0.))
                        .gap_0()
                        .child(div().line_clamp(2).child(title))
                        .child(self.note(detail).truncate().text_size(px(12.)))
                })
                .child(
                    self.command(
                        ("speech-play-recording", i),
                        self.t("Putar", "Play"),
                        A::PlayFile(i),
                        true,
                    )
                    .ghost(),
                )
                .child(
                    self.command(
                        ("speech-schedule-recording", i),
                        self.t("Jadwalkan", "Schedule"),
                        A::AddFile(i),
                        true,
                    )
                    .outline(),
                );
            local = if let Some(serial) = self.recording_reveal_serial.filter(|_| is_target) {
                let panel = self.cx.weak_entity();
                local.child(row.on_prepaint(move |bounds, window, cx| {
                    let panel = panel.clone();
                    window.defer(cx, move |window, cx| {
                        let _ = panel.update(cx, |panel, cx| {
                            panel.finish_recording_reveal(serial, bounds, window, cx);
                        });
                    });
                }))
            } else {
                local.child(row)
            };
        }

        let mut archive = pane(archive_title).child(
            line().px_3().py_2().child(
                self.command(
                    "speech-history",
                    if m.remote.is_some() {
                        self.t("Muat ulang riwayat", "Reload history")
                    } else {
                        self.t("Muat riwayat", "Load history")
                    },
                    A::Remote,
                    !m.busy,
                )
                .outline(),
            ),
        );
        match m.remote.as_ref() {
            None => {
                archive = archive.child(
                    self.note(self.t(
                        "Muat hingga 25 rekaman terbaru. Rekaman lama dapat dibuka per halaman.",
                        "Load up to 25 recent items, then browse older items one page at a time.",
                    ))
                    .px_4()
                    .pb_3(),
                );
            }
            Some(history) => {
                if history.items.is_empty() {
                    let empty = if history.skipped > 0 {
                        self.t(
                            "Tidak ada item dengan ID unduhan yang valid.",
                            "No items had a valid download ID.",
                        )
                    } else if m.history_has_previous() || history.next.is_some() {
                        self.t(
                            "Tidak ada item di halaman ini.",
                            "There are no items on this page.",
                        )
                    } else {
                        self.t(
                            "Belum ada audio di riwayat.",
                            "There’s no audio in your history yet.",
                        )
                    };
                    archive = archive.child(self.note(empty).px_4().pb_3());
                } else if history.skipped > 0 {
                    archive = archive.child(
                        self.note(self.t(
                            "Sebagian item tidak memiliki ID unduhan yang valid.",
                            "Some items did not have a valid download ID.",
                        ))
                        .px_4()
                        .pb_3(),
                    );
                }
                for (i, item) in history.items.iter().enumerate() {
                    let title = item
                        .text
                        .as_deref()
                        .unwrap_or(self.t("Audio tanpa teks", "Audio without text"));
                    let voice = item
                        .voice_name
                        .as_deref()
                        .unwrap_or(self.t("Nama suara tidak tersedia", "Voice name unavailable"));
                    archive = archive.child(
                        line()
                            .flex_nowrap()
                            .min_w(px(0.))
                            .px_3()
                            .py_2()
                            .border_t_1()
                            .border_color(rgb(self.ink.border))
                            .child(
                                stack()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap_0()
                                    .child(flex().truncate().child(title.to_owned()))
                                    .child(self.note(voice).truncate().text_size(px(12.))),
                            )
                            .child(
                                self.command(
                                    gpui::SharedString::from(format!(
                                        "speech-download-history-{}",
                                        item.id
                                    )),
                                    self.t("Unduh", "Download"),
                                    A::Retrieve(i),
                                    !m.busy,
                                )
                                .outline(),
                            ),
                    );
                }
                if m.history_has_previous() || history.next.is_some() {
                    archive = archive.child(
                        line()
                            .flex_wrap()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .border_t_1()
                            .border_color(rgb(self.ink.border))
                            .when(m.history_has_previous(), |row| {
                                row.child(
                                    self.command(
                                        "speech-history-previous",
                                        self.t("Lebih baru", "Newer"),
                                        A::RemotePrevious,
                                        !m.busy,
                                    )
                                    .outline(),
                                )
                            })
                            .when(history.next.is_some(), |row| {
                                row.child(
                                    self.command(
                                        "speech-history-next",
                                        self.t("Lebih lama", "Older"),
                                        A::RemoteNext,
                                        !m.busy,
                                    )
                                    .outline(),
                                )
                            }),
                    );
                }
            }
        }
        stack()
            .gap_3()
            .child(
                div()
                    .id("speech-library-title")
                    .role(gpui::Role::Heading)
                    .aria_level(2)
                    .child(
                        self.title(self.t("Pustaka audio", "Audio library"))
                            .text_size(px(18.)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .when(wide, |row| row.items_start())
                    .when(!wide, |row| row.flex_col())
                    .child(local.when(wide, |col| col.flex_1()))
                    .child(archive.when(wide, |col| col.flex_1())),
            )
    }

    fn speech(&self, layout: DashboardLayout) -> Div {
        let m = self.m;
        let wide = layout.audio_wide();
        let inline_options = layout.audio_inline_options();
        let text = m.phrase.as_ref();
        let chars = text.chars().count();
        let selected = m.selected_speech_model();
        let selection = m.speech_selection();
        let estimated = selection
            .as_ref()
            .ok()
            .and_then(|(spec, voice, _)| spec.estimate(chars, voice));
        let over_length = selected.is_some_and(|spec| chars > spec.limit());
        let ready = !m.busy && !text.trim().is_empty() && !over_length && selection.is_ok();
        let character_label = selected.map_or_else(
            || format!("{chars} {}", self.t("karakter", "characters")),
            |spec| {
                format!(
                    "{chars} / {} {}",
                    spec.limit(),
                    self.t("karakter", "characters")
                )
            },
        );
        let estimate = if text.trim().is_empty() {
            self.t(
                "Ketik teks untuk memperkirakan kredit.",
                "Enter text to estimate credits.",
            )
            .to_owned()
        } else {
            m.estimate_line(estimated)
        };
        let low_balance = m
            .quota
            .as_ref()
            .zip(estimated)
            .is_some_and(|(usage, cost)| cost > usage.remaining());
        let compose_label = self.t("Naskah pengumuman", "Announcement script");
        let editor = stack()
            .gap_2()
            .flex_1()
            .child(self.speech_heading(compose_label))
            .when_some(self.speech_input, |panel, input| {
                panel.child(
                    Textarea::new(input)
                        .h(px(if wide { 170. } else { 106. }))
                        .accessibility_id("speech-announcement")
                        .aria_label(compose_label),
                )
            })
            .child(
                self.note(character_label)
                    .when(over_length, |text| text.text_color(rgb(self.ink.alarm)))
                    .text_size(px(12.)),
            );

        let models = self.speech_models();
        let voices = self.speech_voice();
        let controls = div()
            .flex()
            .gap_4()
            .when(!inline_options, |col| col.flex_col())
            .when(inline_options, |row| row.items_start())
            .child(models.when(inline_options, |col| col.flex_1()))
            .child(voices.when(inline_options, |col| col.flex_1()));

        let body = div()
            .flex()
            .p_4()
            .gap_4()
            .when(wide, |row| row.items_start())
            .when(!wide, |row| row.flex_col())
            .child(editor)
            .child(controls.when(wide, |col| col.w(px(300.)).flex_none()));

        let note = stack()
            .gap_1()
            .child(
                div()
                    .id("speech-credit-preview")
                    .role(gpui::Role::Status)
                    .aria_label(estimate.clone())
                    .child(self.speech_heading(estimate)),
            )
            .when(low_balance, |row| {
                row.child(
                    self.note(self.t(
                        "Perkiraan melebihi saldo paket terakhir yang diketahui.",
                        "The estimate exceeds the last known included balance.",
                    ))
                    .text_color(rgb(self.ink.alarm)),
                )
            })
            .when_some(
                selection.err().filter(|_| m.speech_loaded),
                |row, reason| row.child(self.note(reason)),
            );
        let footer = line()
            .justify_between()
            .gap_3()
            .px_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(self.ink.border))
            .bg(rgb(self.ink.bg))
            .child(note)
            .child(
                self.command(
                    "speech-generate",
                    if m.generating_audio() {
                        self.t("Sedang membuat audio…", "Generating audio…")
                    } else {
                        self.t("Buat audio…", "Generate audio…")
                    },
                    A::Generate,
                    ready,
                )
                .h(px(33.))
                .primary(),
            );

        let catalog_tools = line()
            .flex_nowrap()
            .flex_none()
            .child(self.speech_credit_balance())
            .child(
                self.icon_command(
                    "speech-reload-catalog",
                    self.t("Muat ulang katalog", "Reload catalog"),
                    "icons/tabler-rotate-clockwise.svg",
                    A::Refresh,
                    !m.busy,
                )
                .outline()
                .size(px(33.)),
            );
        dashboard_page(layout)
            .child(self.dashboard_heading_with(
                self.t("Buat pengumuman", "Create an announcement"),
                self.t(
                    "Teks dikirim ke ElevenLabs hanya setelah Anda konfirmasi.",
                    "Your text is sent to ElevenLabs only after you confirm.",
                ),
                Some(catalog_tools.into_any_element()),
            ))
            .when(!m.speech_loaded, |page| page.child(self.speech_setup()))
            .child(
                stack()
                    .gap_0()
                    .rounded_lg()
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(self.ink.border))
                    .bg(rgb(self.ink.card))
                    .child(body)
                    .when_some(self.speech_tuning(), |card, tuning| {
                        card.child(div().px_4().pb_3().child(tuning))
                    })
                    .when(m.generating_audio(), |card| {
                        card.child(self.speech_generation_status())
                    })
                    .child(footer),
            )
            .child(self.speech_library(wide))
    }

    fn mini_playback_badge(&self) -> Stateful<Div> {
        let (label, fill, ink) = if self.m.paused {
            (
                self.t("Dijeda", "Paused"),
                self.ink.paused_bg,
                self.ink.paused_fg,
            )
        } else {
            (
                self.t("Diputar", "Playing"),
                self.ink.running_bg,
                self.ink.running_fg,
            )
        };
        div()
            .id("mini-playback-badge")
            .role(gpui::Role::Status)
            .aria_label(label)
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .px_2()
            .h(px(24.))
            .rounded_full()
            .bg(rgb(fill))
            .text_color(rgb(ink))
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(if self.m.paused {
                div().flex_none().child(
                    svg()
                        .path("icons/tabler-player-pause.svg")
                        .size(px(12.))
                        .text_color(rgb(ink)),
                )
            } else {
                self.playback_equalizer()
            })
            .child(label)
    }

    fn mini_track(&self, q: &Queue) -> Div {
        let title = q.track().title();
        let schedule = q.schedule.title();
        let mut context = format!(
            "{} {} / {}",
            self.t("Media", "Track"),
            q.index + 1,
            q.schedule.media.len()
        );
        let track_loops = q.track().loop_count.max(1);
        if track_loops > 1 {
            context.push_str(&format!(
                " · {} {}/{}",
                self.t("Ulang", "Repeat"),
                q.iteration,
                track_loops
            ));
        }
        if q.schedule.loop_count != 1 {
            let passes = if q.schedule.loop_count == 0 {
                "∞".into()
            } else {
                q.schedule.loop_count.to_string()
            };
            context.push_str(&format!(
                " · {} {}/{}",
                self.t("Putaran", "Round"),
                q.pass,
                passes
            ));
        }

        stack()
            .gap_1()
            .child(
                div()
                    .id("mini-track-title")
                    .aria_label(title.to_owned())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(19.))
                    .line_height(px(23.))
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(title.to_owned()),
            )
            .child(
                line()
                    .flex_nowrap()
                    .justify_between()
                    .child(
                        self.note(schedule.to_owned())
                            .flex_1()
                            .min_w(px(0.))
                            .truncate(),
                    )
                    .child(self.mini_playback_badge()),
            )
            .child(self.note(context).text_size(px(11.)))
    }

    fn mini_timeline(&self) -> Div {
        let (position, total) = self.m.progress;
        let total = total.filter(|total| *total > 0);
        let elapsed = stamp(position);
        let duration = total.map(stamp).unwrap_or_else(|| "—".into());
        let timeline = div()
            .id("mini-timeline")
            .role(gpui::Role::ProgressIndicator)
            .aria_label(self.t("Progres pemutaran", "Playback progress"))
            .aria_value(format!("{elapsed} / {duration}"))
            .w_full()
            .h(px(4.))
            .rounded_full()
            .bg(rgb(self.ink.border))
            .when_some(total, |bar, total| {
                let position = position.min(total);
                bar.aria_min_numeric_value(0.)
                    .aria_max_numeric_value(total as f64)
                    .aria_numeric_value(position as f64)
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(rgb(self.ink.accent))
                            .w(relative(position as f32 / total as f32)),
                    )
            });

        stack().gap_1().child(timeline).child(
            line()
                .justify_between()
                .child(self.mono(elapsed).text_size(px(11.)))
                .child(
                    self.mono(duration)
                        .text_size(px(11.))
                        .text_color(rgb(self.ink.muted)),
                ),
        )
    }

    fn mini_command(
        &self,
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        action: A,
    ) -> Stateful<Div> {
        let button = self.icon_action_button(id, label, icon, action);
        let button = match action {
            A::Pause => button.primary().label(label).h(px(42.)).min_w(px(104.)),
            A::Stop => button.outline().label(label).small().h(px(34.)),
            _ => button.ghost().size(px(34.)),
        };
        self.button_hint(id, label, button)
    }

    fn mini_transport(&self) -> Stateful<Div> {
        let paused = self.m.paused;
        div()
            .id("mini-transport")
            .role(gpui::Role::Group)
            .aria_label(self.t("Kontrol pemutaran", "Playback controls"))
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .child(self.mini_command(
                "mini-restart",
                self.t("Mulai ulang media", "Restart track"),
                "icons/tabler-rotate-clockwise.svg",
                A::Restart,
            ))
            .child(self.mini_command(
                "mini-play-pause",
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
            .child(self.mini_command(
                "mini-next",
                self.t("Lewati media", "Skip track"),
                "icons/tabler-player-skip-forward.svg",
                A::Next,
            ))
            .child(
                div()
                    .flex_none()
                    .ml_2()
                    .pl_3()
                    .border_l_1()
                    .border_color(rgb(self.ink.border))
                    .child(
                        self.mini_command(
                            "mini-stop",
                            self.t("Hentikan", "Stop"),
                            "icons/tabler-player-stop.svg",
                            A::Stop,
                        )
                        .aria_keyshortcuts(if cfg!(target_os = "macos") {
                            "Meta+."
                        } else {
                            "Control+."
                        }),
                    ),
            )
    }

    fn mini_queue(&self, q: &Queue) -> Div {
        let playlist = self.t("Daftar putar", "Playlist");
        let count = q.schedule.media.len();
        let handle = self.mini_queue_scroll.clone();
        let focus = self.ink.focus;
        let mut rows = stack()
            .id("mini-queue")
            .role(gpui::Role::List)
            .aria_label(playlist)
            .size_full()
            .min_h(px(0.))
            .gap_1()
            .pr(px(10.))
            .rounded_md()
            .border_1()
            .border_color(rgba(0x00000000))
            .overflow_y_scroll()
            .track_scroll(self.mini_queue_scroll)
            .tab_index(0)
            .focus_visible(move |list| list.border_color(rgb(focus)))
            .on_key_down(move |event, window, cx| {
                let mut offset = handle.offset();
                let bottom = -handle.max_offset().y;
                offset.y = match event.keystroke.key.as_str() {
                    "up" => (offset.y + px(36.)).min(px(0.)),
                    "down" => (offset.y - px(36.)).max(bottom),
                    "home" => px(0.),
                    "end" => bottom,
                    _ => return,
                };
                handle.set_offset(offset);
                window.refresh();
                cx.stop_propagation();
            });
        for (i, item) in q.schedule.media.iter().enumerate() {
            let current = i == q.index;
            let label = match (current, self.m.paused) {
                (true, true) => self.t("Dijeda", "Paused"),
                (true, false) => self.t("Sedang diputar", "Playing"),
                _ => "",
            };
            let title = item.title().to_owned();
            let loop_count = item.loop_count.max(1);
            let accessible = if current {
                format!("{} · {title} · {label}", i + 1)
            } else {
                format!("{} · {title}", i + 1)
            };
            rows = rows.child(
                div()
                    .id(("mini-queue-track", i))
                    .role(gpui::Role::ListItem)
                    .aria_label(accessible)
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .h(px(32.))
                    .px_2()
                    .rounded_md()
                    .when(current, |row| row.bg(rgb(self.ink.surface)))
                    .child(
                        div()
                            .w(px(24.))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .items_center()
                            .when(current, |marker| {
                                marker.child(
                                    svg()
                                        .path(if self.m.paused {
                                            "icons/tabler-player-pause.svg"
                                        } else {
                                            "icons/tabler-player-play.svg"
                                        })
                                        .size(px(13.))
                                        .text_color(rgb(self.ink.accent)),
                                )
                            })
                            .when(!current, |marker| {
                                marker.child(
                                    self.mono(format!("{:02}", i + 1))
                                        .text_size(px(11.))
                                        .text_color(rgb(self.ink.muted)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(13.))
                            .truncate()
                            .when(current, |text| text.font_weight(FontWeight::SEMIBOLD))
                            .child(title),
                    )
                    .when(loop_count > 1, |row| {
                        row.child(
                            self.mono(format!("{loop_count}×"))
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(rgb(self.ink.muted)),
                        )
                    }),
            );
        }
        stack()
            .gap_1()
            .flex_1()
            .min_h(px(0.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(25.))
                    .flex_none()
                    .child(self.summary_icon("icons/tabler-list-details.svg"))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(13.))
                            .child(playlist),
                    )
                    .child(
                        self.note(if count == 1 {
                            self.t("1 media", "1 track").to_owned()
                        } else {
                            format!("{count} {}", self.t("media", "tracks"))
                        })
                        .text_size(px(11.)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(rows)
                    .child(Scrollbar::vertical(self.mini_queue_scroll).viewport_from_layout()),
            )
    }

    fn mini(&self) -> Div {
        let root = stack().flex_1().min_h(px(0.)).gap_2().p_3();
        if let Some(q) = self.m.now.as_ref() {
            root.child(
                stack()
                    .flex_none()
                    .gap_3()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(self.ink.border))
                    .bg(rgb(self.ink.card))
                    .child(self.mini_track(q))
                    .child(self.mini_timeline())
                    .child(self.mini_transport()),
            )
            .child(self.mini_queue(q))
        } else {
            root.child(
                stack()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(
                        svg()
                            .path("icons/tabler-music.svg")
                            .size(px(26.))
                            .text_color(rgb(self.ink.muted)),
                    )
                    .child(self.t("Tidak ada media yang diputar", "Nothing is playing"))
                    .child(self.note(if cfg!(target_os = "macos") {
                        self.t(
                            "Buka jadwal dari bar menu.",
                            "Open your schedules from the menu bar.",
                        )
                    } else {
                        self.t(
                            "Buka jadwal dari menu tray.",
                            "Open your schedules from the tray menu.",
                        )
                    })),
            )
        }
    }
}
#[derive(Clone)]
struct DraggedTrack {
    key: u64,
    revision: u64,
    title: String,
    background: u32,
    foreground: u32,
    accent: u32,
}
impl Render for DraggedTrack {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .max_w(px(280.))
            .truncate()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.accent))
            .bg(rgb(self.background))
            .text_color(rgb(self.foreground))
            .child(self.title.clone())
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.kind == PanelKind::Dashboard {
            self.sync_row_focus(cx);
        }
        let m = self.model.read(cx);
        if self.kind == PanelKind::Mini {
            let track = m.now.as_ref().map(|q| (q.schedule.id.as_str(), q.index));
            let previous = self
                .mini_queue_track
                .as_ref()
                .map(|(id, index)| (id.as_str(), *index));
            // Progress ticks, pause and repeats keep the user's scroll position.
            if track != previous {
                if let Some((_, index)) = track {
                    self.mini_queue_scroll.scroll_to_item(index);
                }
                self.mini_queue_track = track.map(|(id, index)| (id.to_owned(), index));
            }
        }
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
            track_volume: self.track_volume.as_ref(),
            speech_input: self.speech_input.as_ref(),
            voice_picker: self.voice_picker.as_ref(),
            row_focus: &self.row_focus,
            list_scroll: &self.list_scroll,
            media_queue_scroll: &self.media_queue_scroll,
            mini_queue_scroll: &self.mini_queue_scroll,
            feedback_pulse: &self.feedback_pulse,
            recording_feedback: self.recording_feedback.as_deref(),
            credit_focus: &self.credit_focus,
            credit_focused: window.is_window_active() && self.credit_focus.is_focused(window),
            recording_focus: &self.recording_focus,
            recording_focus_target: self.recording_focus_target.as_deref(),
            recording_reveal_serial: self.recording_reveal_serial,
            playlist_pulse: &self.playlist_pulse,
            playlist_cue: self.playlist_cue,
            playlist_focus: &self.playlist_focus,
            add_media_focus: &self.add_media_focus,
            controls_enabled: true,
            ink: Ink::new(dark),
        };
        let base = div()
            .id("main-panel")
            .track_focus(&self.focus)
            .relative()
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
                if p.kind == PanelKind::Dashboard {
                    p.model.update(cx, |m, cx| m.act(A::New, cx));
                }
            }))
            .on_action(cx.listener(|p, _: &SaveSchedule, _, cx| {
                if p.kind == PanelKind::Schedule && p.model.read(cx).editing() {
                    p.model.update(cx, |m, cx| {
                        let action = if m.popup.is_some() && m.discard_for.is_none() {
                            A::ApplyPopup
                        } else {
                            A::Save
                        };
                        m.act(action, cx);
                    });
                }
            }))
            .on_action(cx.listener(|p, _: &ReturnToList, _, cx| {
                if p.kind == PanelKind::Schedule {
                    p.model.update(cx, |m, cx| {
                        let action = if m.discard_for.is_some() {
                            A::KeepEditing
                        } else if m.popup.is_some() {
                            A::CancelPopup
                        } else {
                            A::Cancel
                        };
                        m.act(action, cx);
                    });
                }
            }))
            .on_action(cx.listener(|p, _: &StopPlayback, _, cx| {
                p.model.update(cx, |m, cx| m.act(A::Stop, cx))
            }));
        match self.kind {
            PanelKind::Mini => base.child(ui.feedback_bar(12., true)).child(ui.mini()),
            PanelKind::Schedule => {
                if matches!(m.schedule_view, ScheduleView::Closed) {
                    return base;
                }
                let popup_scale = if self.popup_entrance.is_active() {
                    match self.popup_entrance.strength(
                        cx.background_executor().now(),
                        feedback_motion::POPUP_DURATION,
                        window.is_visible()
                            && feedback_motion::permits_feedback(platform::motion_preference()),
                    ) {
                        Some(strength) => {
                            window.request_animation_frame();
                            feedback_motion::popup_scale(strength)
                        }
                        None => 1.,
                    }
                } else {
                    1.
                };
                let overlay = ui.popup_overlay(
                    &self.modal_focus,
                    f32::from(window.viewport_size().height),
                    popup_scale,
                );
                let background = Ui {
                    controls_enabled: overlay.is_none(),
                    ..ui
                };
                base.when(overlay.is_none(), |base| base.child(background.feedback()))
                    .child(scroll(
                        "schedule-window-body",
                        background.schedule_summary(f32::from(window.viewport_size().width)),
                    ))
                    .child(background.editor_footer())
                    .when_some(overlay, |base, overlay| base.child(overlay))
            }
            PanelKind::Dashboard => {
                let layout = DashboardLayout::new(f32::from(window.viewport_size().width));
                let body = match m.page {
                    Page::Schedules => ui.scheduled(layout),
                    Page::Speech => {
                        scroll("body-speech", ui.speech(layout)).track_scroll(&self.speech_scroll)
                    }
                    Page::Settings => scroll("body-settings", ui.settings(layout)),
                };
                base.child(ui.header(layout))
                    .child(ui.feedback_with_inset(layout.inset()))
                    .child(body)
                    .child(ui.main_transport(layout))
            }
        }
    }
}
