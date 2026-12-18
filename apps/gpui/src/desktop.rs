use crate::{
    audio_workspace::{AudioLocation, reveal_scroll_delta},
    feedback_motion::{self, FeedbackPulse},
    input::{self, TextInput},
    platform,
    player::{Command, Notice, Player},
    schedule_workspace::ScheduleScope,
    speech,
    speech_protocol::{self, HistoryPage, ModelSpec, ServiceError, Tuning, Usage, Voice},
};
use anyhow::{Context as _, Result, ensure};
use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, ScrollHandle, SharedString,
    Subscription, Window, WindowAppearance, WindowHandle,
};
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::component::time_field::{HourCycle, TimeFieldEvent, TimeFieldState, TimePrecision};
use siputar_desktop::{CHIMES, Config, Profile, Queue, Schedule, import_legacy};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Schedules,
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
    Preview,
    Replace,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Page(Page),
    ScheduleScope(ScheduleScope),
    New,
    Details(usize),
    OpenPopup(PopupKind),
    ApplyPopup,
    CancelPopup,
    Duplicate(usize),
    Remove(usize),
    Play(usize),
    PauseClock,
    Day(u8),
    Week,
    Daily,
    SetDraftEnabled(bool),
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
    KeepEditing,
    DiscardDraft,
    Quit,
    Pause,
    Restart,
    Next,
    Stop,
    Seek(i32),
    Dismiss,
    Retry,
    Theme(&'static str),
    Locale(&'static str),
    #[cfg(windows)]
    Startup,
    Import,
    Backup,
    OpenFolder,
    PickFolder,
    SetCredential,
    OldCredential,
    ForgetCredential,
    Refresh,
    Language(&'static str),
    Model(&'static str),
    Tune(Tune, i32),
    Generate,
    RefreshLocal,
    PlayFile(usize),
    AddFile(usize),
    Remote,
    RemotePrevious,
    RemoteNext,
    Retrieve(usize),
}

pub struct Desktop {
    pub model: Entity<Model>,
    pub main: Option<WindowHandle<Panel>>,
    pub mini: Option<WindowHandle<Panel>>,
    pub schedule: Option<WindowHandle<Panel>>,
    pub tray: tray_icon::TrayIcon,
}
impl gpui::Global for Desktop {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Dashboard,
    Schedule,
    Mini,
}

pub enum ScheduleView {
    Closed,
    Editor(Schedule),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupKind {
    Name,
    Time,
    Days,
    Repeat,
    Reminders,
    Status,
    Media,
    Track(usize),
}

pub struct SchedulePopup {
    pub kind: PopupKind,
    pub before: Schedule,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DiscardFor {
    Close,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScheduleOverlay {
    Attribute(PopupKind),
    Discard(DiscardFor),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaylistFeedback {
    Moved(u64),
    Removed { deleted: u64, neighbor: Option<u64> },
}
impl PlaylistFeedback {
    pub(crate) fn target(self) -> Option<u64> {
        match self {
            Self::Moved(key) => Some(key),
            Self::Removed { neighbor, .. } => neighbor,
        }
    }
}

pub(crate) struct PlaylistFocus {
    pub(crate) up: FocusHandle,
    pub(crate) down: FocusHandle,
    pub(crate) edit: FocusHandle,
    pub(crate) remove: FocusHandle,
}
impl PlaylistFocus {
    fn owns(&self, current: &FocusHandle) -> bool {
        [&self.up, &self.down, &self.edit, &self.remove].contains(&current)
    }
}

pub struct Panel {
    pub model: Entity<Model>,
    pub kind: PanelKind,
    pub focus: FocusHandle,
    pub schedule_time: Option<ScheduleTimeEditor>,
    pub track_volume: Option<TrackVolumeEditor>,
    pub speech_input: Option<Entity<TextareaState>>,
    speech_placeholder: Option<&'static str>,
    pub voice_picker: Option<Entity<VoicePickerState>>,
    voice_picker_catalog: Option<(u64, String)>,
    pub row_focus: HashMap<String, FocusHandle>,
    pub list_scroll: ScrollHandle,
    pub(crate) speech_scroll: ScrollHandle,
    pub(crate) credit_focus: FocusHandle,
    pub(crate) recording_focus: FocusHandle,
    pub(crate) recording_focus_target: Option<PathBuf>,
    pub(crate) recording_reveal_serial: Option<u64>,
    pub media_queue_scroll: ScrollHandle,
    pub(crate) mini_queue_scroll: ScrollHandle,
    pub(crate) mini_queue_track: Option<(String, usize)>,
    pub feedback_pulse: FeedbackPulse,
    pub recording_feedback: Option<PathBuf>,
    seen_media_stage: u64,
    seen_recording: u64,
    seen_playlist_revision: u64,
    pub(crate) popup_entrance: FeedbackPulse,
    pub(crate) playlist_pulse: FeedbackPulse,
    pub(crate) playlist_cue: Option<PlaylistFeedback>,
    pub(crate) playlist_focus: HashMap<u64, PlaylistFocus>,
    pub(crate) add_media_focus: FocusHandle,
    title: &'static str,
    pub modal_focus: FocusHandle,
    overlay: Option<ScheduleOverlay>,
    previous_focus: Option<FocusHandle>,
}
#[derive(Clone)]
pub struct VoiceChoice {
    id: SharedString,
    label: SharedString,
    search: String,
    unavailable: bool,
}

impl SearchableListItem for VoiceChoice {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.label.clone()
    }
    fn value(&self) -> &Self::Value {
        &self.id
    }
    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query
            .split_whitespace()
            .all(|word| self.search.contains(word))
    }
    fn disabled(&self) -> bool {
        self.unavailable
    }
}

pub type VoicePickerState = SelectState<SearchableVec<VoiceChoice>>;

pub struct ScheduleTimeEditor {
    pub field: Entity<TimeFieldState>,
    revision: u64,
    _change: Subscription,
}
pub struct TrackVolumeEditor {
    pub slider: Entity<SliderState>,
    revision: u64,
    _change: Subscription,
}

impl Panel {
    pub fn new(
        model: Entity<Model>,
        kind: PanelKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let seen_media_stage = model.read(cx).media_stage_serial;
        let seen_recording = model.read(cx).recording_serial;
        let seen_playlist_revision = model.read(cx).playlist_revision;
        let mut panel = Self {
            model: model.clone(),
            kind,
            focus,
            schedule_time: None,
            track_volume: None,
            speech_input: None,
            speech_placeholder: None,
            voice_picker: None,
            voice_picker_catalog: None,
            row_focus: HashMap::new(),
            list_scroll: ScrollHandle::new(),
            speech_scroll: ScrollHandle::new(),
            credit_focus: cx.focus_handle(),
            recording_focus: cx.focus_handle(),
            recording_focus_target: None,
            recording_reveal_serial: None,
            media_queue_scroll: ScrollHandle::new(),
            mini_queue_scroll: ScrollHandle::new(),
            mini_queue_track: None,
            feedback_pulse: FeedbackPulse::default(),
            recording_feedback: None,
            seen_media_stage,
            seen_recording,
            seen_playlist_revision,
            popup_entrance: FeedbackPulse::default(),
            playlist_pulse: FeedbackPulse::default(),
            playlist_cue: None,
            playlist_focus: HashMap::new(),
            add_media_focus: cx.focus_handle(),
            title: "",
            modal_focus: cx.focus_handle(),
            overlay: None,
            previous_focus: None,
        };
        if kind == PanelKind::Dashboard {
            cx.on_focus(&panel.credit_focus, window, |_, _, cx| cx.notify())
                .detach();
            cx.on_blur(&panel.credit_focus, window, |_, _, cx| cx.notify())
                .detach();
            let m = model.read(cx);
            let initial = m.phrase.clone();
            let placeholder = m.speech_placeholder();
            let editor = cx.new(|cx| {
                let mut editor = TextareaState::new(window, cx).placeholder(placeholder);
                editor.set_value(initial, window, cx);
                editor
            });
            cx.subscribe_in(
                &editor,
                window,
                |panel, editor, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = editor.read(cx).value();
                        panel.model.update(cx, |m, cx| {
                            if m.phrase != value {
                                m.audio_location.edited();
                                m.phrase = value;
                                cx.notify();
                            }
                        });
                    }
                },
            )
            .detach();
            panel.speech_input = Some(editor);
            panel.speech_placeholder = Some(placeholder);
        }
        if kind == PanelKind::Mini {
            panel.sync_ui_theme(window, cx);
            cx.observe_in(&model, window, |panel, _, w, cx| {
                panel.sync_ui_theme(w, cx);
                cx.notify();
            })
            .detach();
        } else {
            panel.sync_schedule_editor(window, cx);
            if kind == PanelKind::Schedule {
                panel.sync_playlist_focus(cx);
            }
            cx.observe_window_visibility(window, |panel, visibility, _, _| {
                if !visibility.is_visible() {
                    panel.feedback_pulse.cancel();
                    panel.recording_feedback = None;
                    panel.recording_reveal_serial = None;
                    panel.recording_focus_target = None;
                    panel.popup_entrance.cancel();
                    panel.playlist_pulse.cancel();
                    panel.playlist_cue = None;
                }
            })
            .detach();
            cx.observe_in(&model, window, |panel, _, w, cx| {
                panel.sync_feedback_motion(w, cx);
                if panel.kind == PanelKind::Schedule {
                    panel.sync_playlist_feedback(w, cx);
                }
                panel.sync_schedule_editor(w, cx);
                cx.notify();
            })
            .detach();
        }
        cx.observe_window_appearance(window, |panel, w, cx| {
            panel.sync_ui_theme(w, cx);
            cx.notify();
        })
        .detach();
        panel
    }
    fn sync_feedback_motion(&mut self, window: &Window, cx: &App) {
        let model = self.model.read(cx);
        let new_stage = model.media_stage_serial != self.seen_media_stage;
        let new_recording = model.recording_serial != self.seen_recording;
        self.seen_media_stage = model.media_stage_serial;
        self.seen_recording = model.recording_serial;
        let in_context = window.is_visible()
            && match self.kind {
                PanelKind::Schedule => {
                    model.popup_kind() == Some(PopupKind::Media) && model.discard_for.is_none()
                }
                PanelKind::Dashboard => model.page == Page::Speech && !model.dialog_open,
                PanelKind::Mini => false,
            };
        if !in_context {
            self.feedback_pulse.cancel();
            self.recording_feedback = None;
            self.recording_reveal_serial = None;
            self.recording_focus_target = None;
            return;
        }
        if self.kind == PanelKind::Schedule && new_stage {
            self.feedback_pulse.cancel();
            if feedback_motion::permits_feedback(platform::motion_preference()) {
                self.feedback_pulse.arm(cx.background_executor().now());
            }
        }
        if self.kind == PanelKind::Dashboard && new_recording {
            self.feedback_pulse.cancel();
            self.recording_feedback = None;
            self.recording_reveal_serial = None;
            self.recording_focus_target = None;
            if window.is_window_active()
                && model.recording_reveal_allowed(model.recording_serial)
                && let Some(path) = &model.latest_generated_recording
                && model.recordings.iter().take(100).any(|item| item == path)
            {
                self.recording_focus_target = Some(path.clone());
                self.recording_reveal_serial = Some(model.recording_serial);
            }
        }
        if let Some(path) = &self.recording_focus_target
            && !model.recordings.iter().take(100).any(|item| item == path)
        {
            self.recording_reveal_serial = None;
            self.recording_focus_target = None;
            self.recording_feedback = None;
            self.feedback_pulse.cancel();
        }
    }

    pub(crate) fn finish_recording_reveal(
        &mut self,
        serial: u64,
        row_bounds: gpui::Bounds<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.recording_reveal_serial != Some(serial) {
            return;
        }
        self.recording_reveal_serial = None;
        if window.is_visible()
            && window.is_window_active()
            && self.model.read(cx).recording_reveal_allowed(serial)
        {
            let viewport = self.speech_scroll.bounds();
            let delta = reveal_scroll_delta(
                f32::from(viewport.top()),
                f32::from(viewport.bottom()),
                f32::from(row_bounds.top()),
                f32::from(row_bounds.bottom()),
            );
            let offset = self.speech_scroll.offset();
            let max = self.speech_scroll.max_offset();
            self.speech_scroll.set_offset(gpui::point(
                offset.x,
                (offset.y + gpui::px(delta)).clamp(-max.y.abs(), gpui::px(0.)),
            ));
            window.focus(&self.recording_focus, cx);
            // Start the optional paint cue on the frame after revealing the
            // row. Its focus and geometry are immediate with Reduce Motion.
            if feedback_motion::permits_feedback(platform::motion_preference()) {
                self.recording_feedback
                    .clone_from(&self.recording_focus_target);
                self.feedback_pulse.arm(cx.background_executor().now());
            }
        } else {
            self.recording_focus_target = None;
        }
        cx.notify();
    }
    fn sync_playlist_focus(&mut self, cx: &App) {
        let model = self.model.read(cx);
        if !model.editing() {
            self.playlist_focus.clear();
            return;
        }
        self.playlist_focus
            .retain(|key, _| model.playlist_keys.contains(key));
        for &key in &model.playlist_keys {
            self.playlist_focus
                .entry(key)
                .or_insert_with(|| PlaylistFocus {
                    up: cx.focus_handle(),
                    down: cx.focus_handle(),
                    edit: cx.focus_handle(),
                    remove: cx.focus_handle(),
                });
        }
    }
    fn sync_playlist_feedback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let revision = model.playlist_revision;
        let changed = self.seen_playlist_revision != revision;
        let in_list = model.editing() && model.popup.is_none() && model.discard_for.is_none();
        if !in_list || !window.is_visible() || changed {
            self.playlist_pulse.cancel();
            self.playlist_cue = None;
        }
        if !changed {
            return;
        }
        self.seen_playlist_revision = revision;
        let edit = model
            .playlist_feedback
            .filter(|(at, _)| in_list && *at == revision)
            .map(|(_, edit)| edit);
        let focused = window.focused(cx);
        let mut next_focus = None;
        match edit {
            Some(PlaylistFeedback::Moved(key)) => {
                if let (Some(handles), Some(current), Some(index)) = (
                    self.playlist_focus.get(&key),
                    focused.as_ref(),
                    model.playlist_keys.iter().position(|item| *item == key),
                ) {
                    // If the very arrow just used becomes disabled at an edge,
                    // keep the same occurrence reachable via its opposite arrow.
                    if index == 0 && current == &handles.up {
                        next_focus = Some(handles.down.clone());
                    } else if index + 1 == model.playlist_keys.len() && current == &handles.down {
                        next_focus = Some(handles.up.clone());
                    }
                }
            }
            Some(PlaylistFeedback::Removed { deleted, neighbor }) => {
                if let (Some(handles), Some(current)) =
                    (self.playlist_focus.get(&deleted), focused.as_ref())
                    && handles.owns(current)
                {
                    next_focus = neighbor
                        .and_then(|key| {
                            self.playlist_focus
                                .get(&key)
                                .map(|handles| handles.edit.clone())
                        })
                        .or_else(|| Some(self.add_media_focus.clone()));
                }
            }
            None => {}
        }
        self.sync_playlist_focus(cx);
        if let Some(handle) = next_focus
            && window.is_visible()
        {
            window.focus(&handle, cx);
        }
        if let Some(edit) = edit
            && window.is_visible()
            && feedback_motion::permits_feedback(platform::motion_preference())
        {
            self.playlist_cue = Some(edit);
            self.playlist_pulse.arm(cx.background_executor().now());
        }
    }
    fn sync_ui_theme(&self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = match self.model.read(cx).config.settings.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        crate::ui::sync_kit_theme(dark, cx);
    }
    pub fn sync_row_focus(&mut self, cx: &App) {
        let schedules = &self.model.read(cx).config.schedules;
        self.row_focus
            .retain(|id, _| schedules.iter().any(|schedule| &schedule.id == id));
        for schedule in schedules {
            self.row_focus
                .entry(schedule.id.clone())
                .or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true));
        }
    }
    fn sync_track_volume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let Some(PopupKind::Track(index)) = model.popup_kind() else {
            self.track_volume = None;
            return;
        };
        let Some(track) = model.draft.media.get(index) else {
            self.track_volume = None;
            return;
        };
        let revision = model.draft_revision;
        if self
            .track_volume
            .as_ref()
            .is_some_and(|editor| editor.revision == revision)
        {
            return;
        }
        let percent = f32::from(crate::schedule_workspace::volume_percent(track.volume));
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(1.)
                .default_value(percent)
        });
        let change = cx.subscribe_in(&slider, window, move |panel, _, event, _, cx| {
            let SliderEvent::Change(SliderValue::Single(percent)) = event else {
                return;
            };
            let Some(value) = crate::schedule_workspace::volume_from_slider(*percent) else {
                return;
            };
            panel.model.update(cx, |m, cx| {
                if m.draft_revision == revision
                    && m.popup_kind() == Some(PopupKind::Track(index))
                    && m.discard_for.is_none()
                    && !m.dialog_open
                    && let Some(track) = m.draft.media.get_mut(index)
                    && track.volume != value
                {
                    track.volume = value;
                    cx.notify();
                }
            });
        });
        self.track_volume = Some(TrackVolumeEditor {
            slider,
            revision,
            _change: change,
        });
    }

    fn sync_voice_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let current = model
            .voice()
            .map(|index| SharedString::from(model.voices[index].voice_id.clone()));
        let version = (
            model.speech_catalog_rev,
            model.config.settings.last_selected_model_id.clone(),
        );
        let update_items = self.voice_picker_catalog.as_ref() != Some(&version);
        let items = update_items.then(|| {
            let mut names = HashMap::<String, usize>::new();
            for voice in &model.voices {
                *names.entry(voice.name.trim().to_lowercase()).or_default() += 1;
            }
            let model_spec = model.selected_speech_model();
            let choices = model
                .voices
                .iter()
                .map(|voice| {
                    let name = voice.name.trim();
                    let folded = name.to_lowercase();
                    let label = if names.get(&folded).copied().unwrap_or(0) > 1 {
                        // Identical display names must remain visually and logically distinct.
                        format!("{name} · {}", voice.voice_id)
                    } else {
                        name.to_owned()
                    };
                    let category = voice.category.as_deref().unwrap_or_default();
                    VoiceChoice {
                        id: SharedString::from(voice.voice_id.clone()),
                        label: SharedString::from(label),
                        search: format!("{folded} {} {category}", voice.voice_id).to_lowercase(),
                        unavailable: model_spec.is_some_and(|spec| !spec.supports_voice(voice)),
                    }
                })
                .collect::<Vec<_>>();
            SearchableVec::new(choices)
        });
        if let Some(picker) = &self.voice_picker {
            if update_items || picker.read(cx).selected_value() != current.as_ref() {
                picker.update(cx, |picker, cx| {
                    if let Some(items) = items {
                        picker.set_items(items, window, cx);
                    }
                    if picker.selected_value() != current.as_ref() {
                        if let Some(current) = current.as_ref() {
                            picker.set_selected_value(current, window, cx);
                        } else {
                            picker.set_selected_index(None, window, cx);
                        }
                    }
                });
            }
        } else {
            let picker = cx.new(|cx| {
                let mut picker =
                    SelectState::new(items.expect("initial voice catalog"), None, window, cx)
                        .searchable(true);
                if let Some(current) = current.as_ref() {
                    picker.set_selected_value(current, window, cx);
                }
                picker
            });
            cx.subscribe_in(
                &picker,
                window,
                |panel, _, event: &SelectEvent<_>, _, cx| {
                    if let SelectEvent::Confirm(Some(id)) = event {
                        panel.model.update(cx, |model, cx| {
                            model.feedback = None;
                            if let Err(error) = model.select_speech_voice(id.as_ref()) {
                                model.feedback(format!("{error:#}"), true);
                            }
                            cx.notify();
                        });
                    }
                },
            )
            .detach();
            self.voice_picker = Some(picker);
        }
        self.voice_picker_catalog = Some(version);
    }

    fn sync_schedule_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_ui_theme(window, cx);
        if let Some(editor) = &self.speech_input {
            let model = self.model.read(cx);
            let placeholder = model.speech_placeholder();
            let value = model.phrase.clone();
            let new_placeholder = self.speech_placeholder != Some(placeholder);
            let new_value = editor.read(cx).value() != value;
            self.speech_placeholder = Some(placeholder);
            if new_placeholder || new_value {
                editor.update(cx, |state, cx| {
                    if new_placeholder {
                        state.set_placeholder(placeholder, window, cx);
                    }
                    if new_value {
                        state.set_value(value, window, cx);
                    }
                });
            }
        }
        if self.kind == PanelKind::Dashboard {
            self.sync_voice_picker(window, cx);
        }
        if self.kind != PanelKind::Schedule {
            return;
        }
        self.sync_track_volume(window, cx);
        let model = self.model.read(cx);
        let title = model.t("SIPUTAR · Jadwal", "SIPUTAR · Schedule");
        if self.title != title {
            self.title = title;
            window.set_window_title(title);
        }
        let overlay = model
            .discard_for
            .map(ScheduleOverlay::Discard)
            .or_else(|| model.popup_kind().map(ScheduleOverlay::Attribute));
        let overlay_changed = overlay != self.overlay;
        if overlay_changed {
            self.popup_entrance.cancel();
            if overlay.is_some()
                && window.is_visible()
                && feedback_motion::permits_feedback(platform::motion_preference())
            {
                self.popup_entrance.arm(cx.background_executor().now());
            }
            if self.overlay.is_none() {
                self.previous_focus = window.focused(cx);
                if overlay == Some(ScheduleOverlay::Attribute(PopupKind::Media)) {
                    self.media_queue_scroll = ScrollHandle::new();
                }
            }
            self.overlay = overlay;
            let focus = match overlay {
                Some(ScheduleOverlay::Attribute(PopupKind::Name)) => {
                    model.name.read(cx).focus_handle(cx)
                }
                Some(_) => self.modal_focus.clone(),
                None => self
                    .previous_focus
                    .take()
                    .unwrap_or_else(|| self.focus.clone()),
            };
            window.focus(&focus, cx);
        }
        let model = self.model.read(cx);
        if !model.time_popup() {
            self.schedule_time = None;
            return;
        }
        let revision = model.draft_revision;
        if let Some(editor) = &self.schedule_time
            && editor.revision == revision
        {
            if overlay_changed && overlay == Some(ScheduleOverlay::Attribute(PopupKind::Time)) {
                let focus = editor.field.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
            }
            return;
        }
        // Always expose all three stored time segments, including zero seconds.
        let value = model
            .draft
            .time
            .parse::<jiff::civil::Time>()
            .unwrap_or_else(|_| jiff::civil::Time::new(8, 0, 0, 0).expect("08:00 is valid"));
        let field = cx.new(|cx| {
            let mut state = TimeFieldState::new(window, cx)
                .hour_cycle(HourCycle::H23)
                .precision(TimePrecision::Second);
            state.set_time(value, window, cx);
            state
        });
        if overlay == Some(ScheduleOverlay::Attribute(PopupKind::Time)) {
            let time_focus = field.read(cx).focus_handle(cx);
            window.focus(&time_focus, cx);
        }
        let change = cx.subscribe_in(&field, window, move |panel, _, event, _, cx| {
            let TimeFieldEvent::Change(value) = *event;
            panel.model.update(cx, |m, cx| {
                // Ignore a delayed event from a prior draft or window.
                if m.time_popup() && m.draft_revision == revision {
                    m.draft.time = value.strftime("%H:%M:%S").to_string();
                    cx.notify();
                }
            });
        });
        self.schedule_time = Some(ScheduleTimeEditor {
            field,
            revision,
            _change: change,
        });
    }
}
#[derive(Clone, Copy)]
enum HistoryNavigation {
    Newest,
    Previous,
    Next,
}

pub struct Model {
    pub profile: Profile,
    pub config: Config,
    pub player: Player,
    pub page: Page,
    pub schedule_scope: ScheduleScope,
    pub schedule_view: ScheduleView,
    pub discard_for: Option<DiscardFor>,
    pub draft: Schedule,
    pub popup: Option<SchedulePopup>,
    pub playlist_keys: Vec<u64>,
    pub playlist_revision: u64,
    next_playlist_key: u64,
    // View only: never persisted or passed to the scheduler.
    pub inspected: Option<String>,
    pub name: Entity<TextInput>,
    draft_revision: u64,
    pub now: Option<Queue>,
    pub paused: bool,
    pub progress: (u64, Option<u64>),
    pub feedback: Option<(String, bool)>,
    pub retry: Option<Schedule>,
    pub voices: Vec<Voice>,
    pub speech_models: Vec<ModelSpec>,
    pub speech_loaded: bool,
    pub quota: Option<Usage>,
    pub quota_checked: Option<chrono::DateTime<chrono::Local>>,
    pub quota_stale: bool,
    pub quota_updating: bool,
    generation_pending: bool,
    audio_location: AudioLocation,
    generation_origin: Option<AudioLocation>,
    recording_origin: Option<AudioLocation>,
    speech_epoch: u64,
    speech_catalog_rev: u64,
    pub phrase: SharedString,
    pub recordings: Vec<PathBuf>,
    pub recording_excerpts: HashMap<PathBuf, String>,
    media_stage_serial: u64,
    recording_serial: u64,
    latest_generated_recording: Option<PathBuf>,
    playlist_feedback: Option<(u64, PlaylistFeedback)>,
    pub remote: Option<HistoryPage>,
    history_cursor: Option<String>,
    history_previous: Vec<Option<String>>,
    history_pending: Option<(HistoryNavigation, Option<String>)>,
    pub stability: i32,
    pub similarity: i32,
    pub speed: i32,
    pub busy: bool,
    dialog_open: bool,
    pub speech_tx: async_channel::Sender<speech::Completion>,
}
impl Model {
    pub fn new(
        profile: Profile,
        config: Config,
        player: Player,
        speech_tx: async_channel::Sender<speech::Completion>,
        cx: &mut Context<Self>,
    ) -> Self {
        let rec = speech::recordings(&speech::folder(&config.settings, &profile.root));
        let recording_excerpts =
            Self::load_recording_excerpts(&rec, &speech::script_folder(&profile.root));
        Self {
            profile,
            config,
            player,
            page: Page::Schedules,
            schedule_scope: ScheduleScope::default(),
            schedule_view: ScheduleView::Closed,
            discard_for: None,
            draft: Schedule::default(),
            popup: None,
            playlist_keys: Vec::new(),
            playlist_revision: 0,
            next_playlist_key: 0,
            inspected: None,
            name: input::field("Nama jadwal / Schedule name", "", cx),
            draft_revision: 0,
            phrase: SharedString::default(),
            now: None,
            paused: false,
            progress: (0, None),
            feedback: None,
            retry: None,
            voices: Vec::new(),
            speech_models: Vec::new(),
            speech_loaded: false,
            quota: None,
            quota_checked: None,
            quota_stale: false,
            quota_updating: false,
            generation_pending: false,
            audio_location: AudioLocation::default(),
            generation_origin: None,
            recording_origin: None,
            speech_epoch: 0,
            speech_catalog_rev: 0,
            recordings: rec,
            recording_excerpts,
            media_stage_serial: 0,
            recording_serial: 0,
            latest_generated_recording: None,
            playlist_feedback: None,
            remote: None,
            history_cursor: None,
            history_previous: Vec::new(),
            history_pending: None,
            stability: 50,
            similarity: 75,
            speed: 100,
            busy: false,
            dialog_open: false,
            speech_tx,
        }
    }
    pub fn editing(&self) -> bool {
        matches!(self.schedule_view, ScheduleView::Editor(_))
    }
    pub fn has_unsaved_draft(&self, cx: &App) -> bool {
        let ScheduleView::Editor(original) = &self.schedule_view else {
            return false;
        };
        crate::schedule_workspace::draft_changed(original, &self.edit_plan(cx))
    }
    pub fn reset_schedule_view(&mut self) {
        self.schedule_view = ScheduleView::Closed;
        self.discard_for = None;
        self.popup = None;
    }
    fn retain_open_draft(&mut self, same: bool, cx: &mut Context<Self>) -> bool {
        if !self.editing() || (!same && self.popup.is_none() && !self.has_unsaved_draft(cx)) {
            return false;
        }
        if !same {
            self.feedback(
                self.t(
                    "Simpan atau batalkan draf yang terbuka untuk memilih jadwal lain.",
                    "Save or cancel the open draft before choosing another schedule.",
                ),
                false,
            );
        }
        crate::windows_app::present_schedule(cx);
        true
    }
    fn complete_close(&mut self, intent: DiscardFor, cx: &mut Context<Self>) {
        self.reset_schedule_view();
        match intent {
            DiscardFor::Close => crate::windows_app::close_schedule(cx),
            DiscardFor::Quit => {
                let _ = self.player.send(Command::Shutdown);
                cx.defer(|cx| cx.quit());
            }
        }
    }
    fn request_close(&mut self, intent: DiscardFor, cx: &mut Context<Self>) {
        if self.has_unsaved_draft(cx) {
            self.discard_for = Some(intent);
            crate::windows_app::present_schedule(cx);
        } else {
            self.complete_close(intent, cx);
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
    fn select_speech_voice(&mut self, id: &str) -> Result<()> {
        // Confirmations identify a voice by its provider ID, not by its position
        // in an asynchronously refreshed or filtered list.
        if self.page != Page::Speech || self.dialog_open || self.discard_for.is_some() {
            return Ok(());
        }
        self.ensure_speech_idle()?;
        let voice = self
            .voices
            .iter()
            .find(|voice| voice.voice_id == id)
            .context(self.t(
                "Suara ini tidak lagi tersedia.",
                "This voice is no longer available.",
            ))?;
        ensure!(
            speech_protocol::valid_id(id)
                && self
                    .selected_speech_model()
                    .is_none_or(|spec| spec.supports_voice(voice)),
            "{}",
            self.t(
                "Suara ini tidak didukung oleh model tersebut.",
                "This voice is not supported by the selected model."
            )
        );
        if self.config.settings.last_selected_voice_id != id {
            self.change(|config| {
                config.settings.last_selected_voice_id = id.into();
                Ok(())
            })?;
        }
        Ok(())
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
            Notice::Ended { .. } => {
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
                    .context("Restore sign-in setting")?;
            }
            return Err(err);
        }
        self.config = next;
        self.player.sync(&self.config);
        Ok(())
    }
    fn edit(&mut self, plan: Schedule, cx: &mut Context<Self>) {
        self.set_name_input(&plan, cx);
        self.schedule_view = ScheduleView::Editor(plan.clone());
        self.draft = plan;
        self.popup = None;
        self.draft_revision = self.draft_revision.wrapping_add(1);
        self.playlist_revision = self.playlist_revision.wrapping_add(1);
        self.playlist_keys.clear();
        self.extend_playlist_keys();
        crate::windows_app::present_schedule(cx);
    }
    fn set_name_input(&mut self, plan: &Schedule, cx: &mut App) {
        self.name = input::field(
            "Nama jadwal / Schedule name",
            plan.name.as_deref().unwrap_or_default(),
            cx,
        );
    }
    pub fn popup_kind(&self) -> Option<PopupKind> {
        self.popup.as_ref().map(|popup| popup.kind)
    }
    pub fn time_popup(&self) -> bool {
        self.popup_kind() == Some(PopupKind::Time)
    }
    pub fn draft_for_summary(&self, cx: &App) -> Schedule {
        self.popup
            .as_ref()
            .map(|p| p.before.clone())
            .unwrap_or_else(|| self.edit_plan(cx))
    }
    fn begin_popup(&mut self, kind: PopupKind, cx: &mut Context<Self>) {
        if !self.editing() || self.popup.is_some() {
            return;
        }
        if let PopupKind::Track(i) = kind
            && self.draft.media.get(i).is_none()
        {
            return;
        }
        self.draft_revision = self.draft_revision.wrapping_add(1);
        self.popup = Some(SchedulePopup {
            kind,
            before: self.edit_plan(cx),
        });
    }
    fn extend_playlist_keys(&mut self) {
        while self.playlist_keys.len() < self.draft.media.len() {
            self.playlist_keys.push(self.next_playlist_key);
            self.next_playlist_key = self.next_playlist_key.wrapping_add(1);
        }
    }
    fn end_popup(&mut self, apply: bool, cx: &mut Context<Self>) {
        if apply
            && self.popup.as_ref().is_some_and(|popup| {
                popup.kind == PopupKind::Media && popup.before.media.len() == self.draft.media.len()
            })
        {
            return;
        }
        let Some(popup) = self.popup.take() else {
            return;
        };
        if !apply {
            self.set_name_input(&popup.before, cx);
            self.draft = popup.before;
        } else if popup.kind == PopupKind::Media {
            self.extend_playlist_keys();
            self.playlist_revision = self.playlist_revision.wrapping_add(1);
        }
        self.draft_revision = self.draft_revision.wrapping_add(1);
    }
    pub fn move_from_drop(
        &mut self,
        revision: u64,
        from: u64,
        target: u64,
        cx: &mut Context<Self>,
    ) {
        if self.playlist_revision != revision
            || self.popup.is_some()
            || !self.editing()
            || self.discard_for.is_some()
        {
            return;
        }
        if crate::schedule_workspace::move_playlist_track(
            &mut self.draft.media,
            &mut self.playlist_keys,
            from,
            target,
        ) {
            self.record_playlist_edit(PlaylistFeedback::Moved(from));
            cx.notify();
        }
    }
    fn record_playlist_edit(&mut self, edit: PlaylistFeedback) {
        self.playlist_revision = self.playlist_revision.wrapping_add(1);
        self.playlist_feedback = Some((self.playlist_revision, edit));
    }
    fn add_media(&mut self, cx: &mut Context<Self>) {
        let revision = self.draft_revision;
        let dialog = self.editor_picker(cx);
        self.prompt(
            cx,
            async move { Ok(dialog.pick_files().await) },
            move |m, files, cx| {
                if m.draft_revision == revision {
                    m.stage_local_media(files.into_iter().map(|file| file.path().to_owned()), cx);
                }
                Ok(())
            },
        );
    }
    pub(crate) fn stage_local_media(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if self.popup_kind() != Some(PopupKind::Media)
            || self.discard_for.is_some()
            || self.dialog_open
        {
            return;
        }
        let queue_was_empty = self
            .popup
            .as_ref()
            .is_some_and(|popup| popup.before.media.len() == self.draft.media.len());
        self.feedback = None;
        let mut skipped = 0;
        let mut added = 0;
        for path in paths {
            if let Some(track) = local_media_track(&path) {
                self.draft.media.push(track);
                added += 1;
            } else {
                skipped += 1;
            }
        }
        if added > 0 && queue_was_empty {
            self.media_stage_serial = self.media_stage_serial.wrapping_add(1);
        }
        if skipped > 0 {
            let label = self.t(
                "Berkas atau folder yang dilewati",
                "Files or folders skipped",
            );
            self.feedback(format!("{label}: {skipped}"), added == 0);
        }
        cx.notify();
    }
    fn editor_picker(&self, cx: &mut Context<Self>) -> rfd::AsyncFileDialog {
        let mut dialog = picker();
        if cx.has_global::<Desktop>()
            && let Some(handle) = cx.global::<Desktop>().schedule
        {
            // The current UI event may already have borrowed the editor window.
            // Its platform-owned modal dialog still works when unparented.
            if let Ok(with_parent) = handle.update(cx, |_, w, _| picker().set_parent(w)) {
                dialog = with_parent;
            }
        }
        dialog
    }
    fn edit_plan(&self, cx: &App) -> Schedule {
        let mut s = self.draft.clone();
        s.name = Some(self.name.read(cx).text().trim().to_owned());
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
    pub fn selected_speech_model(&self) -> Option<&ModelSpec> {
        self.speech_model(&self.config.settings.last_selected_model_id)
    }

    pub fn speech_model(&self, id: &str) -> Option<&ModelSpec> {
        self.speech_models
            .iter()
            .find(|spec| spec.model_id == id && spec.offered())
    }

    pub fn speech_selection(&self) -> Result<(&ModelSpec, &Voice, &str), &'static str> {
        let Some(spec) = self.selected_speech_model() else {
            return Err(if self.speech_loaded {
                self.t("Pilih model yang tersedia.", "Choose an available model.")
            } else {
                self.t(
                    "Muat model dan suara dahulu.",
                    "Load models and voices first.",
                )
            });
        };
        let Some(voice) = self.voice().and_then(|i| self.voices.get(i)) else {
            return Err(if self.voices.is_empty() {
                self.t(
                    "Tidak ada suara yang tersedia untuk kunci ini.",
                    "No voices are available for this key.",
                )
            } else {
                self.t("Pilih suara yang tersedia.", "Choose an available voice.")
            });
        };
        if !spec.supports_voice(voice) {
            return Err(self.t(
                "Suara ini tidak didukung oleh model tersebut.",
                "This voice is not supported by the selected model.",
            ));
        }
        let lang = language(&self.config.settings.last_selected_language);
        if !spec.supports_language(lang) {
            return Err(self.t(
                "Pilih bahasa yang didukung oleh model.",
                "Choose a language supported by the model.",
            ));
        }
        Ok((spec, voice, lang))
    }

    fn speech_placeholder(&self) -> &'static str {
        self.t("Tulis pengumuman Anda…", "Write your announcement…")
    }

    pub fn estimate_line(&self, estimated: Option<u64>) -> String {
        match estimated {
            Some(n) => format!(
                "{}: ≈{n} {}",
                self.t("Perkiraan biaya", "Estimated cost"),
                self.t("kredit", "credits")
            ),
            None => self
                .t(
                    "Perkiraan biaya tidak tersedia",
                    "Estimated cost unavailable",
                )
                .into(),
        }
    }

    fn clear_speech_catalog(&mut self) {
        self.speech_loaded = false;
        self.speech_catalog_rev = self.speech_catalog_rev.wrapping_add(1);
        self.speech_models.clear();
        self.voices.clear();
    }

    fn credentials_changed(&mut self) {
        self.speech_epoch = self.speech_epoch.wrapping_add(1);
        self.clear_speech_catalog();
        self.quota = None;
        self.quota_checked = None;
        self.quota_stale = false;
        self.quota_updating = false;
        self.generation_pending = false;
        self.generation_origin = None;
        self.recording_origin = None;
        self.remote = None;
        self.history_cursor = None;
        self.history_previous.clear();
        self.history_pending = None;
    }

    fn ensure_speech_idle(&self) -> Result<()> {
        ensure!(
            !self.busy,
            "{}",
            self.t(
                "Tunggu hingga permintaan ElevenLabs selesai.",
                "Wait for the current ElevenLabs request to finish.",
            )
        );
        Ok(())
    }

    fn speak(&mut self, task: speech::Task) -> Result<()> {
        self.ensure_speech_idle()?;
        let generation = matches!(task, speech::Task::Generate { .. });
        let loading = matches!(task, speech::Task::Load);
        let refresh_balance = matches!(task, speech::Task::RefreshUsage);
        let tx = self.speech_tx.clone();
        let epoch = self.speech_epoch;
        std::thread::Builder::new()
            .name("siputar-speech".into())
            .spawn(move || {
                let _ = tx.send_blocking((epoch, speech::run(task)));
            })?;
        self.busy = true;
        if loading {
            self.clear_speech_catalog();
        }
        if loading || generation || refresh_balance {
            // Keep the previous snapshot visible, but don't present it as current
            // during a POST, account refresh, or after a failed balance read.
            self.quota_stale = self.quota.is_some();
            self.quota_updating = true;
        }
        self.generation_pending = generation;
        self.generation_origin =
            (generation && self.page == Page::Speech).then_some(self.audio_location);
        Ok(())
    }

    pub fn response_for(&mut self, (epoch, response): speech::Completion) -> Result<()> {
        if epoch != self.speech_epoch {
            return Ok(());
        }
        let refresh_balance = std::mem::take(&mut self.generation_pending);
        let result = self.response(response);
        self.generation_origin = None;
        self.history_pending = None;
        self.quota_updating = false;
        if refresh_balance {
            // Publish the audio result first. Even a failed attempt may have been
            // billed; follow it with one read-only request, never another POST.
            let _ = self.speak(speech::Task::RefreshUsage);
        }
        result
    }

    pub(crate) fn generating_audio(&self) -> bool {
        self.generation_pending
    }

    fn recording_reveal_allowed(&self, serial: u64) -> bool {
        serial == self.recording_serial
            && self.audio_location.accepts(
                self.recording_origin,
                self.page == Page::Speech && !self.dialog_open,
            )
    }

    fn apply_usage(&mut self, usage: Option<Usage>) {
        if let Some(usage) = usage {
            self.quota = Some(usage);
            self.quota_checked = Some(chrono::Local::now());
            self.quota_stale = false;
        } else {
            self.quota_stale = self.quota.is_some();
        }
    }

    pub fn history_has_previous(&self) -> bool {
        !self.history_previous.is_empty()
    }

    fn fetch_history(&mut self, nav: HistoryNavigation) -> Result<()> {
        let cursor = match nav {
            HistoryNavigation::Newest => None,
            HistoryNavigation::Previous => self
                .history_previous
                .last()
                .context("No newer history page")?
                .clone(),
            HistoryNavigation::Next => Some(
                self.remote
                    .as_ref()
                    .and_then(|page| page.next.as_ref())
                    .context("No older history page")?
                    .clone(),
            ),
        };
        self.speak(speech::Task::FetchHistory(cursor.clone()))?;
        self.history_pending = Some((nav, cursor));
        Ok(())
    }

    fn apply_history(&mut self, mut page: HistoryPage) {
        let (nav, cursor) = self
            .history_pending
            .take()
            .unwrap_or((HistoryNavigation::Newest, None));
        match nav {
            HistoryNavigation::Newest => self.history_previous.clear(),
            HistoryNavigation::Previous => {
                self.history_previous.pop();
            }
            HistoryNavigation::Next => self.history_previous.push(self.history_cursor.clone()),
        }
        self.history_cursor = cursor;
        if page.next.is_some()
            && (page.next == self.history_cursor || self.history_previous.contains(&page.next))
        {
            page.next = None;
        }
        self.remote = Some(page);
    }

    fn speech_error(&self, error: ServiceError) -> String {
        match error {
            ServiceError::Authentication => self.t("Kunci API ditolak. Periksa kunci di Pengaturan.", "API key rejected. Check the key in Settings.").into(),
            ServiceError::Credits => self.t("Kredit ElevenLabs tidak cukup. Periksa saldo atau gunakan rekaman yang sudah ada.", "Not enough ElevenLabs credits. Check the balance or use an existing recording.").into(),
            ServiceError::Permission => self.t("Kunci atau paket ini tidak memiliki akses yang diperlukan.", "This key or plan does not have the required access.").into(),
            ServiceError::ModelAccess => self.t("Akun ini tidak dapat memakai model tersebut. Muat ulang katalog atau pilih model lain.", "This account cannot use that model. Reload the catalog or choose another model.").into(),
            ServiceError::VoiceAccess => self.t("Suara ini tidak tersedia untuk akun atau model ini.", "This voice is not available for this account or model.").into(),
            ServiceError::Rate | ServiceError::Concurrency | ServiceError::Busy => self.t("ElevenLabs sedang sibuk atau membatasi permintaan. Coba lagi nanti.", "ElevenLabs is busy or limiting requests. Try again later.").into(),
            ServiceError::TextTooLong => self.t("Teks terlalu panjang untuk model ini. Pendekkan teksnya.", "This text is too long for the selected model. Shorten it and try again.").into(),
            ServiceError::Uncertain => self.t("Hasil permintaan belum diketahui. Periksa Riwayat ElevenLabs sebelum membuat ulang.", "The result is unknown. Check ElevenLabs History before generating again.").into(),
            ServiceError::AudioSave => self.t("ElevenLabs mengirim audio, tetapi SIPUTAR tidak bisa menyimpannya. Periksa folder atau unduh dari Riwayat; jangan buat ulang.", "ElevenLabs returned audio, but SIPUTAR couldn’t save it. Check the folder or download from History rather than generating again.").into(),
            ServiceError::InvalidHistory => self.t("Format riwayat ElevenLabs tidak dikenali. Coba muat riwayat lagi.", "ElevenLabs returned history in an unexpected format. Try loading history again.").into(),
            ServiceError::Other(status) => format!("{} ({status}).", self.t("Permintaan ElevenLabs gagal", "ElevenLabs request failed")),
        }
    }
    fn load_recording_excerpts(paths: &[PathBuf], scripts: &Path) -> HashMap<PathBuf, String> {
        paths
            .iter()
            .take(100)
            .filter_map(|path| {
                speech::recording_excerpt(path, scripts).map(|text| (path.clone(), text))
            })
            .collect()
    }

    pub fn reload_local(&mut self) {
        self.recordings =
            speech::recordings(&speech::folder(&self.config.settings, &self.profile.root));
        self.recording_excerpts = Self::load_recording_excerpts(
            &self.recordings,
            &speech::script_folder(&self.profile.root),
        );
    }
    pub fn response(&mut self, response: Result<speech::Response>) -> Result<()> {
        self.busy = false;
        let response = match response {
            Ok(response) => response,
            Err(e) => {
                if let Some(error) = e.downcast_ref::<ServiceError>() {
                    self.feedback(self.speech_error(*error), true);
                    return Ok(());
                }
                return Err(e);
            }
        };
        match response {
            speech::Response::Loaded(catalog) => {
                self.speech_loaded = true;
                self.speech_catalog_rev = self.speech_catalog_rev.wrapping_add(1);
                self.speech_models = catalog.models;
                self.voices = catalog.voices;
                self.apply_usage(catalog.usage);
                // Restore the exact preference. Missing models or voices are
                // never replaced behind the user's back.
                self.feedback(
                    self.t(
                        "Model dan suara diperbarui.",
                        "Models and voices refreshed.",
                    ),
                    false,
                );
            }
            speech::Response::Generated(path) => self.report_generated(path),
            speech::Response::Saved(path) => self.report_recording_saved(path),
            speech::Response::ScriptNotSaved(path, generated) => {
                if generated {
                    self.report_generated(path);
                } else {
                    self.report_recording_saved(path);
                }
                self.feedback(
                    self.t(
                        "Audio tersimpan, tetapi teksnya tidak dapat disimpan.",
                        "The audio was saved, but its script couldn’t be saved.",
                    ),
                    true,
                );
            }
            speech::Response::History(page) => self.apply_history(page),
            speech::Response::Usage(usage) => self.apply_usage(usage),
        }
        Ok(())
    }
    fn report_generated(&mut self, path: PathBuf) {
        if path.is_file() {
            if !self.recordings.contains(&path) {
                self.recording_serial = self.recording_serial.wrapping_add(1);
                self.recording_origin = self.generation_origin;
                self.latest_generated_recording = Some(path.clone());
            }
            self.report_recording_saved(path);
        } else {
            self.feedback(
                self.t(
                    "Rekaman baru tidak ditemukan di lokasi penyimpanan.",
                    "The new recording was not found at its saved location.",
                ),
                true,
            );
        }
    }

    fn report_recording_saved(&mut self, path: PathBuf) {
        self.reload_local();
        if !self.recordings.contains(&path) {
            self.recordings.insert(0, path.clone());
        }
        self.feedback(
            format!("{}: {}", self.t("Tersimpan", "Saved"), path.display()),
            false,
        );
    }
    /// AppKit native sheets (or synchronous fallback dialogs) must never run
    /// while GPUI is updating the model. AppKit can deliver timer, playback
    /// and other UI events before a dialog closes.
    fn prompt<T: 'static>(
        &mut self,
        cx: &mut Context<Self>,
        wait: impl Future<Output = Result<Option<T>>> + 'static,
        apply: impl FnOnce(&mut Self, T, &mut Context<Self>) -> Result<()> + 'static,
    ) {
        self.dialog_open = true;
        cx.spawn(async move |weak, ax| {
            let choice = wait.await;
            let _ = ax.update(|cx| {
                weak.update(cx, |m, cx| {
                    m.dialog_open = false;
                    let result = match choice {
                        Ok(Some(v)) => apply(m, v, cx),
                        Ok(None) => Ok(()),
                        Err(e) => Err(e),
                    };
                    if let Err(e) = result {
                        m.feedback(format!("{e:#}"), true);
                    }
                    cx.notify();
                })
            });
        })
        .detach();
    }
    fn confirm(
        &mut self,
        cx: &mut Context<Self>,
        message: impl Into<String>,
        apply: impl FnOnce(&mut Self, &mut Context<Self>) -> Result<()> + 'static,
    ) {
        let message = message.into();
        self.prompt(
            cx,
            async move {
                use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult};
                let answer = AsyncMessageDialog::new()
                    .set_title("SIPUTAR")
                    .set_description(message)
                    .set_buttons(MessageButtons::YesNo)
                    .show()
                    .await;
                Ok((answer == MessageDialogResult::Yes).then_some(()))
            },
            move |m, (), cx| apply(m, cx),
        );
    }
    #[cfg(target_os = "macos")]
    pub fn dialog_pending(&self) -> bool {
        self.dialog_open
    }
    fn show_page(&mut self, dest: Page) {
        if self.page != dest {
            self.audio_location.navigated();
        }
        self.page = dest;
        if self.page == Page::Speech {
            self.reload_local();
        }
    }
    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        if (self.dialog_open && action != Action::Stop)
            || (self.discard_for.is_some()
                && !matches!(
                    action,
                    Action::KeepEditing
                        | Action::DiscardDraft
                        | Action::Save
                        | Action::Stop
                        | Action::Quit
                ))
        {
            return;
        }
        let required_popup = match action {
            Action::Day(_) | Action::Week | Action::Daily => Some(PopupKind::Days),
            Action::Repeat(_) | Action::Forever => Some(PopupKind::Repeat),
            Action::Reminder(_) | Action::ClearReminders => Some(PopupKind::Reminders),
            Action::SetDraftEnabled(_) => Some(PopupKind::Status),
            _ => None,
        };
        if let Some(kind) = required_popup
            && self.popup_kind() != Some(kind)
        {
            return;
        }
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
            Page(dest) => self.show_page(dest),
            ScheduleScope(scope) => self.schedule_scope = scope,
            New => {
                if !self.retain_open_draft(false, cx) {
                    self.edit(Schedule::default(), cx);
                }
            }
            Details(i) => {
                let schedule = sched(i)?;
                let same = self.editing() && schedule.id == self.draft.id;
                if !self.retain_open_draft(same, cx) {
                    self.inspected = Some(schedule.id.clone());
                    self.edit(schedule, cx);
                }
            }
            OpenPopup(kind) => self.begin_popup(kind, cx),
            ApplyPopup => self.end_popup(true, cx),
            CancelPopup => self.end_popup(false, cx),
            Duplicate(i) => {
                let schedule = sched(i)?;
                if !self.retain_open_draft(false, cx) {
                    self.inspected = Some(schedule.id.clone());
                    self.edit(schedule.duplicate(), cx);
                }
            }
            Remove(i) => {
                let old = sched(i)?;
                if self.editing() && self.draft.id == old.id {
                    // Even a clean opened draft cannot remain after its source is deleted.
                    self.feedback(
                        self.t(
                            "Tutup editor sebelum menghapus jadwal ini.",
                            "Close the editor before deleting this schedule.",
                        ),
                        false,
                    );
                    crate::windows_app::present_schedule(cx);
                    return Ok(());
                }
                self.confirm(
                    cx,
                    format!("{} “{}”?", self.t("Hapus", "Delete"), old.title()),
                    move |m, _| {
                        m.change(|c| {
                            c.schedules.retain(|s| s.id != old.id);
                            Ok(())
                        })?;
                        m.feedback(m.t("Jadwal dihapus.", "Schedule removed."), false);
                        Ok(())
                    },
                );
            }
            Play(i) => self.play(sched(i)?)?,
            PauseClock => self.change(|c| {
                c.paused = !c.paused;
                Ok(())
            })?,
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
            SetDraftEnabled(enabled) => self.draft.enabled = enabled,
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
            Chime(n)
                if self
                    .popup
                    .as_ref()
                    .is_some_and(|p| p.kind == PopupKind::Media) =>
            {
                let (name, _) = CHIMES.get(n).context("Invalid built-in chime")?;
                self.draft
                    .media
                    .push(siputar_desktop::Track::new(format!("/media/{name}")));
            }
            AddFiles
                if self
                    .popup
                    .as_ref()
                    .is_some_and(|p| p.kind == PopupKind::Media) =>
            {
                self.add_media(cx)
            }
            Chime(_) | AddFiles => {}
            Track(i, op) => {
                let modal_op = matches!(
                    op,
                    TrackOp::More | TrackOp::Less | TrackOp::Replace | TrackOp::Preview
                );
                if !self.editing()
                    || if modal_op {
                        self.popup.as_ref().map(|p| p.kind) != Some(PopupKind::Track(i))
                    } else {
                        self.popup.is_some()
                    }
                {
                    return Ok(());
                }
                let media = &mut self.draft.media;
                let len = media.len();
                let t = media.get_mut(i).context("Invalid track")?;
                match op {
                    TrackOp::Up if i > 0 => {
                        media.swap(i, i - 1);
                        self.playlist_keys.swap(i, i - 1);
                        self.record_playlist_edit(PlaylistFeedback::Moved(
                            self.playlist_keys[i - 1],
                        ));
                    }
                    TrackOp::Down if i + 1 < len => {
                        media.swap(i, i + 1);
                        self.playlist_keys.swap(i, i + 1);
                        self.record_playlist_edit(PlaylistFeedback::Moved(
                            self.playlist_keys[i + 1],
                        ));
                    }
                    TrackOp::Up | TrackOp::Down => {}
                    TrackOp::Remove => {
                        media.remove(i);
                        let deleted = self.playlist_keys.remove(i);
                        let neighbor = self
                            .playlist_keys
                            .get(i)
                            .or_else(|| self.playlist_keys.last())
                            .copied();
                        self.record_playlist_edit(PlaylistFeedback::Removed { deleted, neighbor });
                    }
                    TrackOp::More => t.loop_count = t.loop_count.max(1).saturating_add(1),
                    TrackOp::Less => t.loop_count = t.loop_count.saturating_sub(1).max(1),
                    TrackOp::Replace => {
                        let revision = self.draft_revision;
                        let dialog = self.editor_picker(cx);
                        self.prompt(
                            cx,
                            async move { Ok(dialog.pick_file().await) },
                            move |m, file, _| {
                                if m.draft_revision == revision
                                    && let Some(item) = m.draft.media.get_mut(i)
                                {
                                    item.path = file.path().to_string_lossy().into_owned();
                                }
                                Ok(())
                            },
                        );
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
            Save if self.editing() && self.popup.is_none() => {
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
                let id = schedule.id.clone();
                let reveal_in_all_days = !self
                    .schedule_scope
                    .includes(&schedule, chrono::Local::now().date_naive());
                self.change(|c| c.save_schedule(schedule))?;
                if reveal_in_all_days {
                    self.schedule_scope = crate::schedule_workspace::ScheduleScope::AllDays;
                }
                self.inspected = Some(id);
                self.page = crate::desktop::Page::Schedules;
                self.complete_close(DiscardFor::Close, cx);
                let message = if reveal_in_all_days {
                    self.t(
                        "Jadwal disimpan. Menampilkan semua hari.",
                        "Schedule saved. Showing all days.",
                    )
                } else {
                    self.t("Jadwal disimpan.", "Schedule saved.")
                };
                self.feedback(message, false);
            }
            Save => {}
            Cancel => self.request_close(DiscardFor::Close, cx),
            KeepEditing => self.discard_for = None,
            DiscardDraft => {
                if let Some(intent) = self.discard_for {
                    self.complete_close(intent, cx);
                }
            }
            Quit => self.request_close(DiscardFor::Quit, cx),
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
            #[cfg(windows)]
            Startup => self.change(|c| {
                c.settings.run_on_startup = !c.settings.run_on_startup;
                Ok(())
            })?,
            Import => {
                if self.editing() {
                    self.feedback(
                        self.t(
                            "Tutup editor sebelum mengimpor profil.",
                            "Close the editor before importing a profile.",
                        ),
                        false,
                    );
                    crate::windows_app::present_schedule(cx);
                    return Ok(());
                }
                let legacy = platform::legacy_path()?;
                let start = legacy
                    .parent()
                    .filter(|d| d.is_dir())
                    .unwrap_or(&self.profile.root)
                    .to_path_buf();
                self.prompt(cx,async move {
                    Ok(rfd::AsyncFileDialog::new().set_directory(start).set_file_name("app-config.json")
                        .add_filter("SIPUTAR",&["json"]).pick_file().await)
                }, |m,file,cx| {
                    let next=import_legacy(file.path())?;
                    let message=format!("{} {}. {}",next.schedules.len(),m.t("jadwal","schedules"),m.t(
                        "Ganti profil GPUI dan jeda penjadwal? Berkas asli tidak diubah. Tutup aplikasi lama sebelum mengaktifkan jadwal.",
                        "Replace the GPUI profile and pause scheduling? The original stays intact. Quit the old app before resuming."));
                    m.confirm(cx,message,move |m,cx|{
                        m.change(|c|{ *c=next; Ok(()) })?;
                        if !matches!(m.schedule_view, ScheduleView::Closed) {
                            m.complete_close(DiscardFor::Close, cx);
                        }
                        m.player.send(Command::Stop)?;
                        m.page=crate::desktop::Page::Schedules;
                        m.feedback(m.t(
                           "Data disalin. Tutup aplikasi lama lalu tekan Lanjutkan.",
                           "Data copied. Quit the old app, then resume scheduling.",
                        ),false);
                        Ok(())
                    });
                    Ok(())
                });
            }
            Backup => self.prompt(
                cx,
                async {
                    Ok(rfd::AsyncFileDialog::new()
                        .set_file_name("SIPUTAR-backup.json")
                        .add_filter("SIPUTAR", &["json"])
                        .save_file()
                        .await)
                },
                |m, file, _| {
                    use std::io::Write;
                    let bytes = serde_json::to_vec_pretty(&serde_json::json!({"config":m.config}))?;
                    let mut out = std::fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(file.path())
                        .context("Choose a new backup filename")?;
                    out.write_all(&bytes)?;
                    out.sync_all()?;
                    m.feedback(m.t("Cadangan tersimpan.", "Backup saved."), false);
                    Ok(())
                },
            ),
            OpenFolder => {
                let path = speech::folder(&self.config.settings, &self.profile.root);
                ensure!(path.is_absolute(), "Choose a folder");
                std::fs::create_dir_all(&path)?;
                #[cfg(target_os = "macos")]
                std::process::Command::new("/usr/bin/open")
                    .arg(&path)
                    .spawn()?;
                #[cfg(windows)]
                std::process::Command::new(
                    std::env::var_os("SystemRoot")
                        .map(PathBuf::from)
                        .context("Missing system root")?
                        .join("explorer.exe"),
                )
                .arg(path)
                .spawn()?;
            }
            PickFolder => self.prompt(
                cx,
                async { Ok(rfd::AsyncFileDialog::new().pick_folder().await) },
                |m, file, _| {
                    m.change(|c| {
                        c.settings.tts_audio_folder = file.path().to_string_lossy().into_owned();
                        Ok(())
                    })?;
                    m.reload_local();
                    Ok(())
                },
            ),
            SetCredential => {
                self.ensure_speech_idle()?;
                let indonesian = self.id();
                self.prompt(
                    cx,
                    async move { Ok(speech::ask_key(indonesian)?.then_some(())) },
                    |m, (), _| {
                        m.credentials_changed();
                        m.feedback(
                            m.t(
                                if cfg!(target_os = "macos") {
                                    "Kunci disimpan di Rantai Kunci Mac."
                                } else {
                                    "Kunci disimpan di Windows."
                                },
                                if cfg!(target_os = "macos") {
                                    "Saved in macOS Keychain."
                                } else {
                                    "Saved in Windows Credential Manager."
                                },
                            ),
                            false,
                        );
                        Ok(())
                    },
                );
            }
            OldCredential => {
                self.ensure_speech_idle()?;
                let msg = self.t(
                    "Salin kunci ElevenLabs dari SIPUTAR lama ke profil ini?",
                    "Copy the old SIPUTAR ElevenLabs key to this profile?",
                );
                self.prompt(
                    cx,
                    async move {
                        use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult};
                        if AsyncMessageDialog::new()
                            .set_title("SIPUTAR")
                            .set_description(msg)
                            .set_buttons(MessageButtons::YesNo)
                            .show()
                            .await
                            != MessageDialogResult::Yes
                        {
                            return Ok(None);
                        }
                        // The OS can itself display a Keychain confirmation.
                        speech::copy_old()?;
                        Ok(Some(()))
                    },
                    |m, (), _| {
                        m.credentials_changed();
                        m.feedback(m.t("Kunci disalin.", "Key copied."), false);
                        Ok(())
                    },
                );
            }
            ForgetCredential => {
                self.ensure_speech_idle()?;
                let msg = self.t(
                    "Hapus kunci profil ini saja?",
                    "Remove the API key from this profile only?",
                );
                self.prompt(
                    cx,
                    async move {
                        use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult};
                        if AsyncMessageDialog::new()
                            .set_title("SIPUTAR")
                            .set_description(msg)
                            .set_buttons(MessageButtons::YesNo)
                            .show()
                            .await
                            != MessageDialogResult::Yes
                        {
                            return Ok(None);
                        }
                        speech::clear_key()?;
                        Ok(Some(()))
                    },
                    |m, (), _| {
                        m.credentials_changed();
                        Ok(())
                    },
                );
            }
            Refresh => self.speak(speech::Task::Load)?,
            Remote => self.fetch_history(HistoryNavigation::Newest)?,
            RemotePrevious => self.fetch_history(HistoryNavigation::Previous)?,
            RemoteNext => self.fetch_history(HistoryNavigation::Next)?,
            Retrieve(i) => {
                let item = self
                    .remote
                    .as_ref()
                    .and_then(|history| history.items.get(i))
                    .context("Select a history item")?;
                self.speak(speech::Task::Retrieve {
                    item: item.id.clone(),
                    text: item.text.clone(),
                    folder: speech::folder(&self.config.settings, &self.profile.root),
                    scripts: speech::script_folder(&self.profile.root),
                })?;
            }
            Model(id) => {
                ensure!(
                    self.speech_model(id).is_some(),
                    "{}",
                    self.t("Model tidak tersedia.", "Model is not available.")
                );
                self.change(|c| {
                    c.settings.last_selected_model_id = id.into();
                    Ok(())
                })?;
            }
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
                self.ensure_speech_idle()?;
                let text = self.phrase.as_ref();
                let (spec, voice, lang) = self.speech_selection().map_err(anyhow::Error::msg)?;
                let chars = text.chars().count();
                ensure!(
                    !text.trim().is_empty() && chars <= spec.limit(),
                    "{} {}.",
                    self.t("Masukkan 1 hingga", "Enter 1 to"),
                    format_args!("{} {}", spec.limit(), self.t("karakter", "characters"))
                );
                let cost = spec.estimate(chars, voice);
                let request = speech_protocol::generation_request(
                    spec,
                    voice,
                    text,
                    lang,
                    Tuning {
                        stability: self.stability as f64 / 100.,
                        similarity_boost: self.similarity as f64 / 100.,
                        speed: self.speed as f64 / 100.,
                    },
                )?;
                let model_name =
                    speech_protocol::model_label(&spec.model_id).unwrap_or(&spec.model_id);
                let language_name = if lang == "id" {
                    "Bahasa Indonesia"
                } else {
                    "English"
                };
                let mut msg = format!(
                    "{} {chars} {}\n{model_name} · {} · {language_name}\n{}\n{}",
                    self.t("Kirim", "Send"),
                    self.t("karakter ke ElevenLabs?", "characters to ElevenLabs?"),
                    voice.name,
                    self.estimate_line(cost),
                    self.t(
                        "ElevenLabs menentukan biaya aktual sesuai akun dan suara.",
                        "ElevenLabs determines the actual charge for this account and voice.",
                    ),
                );
                if self.quota_stale {
                    msg.push('\n');
                    msg.push_str(self.t(
                        "Saldo di layar adalah saldo terakhir yang diketahui.",
                        "The displayed balance is the last known value.",
                    ));
                }
                match (&self.quota, cost) {
                    (Some(quota), Some(estimate)) if estimate > quota.remaining() => {
                        msg.push('\n');
                        msg.push_str(self.t(
                            "Perkiraan melebihi saldo bawaan yang terakhir diketahui.",
                            "The estimate exceeds the last known included balance.",
                        ));
                    }
                    (None, _) => {
                        msg.push('\n');
                        msg.push_str(self.t(
                            "Saldo kredit saat ini tidak diketahui.",
                            "The current credit balance is unknown.",
                        ));
                    }
                    _ => {}
                }
                let epoch = self.speech_epoch;
                let task = speech::Task::Generate {
                    request,
                    folder: speech::folder(&self.config.settings, &self.profile.root),
                    scripts: speech::script_folder(&self.profile.root),
                };
                self.confirm(cx, msg, move |m, _| {
                    ensure!(
                        m.speech_epoch == epoch,
                        "ElevenLabs credentials changed. Reload models and voices."
                    );
                    m.speak(task)
                });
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
                } else if !self.retain_open_draft(false, cx) {
                    self.edit(s, cx);
                }
            }
        }
        Ok(())
    }
}
pub fn language(lang: &str) -> &str {
    if lang == "en" { "en" } else { "id" }
}
#[cfg(target_os = "macos")]
const MEDIA_EXTENSIONS: &[&str] = &["mp3", "wav", "flac", "ogg", "mp4", "m4v", "mov"];
#[cfg(windows)]
const MEDIA_EXTENSIONS: &[&str] = &[
    "mp3", "wav", "flac", "ogg", "mp4", "m4v", "mov", "avi", "wmv", "mpg", "mpeg",
];

fn local_media_track(path: &Path) -> Option<siputar_desktop::Track> {
    let name = path.to_str()?;
    let extension = path.extension()?.to_str()?;
    (path.is_absolute()
        && MEDIA_EXTENSIONS
            .iter()
            .any(|allowed| extension.eq_ignore_ascii_case(allowed))
        && path.is_file())
    .then(|| siputar_desktop::Track::new(name))
}

fn picker() -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().add_filter("Audio / Video", MEDIA_EXTENSIONS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_drop_accepts_matching_files_but_not_folders_or_unsupported_paths() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let wave = temp.path().join("Fixture.WAV");
        let mp3 = temp.path().join("second.mp3");
        let folder = temp.path().join("folder.wav");
        let unsupported = temp.path().join("notes.txt");
        for path in [&wave, &mp3, &unsupported] {
            std::fs::write(path, [])?;
        }
        std::fs::create_dir(folder.as_path())?;
        assert_eq!(
            local_media_track(&wave).unwrap().path,
            wave.to_str().unwrap()
        );
        assert_eq!(local_media_track(&mp3).unwrap().path, mp3.to_str().unwrap());
        assert!(local_media_track(&folder).is_none());
        assert!(local_media_track(&unsupported).is_none());
        assert!(local_media_track(&temp.path().join("missing.mp3")).is_none());
        assert!(local_media_track(Path::new("relative.mp3")).is_none());
        Ok(())
    }
}
