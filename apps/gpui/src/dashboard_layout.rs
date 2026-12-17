//! Shared logical-pixel geometry for the primary SIPUTAR workspace.

const MAX_RAIL: f32 = 1_120.;
const MIN_GUTTER: f32 = 20.;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DashboardLayout {
    width: f32,
    inset: f32,
}

impl DashboardLayout {
    pub(crate) fn new(viewport_width: f32) -> Self {
        let viewport_width = viewport_width.max(0.);
        let width = (viewport_width - 2. * MIN_GUTTER).clamp(0., MAX_RAIL);
        Self {
            width,
            inset: (viewport_width - width) / 2.,
        }
    }

    pub(crate) fn width(self) -> f32 {
        self.width
    }

    pub(crate) fn inset(self) -> f32 {
        self.inset
    }

    pub(crate) fn audio_wide(self) -> bool {
        self.width >= 880.
    }

    pub(crate) fn audio_inline_options(self) -> bool {
        (660. ..880.).contains(&self.width)
    }

    pub(crate) fn settings_compact(self) -> bool {
        self.width < 700.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_width_and_gutters_stay_centered_until_the_window_shrinks() {
        for (viewport, width, inset) in [
            (760., 720., 20.),
            (920., 880., 20.),
            (1160., 1120., 20.),
            (1440., 1120., 160.),
            (1920., 1120., 400.),
            (2560., 1120., 720.),
        ] {
            let grid = DashboardLayout::new(viewport);
            assert_eq!(grid.width(), width);
            assert_eq!(grid.inset(), inset);
            assert_eq!(grid.width() + 2. * grid.inset(), viewport);
        }
        assert_eq!(DashboardLayout::new(20.).width(), 0.);
    }

    #[test]
    fn content_breakpoints_use_the_shared_inner_width() {
        let compact = DashboardLayout::new(760.);
        assert!(!compact.audio_wide());
        assert!(compact.audio_inline_options());
        assert!(!compact.settings_compact());
        let narrower = DashboardLayout::new(660.);
        assert!(!narrower.audio_wide());
        assert!(!narrower.audio_inline_options());
        assert!(narrower.settings_compact());
        assert!(!DashboardLayout::new(919.).audio_wide());
        assert!(DashboardLayout::new(920.).audio_wide());
        assert!(!DashboardLayout::new(920.).audio_inline_options());
    }
}
