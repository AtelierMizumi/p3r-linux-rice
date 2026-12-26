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

## Wipes of the menu
Read off the footage frame by frame, built in `crates/p3r-daemon/src/wipe.rs`; look at them with `cargo run --release --example preview_wipe`.
- **Into a page** (330 ms): blue runs over the old page from the left, one uneven drop opens the new one beside the words.
- **Back** (270 ms): two drops, on Makoto's face and at the top right. He already hangs in place.
- **Opening** (420 ms): foam and falling water over the live desktop. **Closing** (260 ms): drops open the desktop; keyboard and pointer are free from its first frame.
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
