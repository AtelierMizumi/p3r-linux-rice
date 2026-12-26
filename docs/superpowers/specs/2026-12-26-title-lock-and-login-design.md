# Lock, day change and login: the game's own screens

Status: the day-change sketch is approved. The direction of lock and login is proposed; each has a gate in its plan.

## Lock = the title screen, "PRESS ANY BUTTON"
- **Night** is the level `LV_Title_Before`: classroom window, moon, clouds, curtains, Makoto. **Day** is `LV_Title_After`: the same
  room with cherry blossom and nobody in it. Day is `Hud.period(date).key === "day"` (06:00 to 16:59); every other hour is night.
- **Pictures, not live 3D.** Blender renders layers from the owner's extract, once. A lock surface belongs to the process
  that holds the lock, so a 3D fault there would take the password prompt with it; the midnight trick of a separate
  process is not possible.
- **Phases.** `title` shows the prompt. The first printable key opens the field and is its first letter (a space counts). Enter or a
  click on the prompt opens it empty. Escape, or 20 s without a key, empties it and returns to `title`.
- **The lock never waits for a picture.** Layers load asynchronously over `#050a26`. Missing or broken layers leave the plain
  colour, the clock and a working field.
- **PAM's own words win.** A lockout message must not be replaced by "wrong password".
- **Rest.** The prompt pulses and the clouds drift for 10 s after the lock or the last key, then nothing redraws except the
  minute. On battery nothing moves.
- The clock stays on screen (ours; the game has none there).

## Day change = the approved sketch
- `2026-12/day-sketch/index.html` in the artifacts is the reference; its curves are the game's. This replaces the "2.5 s
  ladder" line of `2026-12-22-look-and-motion-design.md`.
- It plays after the **first unlock of a new date**, once, on every screen. The date last shown is kept in
  `$XDG_STATE_HOME/p3r-desktop/day-shown` as `YYYY-MM-DD`.
- It does not play if a window is on a visible workspace ("never over work"), during the Dark Hour (the date is then not marked,
  so the morning unlock still shows it), or if the date went backwards. With no stored date it only stores today.
- A skipped scene over work still marks the date: it never surprises later in the day.
- Any key or click ends it at once. It is a process of its own, like the midnight scene.

## Login = the Load screen
- `2026-12/login-sketch/` is the reference: sessions are the save slots, the chosen slot holds the password.
- **Every installed session stays reachable by keyboard**, Plasma and Mizu included, however many there are. The list scrolls.
- The greeter runs as user `sddm` and cannot read the owner's home: the installer copies what it needs into the theme folder.
- Without the game art the present drawing of the theme remains, and login works.
