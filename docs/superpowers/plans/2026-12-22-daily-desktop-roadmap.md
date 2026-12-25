# Daily desktop roadmap

Steps 1-4 were built on 2026-12-23 and are **uncommitted**; the owner has not used them yet. Pictures were checked
off-screen on the Intel GPU (`scripts/preview-look.sh`); nothing was tried in the real session.

Read first: `../specs/2026-12-22-daily-workflow-design.md`, `../specs/2026-12-22-look-and-motion-design.md`.
Sketch: `~/.local/state/agent-artifacts/p3r-desktop-fresh/2026-12/daily-look-sketch/p3r-details.mp4` (source `m.html`).

| # | Work | Done when | Plan |
|---|---|---|---|
| 1 | Direct: keys, `Esc` back to work, search everything, shut down | Its tests pass and the owner has used it | `2026-12-22-daily-workflow-phase-1.md`, built |
| 2 | HUD strip: date with real moon, HP/SP plates, workspace floors | Replaces `HudBar.qml`; no animation when idle | `2026-12-23-hud-notifications-look.md`, built |
| 3 | Notifications in the strip: ripples, chime, count, history on Super+N; mako only as a fallback | No window is ever covered; Do Not Disturb is silent | same plan, built |
| 4 | Windows, wallpaper and period colours, Dark Hour | niri config valid; water still behind windows | same plan, built |
| 5 | Camp: Root menu done 2026-12-23 (Makoto, water, sunlight, shards; the desktop itself takes the place of the classroom); all eight sub-screens done 2026-12-23 (`camp_art.rs`, `skill.rs`), then filled, sharpened and put over the wallpaper (specs/2026-12-23-camp-fullness-and-sharpness-design.md). System, Config and Shortcuts rebuilt 2026-12-23 after footage frames 7455, 7950 and 7770 (`system.rs`, `config.rs`; words drawn from `letters.rs`). Left: the second face under his hand on Status, the tarot card on Social Link, a Persona figure, reading network data without holding up the opening | Compared with footage side by side | to write; reuse measurements of `p3r-reload-menu` |
| 6 | Half screen, Persona sets, day-change scene | Owner's choice | later |

## Start next time
1. Ask what the owner noticed while using it, and whether commits are allowed.
2. Check `git status`: everything is uncommitted until the owner says otherwise.
3. Then step 5. The SOCIAL LINK screen of the Camp menu still shows networks; moving Wi-Fi to EQUIP comes with it.

## Open
- HUD art is drawn by the shell; none of it comes from the game.
- P3R's phone message scene and the battle command menu were not seen yet.
- Not tried on real hardware yet: sleep with the lock in front, unlocking after a shell crash, two monitors.
- SYSTEM > LOCK goes through logind, which reports success even while the shell is down; `Super+Escape` does warn.
