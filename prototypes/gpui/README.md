# SIPUTAR GPUI prototype

This standalone Windows and macOS executable tests whether scheduled audio, a tray menu, and a floating mini-player can work together without a WebView. It uses a separate app identity and keeps its one-shot schedule in memory. A Rust worker owns the timer and audio device. The main window can close before playback starts.

## Download the Windows build from GitHub Actions

Push `codex/gpui-experiment` to GitHub to start **GPUI Windows Prototype**. The workflow builds an x64 `.exe` when the workflow, prototype, or its embedded Windows assets change on that branch. Open the run in **Actions → GPUI Windows Prototype**. Use **Re-run all jobs** on an existing run to rebuild the same commit.

Open the successful run and download **siputar-gpui-windows-x64** under **Artifacts**. Extract `siputar-gpui-prototype.exe` and send it to the Windows tester. Rust and Cargo are only needed to build from source. The release `.exe` embeds the DirectX shaders, sample chime, and tray icon.

On Windows 10 version 1607 (build 14393), the prototype can use DirectWrite 4 system fonts and DXGI Factory 2. It prefers DirectWrite 5 and DXGI Factory 6 on Windows releases that support them.

## Run from the repository root

Use Rust 1.95 or newer and the platform’s native build tools. The commands below use Rust 1.100.1. On Windows, use the MSVC toolchain with the Windows SDK. Use a release build to share the Windows `.exe`, since GPUI debug builds read shader sources from the build machine. On macOS, select Xcode for the SDK. The prototype compiles Metal shaders at runtime.

```sh
cargo +1.100.1 run --locked --manifest-path prototypes/gpui/Cargo.toml
```

With a local WAV or MP3, pass the path after `--`. The default source is SIPUTAR’s bundled Tritone Chime.

```sh
cargo +1.100.1 run --locked --manifest-path prototypes/gpui/Cargo.toml -- "C:\Announcements\bell.wav"
```

## Test on a Windows PC

1. **Launch and play.** Extract and run the `.exe`, then click **Play now**. The bundled chime should be audible from start to finish on the intended speaker.
2. **Schedule from the tray.** Click **Schedule in 30s**, close the main window with **X**, then type in Notepad. After 30 seconds, listen for exactly one chime. The mini-player should appear above Notepad while keystrokes still go to Notepad.
3. **Reopen and quit.** Find SIPUTAR in the notification area, including its overflow menu. Click **Open SIPUTAR**, then close it again and choose **Quit** from the tray. The icon and windows should go away.
4. **Playback controls.** Launch with a longer WAV or MP3. Try **Pause**, **Resume**, and **Stop**. Pause should silence the clip and resume should continue from the same spot. Repeat using Tab and Enter.
5. **Cancel and recover.** Schedule a clip, press **Stop**, and wait past 30 seconds. It should stay silent. Then reconnect the default audio device and play again. Check the beginning and end of the clip.

From PowerShell in the extracted folder, run the audio smoke test with the bundled chime or a short WAV. To try controls interactively with a longer file, use the same command without `--smoke-test`.

```powershell
.\siputar-gpui-prototype.exe --smoke-test
.\siputar-gpui-prototype.exe --smoke-test "C:\Announcements\short test.wav"
```

## Automated smoke test

For an automated smoke test in a graphical session, pass `--smoke-test` and optionally a short audio file. This closes the main window programmatically, triggers playback one second later, opens the mini-player, and waits for the audio queue to drain. It checks the application and decoder path. Audibility, focus, and tray interaction need the manual checks above.

GitHub Actions runs the smoke test from the staged release folder using the default graphics and font paths, then forces DXGI Factory 2 and DirectWrite 4. Each run measures a system font glyph before attempting playback. If the runner reports that it has no default audio device, the run summary records the playback check as skipped and the build still uploads the artifact. Use the Windows checklist to verify playback and desktop behavior on the target machine.

```sh
cargo +1.100.1 run --locked --manifest-path prototypes/gpui/Cargo.toml -- --smoke-test
```

Recurring schedules, video, autostart, and installer upgrades remain migration checkpoints. Test them before using GPUI as the production interface.
