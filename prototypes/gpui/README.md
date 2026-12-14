# SIPUTAR GPUI prototype

This standalone Windows and macOS executable tests whether scheduled audio, a tray menu, and a floating mini-player can work together without a WebView. It uses a separate app identity and keeps its one-shot schedule in memory. A Rust worker owns the timer and audio device. The main window can close before playback starts.

## Download the Windows build from GitHub Actions

Push `codex/gpui-experiment` to GitHub to start **GPUI Windows Prototype**. The workflow builds an x64 `.exe` when the workflow, prototype, or its embedded Windows assets change on that branch. Open the run in **Actions → GPUI Windows Prototype**. Use **Re-run all jobs** on an existing run to rebuild the same commit.

Open the successful run and download **siputar-gpui-windows-x64** under **Artifacts**. Extract `siputar-gpui-prototype.exe` and send it to the Windows tester. Rust and Cargo are only needed to build from source. The sample chime and tray icon are embedded in the `.exe`.

## Run from the repository root

Use Rust 1.95 or newer and the platform’s native build tools. The commands below use Rust 1.100.1. On Windows, use the MSVC toolchain with the Windows SDK. On macOS, select Xcode for the SDK. The prototype compiles Metal shaders at runtime.

```sh
cargo +1.100.1 run --locked --manifest-path prototypes/gpui/Cargo.toml
```

With a local WAV or MP3, pass the path after `--`. The default source is SIPUTAR’s bundled Tritone Chime.

```sh
cargo +1.100.1 run --locked --manifest-path prototypes/gpui/Cargo.toml -- "C:\Announcements\bell.wav"
```

## Verify the prototype

1. Choose **Schedule in 30s** and close the main window. With another app focused, listen for the audio and check that the mini-player appears above that app without moving keyboard focus.
2. Use **Open SIPUTAR** from the tray to reopen the main window. On macOS, look for the icon in the menu bar. On Windows, check the notification area, including its overflow menu.
3. Try **Pause**, **Resume**, and **Stop** with a longer clip. Stop a pending schedule and wait past its due time to confirm it stays canceled. Repeat using Tab and Enter.
4. Run a short clip after a long idle period and after reconnecting the default audio device. Check the actual speaker output, including the start and tail of the clip.

For an automated smoke test in a graphical session, pass `--smoke-test` and optionally a short audio file. This closes the main window programmatically, triggers playback one second later, opens the mini-player, and waits for the audio queue to drain. It checks the application and decoder path. Audibility, focus, and tray interaction need the manual checks above.

```sh
cargo +1.100.1 run --locked --manifest-path prototypes/gpui/Cargo.toml -- --smoke-test
```

Recurring schedules, video, autostart, and installer upgrades remain migration checkpoints. Test them before using GPUI as the production interface.
