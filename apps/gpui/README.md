# SIPUTAR Native · Windows x64

Native GPUI application, not the 30-second prototype and not the Tauri app.
This is **0.9.0-rc.1 source**, not a signed or approved production release.
A Windows CI run and the hardware checks below are required before deployment.

## Quick start

1. On a verified candidate, install the per-user MSI **or** extract and run
   `SIPUTAR.exe`. Do not run the native player and the original Tauri scheduler
   together. Only one native copy can hold its profile lock at a time.
2. Select **Pengaturan → English** if preferred. Select **Jadwal → Buat jadwal**
   (**Schedules → New schedule**), enter the local time and weekdays, and choose
   files or bundled chimes. Preview tests the current draft. **Save schedule**
   changes what the scheduler actually plays.
3. Closing the main window leaves the scheduler in the tray. Use **Quit** to
   stop it. The PC must be awake. **Pause schedules** prevents new triggers;
   use **Stop** to cancel playback and clear pending tracks.
4. For speech, set a key under **Settings** in the masked Windows prompt,
   or explicitly copy a saved legacy key. Choose **Speech → Load voices**,
   pick a voice, model and language, type text, and confirm the credit-using
   request. Local MP3s remain available offline. Refresh lists the first 100
   files by descending filename, with a saved text preview where available.
   Preview text stays in the SIPUTAR profile and is not exported with MP3s.
   Remote history shows up to 25 newest items, with one request per page.
   The included balance updates after a generation attempt via a read-only
   subscription request; if unavailable, any last known balance is marked stale.
   No key is needed for scheduling local files or playing chimes.

**Keyboard:** Tab / Shift+Tab for focus, Enter / Space to activate, Ctrl+N for
a new schedule, Ctrl+S to save, Esc to leave an edit, Ctrl+. to stop playback.
The floating player has ±5-second seeking, play/pause, restart, skip and stop.

## Move from SIPUTAR 0.8.2

- Back up your old folder first. The old profile is at
  `%APPDATA%\com.disperpusip.siputar`. Select **Settings → Import JSON** and
  choose its **app-config.json**. Import replaces the **native** schedule list,
  starts paused, and disables the native startup setting. Original files are
  not rewritten. Confirm file paths and close the old app before resuming.
- The native profile lives at `%APPDATA%\com.disperpusip.siputar.gpui`.
  Saves use a same-directory temporary file, a flushed replacement, and a
  previous-copy backup. Invalid files do not silently reset the schedule list.
  Recovery retains damaged data and pauses scheduling.
- **Export backup** writes a new JSON file containing settings and schedules.
  It does not copy media, API keys or the old SQLite history. Keep the
  referenced audio/video files. The app reads MP3s from the chosen audio
  folder and supports on-demand ElevenLabs history and re-download.
- To roll back, quit Native and disable its login setting before restarting
  Tauri. Native changes do not sync back automatically. MSI removal retains
  both profiles and recordings. Remove the native key separately in Settings
  if you do not want Windows Credential Manager to retain it.

## Playback contract

The wall clock checks local weekdays, including midnight transitions, with
a ten-second late-tick limit. Older events missed during sleep are not replayed.
The earlier occurrence of an ambiguous local time is used. The clock does not
replay a delivered occurrence when the profile changes in the same process.

Finite schedules queue in due order. A new trigger interrupts an indefinitely
repeating schedule. Manual Play supersedes the current and queued playlists.
A missing file is reported and skipped without repeating it. An entirely broken
playlist cannot loop forever. The activity log is `activity.jsonl` in the
native profile.

All seven bundled chimes and MP3/WAV/FLAC/Ogg Vorbis use Rodio. Video uses a
separate native Windows MCI window via the MPEGVideo driver. Available formats
depend on the machine's codecs. Verify the actual deployment clips; supported
extensions in the picker are not a guarantee of successful decoding.

## Build on Windows

Use Windows x64, Visual Studio Build Tools with MSVC and the Windows SDK
(including `fxc.exe`), Rustup, PowerShell 7 and WiX Toolset 3.14. Run in the
repository root, not in the prototype directory. The build uses the repository's
existing Windows GPUI compatibility patch.

```powershell
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc --profile minimal --component rustfmt --component clippy
./apps/gpui/windows/build.ps1
```

The script builds, tests and stages an unsigned installer, portable EXE and
SHA-256 sums in `apps/gpui/target/candidate`. Start with an empty staging
directory. It does not install or publish anything. On any supported Rust host:

```sh
cargo test --locked --manifest-path apps/gpui/Cargo.toml
```

The GitHub Actions workflow `SIPUTAR Native Windows candidate` runs on
relevant pushes to `codex/gpui-production`, `codex/gpui-production-*` or
`codex/gpui-experiment`, and relevant pull requests. It uses read-only
repository permissions and does not tag, sign, or publish. After a successful
run, download the `siputar-native-windows-x64-<commit>` artifact. The hosted
runner uses an in-memory audio mixer: a missing or muted decoded signal fails
the test, but the test cannot prove actual audio output. The MSI check upgrades a
synthetic older native package, not a Tauri installation. To prevent downgrades,
RC1 uses MSI version 0.8.9001, below the planned 0.9.0 final release.

## Release acceptance checklist

- [ ] Run CI on the exact proposed commit. Record SHA-256 hashes and verify
      install, upgrade, downgrade refusal, uninstall and rollback on a clean PC.
- [ ] Run `.\SIPUTAR.exe --smoke-device` with the intended output device.
      Confirm the bundled chime is audible from beginning to end. This uses a
      temporary profile and the real default audio device, not the CI mixer.
- [ ] Schedule a Windows drive-letter file and, where relevant, a UNC path.
      Restart, close the main window, type in another app, and verify one
      announcement without keyboard focus changing. Verify tray reopen and Quit.
- [ ] Try missing files, disconnection and reconnection, repeats, volume,
      playback pause/resume and Stop during startup. Confirm correct handling
      of long filenames, keyboard navigation, DPI scaling and small displays.
- [ ] Test representative video files and transport controls on each target
      Windows version, including any older Windows 10 installation in use.
- [ ] Check credential save/remove and requesting a small sample with an
      approved account. Verify credit display, offline reuse and re-download.
- [ ] Review remaining differences: no automatic updater or signing, no full
      legacy SQLite history transfer, no native macOS/Linux package, and
      Windows codec-dependent video in its own window. Do not replace Tauri
      where those are deployment requirements.

The sample-derived editor carries its own Apache-2.0 notice in LICENSE-GPUI.
Other SIPUTAR code is distributed under the repository's GPL terms.

