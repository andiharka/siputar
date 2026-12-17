# SIPUTAR Native · Apple Silicon • 0.9.0-rc.1

This is a local test build of the GPUI application based on commit
d5a1d92200a6bd61208adfc36ae51015cf202bbf, not the older single-timer prototype.
The Apple Silicon build uses a local ad-hoc signature and is not Apple Developer
ID signed or notarized. Keep your prior app and settings until tested.

## Try one announcement

1. Open **SIPUTAR Native.app**. For English choose **Pengaturan → English**.
2. Choose **Jadwal → Buat jadwal** (Schedules → New schedule) or press **⌘N**.
   Choose today's weekday, enter a time a minute or two in the future, and add
   **Tritone Chime**. Use **Preview playlist** at a comfortable volume.
3. Save with **⌘S**. Close just the window; keep the Mac awake. Listen for a
   single chime and look for the mini-player. Check that your foreground app
   keeps keyboard focus. Return with the menu bar icon or Dock.
4. Disable or delete the test schedule so it won't repeat. **⌘.** stops
   playback, **⌘1** opens the dashboard, **⌘2** opens the mini-player,
   and **⌘Q** quits the app and scheduler.

## Scope

- New test profile: ~/Library/Application Support/com.disperpusip.siputar.gpui.mac-test
- The Tauri profile is not changed. JSON import is opt-in and starts paused.
  Keep the original media files. Avoid running two schedulers at the same time.
- Audio: bundled MP3s plus MP3/WAV/FLAC/Ogg Vorbis. Local video uses AVKit,
  with support subject to system codecs. Try a short H.264 MP4 or MOV first.
- Keychain is used for any API key explicitly added in Settings. Speech calls
  are optional and may consume ElevenLabs credits; no key is needed for local playback.
- This portable test build does not register login items, install updates or
  automatically arm the old app's schedules. Reopen it manually after login.

## Build from the patched project root

On a Mac with Xcode, the selected macOS SDK, and Rust 1.100.1:

    cargo +1.100.1 test --release --locked --manifest-path apps/gpui/Cargo.toml
    bash apps/gpui/package-macos.sh
    "dist-mac-lifecycle/SIPUTAR Native.app/Contents/MacOS/SIPUTAR" --smoke-test

The silent smoke test uses a temporary profile and a virtual audio mixer.
It checks GPUI launch, schedule persistence, background playback, decoder signal,
and mini-player creation without testing your actual speakers. The screen,
hardware audio, optional video clips, login behavior and speech service still
require hands-on validation. This is not a production release.

Mac build 2 fixes a crash when file dialogs overlapped with UI refreshes. The --smoke-dialog check exercises the native file-picker cancellation path in a throwaway profile.

Mac build 3 re-orders the mini-player above ordinary windows even when an unrelated app has focus. The silent smoke checks the native window-server list, not merely that a window was allocated. Full-screen Spaces and manual keyboard interaction still need separate testing.

Mac build 4 hides the mini-player when the playback queue finishes or is stopped. It stays visible when paused or moving through the playlist, and later playback can show it without taking focus. Pause schedules only prevents later starts; Stop is what ends current playback. A terminal media error still leaves its recovery controls available.
