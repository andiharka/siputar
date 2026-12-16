use crate::{
    desktop::{Action, Desktop, Model, Panel},
    input, platform,
    player::{Command, Notice, Player},
    ui,
};
use anyhow::{Context as _, Result, ensure};
use chrono::Local;
use gpui::{
    App, Bounds, QuitMode, TitlebarOptions, Window, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, prelude::*, px, size,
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
}
impl Mode {
    fn testing(self) -> bool {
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
        _ => anyhow::bail!("SIPUTAR [--tray | --smoke-test | --smoke-device]"),
    };
    ensure!(args.next().is_none(), "Unexpected arguments");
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
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            if let Err(error) = launch(profile, config, mode, cx) {
                eprintln!("Starting SIPUTAR: {error:#}");
                if !mode.testing() {
                    platform::error(&format!("{error:#}"));
                }
                process::exit(1);
            }
        });
    drop(temporary);
    Ok(())
}
fn launch(profile: Profile, config: Config, mode: Mode, cx: &mut App) -> Result<()> {
    cx.set_app_identity("com.disperpusip.siputar.gpui", "SIPUTAR Native");
    input::bindings(cx);
    ui::bindings(cx);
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
    let player = Player::new(config.clone(), notice_tx, mode == Mode::Smoke)?;
    let tray = create_tray(config.settings.language != "en")?;
    let model = cx.new(|cx| Model::new(profile, config, player, speech_tx, cx));
    cx.set_global(Desktop {
        model: model.clone(),
        main: None,
        mini: None,
        tray,
    });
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
                        let _ = model.read(cx).player.send(Command::Shutdown);
                        cx.quit();
                        Ok(())
                    }
                    _ => Ok(()),
                };
                if let Err(e) = result {
                    platform::error(&format!("{e:#}"));
                }
            });
        }
    })
    .detach();
    if mode != Mode::Tray {
        let dashboard = open(false, !mode.testing(), !mode.testing(), cx)?;
        if mode.testing() {
            // Exercise the UI action path with the actual model. Resolve wall time
            // after GPUI startup so slow runner initialization cannot miss it.
            model.update(cx, |m, cx| -> Result<()> {
                m.act(Action::New, cx);
                m.act(Action::Chime(0), cx);
                m.act(Action::Chime(1), cx);
                m.act(Action::Track(1, crate::desktop::TrackOp::Remove), cx);
                let when = (Local::now() + chrono::Duration::seconds(3))
                    .format("%H:%M:%S")
                    .to_string();
                m.time.update(cx, |field, cx| field.set(&when, cx));
                m.act(Action::Save, cx);
                let persisted = m.profile.load()?;
                ensure!(
                    persisted.schedules.len() == 1
                        && persisted.schedules[0].media.len() == 1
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
                    if let Err(e) = m.response(response) {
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
        while let Ok(notice) = notice_rx.recv().await {
            cx.update(|cx| {
                match &notice {
                    Notice::Playing(_) | Notice::Reminder(_, _) => {
                        if mode.testing() && (!cx.windows().is_empty() || played) {
                            eprintln!("Expected one start and a closed main window");
                            process::exit(1);
                        }
                        match open(true, false, true, cx) {
                            Ok(_) if mode.testing() => {
                                println!("Scheduled playback opened mini-player with main closed");
                                played = true;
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
                    }
                    Notice::Error(e) => {
                        eprintln!("Playback failed: {e}");
                        if mode.testing() {
                            process::exit(1);
                        } else {
                            let _ = open(true, false, true, cx);
                        }
                    }
                    Notice::Ended if mode.testing() => {
                        if !played || (!signal && mode == Mode::Smoke) {
                            eprintln!("Playback not verified");
                            process::exit(1);
                        }
                        println!("Schedule smoke passed");
                        cx.quit();
                    }
                    _ => {}
                }
                model.update(cx, |m, cx| {
                    m.on_notice(notice);
                    cx.notify();
                });
            });
        }
    })
    .detach();
    Ok(())
}
fn open(mini: bool, focus: bool, show: bool, cx: &mut App) -> Result<WindowHandle<Panel>> {
    let d = cx.global::<Desktop>();
    let model = d.model.clone();
    let existing = if mini { d.mini } else { d.main };
    if let Some(h) = existing
        && h.update(cx, |_, w, _| {
            if focus {
                w.activate_window()
            }
        })
        .is_ok()
    {
        return Ok(h);
    }
    let (label, dim, min, kind) = if mini {
        (
            "SIPUTAR · Player",
            size(px(420.), px(430.)),
            size(px(360.), px(380.)),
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
            focus,
            show,
            is_resizable: true,
            ..Default::default()
        },
        move |window, cx| {
            cx.new(|cx| {
                cx.observe(&model, |_, _, cx| cx.notify()).detach();
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                Panel { model, mini, focus }
            })
        },
    )?;
    if mini {
        handle.update(cx, |_, window, _| topmost(window))??;
        cx.global_mut::<Desktop>().mini = Some(handle);
    } else {
        cx.global_mut::<Desktop>().main = Some(handle);
    }
    Ok(handle)
}
fn topmost(window: &Window) -> Result<()> {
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
    let image =
        image::load_from_memory(include_bytes!("../../../src-tauri/icons/tray-active.png"))?
            .into_rgba8();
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
        .with_icon(Icon::from_rgba(image.into_raw(), w, h)?)
        .build()?)
}
