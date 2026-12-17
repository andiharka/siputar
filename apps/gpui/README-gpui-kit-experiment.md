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
