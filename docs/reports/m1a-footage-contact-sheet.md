# M1a: reference frames and a footage warning

Date: 2026-11-28. Recorded in `data/measured/reference-frames.json` (identification only, no value measured).

## Which footage is real game footage

`$P3R_EXTRACT_DIR/ground-truth/` holds two frame sequences. Only one is the game.

- `4d6x1CIgLSc` (10034 frames, 1280×720): the real game. Shows the Camp menu, the Item list, Skill, Equip, Persona, Stats, Quest, Social Link, Calendar and System screens.
- `p3r-ui` (876 frames, 1920×1080): **not game footage.** Its frames show an OBS window, a Godot icon, an "In-Game HUD UI" label and "There is nothing to do" text, so it is a recording of a rebuild. `ASSET-GUIDE.md` lists it as a "pause-menu video"; do not use it as ground truth for any comparison.

## How the frames were found

Sheets are written to `$XDG_STATE_HOME/agent-artifacts/p3r-desktop-fresh/2026-11/sheets/` (kept out of the repo). Each sheet has 6 columns; tile *i* of sheet *k* (both counted from 0) is source frame `start + (k * tiles_per_sheet + i) * step`. For example `gt-01.png` is sheet 0 of the coarse run, covering frames 0 to 2900.

```bash
# real game footage, coarse: every 100th frame, 6x5 tiles per sheet
ffmpeg -framerate 1 -start_number 0 -i <4d6x1CIgLSc>/frames/%06d.png \
  -vf "select='not(mod(n,100))',scale=320:180,tile=6x5" -fps_mode vfr gt-%02d.png
# fine run for the Item screen: every 10th frame from 560, one 6x6 sheet (36 tiles = frames 560 to 910)
ffmpeg -framerate 1 -start_number 560 -i <4d6x1CIgLSc>/frames/%06d.png \
  -vf "select='not(mod(n,10))',scale=320:180,tile=6x6" -frames:v 1 item-fine.png
# the rebuild recording, used only to establish that it is not game footage: every 8th frame
ffmpeg -framerate 1 -start_number 0 -i <p3r-ui>/frames/%06d.png \
  -vf "select='not(mod(n,8))',scale=320:180,tile=6x5" -fps_mode vfr ui-%02d.png
```

Findings:

- Item screen: transition in around frame 600; the list is visible from about 610 to 790; transition out at about 800.
- Within it the Consumable Items tab shows from about 610 to 658 and becomes Order Obtained at 659 (list-region SSIM 0.667 across 658 to 659).
- **There is no steady frame range.** Makoto animates continuously, so full-frame SSIM between frames in the range falls from 0.94 (5 frames apart) to about 0.81 (40 frames apart). An earlier version of this note called frames 620 to 660 identical; that was wrong.
- Skill screen: the list shows at the coarse samples 300, 400 and 500; 250 and 550 are the root menu, so the bounds are good to about 50 frames.
- The Item list covers most of the right half; Makoto is the dark navy figure behind it, the multiply look the owner described.

## Consequence for M1b and M1c

Use **frame 640** of `4d6x1CIgLSc` (1280×720) as the single Item reference. M1b must reproduce Makoto's pose at that frame; the pose of other frames will not match. The comparison harness refuses images of different size, so the render must also be 1280×720.
