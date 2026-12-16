use super::*;
/// A bounded cursor, even for unlimited repeats. Never spin on a playlist
/// containing only broken files, and do not re-open a broken track N times.
#[derive(Clone, Debug)]
pub struct Queue {
    pub schedule: Schedule,
    pub index: usize,
    pub pass: u32,
    pub iteration: u32,
    good_this_pass: bool,
}
impl Queue {
    pub fn new(schedule: Schedule) -> Option<Self> {
        if schedule.media.is_empty() {
            return None;
        }
        Some(Self {
            schedule,
            index: 0,
            pass: 1,
            iteration: 1,
            good_this_pass: false,
        })
    }
    pub fn track(&self) -> &Track {
        &self.schedule.media[self.index]
    }
    pub fn advance(&mut self, success: bool) -> bool {
        self.good_this_pass |= success;
        if success && self.iteration < self.track().loop_count.max(1) {
            self.iteration += 1;
            return true;
        }
        self.iteration = 1;
        if self.index + 1 < self.schedule.media.len() {
            self.index += 1;
            return true;
        }
        if !self.good_this_pass
            || (self.schedule.loop_count != 0 && self.pass >= self.schedule.loop_count)
        {
            return false;
        }
        self.good_this_pass = false;
        self.index = 0;
        self.pass = self.pass.saturating_add(1);
        true
    }
}
