use chrono::{Datelike, NaiveDate};
use siputar_desktop::Schedule;

/// Dashboard view only. Use the same Monday-based weekday numbers as the
/// scheduler without suppressing disabled, empty, or already-past schedules.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScheduleScope {
    #[default]
    Today,
    AllDays,
}

impl ScheduleScope {
    pub(crate) fn includes(self, schedule: &Schedule, date: NaiveDate) -> bool {
        self == Self::AllDays
            || schedule
                .active_days
                .contains(&(date.weekday().number_from_monday() as u8))
    }
}

/// Draft row keys are per occurrence, not file paths or imported track IDs.
pub(crate) fn move_playlist_track<T>(
    media: &mut Vec<T>,
    keys: &mut Vec<u64>,
    from: u64,
    target: u64,
) -> bool {
    if media.len() != keys.len() || from == target {
        return false;
    }
    let (Some(from_ix), Some(to_ix)) = (
        keys.iter().position(|key| *key == from),
        keys.iter().position(|key| *key == target),
    ) else {
        return false;
    };
    let media_item = media.remove(from_ix);
    media.insert(to_ix, media_item);
    keys.remove(from_ix);
    keys.insert(to_ix, from);
    true
}

/// Preserve a precise whole-percent knob without accumulating float steps or
/// rewriting a legacy fractional value until the user actually moves it.
pub(crate) fn volume_percent(volume: f32) -> u8 {
    (volume * 100.).round().clamp(0., 100.) as u8
}

pub(crate) fn volume_from_slider(percent: f32) -> Option<f32> {
    percent
        .is_finite()
        .then(|| percent.round().clamp(0., 100.) / 100.)
}

/// Split the canonical 24-hour display without changing the stored trigger.
pub(crate) fn dashboard_time_parts(time: &str) -> (&str, &str) {
    let bytes = time.as_bytes();
    if bytes.len() == 8 && bytes[2] == b':' && bytes[5] == b':' {
        time.split_at(5)
    } else {
        (time, "")
    }
}

pub(crate) fn draft_changed(before: &Schedule, after: &Schedule) -> bool {
    // Do not prompt just because the optional name entry was created with an
    // empty string. Compare the same normalized title that Save would write.
    let mut normalized = before.clone();
    normalized.name = Some(before.name.as_deref().unwrap_or("").trim().to_owned());
    &normalized != after
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaybackActivity {
    Idle,
    Paused,
    Playing,
}
impl PlaybackActivity {
    pub(crate) fn from_queue(queued: bool, paused: bool) -> Self {
        match (queued, paused) {
            (false, _) => Self::Idle,
            (true, true) => Self::Paused,
            (true, false) => Self::Playing,
        }
    }

    pub(crate) fn active(self) -> bool {
        self == Self::Playing
    }
}

/// A gentle decorative rhythm, not a volume or audio-signal measurement.
pub(crate) fn playback_bar_height(bar: usize, phase: f32) -> f32 {
    let offsets = [0.08, 0.38, 0.71];
    let scales = [0.72, 1.0, 0.88];
    let angle = std::f32::consts::TAU * (phase + offsets[bar]);
    3.0 + (angle.sin() + 1.0) * 4.5 * scales[bar]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScheduleState {
    Enabled,
    Disabled,
    Playing,
    PlaybackPaused,
}

impl ScheduleState {
    pub(crate) fn for_row(schedule: &Schedule, playing_id: Option<&str>, paused: bool) -> Self {
        // Manual playback of a disabled schedule is valid. It temporarily
        // replaces the card's enabled state, but only for the matching ID.
        if playing_id == Some(schedule.id.as_str()) {
            if paused {
                Self::PlaybackPaused
            } else {
                Self::Playing
            }
        } else if schedule.enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }

    pub(crate) fn playback(self) -> Option<PlaybackActivity> {
        match self {
            Self::Playing => Some(PlaybackActivity::Playing),
            Self::PlaybackPaused => Some(PlaybackActivity::Paused),
            Self::Enabled | Self::Disabled => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schedule(id: &str) -> Schedule {
        Schedule {
            id: id.to_owned(),
            ..Schedule::default()
        }
    }

    #[test]
    fn playback_activity_distinguishes_paused_from_idle_but_neither_is_active() {
        assert_eq!(
            PlaybackActivity::from_queue(false, true),
            PlaybackActivity::Idle
        );
        assert_eq!(
            PlaybackActivity::from_queue(true, true),
            PlaybackActivity::Paused
        );
        assert!(!PlaybackActivity::from_queue(false, false).active());
        assert!(!PlaybackActivity::from_queue(true, true).active());
        assert!(PlaybackActivity::from_queue(true, false).active());
    }

    #[test]
    fn decorative_bar_heights_are_small_and_vary_across_one_cycle() {
        for index in 0..3 {
            for step in 0..=20 {
                assert!((3.0..=12.0).contains(&playback_bar_height(index, step as f32 / 20.0)));
            }
            assert!(
                (playback_bar_height(index, 0.0) - playback_bar_height(index, 1.0)).abs() < 0.0001
            );
            assert_ne!(
                playback_bar_height(index, 0.0),
                playback_bar_height(index, 0.5)
            );
        }
    }

    #[test]
    fn dashboard_time_keeps_seconds_and_tolerates_noncanonical_labels() {
        assert_eq!(dashboard_time_parts("08:09:00"), ("08:09", ":00"));
        assert_eq!(dashboard_time_parts("23:59:59"), ("23:59", ":59"));
        assert_eq!(dashboard_time_parts("08:09"), ("08:09", ""));
        assert_eq!(dashboard_time_parts("before 6"), ("before 6", ""));
        assert_eq!(dashboard_time_parts("時間"), ("時間", ""));
    }

    #[test]
    fn volume_slider_rounds_whole_percent_and_rejects_bad_input() {
        assert_eq!(volume_percent(0.5999), 60);
        assert_eq!(volume_percent(0.524), 52);
        assert_eq!(volume_from_slider(53.3), Some(0.53));
        assert_eq!(volume_from_slider(53.7), Some(0.54));
        assert_eq!(volume_from_slider(-1.), Some(0.));
        assert_eq!(volume_from_slider(120.), Some(1.));
        assert_eq!(volume_from_slider(f32::NAN), None);
        assert_eq!(volume_from_slider(f32::INFINITY), None);
        assert_eq!(volume_percent(volume_from_slider(67.).unwrap()), 67);
    }

    #[test]
    fn drag_moves_one_occurrence_without_losing_duplicates_and_checks_bounds() {
        let mut media = vec![("sound.wav", 50), ("sound.wav", 90), ("end.wav", 100)];
        let mut keys = vec![10, 20, 30];
        assert!(move_playlist_track(&mut media, &mut keys, 10, 30));
        assert_eq!((media[0], media[2]), (("sound.wav", 90), ("sound.wav", 50)));
        assert_eq!(keys, [20, 30, 10]);
        assert!(move_playlist_track(&mut media, &mut keys, 10, 20));
        assert_eq!(keys, [10, 20, 30]);
        assert!(!move_playlist_track(&mut media, &mut keys, 10, 10));
        assert!(!move_playlist_track(&mut media, &mut keys, 90, 10));
        assert!(!move_playlist_track(&mut media, &mut keys, 10, 90));
    }

    #[test]
    fn an_unmodified_optional_title_is_not_an_unsaved_edit() {
        let empty = schedule("fixture");
        let mut draft = empty.clone();
        draft.name = Some(String::new());
        assert!(!draft_changed(&empty, &draft));
        draft.name = Some("New title".into());
        assert!(draft_changed(&empty, &draft));
        let mut padded = empty;
        padded.name = Some(" New title  ".into());
        assert!(!draft_changed(&padded, &draft));
    }

    #[test]
    fn changing_and_restoring_playlist_and_seconds_updates_draft_state() {
        let mut saved = schedule("fixture");
        saved.name = Some("Announcement".into());
        saved.media = vec![
            siputar_desktop::Track::new("first.wav"),
            siputar_desktop::Track::new("second.wav"),
        ];
        let mut draft = saved.clone();
        draft.media.swap(0, 1);
        assert!(draft_changed(&saved, &draft));
        draft.media.swap(0, 1);
        draft.time = "08:00:07".into();
        assert!(draft_changed(&saved, &draft));
        draft.time = saved.time.clone();
        assert!(!draft_changed(&saved, &draft));
    }

    #[test]
    fn only_the_matching_schedule_shows_playback_in_place_of_enablement() {
        let mut disabled = schedule("disabled-id");
        disabled.enabled = false;
        disabled.name = Some("Same name".into());
        let mut enabled = disabled.clone();
        enabled.id = "enabled-id".into();
        enabled.enabled = true;

        assert_eq!(
            ScheduleState::for_row(&disabled, None, false),
            ScheduleState::Disabled
        );
        assert_eq!(
            ScheduleState::for_row(&enabled, None, false),
            ScheduleState::Enabled
        );
        assert_eq!(
            ScheduleState::for_row(&disabled, Some(&disabled.id), false),
            ScheduleState::Playing
        );
        assert_eq!(
            ScheduleState::for_row(&disabled, Some(&disabled.id), true),
            ScheduleState::PlaybackPaused
        );
        assert_eq!(
            ScheduleState::for_row(&enabled, Some(&disabled.id), true),
            ScheduleState::Enabled
        );

        assert_eq!(
            ScheduleState::for_row(&disabled, Some(&enabled.id), false),
            ScheduleState::Disabled
        );
        assert_eq!(
            ScheduleState::for_row(&enabled, Some(&enabled.id), false),
            ScheduleState::Playing
        );
        assert_eq!(
            ScheduleState::for_row(&enabled, Some(&enabled.id), true),
            ScheduleState::PlaybackPaused
        );
        assert_eq!(
            ScheduleState::for_row(&enabled, None, true),
            ScheduleState::Enabled
        );
        assert!(!disabled.enabled);
        assert!(enabled.enabled);
    }
}

#[cfg(test)]
mod schedule_scope_tests {
    use super::*;

    #[test]
    fn defaults_to_today_and_keeps_disabled_daily_and_earlier_schedules() {
        let monday = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        assert_eq!(ScheduleScope::default(), ScheduleScope::Today);
        let daily = Schedule::default();
        let monday_disabled = Schedule {
            enabled: false,
            active_days: vec![1],
            time: "00:01:00".into(),
            ..Schedule::default()
        };
        let tuesday = Schedule {
            active_days: vec![2],
            ..Schedule::default()
        };
        let no_days = Schedule {
            enabled: false,
            active_days: vec![],
            ..Schedule::default()
        };
        let schedules = [daily, tuesday, monday_disabled, no_days];
        let indexes = |scope: ScheduleScope, date| {
            schedules
                .iter()
                .enumerate()
                .filter_map(|(i, schedule)| scope.includes(schedule, date).then_some(i))
                .collect::<Vec<_>>()
        };
        assert_eq!(indexes(ScheduleScope::Today, monday), vec![0, 2]);
        assert_eq!(
            indexes(ScheduleScope::Today, monday.succ_opt().unwrap()),
            vec![0, 1]
        );
        assert_eq!(indexes(ScheduleScope::AllDays, monday), vec![0, 1, 2, 3]);
    }

    #[test]
    fn follows_the_local_weekday_across_sunday_midnight() {
        let sunday = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let sunday_only = Schedule {
            active_days: vec![7],
            ..Schedule::default()
        };
        assert!(ScheduleScope::Today.includes(&sunday_only, sunday));
        assert!(!ScheduleScope::Today.includes(&sunday_only, sunday.succ_opt().unwrap()));
    }
}
