use siputar_desktop::Schedule;

// Keep space for the timing controls and a readable playlist. Narrow windows
// retain the single-column schedule list/editor instead of squeezing both.
pub(crate) fn use_split_view(width_px: f32) -> bool {
    width_px >= 940.0
}

pub(crate) fn selected_index(schedules: &[Schedule], selection: Option<&str>) -> Option<usize> {
    selection
        .and_then(|id| schedules.iter().position(|schedule| schedule.id == id))
        .or_else(|| (!schedules.is_empty()).then_some(0))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScheduleState {
    Ready,
    Disabled,
    SchedulingPaused,
    Playing,
    PlaybackPaused,
}

// Manual play can run a disabled or globally paused schedule. An actual
// playback state must outrank scheduling, which only governs later starts.
pub(crate) fn schedule_state(
    enabled: bool,
    clock_paused: bool,
    playback_paused: Option<bool>,
) -> ScheduleState {
    match playback_paused {
        Some(true) => ScheduleState::PlaybackPaused,
        Some(false) => ScheduleState::Playing,
        None if !enabled => ScheduleState::Disabled,
        None if clock_paused => ScheduleState::SchedulingPaused,
        None => ScheduleState::Ready,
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
    fn split_threshold_preserves_the_narrow_editor() {
        assert!(!use_split_view(760.));
        assert!(!use_split_view(939.));
        assert!(use_split_view(940.));
        assert!(use_split_view(1024.));
    }

    #[test]
    fn selection_follows_the_saved_id_not_its_sort_position() {
        let mut items = [schedule("first"), schedule("selected")];
        assert_eq!(selected_index(&items, Some("selected")), Some(1));
        items.swap(0, 1);
        assert_eq!(selected_index(&items, Some("selected")), Some(0));
        assert_eq!(selected_index(&items[1..], Some("selected")), Some(0));
        assert_eq!(selected_index(&[], Some("selected")), None);
    }

    #[test]
    fn playback_status_and_scheduling_state_are_independent() {
        assert_eq!(
            schedule_state(false, true, Some(false)),
            ScheduleState::Playing
        );
        assert_eq!(
            schedule_state(false, true, Some(true)),
            ScheduleState::PlaybackPaused
        );
        assert_eq!(schedule_state(false, true, None), ScheduleState::Disabled);
        assert_eq!(
            schedule_state(true, true, None),
            ScheduleState::SchedulingPaused
        );
        assert_eq!(schedule_state(true, false, None), ScheduleState::Ready);
    }
}
