# Daily workflow: menu structure

Status: **accepted** 2026-12-23. Phase 1 is implemented. Structure only; the look of each screen is designed after this.

## Why
The owner wants a menu that is comfortable every day before it is made to look more like the game. Read from the code on 2026-12-22:

| Problem | Where |
|---|---|
| `Super+D` and `Super+Space` do the same thing, and no key uses the deep links the daemon already has | `session/p3r-niri.kdl` |
| Search only looks inside the open tab, and the first tab is "Recent": an app never started before is not found | `SkillState::visible` |
| Letters move the cursor on Root (`j`, `k`, `h`, `l`), so typing a name does nothing useful | `ergonomic_non_skill_intent` |
| `Esc` after a direct open lands on Root, a screen the user never asked for | `return_to_root` |
| Network is reachable in three places; sound and brightness in two | `SYSTEM_ENTRIES`, `EQUIP`, `CONFIG`, `SOCIAL LINK` |
| There is no way to shut the computer down | `PowerAction` |
| Notifications disappear after five seconds with no history | `p3r-mako.conf` |
| Menu keys differ from the owner's Mizu session, and `Super+Shift+L` locks here but moves a window there | both niri configs |

## Principle: three depths
1. **Glance** (HUD): date, moon, workspace, battery. No key.
2. **Direct** (one key): the thing used many times a day opens at once; the same key or `Esc` returns to work.
3. **Camp** (Root): the place to look around, and where typing anything searches everything.

A daily job costs one key plus typing. Root is never a toll gate.

## Keys (same as Mizu wherever Mizu has one)
| Key | Opens | Phase |
|---|---|---|
| `Super+D` | SKILL: search | 1 |
| `Super+Space` | Camp Root, from anywhere; again closes | 1 |
| `Super+S` | EQUIP: sound, Bluetooth, brightness | 1 |
| `Super+Shift+V` | ITEM: clipboard | 1 |
| `Super+Alt+S` | CONFIG | 1 |
| `Super+Escape` | Lock | 1 |
| `Super+N` | SOCIAL LINK: notifications | 2 |
| `Super+P` | Screen mode | 2 |

## Nine entries, one owner per job
The names and order stay the game's: position is muscle memory, so nothing is ever reordered by use.

| Entry | Owns | Changes |
|---|---|---|
| SKILL | Starting and finding anything | Phase 1: windows and desktop pages join the search |
| ITEM | Clipboard, recent files | Later: screenshots |
| EQUIP | What the machine is wearing: sound, Bluetooth, brightness, **Wi-Fi**, screen mode | Phase 2: Wi-Fi moves in |
| PERSONA | Windows and workspaces | Phase 3: Persona sets |
| STATS | Health of the machine, power profile | none |
| QUEST | To-do, updates, services | none |
| SOCIAL LINK | **People and apps talking to you**: notification history by app | Phase 2: replaces Wi-Fi |
| CALENDAR | Date, moon, notes | Opened by clicking the date |
| SYSTEM | Config, lock, sleep, log out, restart, **shut down** | Phase 1: network leaves, shut down joins |

## Ideas that earn their place
- **Persona sets (phase 3).** Switching Persona changes what you can do; here it opens a saved group of apps on its workspace: *Study*, *Code*, *Game*. The strongest link between the theme and daily work.
- **Dark Hour (phase 3).** From 00:00 to 01:00 the HUD turns green and notifications go quiet: a real reminder to sleep, off with one switch.
- **Ally call-outs (phase 2).** New notifications slide in as the diagonal corner call-out from battle, then wait in SOCIAL LINK.
- **Half screen (phase 2).** A direct open covers only its side of the screen, so changing the volume does not hide the work.

Rejected: an order that changes with use (breaks muscle memory); a radial command wheel (slower than typing with a keyboard); a permanent dock (SKILL already does it).

## Phases
Each phase has its own plan and is usable alone.
1. **Direct**: keys, `Esc`, search, shut down. Plan: `../plans/2026-12-22-daily-workflow-phase-1.md`.
2. **Calm**: notifications, Wi-Fi in EQUIP, half screen, screen mode.
3. **Character**: Persona sets, Dark Hour.

## Approaches considered
- **Keep the nine entries, add direct depth (chosen).** Keeps the game's menu whole; most pieces exist.
- Replace Root by one search box. Fastest, but throws away the screen the rice is known for.
- Control center plus launcher as in Mizu. Familiar, but no longer P3R.

## Not changed
`P3rGame` profile, zero frames when idle, Intel GPU only, Plasma and Mizu sessions.
