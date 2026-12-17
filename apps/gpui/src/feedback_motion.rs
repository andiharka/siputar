//! Short, consumable feedback and entrance cues. No timer and no persistent state.
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

pub(crate) const READY_DURATION: Duration = Duration::from_millis(150);
pub(crate) const RECORDING_DURATION: Duration = Duration::from_millis(140);
pub(crate) const PLAYLIST_DURATION: Duration = Duration::from_millis(300);
pub(crate) const POPUP_DURATION: Duration = Duration::from_millis(180);
const MAX_FIRST_FRAME_DELAY: Duration = Duration::from_millis(450);

pub(crate) fn permits_feedback(preference: Option<bool>) -> bool {
    preference == Some(false)
}

#[derive(Clone, Default)]
pub(crate) struct FeedbackPulse(Rc<Cell<Option<PulseStart>>>);

#[derive(Clone, Copy)]
enum PulseStart {
    Armed(Instant),
    Painted(Instant),
}

/// Scale the modal’s center-aligned layout instead of transforming only its
/// pixels. The pinned GPUI renderer does not expose a tree-wide paint scale;
/// resizing real bounds keeps hit testing and file-drop targets in sync.
pub(crate) fn popup_scale(strength: f32) -> f32 {
    1. - 0.035 * strength.clamp(0., 1.)
}

impl FeedbackPulse {
    pub(crate) fn arm(&self, at: Instant) {
        self.0.set(Some(PulseStart::Armed(at)));
    }
    pub(crate) fn cancel(&self) {
        self.0.set(None);
    }
    pub(crate) fn is_active(&self) -> bool {
        self.0.get().is_some()
    }
    // Cancellation consumes the event. An offscreen, hidden, or reduced-motion
    // frame cannot defer its animation until the cue becomes visible later.
    pub(crate) fn strength(
        &self,
        now: Instant,
        duration: Duration,
        permitted: bool,
    ) -> Option<f32> {
        let state = self.0.get()?;
        if !permitted {
            self.cancel();
            return None;
        }
        let start = match state {
            PulseStart::Armed(at) if now.saturating_duration_since(at) < MAX_FIRST_FRAME_DELAY => {
                self.0.set(Some(PulseStart::Painted(now)));
                now
            }
            PulseStart::Armed(_) => {
                self.cancel();
                return None;
            }
            PulseStart::Painted(at) => at,
        };
        let elapsed = now.saturating_duration_since(start);
        if elapsed >= duration {
            self.cancel();
            return None;
        }
        let remaining = 1. - elapsed.as_secs_f32() / duration.as_secs_f32();
        Some(remaining * remaining)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_known_allowing_preference_enables_new_cues() {
        assert!(permits_feedback(Some(false)));
        assert!(!permits_feedback(Some(true)));
        assert!(!permits_feedback(None));
    }
    #[test]
    fn cues_ease_out_and_expire_without_a_repeat() {
        let pulse = FeedbackPulse::default();
        let now = Instant::now();
        assert_eq!(pulse.strength(now, READY_DURATION, true), None);
        for duration in [
            READY_DURATION,
            RECORDING_DURATION,
            PLAYLIST_DURATION,
            POPUP_DURATION,
        ] {
            pulse.arm(now);
            assert_eq!(pulse.strength(now, duration, true), Some(1.));
            assert!(
                (pulse.strength(now + duration / 2, duration, true).unwrap() - 0.25).abs() < 0.001
            );
            assert_eq!(pulse.strength(now + duration, duration, true), None);
            assert!(!pulse.is_active());
        }
    }
    #[test]
    fn delayed_first_frame_starts_at_full_strength_but_stale_cues_are_discarded() {
        let pulse = FeedbackPulse::default();
        let now = Instant::now();
        pulse.arm(now);
        let first = now + Duration::from_millis(200);
        assert_eq!(pulse.strength(first, POPUP_DURATION, true), Some(1.));
        assert!((popup_scale(1.) - 0.965).abs() < 0.001);
        assert_eq!(popup_scale(0.), 1.);
        let midpoint = popup_scale(
            pulse
                .strength(first + POPUP_DURATION / 2, POPUP_DURATION, true)
                .unwrap(),
        );
        assert!((midpoint - 0.99125).abs() < 0.001);
        assert_eq!(popup_scale(-1.), 1.);
        assert_eq!(popup_scale(2.), popup_scale(1.));
        assert_eq!(pulse.strength(now, RECORDING_DURATION, false), None);
        assert_eq!(
            pulse.strength(now + Duration::from_millis(10), RECORDING_DURATION, true),
            None
        );
        pulse.arm(now);
        pulse.cancel();
        assert!(!pulse.is_active());
    }
}
