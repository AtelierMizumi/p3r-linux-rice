# HUD, notifications and living desktop: implementation plan (roadmap 2, 3, 4)

**Goal:** the desktop itself reads as P3R: HUD strip, water-ripple notifications, stacked-plane depth, colours by time of day, a wallpaper that moves only when nothing covers it.

**Spec:** `../specs/2026-12-22-look-and-motion-design.md`. **Picture to match:** the animated sketch named in the roadmap.

**Architecture:** all in `shell/p3r-shell` (Quickshell) plus `session/p3r-niri.kdl`. Decisions live in plain JavaScript (`Hud.js`, `Notes.js`) that `node --test` checks; QML only draws. The shell becomes the notification server, so mako starts only when there is no shell.

## Constraints
- No frame while nothing changes: animations are one-shot; the wallpaper clock runs only on an empty workspace, on mains power, unlocked.
- Notification text is always plain text (a sender must not make the shell load a remote picture).
- Notification history stays in memory: never written to disk.
- Titles and digits use Barlow Condensed ExtraBold: compared with footage, the HUD of the game is a heavy condensed grotesque, not Skip. No game font is needed.
- Small text at least 4.5:1 against its plane, in every palette.
- Intel GPU only; previews run through `scripts/off-screen.sh`.

## Tasks
1. `Hud.js` + `shell/tests/hud.test.mjs`: `moonFraction`, `daysToFullMoon`, `period`, `dayWord`, `palette`, `cpuPercent`, `memPercent`, `vitalState`. Contrast of every palette is tested.
2. `Notes.js` + tests: `plain(text)`, `accept(state, note, quiet)`, `next`, `fold`, `remove`: one call-out at a time, urgent first, quiet only counts, urgent waits to be read.
3. `Slab`, `Moon`, `Ripple`, `Vital`, `HudBar`: the strip. 56 px high; floors, vitals, volume and input, word of the day, date, moon.
4. `NoteServer`, `CallOut`, `NoteLog`: arrival inside the strip on the focused screen, count, log on `Super+N`, chime. `--notes` and `--quiet` in the session wrapper.
5. `Wallpaper` shader and palette change as a circle from the date.
6. niri: radii 4 20 4 20, 3 px ring, hard shadow, gap 16.
7. Off-screen pictures of each state, idle measurement, review.
