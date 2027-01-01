# Look and motion of the daily desktop

Status: **accepted** 2026-12-23. Companion of `2026-12-22-daily-workflow-design.md`.
Sources: game footage `4d6x1CIgLSc` (Camp, Calendar) and a public walkthrough (day change, HUD, dialogue box).

## What the game does
| Observation | Rule here |
|---|---|
| Frames tilt and are cropped; lists stay upright | Tilt frames, never reading text |
| Depth is flat planes with an offset, a hard one-colour shadow and a thin rim; almost no blur | No soft shadows, no glass blur |
| The day change slides about 0.5 s, stops, then rings spread from the new date | Water answers: **a ripple marks the moment something lands** |
| Every day carries its moon | The moon is always the real phase |
| Persona 5 calls with torn edges and shaking; P3R calls with water | No torn paper, no shaking except danger |

## Depth recipe, bottom to top
1. Hard shadow, dark navy, offset down-right (HUD 4 px); behind a window it is a bright blue plane up and to the right, 10 px, as on the game's message box.
2. Colour plane, showing 6 to 10 px on one side.
3. Rim plane, 2 px, pale cyan.
4. Body, black or navy. Large areas may carry one halftone corner, never two.
5. White plane: only the selected or newly arrived thing.

## Parts
- **Notification.** 0 ms avatar card drops in; 50 and 100 ms the rim and body planes follow; 100 and 240 ms two ripples with two chime notes; text appears by 670 ms; after 3 s it folds into a red count. It lives inside the HUD strip and covers no window. Critical ones stay until read.
- **CPU, RAM, battery.** HP and SP plates: number first, bar second. On a sudden fall a white trail follows the bar, as after a hit. Above 90 % the plate turns red and trembles once, for 150 ms. Battery is yellow, red under 20 %.
- **Calendar.** Opens as a circle from the date that was clicked. Month number cropped by the top edge; moon behind each day; pink triangle on the chosen day; full moon in gold.
- **Day change.** The game's own ladder of dates, 4.7 s, see `2026-12-26-title-lock-and-login-design.md`. Only at the first unlock of a new day, never over work or a full-screen program.
- **Sound.** Own synthesised water notes; silent in Do Not Disturb and Dark Hour.

## Windows
- Corner radii **4, 20, 4, 20** (clockwise from top left): two sharp, two round, which reads as a slant though niri cannot cut a window diagonally.
- Focused: 2 px ring from cyan to blue and the blue plane. Others: muted blue ring, dark plane. Gap 16 px.
- A window opens behind a slanted blue edge (260 ms) and is wiped away on closing (160 ms).
- The terminal's ground is the message box: violet blue to navy (`scripts/build-terminal-panel.py`). Selection and the active tab are black on white.
- The diagonal corner tint and inner highlight in the sketch are **not possible** in niri for foreign windows; only our own surfaces and the terminal background can have them.

## Water behind the menu
The picture behind the menu goes through the game's own rule, `MM_UI_P_Monochrome` with the values of its instance (shader and values are in the extract): the red channel alone, three flat tones that change at 0.14 and 0.36 of linear red, and a thin line where a point is darker than its neighbours. Colours are measured, not computed: footage `4d6x1CIgLSc` shows the classroom before (frame 136) and under the menu (200 to 560), and `backdrop_water.frag` holds the middle tone for every twelfth of the height and what the other two differ by. The test `a_picture_with_all_tones_gets_the_colours_of_the_game` keeps them.
- The picture sways up and down only; the footage shows no sideways movement. How far (some 8 of 720 lines), how fast and in what waves is our approximation: within one visit the footage moves 1 to 4 lines, between two visits up to some 20. The footage also stretches the picture by 8% downwards; ours does not.
- The faint light bands near the surface use the game's texture `T_UI_Camp_Caustics_00`, but their mix, speed and strength are ours. The game lays `MM_UI_Camp_Wave` there; that is not rebuilt.
- Ours, because a desktop is not a lit room: a picture that is nearly all dark or all bright is stretched over the three tones first, small text is smoothed, and behind lists the picture only darkens.

## Glass of the menu
Pieces, places and colours are the game's (`DT_CampHologramTable`, `MB_UI_P_Hologram`), but not the layering. The game lays one sheet over everything: on footage `4d6x1CIgLSc`, frame 1027, a pink piece runs from his hair over his grey shadow. The owner asked on 2026-12-28 for glass that never runs from one layer into the next, so every piece belongs to one layer and is cut where that ends (`ShardRow::owned`, `ShardOn`):
- **Hair and clothes**, through which the water shows: drawn inside the figure (`chara_toon.frag`).
- **Planes and title** behind him: drawn on them, under his shadow and under him.
- **Bare water**: drawn before anything else.
- **Skin, shirt, ribbon and shadow** carry none. Light on white cannot be seen anyway.

A piece goes to the layer that shows most of it while the figure rests. When a pose or a page changes, the table must be fitted again.

## Wipes of the menu
The shapes are the game's own, fitted to footage `4d6x1CIgLSc` on 2026-12-28. Built in `crates/p3r-daemon/src/wipe.rs`; look at them with `cargo run --release --example preview_wipe -- OLD.png NEW.png DIR`. Frames are 60 a second.
- **Opening** (34 frames): sprites 140 to 149 of `SPR_UI_Camp`, each stretched over the screen, at frames 0, 0.5, 1, 4, 5, 6, 10, 14, 20 and 25. The menu shows inside the polygons `In_Mask_00` to `In_Mask_04` under the first five (they agree with 99% of the footage's pixels), then everywhere. The second sprite is never seen in the footage and the start of the last one is read from faint traces.
- **The words** come out of the water from SYSTEM up to SKILL, 2 frames apart, and are whole at frame 35; the cursor comes at frame 28. Words that are not chosen have the game's three tones, which change with the choice (`ROOT_TONES`).
- **Into a page** (24 frames): `Wipe_In_Mask_A` and `Wipe_In_Mask_B` grow about (623, 420), turned by 0.755 x (scale - 1) radians. A holds the old picture 1.4 times larger, multiplied with (0, 110, 255); B opens the new page. Skill, Item and Equip use the same place.
- **Back** (16 frames): two plain circles about (437, 1004) and (1396, 92). He already hangs in place.
- **Closing** (16 frames) is in no footage. It uses the circles of the way back; keyboard and pointer are free from its first frame.
- The clock of a wipe starts when its first picture is on the screen.
- **Makoto comes in from the top** (from frame 16): the white and the MAIN title come down with him, never from the side (`TopInDist` is one screen height). The lower edge of the white keeps behind his hair and opens the bottom left corner last, like a fan. The date box stands still. Look at it with `P3R_PREVIEW_ONLY=m8-open cargo run --release --example preview_offscreen -p p3r-daemon -- OUT_DIR`.
- Tabs and rows do not wipe. Reduced motion has no wipes. Power actions and the overview close the menu at once.

## Colour
One set of roles (`deep`, `strip`, `main`, `mid`, `hi`, `rim`, `shadow`, `danger`), each period of the day a set of values:
| Period | Main | Feel |
|---|---|---|
| Morning, daytime | bright cyan and white | surface of the water |
| Evening | cobalt | default |
| Late night | deep navy, less contrast | calm |
| Dark Hour, 00:00 to 01:00 | green | game's Dark Hour |

Red stays for selection and danger, yellow for the moon and battery, pink for shards and the calendar cursor. The change spreads as a circle from the date. Program themes (kitty, GTK, Qt) stay on one dark navy set: they do not switch four times a day.

## Background
White slab with the day number, water, the real moon with flat seas and one halftone corner, a few shards. The water moves only when the workspace is empty and the machine is on power or music plays; behind windows it stands still, so idle stays at zero frames.

## Limits
- The game's fonts lack Vietnamese letters: Be Vietnam Pro for sentences, the game's fonts for English titles and digits.
- Contrast of small text at least 4.5:1. With reduced motion, planes appear at once and one ripple fades.
