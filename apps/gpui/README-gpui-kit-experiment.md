# SIPUTAR GPUI Kit experiment

This branch starts from SIPUTAR `310a8833bed788c32124103cca289a077f85028d`.
It uses Longbridge's GPUI Kit for native controls, including the 24-hour
segmented TimeField, and preserves SIPUTAR's native scheduling and playback.

## Schedules and their detail window

The dashboard has one full-width schedule list with prominent times and the
status underneath. The Today / All days filter sits beside Add Schedule in the
header, above the next scheduled run. On each card, Play now spans both action
columns above the Duplicate and Delete icons. Activate a schedule title to
open the native summary window used for new schedules. Status and Add Media
are available there. Choose the pencil beside its name or select **Time**,
**Days**, **Playlist repeat**,
**Reminders**, or its **On/Off** badge to edit just that attribute. Choose
**Add Media** under the media list to choose or drop several local audio/video
files into the same zone, or add a built-in sound. Unsupported files and folders
are skipped. Added media does not play or write to disk automatically.
The settings icon on a media row opens its volume slider and repeat stepper. **Apply** commits a popup's changes to the
draft only; **Cancel**, Escape, or clicking the shaded backdrop rolls back
just that popup. In the unsaved-changes prompt, the backdrop keeps editing. The
Add Media popup distinguishes the gray Choose Files area from the purple,
counted queue and its Add action. Adding to the schedule draft still
requires a separate Save schedule to write the profile.

Drag the title or number of a track, or use its keyboard-accessible
up and down chevrons. Repeat controls stack their chevrons around the count;
the volume slider works with pointer, arrows, and Home/End. Even repeated copies of the same file
are independent playlist items. The scheduler and Mini Player are unchanged
until the schedule is saved. A dirty draft is never silently replaced or
discarded on close or quit. **Save schedule** writes it and returns to the
selected row on the dashboard.

## Settings

Appearance and language use grouped Kit controls. Background operation,
audio generation, and profile backups have separate, labeled groups. The
existing import/export, startup, folder and credential flows stay the same;
no key is read or displayed by Settings itself.

## Playback status

In each schedule card, the label underneath the time normally shows whether
the schedule is enabled. The card for the current schedule replaces that
label with Playing or Playback paused, then restores the enabled/disabled
label after Stop or completion. It does not add a row or change any scheduling
settings. The dashboard labels playback Active while media is playing. The
Mini Player shows Playing or Paused beside the schedule name. Its decorative
indicator moves during playback and holds still with reduced motion.

The Mini Player shows elapsed time and duration beneath the track and repeat
details. The progress bar is read-only. Use Restart, Pause/Resume, Skip track,
or Stop in the compact transport row. The five-second seek buttons are on the
dashboard. The playlist reveals the active row when playback changes tracks,
and it can be scrolled independently. Focus the playlist and use the arrow
keys or Home and End to scroll with the keyboard.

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
The 24-hour field always displays HH:mm:ss, including a zero seconds segment.
The stored scheduler format remains HH:mm:ss.

The name input participates in macOS keyboard traversal. In the time popup,
move from the hour to minute to seconds, then the popup controls. Save/cancel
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


## Tauri reference styling

Uses the same SIPUTAR artwork and purple brand from the Tauri v0.8.2 header.
Green means scheduling/playing is active; amber with explicit labels marks
paused or off. The compact native timetable and selected playlist remain.
Use the playlist’s Add Media or Default Chime shortcuts to start an edit;
nothing is written to the schedule until Save. The Kit time field includes
seconds for every time entry. The Mini Player shortcut uses the existing
native window, focus, and transport. No new seek, audio, or scheduler engine
is introduced; the Tauri scrubber itself was not ported. The four additional
glyphs use the same Tabler 3.40.0 MIT notice.

### Audio composer and Mac key paste

Create Audio separates the announcement script, model/voice/language controls,
and the estimate shown before the Generate confirmation. Use the multiline
Kit composer for announcements with line breaks. Local recordings and
ElevenLabs history stay available in the audio library below the composer.
The normal confirmation and estimated-cost behavior are unchanged.

On macOS, the native key prompt stays masked. Use Command+V in the field
or the Paste button. Only saving a valid value writes to macOS Keychain;
canceling leaves the saved key alone. Windows retains its standard
Credential Manager prompt.

## ElevenLabs announcements

Set the key in Settings, then explicitly load **Models & voices**. SIPUTAR
lists supported TTS choices from the provider catalog and preserves saved model
and voice IDs even if they are not available to the current key. Eleven v3 uses
its own defaults; v2 tuning is not sent on a v3 request. Flash v2.5 is an
explicit option when offered, never an automatic fallback.

The character count and approximate credit cost update as you type. If the key
can't read subscription usage, the balance is shown as unavailable; the
estimate is not the workspace or key quota and is not a billing quote. The
confirmation identifies the model, voice and language before sending any text.
SIPUTAR checks the output destination first and never retries generation
automatically. On an uncertain result or a save failure, check ElevenLabs
History before trying again. Local recordings can play and be scheduled
without any further ElevenLabs calls.

Protocol tests use local fixtures only; the app will not use a real API key
or send fixture text during testing.

The voice field uses GPUI Kit's searchable Select. It searches names and IDs locally, commits the selected provider ID, distinguishes duplicate names, and does not replace a missing or incompatible saved selection. History follows the [ElevenLabs list-history schema](https://elevenlabs.io/docs/api-reference/history/list): text and voice name may be missing or null. Items with valid download IDs remain accessible even without labels; malformed IDs cannot reach a download URL.

Schedules, Create Audio, and Settings share a 1,120 logical-pixel centered content rail, with 20-pixel minimum gutters. The page header, toolbar, feedback, and playback strip align to the same rail. Audio switches to the two-column composer and library at 880 pixels of available content space. The separate schedule and mini-player windows keep their own layouts. This change introduces no animation.

Feedback cues are local, paint-only accents: Ready to Add after the first successful file selection/drop into an empty pending queue (150 ms), a newly generated recording when its file and row are present (140 ms), and a successfully moved media row or surviving slot after removal (150 ms). They don't delay the action, add a hit target, replay on reload, or animate playback or window geometry. Reduced Motion, an unknown OS motion preference, and clipped or hidden targets use the same immediate result with no new animation frames. The application does not move focus for either Audio or Add Media feedback. If the focused playlist row is deleted, focus moves to the next row's Edit, the preceding row's Edit, or Add Media when the list is empty.
