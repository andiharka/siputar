use super::*;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Timelike};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Play(Schedule),
    Remind { title: String, minutes: i64 },
}
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct Occurrence {
    id: String,
    date: NaiveDate,
    at: NaiveTime,
    lead: i64,
}

/// Compare local wall-clock *seconds*, not a timer's expected wakeup instant.
/// Fall-back repeats a local wall time, but never a delivered occurrence.
pub struct Scheduler {
    last: i64,
    delivered: HashMap<Occurrence, i64>,
}
impl Scheduler {
    pub fn new<T: TimeZone>(now: DateTime<T>) -> Self {
        Self {
            last: now.timestamp(),
            delivered: HashMap::new(),
        }
    }
    pub fn tick<T: TimeZone>(&mut self, now: DateTime<T>, config: &Config) -> Vec<Event> {
        let end = now.timestamp();
        let start = self.last.max(end - 10);
        self.last = end;
        self.delivered.retain(|_, ts| *ts >= end - 172800);
        if config.paused || start >= end {
            return vec![];
        }
        let mut events = Vec::new();
        let zone = now.timezone();
        for stamp in start + 1..=end {
            for s in config
                .schedules
                .iter()
                .filter(|s| s.enabled && !s.media.is_empty())
            {
                let Ok(at) = s.at() else {
                    continue;
                };
                for lead in
                    std::iter::once(0).chain(s.notifications.iter().map(|r| r.offset_minutes))
                {
                    if !(0..=10080).contains(&lead) {
                        continue;
                    }
                    let Some(target) = zone.timestamp_opt(stamp + lead * 60, 0).single() else {
                        continue;
                    };
                    if target.time() != at
                        || !s
                            .active_days
                            .contains(&(target.weekday().number_from_monday() as u8))
                    {
                        continue;
                    }
                    // A repeated local hour has a single chosen occurrence, even after restart.
                    if zone
                        .from_local_datetime(&target.naive_local())
                        .earliest()
                        .is_none_or(|t| t.timestamp() != target.timestamp())
                    {
                        continue;
                    }
                    let key = Occurrence {
                        id: s.id.clone(),
                        date: target.date_naive(),
                        at,
                        lead,
                    };
                    if self.delivered.contains_key(&key) {
                        continue;
                    }
                    self.delivered.insert(key, stamp);
                    events.push(if lead == 0 {
                        Event::Play(s.clone())
                    } else {
                        Event::Remind {
                            title: s.title().to_owned(),
                            minutes: lead,
                        }
                    });
                }
            }
        }
        events
    }
}

pub fn next_occurrence<T: TimeZone>(now: &DateTime<T>, s: &Schedule) -> Option<DateTime<T>> {
    if !s.enabled || s.media.is_empty() {
        return None;
    }
    let time = s.at().ok()?;
    for days in 0..=7 {
        let date = now.date_naive().checked_add_signed(Duration::days(days))?;
        if !s
            .active_days
            .contains(&(date.weekday().number_from_monday() as u8))
        {
            continue;
        }
        if let Some(target) = now
            .timezone()
            .from_local_datetime(&date.and_time(time))
            .earliest()
            && target.timestamp() > now.timestamp()
        {
            return Some(target);
        }
    }
    None
}

pub fn time_adjust(time: &str, seconds: i64) -> String {
    let at = NaiveTime::parse_from_str(time, "%H:%M:%S").unwrap_or_default();
    let sec = (at.num_seconds_from_midnight() as i64 + seconds).rem_euclid(86400);
    format!("{:02}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60)
}
