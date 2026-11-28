# M2: Root screen

Date: 2026-11-28. Outcome: the Root scene is drawn offscreen from the game's own polygon and layout data and lines up with the footage when the two are laid over each other, but **no number confirms the placement, the label sources or the unit scale in general**, so those stay unknown. The opening length is read from footage as a knee, not recorded as a measurement.

## What was built (all tests green, see the ledger)

- `p3r-data`: readers for polygons (`Plg`), animated geometry (`Uim`), sprite atlas (`Spr`) and the layout, cursor and opening-parameter tables; inconsistent counts, indices, UVs or textures are errors. Real-asset tests: `PLG_UI_Camp` has 172 slots, `UIM_UI_Camp_In` 75 frames of 170 vertices, `SPR_UI_Camp` 1328 sprites over 16 textures.
- `p3r-pack`: Root assets in the recipe (`scripts/build-root-recipe.py`; the 16 textures come from `L10N/en`, because the footage is English); the dev pack now holds 111 entries.
- `p3r-render`: `draw_ui`, a flat 2D pass (our own shaders, blend mode as a parameter) that shares the renderer's texture cache under its own key namespace.
- `p3r-ui` (new): `root_scene` draws the white and red wedges of the selected entry at that entry's row, then the labels at their rows (offset from an anchor, row angle, row scale times a polygon unit); entries without a polygon binding are reported, not drawn.
- `p3r-golden`: `render-root` (scene to PNG and per-region scores) and `transition-frames`.

## Layout reading

`data/measured/reference-frames.json` names the Root frames (516 to 588, reference 543 with SKILL selected, ITEM from the frame at 570). It also holds a **visual reading** of the anchors (Root (910, 420), System (1410, 164) on the 1920x1080 canvas), taken by eye from a 160x90 grid on 640x360 frames, good to about 12 canvas pixels; they are candidates, not measurements (`ui.root_anchor`). The owner approved the mockup built from that reading: Makoto's large figure on the left, the nine entries centre-right.

## Review corrections (wedge placement and order)

The independent review found that wedge corners were placed from the anchor alone. Overlays on footage show the wedge belongs to the selected entry's row: with STATS selected (frame 4300) the table triangle placed at anchor plus the STATS row lands on the red wedge under STATS, while the anchor-only placement lands on ITEM. Fixed with a test (`wedges_follow_the_selected_entrys_row`); SKILL, whose row is (0, 0), was unaffected, which is why the first run did not show it. The footage also shows the selected label on top of its wedge, so wedges are drawn first (`wedges_are_drawn_before_the_labels_...`); the data states no draw order (`ui.root_draw_order`).

## Comparison with footage (frames 543 and 525, SKILL selected)

Scene: labels Skill, Item, Equip, Persona, Quest at their rows, wedges of SKILL; unit scales 0.28 to 0.42 in steps of 0.02; colours are placeholders (`ui.root_colours`). Raw numbers: `m2-evidence/r543.json` and `r525.json` (outside the repository).

- Gradient correlation inside each label's box: -0.13 to 0.17, against nulls (the render slid by up to 96 px) of 0.05 to 0.15.
- Boundary-to-edge distance (the M1d chamfer): 0.855 to 0.95 against nulls of 0.91 to 0.97. Almost never above the null: the footage region is edge-dense (water backdrop, outlines, shadows) and the scene draws flat fills.
- Where a score does exceed its null, in both frames: the Persona label at unit scales 0.28 to 0.36 (correlation 0.08 to 0.12 against 0.05 to 0.07), the Equip label at 0.28 and 0.30 (correlation 0.13 to 0.17 against 0.09 to 0.10, chamfer 0.946 to 0.950 against 0.944 to 0.948), and the Skill label and wedges at 0.40 and 0.42. These are weak and point to different scales, so they do not select one.
- The refusal rule (more than 90 % of the footage edges not near anything drawn) never fired on these regions (uncovered fractions 0.00 to 0.29); each region is the bounding box of the item itself. It is exercised by its synthetic test only; the plan's regions taken from layout rows were not built (ledger).
- Overlay (the render drawn at 65 % over the footage, kept outside the repository under `m2-evidence/`): the five labels and the red wedge sit on the footage's labels and wedge within a few pixels at 1280 wide. This is inspection, not a measurement.
- Therefore the unit scale is **not** measured; `ui.plg_unit_scale` stays open. The polygon named `Commu` draws COMMU while the footage shows SOCIAL LINK, and no polygon was identified for STATS, CALENDAR or SYSTEM (`ui.root_label_sources`).
- Blend: the shapes are opaque, so the three blend modes give the same pixels here; `render-root --blend` exists and the report ran `alpha` only.

## Opening timing

`transition-frames` over frames 130 to 200 and 130 to 230 (whole frame): the mean difference to the last frame drops below 90 % of its first value at frame 138 (139 with the longer range: this only says where a 0.9 threshold is crossed, not when the change starts), is down to about 17 % of its start by frame 166 (28 frames after 138), and keeps shrinking slowly because Makoto never stops moving, so the rule "stay under 2 % of the first value for 10 frames" never fires (`settleFrame` is null) and nothing is written to `data/measured/`.

**The video repeats frames irregularly.** Over frames 100 to 231, 34 of 131 consecutive pairs differ by less than 0.3 (0 to 255, at 320x180), in an uneven pattern (for example 139 to 140, 144 to 146, 151, 157, 159, 164, 167, 170, 175). So frame counts read from this footage are counts of video frames of a partly duplicated 60 fps stream, not game frames, and the "60 fps" used elsewhere (M1d's clip-time tie) is approximate (`footage.frame_cadence`).

`DT_CampParamTop` gives: title 10 frames after a wait of 8; menu 24 frames with an interval of 2; white cursor 10 after 20; red cursor 10 after 28. If the interval staggers nine entries by 2 frames each, the menu ends at 24 + 8 x 2 = 40; the red cursor ends at 38. What the interval means, and whether the table counts game or video frames, is unknown (`ui.top_in_menu_interval`), so the table (38 to 40) and the knee (about 28 video frames) are reported side by side, not declared equal.

## Not done

Makoto's 3D figure and the backdrop (the composition is unknown, M1d), the nine labels' sources and colours, sprites and animated geometry (readers exist, nothing draws them), the opening animation itself, wedges for entries other than SKILL against footage (the placement fix rests on the STATS overlay).

## Reproduce

```bash
cargo build --release -p p3r-golden
F=<4d6x1CIgLSc>/frames
OUT=~/.local/state/agent-artifacts/p3r-desktop-fresh/2026-11/m2-evidence   # keep renders and footage-derived images out of the repository
./target/release/p3r-golden render-root --pack ~/.local/share/p3r-desktop/pack-dev --selection skill \
  --unit-scales 0.28,0.30,0.32,0.34,0.36,0.38,0.40,0.42 --footage $F/000543.png --out $OUT/png
./target/release/p3r-golden transition-frames --frames-dir $F --from 130 --to 200 --region 0,0,1280,720
```
