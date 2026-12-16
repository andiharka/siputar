use chrono::{DateTime, Duration, FixedOffset, TimeZone};
use siputar_desktop::*;
use std::fs;

fn at(d: u32, h: u32, m: u32, s: u32) -> DateTime<FixedOffset> {
    FixedOffset::east_opt(7 * 3600)
        .unwrap()
        .with_ymd_and_hms(2026, 9, d, h, m, s)
        .unwrap()
}
fn plan(time: &str, days: &[u8]) -> Schedule {
    Schedule {
        time: time.to_owned(),
        active_days: days.to_vec(),
        media: vec![Track::new("/media/Tritone Chime.mp3")],
        ..Default::default()
    }
}
fn config(schedules: Vec<Schedule>) -> Config {
    Config {
        schedules,
        ..Default::default()
    }
}

#[test]
fn tauri_import_save_restart_and_play() {
    let temp = tempfile::tempdir().unwrap();
    let old = temp.path().join("legacy.json");
    let old_json = r#"{"config":{"settings":{"theme":"dark","language":"id","runOnStartup":true,"elevenLabsCollectionId":"preserve","hasApiKey":true,"apiKey":"DO_NOT_IMPORT"},"schedules":[{"id":"e1","name":"Buka","time":"08:00:00","activeDays":[1,3],"enabled":true,"notifications":[{"offsetMinutes":1}],"media":[{"id":"a","path":"D:\\Announcements\\开.mp3","loopCount":2,"volume":0.35}],"extraInfo":123}]}}"#;
    fs::write(&old, old_json).unwrap();
    let mut imported = import_legacy(&old).unwrap();
    assert!(imported.paused && !imported.settings.run_on_startup);
    let root = temp.path().join("native");
    let profile = Profile::open(root.clone()).unwrap();
    profile.save(&imported).unwrap();
    let json = fs::read_to_string(profile.file()).unwrap();
    assert!(
        json.contains("preserve") && json.contains("extraInfo") && !json.contains("DO_NOT_IMPORT")
    );
    assert!(Profile::open(root.clone()).is_err());
    let mut scheduler = Scheduler::new(at(21, 7, 59, 59));
    assert!(scheduler.tick(at(21, 8, 0, 0), &imported).is_empty());
    imported.paused = false;
    profile.save(&imported).unwrap();
    drop(profile);
    let after = Profile::open(root).unwrap().load().unwrap();
    assert_eq!(imported, after);
    let mut scheduler = Scheduler::new(at(21, 7, 59, 59));
    assert_eq!(
        scheduler.tick(at(21, 8, 0, 4), &after),
        [Event::Play(after.schedules[0].clone())]
    );
    assert!(scheduler.tick(at(21, 8, 0, 5), &after).is_empty());
    assert_eq!(fs::read_to_string(old).unwrap(), old_json);
}
#[test]
fn bad_config_cannot_replace_saved_data_and_recovery_keeps_evidence() {
    let d = tempfile::tempdir().unwrap();
    let p = Profile::open(d.path().to_owned()).unwrap();
    let c = config(vec![plan("08:00:00", &[2])]);
    p.save(&c).unwrap();
    let mut bad = c.clone();
    bad.schedules[0].media[0].volume = f32::NAN;
    assert!(p.save(&bad).is_err());
    assert_eq!(p.load().unwrap(), c);
    p.save(&Config::default()).unwrap();
    fs::write(p.file(), "{bad").unwrap();
    assert!(p.save(&c).is_err());
    assert_eq!(fs::read_to_string(p.file()).unwrap(), "{bad");
    let r = p.recover().unwrap();
    assert_eq!(r.schedules, c.schedules);
    assert!(r.paused);
    assert!(fs::read_dir(d.path()).unwrap().any(|f| {
        f.unwrap()
            .file_name()
            .to_string_lossy()
            .contains("damaged-")
    }));
}
#[test]
fn unknown_schema_and_duplicate_ids_fail_closed() {
    let d = tempfile::tempdir().unwrap();
    let p = Profile::open(d.path().to_owned()).unwrap();
    let a = plan("08:00:00", &[1]);
    assert!(config(vec![a.clone(), a]).validate().is_err());
    fs::write(
        p.file(),
        r#"{"schema":2,"config":{"settings":{},"schedules":[]}}"#,
    )
    .unwrap();
    assert!(p.load().is_err());
    assert!(p.save(&Config::default()).is_err());
}
#[test]
fn midnight_uses_occurrence_weekday_and_reminder_precedes_it() {
    let a = plan("23:59:59", &[7]);
    let mut b = plan("00:00:00", &[1]);
    b.notifications.push(Reminder { offset_minutes: 1 });
    let c = config(vec![a.clone(), b.clone()]);
    let mut e = Scheduler::new(at(20, 23, 58, 59));
    assert_eq!(
        e.tick(at(20, 23, 59, 2), &c),
        [Event::Remind {
            title: b.time.clone(),
            minutes: 1
        }]
    );
    assert_eq!(
        e.tick(at(21, 0, 0, 1), &c),
        [Event::Play(a), Event::Play(b)]
    );
}
#[test]
fn sleep_backwards_disabled_paused_and_inactive() {
    let c = config(vec![plan("08:00:00", &[1])]);
    let mut e = Scheduler::new(at(21, 7, 59, 59));
    assert!(e.tick(at(21, 8, 0, 11), &c).is_empty());
    assert!(e.tick(at(21, 7, 59, 59), &c).is_empty());
    assert_eq!(e.tick(at(21, 8, 0, 0), &c).len(), 1);
    e.tick(at(21, 7, 59, 59), &c);
    assert!(e.tick(at(21, 8, 0, 1), &c).is_empty());
    let mut paused = c.clone();
    paused.paused = true;
    let mut e = Scheduler::new(at(21, 7, 59, 59));
    assert!(e.tick(at(21, 8, 0, 0), &paused).is_empty());
    assert!(e.tick(at(21, 8, 0, 1), &c).is_empty());
    assert!(e.tick(at(22, 8, 0, 0), &c).is_empty());
    let mut off = c;
    off.schedules[0].enabled = false;
    assert!(e.tick(at(28, 8, 0, 0), &off).is_empty());
}
#[test]
fn edits_keep_delivery_keys_but_moved_time_is_new() {
    let a = plan("08:00:00", &[1]);
    let mut c = config(vec![a.clone()]);
    let mut e = Scheduler::new(at(21, 7, 59, 59));
    assert_eq!(e.tick(at(21, 8, 0, 1), &c).len(), 1);
    let mut moved = a;
    moved.time = "08:00:05".into();
    c.save_schedule(moved).unwrap();
    assert_eq!(e.tick(at(21, 8, 0, 6), &c).len(), 1);
    assert_eq!(c.schedules.len(), 1);
    assert_eq!(
        next_occurrence(&at(21, 8, 0, 6), &c.schedules[0]),
        Some(at(28, 8, 0, 5))
    );
}
#[test]
fn playlists_advance_without_materializing_repeats() {
    let mut a = plan("08:00:00", &[1]);
    a.loop_count = 2;
    a.media[0].loop_count = 2;
    a.media.push(Track::new("clip.MP4"));
    let mut q = Queue::new(a).unwrap();
    let mut seen = vec![];
    loop {
        seen.push((q.pass, q.index, q.iteration));
        if !q.advance(true) {
            break;
        }
    }
    assert_eq!(
        seen,
        [
            (1, 0, 1),
            (1, 0, 2),
            (1, 1, 1),
            (2, 0, 1),
            (2, 0, 2),
            (2, 1, 1)
        ]
    );
    assert!(q.track().is_video());
}
#[test]
fn missing_media_skips_remaining_repetitions_and_broken_infinite_loop_terminates() {
    let mut a = plan("08:00:00", &[1]);
    a.loop_count = 0;
    a.media[0].loop_count = 100;
    a.media.push(Track::new("missing"));
    let mut q = Queue::new(a).unwrap();
    assert!(q.advance(false));
    assert_eq!(q.index, 1);
    assert!(q.advance(true));
    assert_eq!(q.pass, 2);
    assert!(q.advance(false));
    assert!(!q.advance(false));
}
#[test]
fn simultaneous_schedules_keep_stable_order() {
    let a = plan("08:01:00", &[1]);
    let b = plan("08:01:00", &[1]);
    let c = config(vec![a.clone(), b.clone()]);
    let t = at(21, 8, 1, 0);
    let mut e = Scheduler::new(t - Duration::seconds(1));
    assert_eq!(e.tick(t, &c), [Event::Play(a), Event::Play(b)]);
}
#[test]
fn validation_and_draft_identity() {
    let a = plan("08:00:00", &[1]);
    let mut b = a.duplicate();
    assert_ne!(a.id, b.id);
    assert_ne!(a.media[0].id, b.media[0].id);
    assert!(!b.enabled);
    b.time = "25:00:00".into();
    assert!(b.validate().is_err());
    assert_eq!(time_adjust("00:00:00", -1), "23:59:59");
    assert_eq!(time_adjust("23:59:59", 1), "00:00:00");
    for (name, data) in CHIMES {
        assert!(!data.is_empty());
        assert_eq!(chime(&format!("/media/{name}")), Some(*data));
    }
    assert!(chime("/media/../file").is_none());
}
