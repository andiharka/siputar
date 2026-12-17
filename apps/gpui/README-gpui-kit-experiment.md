# SIPUTAR GPUI Kit experiment

This branch starts from SIPUTAR `310a8833bed788c32124103cca289a077f85028d`.
It tests a single change: the schedule editor’s name and local-time row uses
Longbridge’s GPUI Kit `Form` and `Field` layout. SIPUTAR still owns the input
entities, one-minute buttons, validation, saving, and the shortcut/focus order.
There is no change to scheduler data, file pickers, tray/menu bar, mini-player,
playback, or window lifetime. The form uses ordinary labels and layout only;
it does not start the Kit’s window root, overlay stack, theme or keybindings.

## Dependencies and skills

- Pin `gpui-kit = 0.11.0` (component feature only; the component still brings
  in its own assets; no GPUI Fast backend). It uses `gpui-pre 0.3.14`, the same
  backend as SIPUTAR. The existing Windows compatibility patch must still resolve.
- Kit 1.0.0 defaults to the separate official `gpui 0.3.0` family. Do not update
  to it without a planned backend migration and another Windows smoke run.
- The official Longbridge repository provides `gpui-kit` and
  `gpui-kit-design-guides`. Both were read from tag `v0.11.0` (commit
  `e97fe438129c5e4ccab504f2e6fafd9a4e396bba`). No standalone `gpui` skill
  exists in that source. To install only in a disposable Codex checkout:

  ```sh
  git clone --depth 1 --branch v0.11.0 https://github.com/longbridge/gpui-kit ../gpui-kit-011-reference
  DISABLE_TELEMETRY=1 npx --yes skills@1.11.0 add ../gpui-kit-011-reference --project --agent codex --skill gpui-kit --skill gpui-kit-design-guides --yes
  ```

  Project agent files are not part of the application patch.

## Verify before adopting

A push to this branch will run the existing Windows validation-only workflow.
It builds CI artifacts but does not publish releases.

- Run `cargo test --locked --manifest-path apps/gpui/Cargo.toml`.
- On Windows, run `apps/gpui/windows/build.ps1`; keep both normal and fallback
  graphics checks. On macOS, build as described in `README-macOS.md`.
- On each desktop, open **Schedules → New schedule**. At the smallest window
  size, check that both labels and minute buttons fit in Indonesian and English
  in light and dark mode. Tab from name to time and then the minute buttons;
  verify focus, text input, and both minute buttons. Add a chime, change the
  time, save with Command+S or Ctrl+S, and reopen the same schedule. Also check
  Escape/cancel doesn't save the draft and that the file picker and mini-player
  still behave as they did before.

## Segmented time-control follow-up

This private candidate swaps the original text time box and adjacent minute
buttons for Kit's actual TimeField. It is a time-only field, so it does not
introduce a calendar or popover. Type digits, use left/right or Tab to move
between the editable segments, or use up/down to adjust the selected segment.
The default is a 24-hour HH:mm display. Previously saved times with explicit,
nonzero seconds show the seconds segment so editing the name or playlist
does not change their trigger. The stored scheduler format remains HH:mm:ss.

The name input now participates in macOS keyboard traversal. Tab from name to
the time's hour, then minute, and out if no seconds are shown. Save/cancel
still belong to SIPUTAR. The decorative clock is from Tabler Icons v3.40.0
(MIT); see LICENSE-TABLER. No global Kit setup is required.

## Windows bundle notices

Keep the ZIP or installed copy together with its license files. The Windows
packages include GPUI Kit's Apache-2.0 text, the Lucide ISC / Feather MIT
notice supplied by the Kit's asset crate, and the MIT notice for the Tabler
clock. The existing SIPUTAR and GPUI editor notices remain included. The
Windows installation rehearsal compares the new notices to their sources.

## Shared desktop workspace revamp

At 940 logical pixels and wider, Schedules opens a persistent list and an
independently scrolling detail pane. Selecting a row inspects its saved timing,
repeat settings and media order. Edit opens the existing draft in that pane.
Save/Cancel before selecting another schedule; this prevents a list click from
discarding an edit. Narrower windows use the existing one-pane list/editor.
The new main playback bar exposes pause, seek, restart, skip and stop, without
changing mini-player, tray or window behavior. No user profile format changed.

This follows GPUI Kit 0.11's guidance for restrained, consistent desktop
controls and directly applies its button states to common commands,
day/reminder toggles and inactive actions. Preserve the app's time control,
native text entry and file chooser. Kit controls and native text entry share
SIPUTAR's teal/light/dark palette. The Tailwind/browser templates and scripts
from Taste Skill are not part of the app. The existing bundled Tabler clock
stays in the timing field.

### Native acceptance pass

- Resize past the split threshold and back on macOS and Windows. Use both
  languages and both color schemes. Check long Unicode names, long media paths,
  empty profiles, disabled schedules and independent list/detail scrolling.
- Use Tab/Shift+Tab and Enter/Space for the list, editor controls and playlist.
  Change days and reminders, type a 24-hour time, and re-open a saved schedule
  with seconds. Try Escape/Cancel, then save with Command+S or Ctrl+S.
- Edit, reorder, preview, and replace tracks. Closing a picker without choosing
  a file must leave the draft intact. Select a different saved row after saving.
- Confirm Play now works even when scheduling is paused or the selected schedule
  is disabled. Verify playback pause, next and stop, a missing-media error, and
  queue completion. Verify these do not change the mini-player/tray lifecycle.

### Forward seek near the end

+5 s completes the current audio iteration if it reaches the end. The normal
repeat/playlist rules determine what plays next. While paused, +5 s can park
at the end without starting another track; Resume advances and −5 s lets you
back up first. Unverified decoder errors still appear as playback feedback. Bundled chimes use
their known byte length for both backward and forward seeks.

## Native design review

Use the schedule screen as a timetable and run sheet, not as a collection of
cards. The first column aligns times; the selected details show the next event
above an ordered playlist with volume and repeat columns. In the editor, the
same pane uses rules to separate timing and media. The main playback bar uses
locally bundled Tabler outline symbols with localized command names and hover
hints. The existing MIT notice covers the icons from Tabler v3.40.0.

The visual references were Taste Skill’s consistent edges and direct copy,
Apple’s sidebar and toolbar guidance, and the pinned GPUI Kit 0.11 design
guide. This change runs no web design scripts, templates, effects, or icon
downloads at runtime. This branch does not change the seek commands, playback
worker, profile format, or platform window implementation.

For rendered review, use a throwaway profile with three real-looking entries
(e.g. a weekday opening chime, a disabled midday notice, and a two-track
announcement with a 24-hour time including seconds). Compare the app window
at 1024×684 and just below the split breakpoint in light and dark. Check the
playback bar with a queued track and a paused track, and verify hover and
accessible names for the 5-second controls, restart, skip and stop.
