mod playback;

use std::path::PathBuf;
use std::process;
use std::sync::mpsc::Sender;
use std::time::Duration;

use anyhow::{Result, ensure};
use gpui::{
    App, Bounds, Context, Entity, FocusHandle, KeyBinding, QuitMode, SharedString, TitlebarOptions,
    Window, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, prelude::*, px, rgb, size,
};
use playback::{Command, Status};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const SCHEDULE_DELAY: Duration = Duration::from_secs(30);
gpui::actions!(siputar, [FocusNext, FocusPrevious]);

struct Model {
    commands: Sender<Command>,
    audio_name: SharedString,
    status: Status,
}

impl Model {
    fn send(&mut self, command: Command, cx: &mut Context<Self>) {
        if self.commands.send(command).is_err() {
            self.status = Status::Failed("The audio worker stopped".into());
            cx.notify();
        }
    }
}

struct Desktop {
    model: Entity<Model>,
    main: Option<WindowHandle<Panel>>,
    mini: Option<WindowHandle<Panel>>,
    _tray: TrayIcon,
}

impl gpui::Global for Desktop {}

struct Panel {
    model: Entity<Model>,
    mini: bool,
    focus: FocusHandle,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PanelKind {
    Main,
    MiniPlayer,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Presentation {
    Focused,
    Unfocused,
    Hidden,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let title = if self.mini { "Now playing" } else { "SIPUTAR" };
        let (status, color) = match &model.status {
            Status::Idle => ("Ready".into(), 0x9cafc2),
            Status::Scheduled(delay) => (
                format!("Scheduled with a {}s delay", delay.as_secs()),
                0x93c5fd,
            ),
            Status::Started | Status::Resumed => ("Playing".into(), 0x6ee7b7),
            Status::Paused => ("Paused".into(), 0xfcd34d),
            Status::Finished => ("Playback finished".into(), 0x6ee7b7),
            Status::Stopped => ("Stopped".into(), 0x9cafc2),
            Status::Failed(error) => (error.clone(), 0xfda4af),
        };
        let pause_label = if matches!(model.status, Status::Paused) {
            "Resume"
        } else {
            "Pause"
        };
        let can_pause = matches!(
            model.status,
            Status::Started | Status::Resumed | Status::Paused
        );

        div()
            .id("panel")
            .track_focus(&self.focus)
            .tab_group()
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| window.focus_prev(cx)))
            .size_full()
            .bg(rgb(0x10202b))
            .text_color(rgb(0xf2f7fa))
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_2xl()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().truncate().child(model.audio_name.clone()))
            .child(div().text_sm().text_color(rgb(color)).child(status))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .when(!self.mini, |row| {
                        row.child(button(
                            "schedule",
                            "Schedule in 30s",
                            Command::Schedule(SCHEDULE_DELAY),
                            cx,
                        ))
                        .child(button(
                            "start",
                            "Play now",
                            Command::Start,
                            cx,
                        ))
                    })
                    .when(can_pause, |row| {
                        row.child(button("pause", pause_label, Command::TogglePause, cx))
                    })
                    .child(button("stop", "Stop", Command::Stop, cx)),
            )
    }
}

fn button(
    id: &'static str,
    label: &'static str,
    command: Command,
    cx: &Context<Panel>,
) -> impl IntoElement {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .tab_index(0)
        .cursor_pointer()
        .rounded_md()
        .px_3()
        .py_2()
        .bg(rgb(0x234553))
        .hover(|button| button.bg(rgb(0x315b6c)))
        .focus_visible(|button| button.bg(rgb(0x36657a)))
        .child(label)
        .on_click(cx.listener(move |panel, _, _, cx| {
            panel.model.update(cx, |model, cx| model.send(command, cx));
        }))
}

fn open_panel(
    panel: PanelKind,
    presentation: Presentation,
    cx: &mut App,
) -> Result<WindowHandle<Panel>> {
    let mini = panel == PanelKind::MiniPlayer;
    let activate = presentation == Presentation::Focused;
    let desktop = cx.global::<Desktop>();
    let existing = if mini { desktop.mini } else { desktop.main };
    let model = desktop.model.clone();
    if let Some(handle) = existing
        && handle
            .update(cx, |_, window, _| {
                if activate {
                    window.activate_window();
                }
            })
            .is_ok()
    {
        return Ok(handle);
    }

    let (title, dimensions, kind) = if mini {
        (
            "SIPUTAR · Mini-player",
            size(px(360.), px(205.)),
            WindowKind::Floating,
        )
    } else {
        (
            "SIPUTAR · GPUI prototype",
            size(px(570.), px(250.)),
            WindowKind::Normal,
        )
    };
    let mut bounds = Bounds::centered(None, dimensions, cx);
    if mini && let Some(display) = cx.primary_display() {
        let screen = display.bounds();
        bounds.origin.x = (screen.right() - dimensions.width - px(24.)).max(screen.origin.x);
        bounds.origin.y = screen.origin.y + px(60.);
    }
    let handle = cx.open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            kind,
            focus: activate,
            show: presentation != Presentation::Hidden,
            is_resizable: false,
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
    #[cfg(target_os = "windows")]
    if mini {
        let result = handle.update(cx, |_, window, _| set_topmost(window))?;
        if let Err(error) = result {
            handle.update(cx, |_, window, _| window.remove_window())?;
            return Err(error);
        }
    }
    let desktop = cx.global_mut::<Desktop>();
    if mini {
        desktop.mini = Some(handle);
    } else {
        desktop.main = Some(handle);
    }
    Ok(handle)
}

#[cfg(target_os = "windows")]
fn set_topmost(window: &Window) -> Result<()> {
    use anyhow::{Context as _, anyhow};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        },
    };

    let native_handle = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow!("Getting native window handle: {error}"))?;
    let RawWindowHandle::Win32(handle) = native_handle.as_raw() else {
        return Err(anyhow!("Expected a Win32 window"));
    };
    // GPUI's floating window has normal Win32 window furniture. Promote it without activation.
    unsafe {
        SetWindowPos(
            HWND(handle.hwnd.get() as *mut _),
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        )
    }
    .context("Making the mini-player topmost")
}

fn create_tray() -> Result<TrayIcon> {
    #[cfg(target_os = "macos")]
    let icon = include_bytes!("../../../src-tauri/icons/tray-activeTemplate.png");
    #[cfg(target_os = "windows")]
    let icon = include_bytes!("../../../src-tauri/icons/tray-active.png");
    let image = image::load_from_memory(icon)?.into_rgba8();
    let (width, height) = image.dimensions();
    let menu = Menu::new();
    menu.append_items(&[
        &MenuItem::with_id("open", "Open SIPUTAR", true, None),
        &MenuItem::with_id("mini", "Show mini-player", true, None),
        &MenuItem::with_id("stop", "Stop playback", true, None),
        &MenuItem::with_id("quit", "Quit", true, None),
    ])?;

    Ok(TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("SIPUTAR · GPUI prototype")
        .with_icon(Icon::from_rgba(image.into_raw(), width, height)?)
        .with_icon_as_template(cfg!(target_os = "macos"))
        .build()?)
}

fn launch(path: Option<PathBuf>, smoke: bool, cx: &mut App) -> Result<()> {
    cx.set_app_identity(
        "com.disperpusip.siputar.gpui-prototype",
        "SIPUTAR GPUI Prototype",
    );
    #[cfg(target_os = "macos")]
    cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    if smoke {
        let text = cx.text_system();
        let font = text.resolve_font(&gpui::font(".SystemUIFont"));
        ensure!(
            text.advance(font, px(16.), 'A')?.width > px(0.),
            "Could not measure the system UI font"
        );
        println!("Measured a system UI glyph");
    }

    let audio_name = path.as_ref().map_or_else(
        || "Tritone Chime.mp3 (bundled)".into(),
        |path| path.to_string_lossy().into_owned(),
    );
    let (events, playback_events) = async_channel::unbounded();
    let commands = playback::spawn(path, events)?;
    let model = cx.new(|_| Model {
        commands,
        audio_name: audio_name.into(),
        status: Status::Idle,
    });
    cx.set_global(Desktop {
        model,
        main: None,
        mini: None,
        _tray: create_tray()?,
    });

    let (menu_sender, menu_events) = async_channel::unbounded();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = menu_sender.try_send(event);
    }));
    cx.spawn(async move |cx| {
        while let Ok(event) = menu_events.recv().await {
            cx.update(|cx| {
                let open_result = match event.id.as_ref() {
                    "open" => open_panel(PanelKind::Main, Presentation::Focused, cx).map(|_| ()),
                    "mini" => {
                        open_panel(PanelKind::MiniPlayer, Presentation::Focused, cx).map(|_| ())
                    }
                    "stop" => {
                        let model = cx.global::<Desktop>().model.clone();
                        model.update(cx, |model, cx| model.send(Command::Stop, cx));
                        Ok(())
                    }
                    "quit" => {
                        cx.quit();
                        Ok(())
                    }
                    _ => Ok(()),
                };
                if let Err(error) = open_result {
                    eprintln!("SIPUTAR tray: {error:#}");
                }
            });
        }
    })
    .detach();

    let presentation = if smoke {
        Presentation::Hidden
    } else {
        Presentation::Focused
    };
    let dashboard = open_panel(PanelKind::Main, presentation, cx)?;
    if smoke {
        dashboard.update(cx, |_, window, _| window.remove_window())?;
        cx.global::<Desktop>()
            .model
            .read(cx)
            .commands
            .send(Command::Schedule(Duration::from_secs(1)))?;
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_secs(30))
                .await;
            eprintln!("Smoke test timed out");
            process::exit(1);
        })
        .detach();
    }

    cx.spawn(async move |cx| {
        while let Ok(status) = playback_events.recv().await {
            cx.update(|cx| {
                match &status {
                    Status::Started => {
                        if smoke && !cx.windows().is_empty() {
                            eprintln!("Smoke test expected the main window to be closed before playback");
                            process::exit(1);
                        }
                        match open_panel(PanelKind::MiniPlayer, Presentation::Unfocused, cx) {
                            Ok(_) if smoke => println!("Scheduled audio started after the main window closed, and the mini-player opened"),
                            Ok(_) => {}
                            Err(error) => {
                                eprintln!("Opening mini-player: {error:#}");
                                if smoke { process::exit(1); }
                            }
                        }
                    }
                    Status::Finished if smoke => {
                        println!("Scheduled audio finished");
                        cx.quit();
                    }
                    Status::Failed(error) => {
                        eprintln!("Playback failed: {error}");
                        if smoke { process::exit(1); }
                    }
                    _ => {}
                }
                let model = cx.global::<Desktop>().model.clone();
                model.update(cx, |model, cx| {
                    model.status = status;
                    cx.notify();
                });
            });
        }
    })
    .detach();

    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1).peekable();
    let smoke = args.next_if(|arg| arg == "--smoke-test").is_some();
    let path = args.next().map(PathBuf::from);
    ensure!(
        args.next().is_none(),
        "Usage: siputar-gpui-prototype [--smoke-test] [audio-file]"
    );

    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            if let Err(error) = launch(path, smoke, cx) {
                eprintln!("Starting prototype: {error:#}");
                process::exit(1);
            }
        });
    Ok(())
}
