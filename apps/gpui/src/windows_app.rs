use crate::{
    desktop::{Action, Desktop, Model, Page, Panel, PanelKind, PopupKind, ScheduleView},
    input, platform,
    player::{Command, EndReason, Notice, Player},
    ui,
};
#[cfg(windows)]
use anyhow::Context as _;
use anyhow::{Result, ensure};
use chrono::Local;
use gpui::{
    App, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowHandle, WindowKind, WindowOptions,
    prelude::*, px, size,
};
use siputar_desktop::{Config, Profile};
use std::{process, time::Duration};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Tray,
    Smoke,
    Device,
    #[cfg(target_os = "macos")]
    Dialog,
}
impl Mode {
    fn testing(self) -> bool {
        #[cfg(target_os = "macos")]
        if self == Self::Dialog {
            return true;
        }
        matches!(self, Self::Smoke | Self::Device)
    }
}
pub fn start() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mode = match args.next().as_deref().and_then(|arg| arg.to_str()) {
        None => Mode::Normal,
        Some("--tray") => Mode::Tray,
        Some("--smoke-test") => Mode::Smoke,
        Some("--smoke-device") => Mode::Device,
        #[cfg(target_os = "macos")]
        Some("--smoke-dialog") => Mode::Dialog,
        _ => anyhow::bail!("SIPUTAR [--tray | --smoke-test | --smoke-device]"),
    };
    ensure!(args.next().is_none(), "Unexpected arguments");
    #[cfg(windows)]
    // Keep redirected CI handles intact, and never close a user's shell.
    if !mode.testing() {
        use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
        let mut ids = [0; 2];
        // SAFETY: The count matches the two writable DWORDs. Detach only from
        // a private console created for the GUI by Explorer.
        unsafe {
            if GetConsoleProcessList(ids.as_mut_ptr(), 2) == 1 && ids[0] == process::id() {
                FreeConsole();
            }
        }
    }
    let temporary = if mode.testing() {
        Some(tempfile::tempdir()?)
    } else {
        None
    };
    let root = if let Some(dir) = &temporary {
        dir.path().to_path_buf()
    } else {
        platform::native_data()?
    };
    let profile = Profile::open(root.clone())?;
    let config = match profile.load() {
        Ok(c) => c,
        Err(e) => {
            if mode.testing()
                || !root.join("app-config.previous.json").exists()
                || !platform::confirm(
                    "SIPUTAR",
                    &format!(
                        "{e:#}\n\nRestore the previous profile in paused mode? The damaged file will be retained."
                    ),
                )
            {
                return Err(e);
            }
            profile.recover()?
        }
    };
    let app = gpui_platform::application()
        .with_assets(ui::Assets)
        .with_quit_mode(QuitMode::Explicit);
    #[cfg(target_os = "macos")]
    app.on_reopen(move |cx| {
        if !mode.testing() && cx.has_global::<Desktop>() {
            if let Err(e) = open(false, true, true, cx) {
                report_error(cx, format!("{e:#}"));
            }
        }
    });
    app.run(move |cx| {
        if let Err(error) = launch(profile, config, mode, cx) {
            eprintln!("Starting SIPUTAR: {error:#}");
            #[cfg(target_os = "macos")]
            if !mode.testing() {
                let message = format!("{error:#}");
                cx.spawn(async move |_| {
                    platform::error(&message);
                    process::exit(1);
                })
                .detach();
                return;
            }
            #[cfg(windows)]
            if !mode.testing() {
                platform::error(&format!("{error:#}"));
            }
            process::exit(1);
        }
    });
    drop(temporary);
    Ok(())
}
fn report_error(cx: &mut App, msg: String) {
    #[cfg(windows)]
    {
        let _ = cx;
        platform::error(&msg);
    }
    #[cfg(target_os = "macos")]
    cx.spawn(async move |_| {
        rfd::AsyncMessageDialog::new()
            .set_title("SIPUTAR")
            .set_description(msg)
            .set_level(rfd::MessageLevel::Error)
            .show()
            .await;
    })
    .detach();
}
fn launch(profile: Profile, config: Config, mode: Mode, cx: &mut App) -> Result<()> {
    #[cfg(windows)]
    cx.set_app_identity("com.disperpusip.siputar.gpui", "SIPUTAR Native");
    #[cfg(target_os = "macos")]
    {
        cx.set_app_identity("com.disperpusip.siputar.gpui.mac-test", "SIPUTAR Native");
        cx.set_activation_policy(if mode.testing() {
            gpui::ActivationPolicy::Accessory
        } else {
            gpui::ActivationPolicy::Regular
        });
    }
    input::bindings(cx);
    ui::bindings(cx);
    cx.set_reduce_motion(platform::reduce_motion());
    if mode.testing() {
        let text = cx.text_system();
        let font = text.resolve_font(&gpui::font(".SystemUIFont"));
        ensure!(
            text.advance(font, px(16.), 'A')?.width > px(0.),
            "Cannot measure system font"
        );
        println!("Measured a system UI glyph");
    }
    let (notice_tx, notice_rx) = async_channel::unbounded();
    let (speech_tx, speech_rx) = async_channel::unbounded();
    let player = Player::new(
        config.clone(),
        notice_tx,
        mode.testing() && mode != Mode::Device,
    )?;
    let tray = create_tray(config.settings.language != "en")?;
    let model = cx.new(|cx| Model::new(profile, config, player, speech_tx, cx));
    cx.set_global(Desktop {
        model: model.clone(),
        main: None,
        mini: None,
        schedule: None,
        tray,
    });
    cx.on_window_closed(|cx, id| {
        let d = cx.global::<Desktop>();
        if d.schedule.is_some_and(|handle| handle.window_id() == id) {
            let model = d.model.clone();
            cx.global_mut::<Desktop>().schedule = None;
            model.update(cx, |m, cx| {
                m.reset_schedule_view();
                cx.notify();
            });
        }
    })
    .detach();
    #[cfg(target_os = "macos")]
    apple_menu(cx, !mode.testing() && mode == Mode::Normal);
    let (menu_tx, menu_rx) = async_channel::unbounded();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = menu_tx.try_send(event);
    }));
    cx.spawn(async move |cx| {
        while let Ok(event) = menu_rx.recv().await {
            cx.update(|cx| {
                let model = cx.global::<Desktop>().model.clone();
                let result = match event.id.as_ref() {
                    "open" => open(false, true, true, cx).map(|_| ()),
                    "mini" => open(true, true, true, cx).map(|_| ()),
                    "clock" => {
                        model.update(cx, |m, cx| m.act(Action::PauseClock, cx));
                        Ok(())
                    }
                    "stop" => model.read(cx).player.send(Command::Stop),
                    "quit" => {
                        model.update(cx, |m, cx| m.act(Action::Quit, cx));
                        Ok(())
                    }
                    _ => Ok(()),
                };
                if let Err(e) = result {
                    report_error(cx, format!("{e:#}"));
                }
            });
        }
    })
    .detach();
    if mode != Mode::Tray {
        let dashboard = open(false, !mode.testing(), !mode.testing(), cx)?;
        #[cfg(target_os = "macos")]
        if mode == Mode::Dialog {
            cancel_dialog_smoke(model.clone(), cx);
        }
        if mode.testing() && launch_playback_smoke(mode) {
            // Exercise the UI action path with the actual model. Resolve wall time
            // after GPUI startup so slow runner initialization cannot miss it.
            model.update(cx, |m, cx| -> Result<()> {
                m.act(Action::New, cx);
                m.act(Action::OpenPopup(PopupKind::Media), cx);
                m.act(Action::Chime(0), cx);
                m.act(Action::Chime(1), cx);
                m.act(Action::ApplyPopup, cx);
                let lifecycle = cfg!(target_os = "macos") && mode == Mode::Smoke;
                if lifecycle {
                    m.act(Action::OpenPopup(PopupKind::Track(0)), cx);
                    m.act(Action::Track(0, crate::desktop::TrackOp::More), cx);
                    m.act(Action::ApplyPopup, cx);
                } else {
                    m.act(Action::Track(1, crate::desktop::TrackOp::Remove), cx);
                }
                let when = (Local::now() + chrono::Duration::seconds(3))
                    .format("%H:%M:%S")
                    .to_string();
                m.draft.time = when.clone();
                m.act(Action::Save, cx);
                let persisted = m.profile.load()?;
                ensure!(
                    persisted.schedules.len() == 1
                        && persisted.schedules[0].media.len() == (if lifecycle { 2 } else { 1 })
                        && persisted.schedules[0].time == when,
                    "Schedule editor did not persist"
                );
                m.player.sync(&persisted);
                println!("Created and reloaded a weekly schedule");
                Ok(())
            })?;
            dashboard.update(cx, |_, window, _| window.remove_window())?;
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(35))
                    .await;
                eprintln!("Smoke test timed out");
                process::exit(1);
            })
            .detach();
        }
    }
    cx.spawn(async move |cx| {
        while let Ok(response) = speech_rx.recv().await {
            cx.update(|cx| {
                let m = cx.global::<Desktop>().model.clone();
                m.update(cx, |m, cx| {
                    if let Err(e) = m.response_for(response) {
                        m.feedback(format!("ElevenLabs: {e:#}"), true);
                    }
                    cx.notify();
                });
            });
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            cx.update(|cx| {
                cx.set_reduce_motion(platform::reduce_motion());
                let state = cx.global::<Desktop>();
                let m = state.model.clone();
                let label = if m.read(cx).config.paused {
                    "SIPUTAR · Paused"
                } else {
                    "SIPUTAR · Active"
                };
                let _ = state.tray.set_tooltip(Some(label));
                m.update(cx, |_, cx| cx.notify());
            });
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let mut played = false;
        let mut signal = false;
        #[cfg(target_os = "macos")]
        let mut lifecycle = MacSmoke::default();
        while let Ok(notice) = notice_rx.recv().await {
            #[cfg(target_os = "macos")]
            let mut next_check = MacCheck::None;
            cx.update(|cx| {
                if let Notice::Ended { epoch, .. } = &notice
                    && !model.read(cx).player.is_current(*epoch)
                {
                    // Completion from an older play/stop must not dismiss
                    // or clear the state of a replacement session.
                    return;
                }
                #[cfg(target_os = "macos")]
                let idle = matches!(
                    &notice,
                    Notice::Ended {
                        reason: EndReason::Drained | EndReason::Stopped,
                        ..
                    }
                );
                match &notice {
                    Notice::Playing(_) | Notice::Reminder(_, _) => {
                        let extended = cfg!(target_os = "macos") && mode == Mode::Smoke;
                        if mode.testing()
                            && (!played && !cx.windows().is_empty() || played && !extended)
                        {
                            eprintln!("Expected playback with a closed main window");
                            process::exit(1);
                        }
                        #[cfg(target_os = "macos")]
                        if extended {
                            mac_assert(lifecycle.play(&notice));
                        }
                        match open(true, false, true, cx) {
                            Ok(_) if mode.testing() => {
                                println!("Scheduled playback opened mini-player with main closed");
                                played = true;
                                #[cfg(target_os = "macos")]
                                if extended && lifecycle.starts == 4 {
                                    mac_assert(model.read(cx).player.send(Command::Pause));
                                }
                            }
                            Err(e) => {
                                eprintln!("Open mini-player: {e:#}");
                                if mode.testing() {
                                    process::exit(1);
                                }
                            }
                            _ => {}
                        }
                    }
                    Notice::Decoded(n) => {
                        println!("Verified decoded signal: {n} samples");
                        signal = true;
                        #[cfg(target_os = "macos")]
                        if mode == Mode::Smoke {
                            lifecycle.signals += 1;
                            mac_assert(lifecycle.visible(cx));
                        }
                    }
                    Notice::Paused(true) =>
                    {
                        #[cfg(target_os = "macos")]
                        if mode == Mode::Smoke {
                            next_check = MacCheck::Pause;
                        }
                    }
                    Notice::Error(e) => {
                        eprintln!("Playback failed: {e}");
                        if mode.testing() {
                            process::exit(1);
                        } else {
                            let _ = open(true, false, true, cx);
                        }
                    }
                    Notice::Ended { reason, .. } if mode.testing() => {
                        if !played || (!signal && mode == Mode::Smoke) {
                            eprintln!("Playback not verified");
                            process::exit(1);
                        }
                        #[cfg(target_os = "macos")]
                        if mode == Mode::Smoke {
                            next_check = mac_assert(lifecycle.ended(*reason, cx));
                        }
                        if !(cfg!(target_os = "macos") && mode == Mode::Smoke) {
                            if *reason != EndReason::Drained {
                                eprintln!("Expected natural playback completion");
                                process::exit(1);
                            }
                            println!("Schedule smoke passed");
                            cx.quit();
                        }
                    }
                    _ => {}
                }
                model.update(cx, |m, cx| {
                    m.on_notice(notice);
                    cx.notify();
                });
                #[cfg(target_os = "macos")]
                if idle {
                    // orderOut (not close) keeps this panel available to re-show.
                    // No delayed task is allowed to hide a later playback session.
                    if let Some(handle) = cx.global::<Desktop>().mini {
                        match handle.update(cx, |_, w, _| crate::mac_window::hide(w)) {
                            Ok(Err(e)) => eprintln!("Hide mini-player: {e:#}"),
                            Err(_) => {
                                // The user already closed it.
                                cx.global_mut::<Desktop>().mini = None;
                            }
                            Ok(Ok(())) => {}
                        }
                    }
                }
            });
            #[cfg(target_os = "macos")]
            if !matches!(next_check, MacCheck::None) {
                // The mutation above is synchronous. Only tests wait for
                // WindowServer to reflect it; no production hide is delayed.
                cx.background_executor()
                    .timer(Duration::from_millis(240))
                    .await;
                cx.update(|cx| mac_assert(lifecycle.check(next_check, &model, cx)));
            }
        }
    })
    .detach();
    Ok(())
}
#[cfg(target_os = "macos")]
#[derive(Default)]
struct MacSmoke {
    starts: usize,
    signals: usize,
    foreground: i32,
}

#[cfg(target_os = "macos")]
enum MacCheck {
    None,
    NaturalEnd,
    Pause,
    Stopped,
}

#[cfg(target_os = "macos")]
impl MacSmoke {
    fn play(&mut self, notice: &Notice) -> Result<()> {
        let Notice::Playing(q) = notice else {
            anyhow::bail!("Unexpected test reminder")
        };
        if self.starts == 0 {
            self.foreground = crate::mac_window::foreground();
        }
        let expected = [(0, 1), (0, 2), (1, 1), (0, 1)];
        ensure!(
            expected.get(self.starts) == Some(&(q.index, q.iteration)),
            "Unexpected mini-player test sequence"
        );
        self.starts += 1;
        Ok(())
    }
    fn visible(&self, cx: &mut App) -> Result<()> {
        cx.global::<Desktop>()
            .mini
            .ok_or_else(|| anyhow::anyhow!("Missing mini-player handle"))?
            .update(cx, |_, w, _| {
                crate::mac_window::check_visibility(w, self.foreground)
            })?
    }
    fn ended(&self, reason: EndReason, cx: &mut App) -> Result<MacCheck> {
        self.visible(cx)?;
        match (reason, self.starts, self.signals) {
            (EndReason::Drained, 3, 3) => Ok(MacCheck::NaturalEnd),
            (EndReason::Stopped, 4, 3) => Ok(MacCheck::Stopped),
            _ => anyhow::bail!("Premature idle event or unexpected playback result ({reason:?})"),
        }
    }
    fn check(&self, check: MacCheck, model: &gpui::Entity<Model>, cx: &mut App) -> Result<()> {
        use siputar_desktop::{Schedule, Track};
        match check {
            MacCheck::None => Ok(()),
            MacCheck::Pause => {
                ensure!(
                    model.read(cx).paused && model.read(cx).now.is_some(),
                    "The paused track should stay active"
                );
                self.visible(cx)?;
                println!("Paused mini-player stayed visible");
                model.read(cx).player.send(Command::Stop)
            }
            MacCheck::NaturalEnd | MacCheck::Stopped => {
                ensure!(model.read(cx).now.is_none(), "The playlist should be clear");
                cx.global::<Desktop>()
                    .mini
                    .ok_or_else(|| anyhow::anyhow!("Missing reusable mini-player"))?
                    .update(cx, |_, w, _| {
                        crate::mac_window::check_hidden(w, self.foreground)
                    })??;
                if matches!(check, MacCheck::NaturalEnd) {
                    println!(
                        "Mini-player hid after the last repeat and track, with focus unchanged"
                    );
                    model.read(cx).player.send(Command::Play(Schedule {
                        media: vec![Track::new("/media/Tritone Chime.mp3")],
                        ..Default::default()
                    }))?;
                } else {
                    println!("Mini-player reappeared without activation, then hid on Stop");
                    println!("Schedule smoke passed");
                    cx.quit();
                }
                Ok(())
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn mac_assert<T>(result: Result<T>) -> T {
    match result {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Mini-player lifecycle smoke: {e:#}");
            process::exit(1)
        }
    }
}

pub(crate) fn open_mini_from_dashboard(cx: &mut App) {
    if cx.has_global::<Desktop>()
        && let Err(error) = open(true, true, true, cx)
    {
        report_error(cx, format!("{error:#}"));
    }
}

fn open(mini: bool, focus: bool, show: bool, cx: &mut App) -> Result<WindowHandle<Panel>> {
    let d = cx.global::<Desktop>();
    let model = d.model.clone();
    let existing = if mini { d.mini } else { d.main };
    if let Some(h) = existing
        && let Ok(result) = h.update(cx, |_, w, _| -> Result<()> {
            #[cfg(target_os = "macos")]
            if mini && show {
                return crate::mac_window::present(w, focus, false);
            }
            if focus {
                w.activate_window()
            }
            Ok(())
        })
    {
        result?;
        return Ok(h);
    }
    let (label, dim, min, kind) = if mini {
        (
            "SIPUTAR · Player",
            size(px(420.), px(430.)),
            size(px(360.), px(380.)),
            // GPUI's AppKit PopUp *constructs* the NSPanel with the
            // non-activating bit; setting it after creation is insufficient.
            #[cfg(target_os = "macos")]
            WindowKind::PopUp,
            #[cfg(windows)]
            WindowKind::Floating,
        )
    } else {
        (
            "SIPUTAR",
            size(px(1024.), px(684.)),
            size(px(760.), px(520.)),
            WindowKind::Normal,
        )
    };
    let mut bounds = Bounds::centered(None, dim, cx);
    if let Some(display) = cx.primary_display() {
        let screen = display.bounds();
        bounds.size.width = dim.width.min(screen.size.width - px(20.));
        bounds.size.height = dim.height.min(screen.size.height - px(78.));
        bounds.origin.x = bounds.origin.x.max(screen.origin.x);
        bounds.origin.y = bounds.origin.y.max(screen.origin.y);
        if mini {
            bounds.origin.x = (screen.right() - bounds.size.width - px(24.)).max(screen.origin.x);
            bounds.origin.y = screen.origin.y + px(38.);
        }
    }
    let handle = cx.open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(label.into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(min),
            kind,
            focus: focus && !(cfg!(target_os = "macos") && mini),
            show: show && !(cfg!(target_os = "macos") && mini),
            is_resizable: true,
            is_minimizable: !(cfg!(target_os = "macos") && mini),
            ..Default::default()
        },
        move |window, cx| {
            cx.new(|cx| {
                Panel::new(
                    model,
                    if mini {
                        PanelKind::Mini
                    } else {
                        PanelKind::Dashboard
                    },
                    window,
                    cx,
                )
            })
        },
    )?;
    if mini {
        #[cfg(windows)]
        handle.update(cx, |_, window, _| topmost(window))??;
        #[cfg(target_os = "macos")]
        if show {
            handle.update(cx, |_, window, _| {
                crate::mac_window::present(window, focus, true)
            })??;
        }
        cx.global_mut::<Desktop>().mini = Some(handle);
    } else {
        cx.global_mut::<Desktop>().main = Some(handle);
    }
    Ok(handle)
}
/// Defer actual native window work until the originating model/window update
/// has returned. A single handle is shared by read-only details and the form.
pub(crate) fn present_schedule(cx: &mut App) {
    cx.defer(|cx| {
        if !cx.has_global::<Desktop>() {
            return;
        }
        let d = cx.global::<Desktop>();
        let model = d.model.clone();
        if matches!(model.read(cx).schedule_view, ScheduleView::Closed) {
            return;
        }
        if let Err(error) = schedule_window(cx) {
            model.update(cx, |m, cx| {
                m.feedback(format!("SIPUTAR: {error:#}"), true);
                cx.notify();
            });
        }
    });
}

fn schedule_window(cx: &mut App) -> Result<WindowHandle<Panel>> {
    if let Some(handle) = cx.global::<Desktop>().schedule
        && handle.update(cx, |_, w, _| w.activate_window()).is_ok()
    {
        return Ok(handle);
    }
    let d = cx.global::<Desktop>();
    let model = d.model.clone();
    let display = d
        .main
        .and_then(|main| main.update(cx, |_, w, cx| w.display(cx)).ok().flatten())
        .or_else(|| cx.primary_display());
    let display_id = display.as_ref().map(|display| display.id());
    let available = display.as_ref().map(|display| display.bounds().size);
    let preferred = size(px(780.), px(704.));
    let minimum = size(px(600.), px(480.));
    let editor_size = available.map_or(preferred, |screen| {
        size(
            preferred
                .width
                .min(screen.width - px(24.))
                .max(minimum.width),
            preferred
                .height
                .min(screen.height - px(82.))
                .max(minimum.height),
        )
    });
    let handle = cx.open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("SIPUTAR".into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                display_id,
                editor_size,
                cx,
            ))),
            window_min_size: Some(minimum),
            focus: true,
            show: true,
            kind: WindowKind::Normal,
            ..Default::default()
        },
        move |window, cx| {
            let id = window.window_handle().window_id();
            window.on_window_should_close(cx, move |_, cx| {
                // Veto the immediate title-bar close. Dispatch on the next
                // native turn, outside AppKit/Win32's close callback.
                cx.spawn(async move |cx| {
                    cx.update(|cx| {
                        if cx
                            .global::<Desktop>()
                            .schedule
                            .is_some_and(|handle| handle.window_id() == id)
                        {
                            request_schedule_close(cx);
                        }
                    });
                })
                .detach();
                false
            });
            cx.new(|cx| Panel::new(model, PanelKind::Schedule, window, cx))
        },
    )?;
    cx.global_mut::<Desktop>().schedule = Some(handle);
    Ok(handle)
}

fn request_schedule_close(cx: &mut App) {
    let model = cx.global::<Desktop>().model.clone();
    model.update(cx, |m, cx| m.act(Action::Cancel, cx));
}

pub(crate) fn close_schedule(cx: &mut App) {
    cx.defer(|cx| {
        if !cx.has_global::<Desktop>() {
            return;
        }
        // A different schedule may have been deliberately opened since the
        // close was requested. Leave the newly chosen content alone.
        if !matches!(
            cx.global::<Desktop>().model.read(cx).schedule_view,
            ScheduleView::Closed
        ) {
            return;
        }
        let Some(handle) = cx.global_mut::<Desktop>().schedule.take() else {
            return;
        };
        let was_active = handle
            .update(cx, |_, w, _| {
                let active = w.is_window_active();
                w.remove_window();
                active
            })
            .unwrap_or_default();
        let d = cx.global::<Desktop>();
        if let Some(main) = d.main {
            let model = d.model.clone();
            let _ = main.update(cx, |panel, w, cx| {
                if was_active {
                    w.activate_window();
                }
                // Preserve other pages' focus when the form was opened from
                // speech generation or a keyboard shortcut.
                let m = model.read(cx);
                if m.page == Page::Schedules
                    && let Some(id) = m.inspected.clone()
                {
                    let item = m.config.schedules.iter().position(|s| s.id == id);
                    panel.sync_row_focus(cx);
                    if let (Some(ix), Some(row)) = (item, panel.row_focus.get(&id)) {
                        panel.list_scroll.scroll_to_item(ix + 2);
                        w.focus(row, cx);
                    }
                }
            });
        }
    });
}

#[cfg(windows)]
fn topmost(window: &gpui::Window) -> Result<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        },
    };
    let handle = HasWindowHandle::window_handle(window).map_err(|e| anyhow::anyhow!("{e}"))?;
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        anyhow::bail!("Expected Win32 window")
    };
    // SAFETY: The borrowed GPUI window owns this live HWND. No focus change.
    unsafe {
        SetWindowPos(
            HWND(h.hwnd.get() as *mut _),
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        )
    }
    .context("Keep mini-player on top")
}
fn create_tray(id: bool) -> Result<TrayIcon> {
    #[cfg(target_os = "macos")]
    let embedded = include_bytes!("../../../src-tauri/icons/tray-activeTemplate.png");
    #[cfg(windows)]
    let embedded = include_bytes!("../../../src-tauri/icons/tray-active.png");
    let image = image::load_from_memory(embedded)?.into_rgba8();
    let (w, h) = image.dimensions();
    let menu = Menu::new();
    for (key, bahasa, english) in [
        ("open", "Buka SIPUTAR", "Open SIPUTAR"),
        ("mini", "Pemutar mini", "Mini-player"),
        (
            "clock",
            "Jeda / lanjutkan jadwal",
            "Pause / resume schedules",
        ),
        ("stop", "Hentikan pemutaran", "Stop playback"),
        ("quit", "Keluar", "Quit"),
    ] {
        menu.append(&MenuItem::with_id(
            key,
            if id { bahasa } else { english },
            true,
            None,
        ))?;
    }
    Ok(TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("SIPUTAR")
        .with_icon_as_template(cfg!(target_os = "macos"))
        .with_icon(Icon::from_rgba(image.into_raw(), w, h)?)
        .build()?)
}

#[cfg(target_os = "macos")]
gpui::actions!(
    siputar_mac,
    [OpenSchedules, OpenPlayer, CloseWindow, QuitNative]
);

#[cfg(target_os = "macos")]
fn apple_menu(cx: &mut App, foreground: bool) {
    use gpui::{KeyBinding, Menu, MenuItem};
    cx.on_action(|_: &QuitNative, cx| {
        let model = cx.global::<Desktop>().model.clone();
        model.update(cx, |m, cx| m.act(Action::Quit, cx));
    });
    cx.on_action(|_: &CloseWindow, cx| {
        if let Some(handle) = cx.active_window() {
            if cx
                .global::<Desktop>()
                .schedule
                .is_some_and(|schedule| schedule.window_id() == handle.window_id())
            {
                request_schedule_close(cx);
            } else {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        }
    });
    cx.on_action(|_: &OpenSchedules, cx| {
        if let Err(e) = open(false, true, true, cx) {
            report_error(cx, format!("{e:#}"));
        }
    });
    cx.on_action(|_: &OpenPlayer, cx| {
        if let Err(e) = open(true, true, true, cx) {
            report_error(cx, format!("{e:#}"));
        }
    });
    cx.bind_keys([
        KeyBinding::new("cmd-q", QuitNative, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-1", OpenSchedules, None),
        KeyBinding::new("cmd-2", OpenPlayer, None),
    ]);
    let id = cx.global::<Desktop>().model.read(cx).id();
    cx.set_menus([Menu::new("SIPUTAR").items([
        MenuItem::action(
            if id { "Buka SIPUTAR" } else { "Open SIPUTAR" },
            OpenSchedules,
        ),
        MenuItem::action(if id { "Pemutar mini" } else { "Mini-player" }, OpenPlayer),
        MenuItem::separator(),
        MenuItem::action(
            if id { "Tutup jendela" } else { "Close window" },
            CloseWindow,
        ),
        MenuItem::action(
            if id {
                "Keluar dari SIPUTAR"
            } else {
                "Quit SIPUTAR"
            },
            QuitNative,
        ),
    ])]);
    if foreground {
        cx.activate(true);
    }
}

fn launch_playback_smoke(mode: Mode) -> bool {
    #[cfg(target_os = "macos")]
    if mode == Mode::Dialog {
        return false;
    }
    let _ = mode;
    true
}

#[cfg(target_os = "macos")]
fn cancel_dialog_smoke(model: gpui::Entity<Model>, cx: &mut App) {
    unsafe extern "C" {
        fn siputar_smoke_cancel_panel() -> bool;
    }
    model.update(cx, |m, cx| {
        m.config.schedules.push(siputar_desktop::Schedule {
            name: Some("Native picker fixture".into()),
            enabled: false,
            ..Default::default()
        });
        m.act(Action::Details(0), cx);
        m.act(Action::OpenPopup(PopupKind::Media), cx);
    });
    let chooser = model.clone();
    cx.defer(move |cx| chooser.update(cx, |m, cx| m.act(Action::AddFiles, cx)));
    cx.spawn(async move |ax| {
        // Wait for the real file picker. Notify in an independent GPUI
        // callback while that native dialog is open.
        let mut closed=false;
        for _ in 0..16 {
            ax.background_executor().timer(Duration::from_millis(300)).await;
            ax.update(|cx| {
                model.update(cx,|m,cx| {
                    if m.dialog_pending(){
                        cx.notify();
                        // SAFETY: main UI thread. Closes this process's own test dialog.
                        closed=unsafe { siputar_smoke_cancel_panel() };
                    }
                });
            });
            if closed { break; }
        }
        if closed {
            for _ in 0..10 {
                ax.background_executor().timer(Duration::from_millis(200)).await;
                let done=ax.update(|cx| {
                    let m=model.read(cx);
                    !m.dialog_pending()
                        && m.editing()
                        && m.draft.media.is_empty()
                        && m.inspected.as_deref() == Some(m.draft.id.as_str())
                });
                if done {
                    println!("File picker stayed responsive during a separate UI update and cancelled cleanly");
                    ax.update(|cx|cx.quit());
                    return;
                }
            }
        }
        eprintln!("Could not verify a responsive native file picker");
        process::exit(1);
    }).detach();
}
