//! Portable policy for highlighting a saved recording without disturbing a newer user task.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioLocation {
    page_revision: u64,
    script_revision: u64,
}

impl AudioLocation {
    pub fn navigated(&mut self) {
        self.page_revision = self.page_revision.wrapping_add(1);
    }

    pub fn edited(&mut self) {
        self.script_revision = self.script_revision.wrapping_add(1);
    }

    pub fn accepts(self, origin: Option<Self>, speech_visible: bool) -> bool {
        speech_visible && origin == Some(self)
    }
}

/// Move only as far as needed to show the target row. Bounds use the same
/// window coordinates; positive deltas reveal content above the viewport.
pub fn reveal_scroll_delta(view_top: f32, view_bottom: f32, top: f32, bottom: f32) -> f32 {
    let padding = 8.;
    if view_bottom - view_top < bottom - top + 2. * padding {
        return view_top - top;
    }
    if top < view_top + padding {
        view_top + padding - top
    } else if bottom > view_bottom - padding {
        view_bottom - padding - bottom
    } else {
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returning_to_audio_or_replacing_script_does_not_reveal_an_old_result() {
        let mut now = AudioLocation::default();
        let start = Some(now);
        assert!(now.accepts(start, true));
        assert!(!now.accepts(start, false));
        assert!(!now.accepts(None, true));
        now.navigated();
        now.navigated();
        assert!(!now.accepts(start, true));
        let next = Some(now);
        now.edited();
        assert!(!now.accepts(next, true));
    }

    #[test]
    fn reveal_scrolls_the_target_without_moving_an_already_visible_row() {
        assert_eq!(reveal_scroll_delta(100., 500., 200., 250.), 0.);
        assert_eq!(reveal_scroll_delta(100., 500., 620., 674.), -182.);
        assert_eq!(reveal_scroll_delta(100., 500., 67., 120.), 41.);
        assert_eq!(reveal_scroll_delta(100., 112., 88., 142.), 12.);
    }
}
