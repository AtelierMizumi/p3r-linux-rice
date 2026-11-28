# M4 report: SKILL launcher

Date: 2026-11-29. Outcome: Enter on SKILL in the Root overlay opens an application list from the user's `.desktop` files, drawn with the game's own fonts, with a crosshair, selection, truncation and marquee, type-to-filter, launch on Enter (with a visible message when it fails) and recents. Verified in a nested niri with a virtual keyboard. **Not** verified: IME composition (not implemented), a real DRM output, HiDPI.

## What exists
- `p3r-actions` (new): Desktop Entry scanning (`Hidden`, `NoDisplay`, `OnlyShowIn`, `NotShowIn`, `TryExec`, localized `Name`, id shadowing), `Exec` expansion per spec (quotes, field codes, no shell), recents file, `launch` (own session, stdio detached, 300 ms watch, stderr tail on a fast failure, the daemon's own Vulkan driver restriction removed from the child via the `P3R_DRIVER_RESTRICTED` marker).
- `p3r-data`: `CampParamSkill` (+ `AnimType` that keeps unknown names), `Uim` handles `geomFormat 1` (no UV), Skill assets in the pack (118 entries; fonts added).
- `p3r-ui`: `SkillState` (categories, filter, selection, scroll, 90° crosshair turns that stay continuous), `skill_scene`.
- `p3r-render`: `text` (cosmic-text shaping, each grapheme drawn with the first game font that covers it, glyph atlas, grapheme-safe ellipsis, marquee), `forget_ui_texture`, bounded swapchain acquire.
- `p3r-daemon`: Root to Skill to Root screens, launch, banner, recents, frame pacing at 60 per second, stats file (screen, selection, focus), dev tool `examples/keys.rs`.
- Scripts: `audit-skill-screen.py`, `stub-apps.sh`, `preview-skill.sh`, `measure-daemon.sh` (`MEASURE_SCREEN=skill|skill-long`).

## Footage findings (measured, labelled in `data/measured/reference-frames.json`)
- The Skill screen spans footage frames 280 to 500 (reference 380). It shows the party panel at left and the skill list at top right: the owner-approved mockup (categories in the left column) is a desktop adaptation, not the game's layout.
- No selection change occurs in that span, so the crosshair's 90° turn **cannot be measured**; 5 frames (`GunRefNextFrame`, name-based) and a smoothstep are placeholders.
- The long white streaks (51.9° and 141.0°, meeting near x 699, y drifting 177 to 159) are **not** the Gun asset: `UIM_UI_Camp_Skill_Gun_Loop` is a tiny tick quad. No fixed crosshair centre was recorded.
- `UIM_UI_Camp_Skill_Gun_S_In` and `_L_In` are empty in the extract (`skill.gun_in_assets`).
- Only 3 of 7 drawables have a shape source (`data/skill-screen-audit.json`): list rows, category panel, cost header and the selected-row shape have none.

## Measured (nested niri, this machine)
| screen, 30 s | frames | CPU | GPU render engine | NVIDIA files |
|---|---|---|---|---|
| Root | 0 | 0 | 0 | 0 |
| Skill, after the crosshair loop ends (about 3.4 s) | 0 | 0 | 0 | 0 |
| Skill, selected label scrolling (marquee) | about 1 per second | 0.8 % of a core | 8 ms | 0 |

The marquee row is **host-throttled** here (the nested window gets about one frame callback per second). An earlier uncapped run measured 6.2 ms of CPU per frame, so a marquee at 60 fps would cost about 37 % of a core: `draw_ui` rebuilds its pipelines per call (deferred).

## Seen (out/m4-skill-*.png, not committed)
Steady: four categories (All apps selected, red) and eight list rows in the game font Amrys, selected row red, four tiny crosshair ticks. Long: the Vietnamese label cut with an ellipsis, the Japanese label (FOT-Skip) scrolling in the selected row. Absent: Makoto, the party panel, the long streaks, COST, descriptions, any app icon (`skill.icons`).

## Findings
- cosmic-text matches a font only when its weight equals the request; asking for "Amrys" at the default weight silently drew Noto Sans. Fixed by choosing per grapheme from the game fonts with their own weights. The game fonts lack Vietnamese ệ and ✓ on this machine; they are reported as fallback characters.
- Launched programs keep the session's `WAYLAND_DISPLAY` on purpose (they must open on it); the daemon's own `P3R_*` settings and its Vulkan restriction are removed from their environment.
- Keys tapped right after `show` are lost until the compositor sends keyboard enter; the stats publish `focus` and the tests wait for it.
- A host that stops delivering frame callbacks froze the daemon in a blocking swapchain acquire; the wait is now 100 ms and the frame is retried.

## Review fix pass
A fresh reviewer found: the glyph atlas filling up ended the daemon (now cleared and rebuilt once); a banner could stay on screen when its deadline passed during a present; the typed filter was never drawn; `Path=` was ignored; `XDG_CURRENT_DESKTOP` lists were not matched as a set; a launched app's stderr lived in an unlinked temp file and a cut inside a Vietnamese character lost the error text; font fallback was silent; and the nested tools could inject keys into the host session if run outside `scripts/in-nested-niri.sh`. All fixed with tests (the filter, banner-order and several of the launch cases were written together with the code, so no failing run was seen for them). The marquee cost is not profiled: suspects are the whole-desktop backdrop copied and uploaded every frame, the 4 MB atlas copied every frame, and per-call pipeline rebuilds.

## Not done
The spec's M4 items **selection snap and wedge scale pop** (no wedge exists on the Skill screen: `skill.list_shapes`), IME (fcitx5) composition (`skill.ime`), key repeat, icons, COST header, description line, party panel, the game's list shapes, measured colours, the real rotation timing. Deferred minors: ledger-m4.md.
