# Repair the glass on the Camp pages and Makoto's ribbon

Status: done 2026-12-27. Steps 1 to 4 and 6 built and checked; step 5 needed no change (stroke median 4 px of 1280x720 in both).

## Cause (proven)
`ui.frag` draws a flat silhouette wherever `u >= 2` (`FLAT_U`, for Makoto's grey shadow, since `4331630`). Since `eaf57fe`
(27 Dec, 02:06) the glass shards use `u` far outside 0..1: a mask at scale 0.4 reaches about 4. There the shader ignores the
mask and fills the area with the glass colour. Separating the two modes in a trial build removed the areas on every page.

The ribbon and cord poses follow the game's clips and match the footage; no physics is missing.

## Steps
1. **Glass.** Regression test first, in `crates/p3r-render/tests/ui_pass.rs`: a masked quad whose `u` runs to 5 stays empty
   outside the mask, and a `FLAT_U` quad still draws a flat shape, also where the shadow offset takes `u` just below it.
   See it fail. Then move `FLAT_U` to 64 with the shader threshold at 32; rebuild with `scripts/build-ui-shaders.sh`.
2. **Texture ids.** `SHARD_MASK_ID + 2` equals `SHEET_ID` (106). No difference was seen on Equip; give the masks four ids of
   their own, with a test that all fixed ids differ.
3. **Preview order.** Compare where the daemon and `preview_offscreen` insert the glass; the preview draws it over Makoto, so
   it shows him tinted when the daemon does not. Make the preview use the daemon's order.
4. **Equip shadow.** The game throws the grey shadow of head and ribbon on the navy board too (footage frames 9000, 9060);
   ours only on white (`board` is a `Shape`, stencil 0). Make it a plate, and check no other page changes.
5. **Ribbon weight on Skill.** Compare stroke width with the footage at matching poses after step 1. Change the line only if
   the model's own `OlOp` data says so.
6. **Check.** All Rust and shell tests; all pages beside the footage at 1080p and scale 1.25; then the owner installs.
