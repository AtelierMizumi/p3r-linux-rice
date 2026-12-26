# Midnight: the desktop falls into the Dark Hour

The owner approved the 12 s sketch on 2026-12-26. This is how it runs on the real desktop.

- **What.** The desktop goes black, the game's clocks fly in at 11:59:56, flip to 00:00:00, turn green, the Roman dial
  passes the viewer and rings open onto the green desktop.
- **When.** The flip falls on the real 00:00:00, so the scene starts 6.1 s earlier. It plays only if the Dark Hour is on,
  the screen is unlocked, the camp menu is closed and no screen shows a window. Otherwise only the colours change. A
  machine that wakes after the start gets the colours, never a late scene. A click, a new window or a lock ends it at once.
- **How.** A Quickshell process of its own (`MidnightScene.qml`), started 12 s before the flip and gone afterwards: a
  fault there cannot take the bar or the lock screen down, and no memory stays in use. The geometry has one bone per
  vertex, so the bone matrices of every frame are one float texture and the graphics card does all the work.
  A video would be simpler but is blurred by compression and tied to one size.
- **Data.** `scripts/build-midnight.py` makes `clock.json` and `clock.bin` from the owner's extract into
  `~/.local/share/p3r-desktop/midnight`. They are game data: never committed. Without them only the colours change.
- **Wallpaper.** The owner's picture is graded green in the Dark Hour by `night.frag`, and the rings bend it. The drawn
  sea already has a green palette. The HUD strip is not graded.
- **Trying it.** `p3r-niri-session --midnight` plays it at any time and then returns to the real hour.

From the game: model, animation, camera angle, green (fitted to footage). Ours: the fade to black, the rings that open
the desktop, the wallpaper grade.
