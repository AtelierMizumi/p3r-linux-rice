# Camp menu: wallpaper in the water, fuller screens, clean edges

Status: approved and built on 2026-12-23, not committed. Follows step 5 of the daily desktop roadmap.

## What the owner said (2026-12-23)
1. What shows through the water should be thought of as the wallpaper people have.
2. The screens are somewhat empty, so things meant as background, like the giant titles, stand out too much.
3. Use antialiasing and look at the real size: Linux must not look less sharp than Windows.
Makoto's rendering is liked: keep his look.

## What was measured
- Share of 40x40 px tiles (1280x720) holding only a smooth gradient, game / ours: Skill 9/35, Item 6/35, Equip 24/30, Persona 3/35,
  Status 9/36, Quest 19/52, Social Link 12/36, Calendar 13/41 %. Video noise lowers the game's number a little.
- The desktop is in the water already, but changes its brightness by only -3 % to +22 %. The game's classroom is far stronger and has ink lines.
  A sketch with two of the owner's wallpapers filled the water without hiding the lists.
- The snapshot is the whole screen, windows and bar included.
- Both screens are 1920x1080 at scale 1.0: no upscaling blur. Faults seen at 400 %: thin lines inside Makoto's shirt break into dots, black
  ribbons and hair step. He is drawn with 4x MSAA, which smooths outer edges only; his textures have no mipmaps and the desktop bands use a hard
  `lum < threshold`.
- A buffer scale of whole numbers only is supported. A screen at 1.25 or 1.5 would be blurred by the compositor.

## Goals
- G1 The water shows the wallpaper as flat tones with ink lines, for any picture, dark or bright, without hurting reading.
- G2 Empty share of each screen at most 8 points above the game's. What fills it carries information.
- G3 No broken or stepped line at 100 % on a 1080p screen, still or moving; exact pixels at fractional scales.
- G4 Hidden or at rest: still no frames. Moving: at most 4 ms GPU per frame on the Intel GPU at 1080p, at most +60 MB in total.

Not goals: a Persona figure, new poses, the System and Config screens, colour changes on Makoto.

## Approaches
Backdrop
- A (chosen) The P3R shell hands its wallpaper to the daemon; without it, the snapshot is used as now. Clean, small, falls back in other sessions.
- B Always the snapshot. Nothing to build, but text of open windows shimmers behind the lists.
- C Read the picture file only. Fails for the drawn wallpaper of the P3R session.

Edges of Makoto
- A (chosen) Draw him at twice the size and average down, with mipmaps. Fixes lines inside the shape too.
- B 8x MSAA. Cheaper, outer edges only: the dotted lines stay.
- C FXAA or SMAA. Cheapest, but it softens text and thin ink, the very complaint about Linux.
If A at 2x breaks G4, use 1.5x. Never C.

## Design
**Wallpaper.** The shell writes `$XDG_RUNTIME_DIR/p3r-wallpaper-<output>.png` (temporary name, then rename) when the wallpaper, day or period
changes. The daemon reads the file of the output it opens on. Missing, unreadable or of another shape: snapshot. Brightness is stretched from the
4th to the 96th percentile (at least 0.12 wide, so grain in a plain picture stays plain) and centred on its mean, so every picture gives water of the same brightness. Four tones with a soft step of one pixel, ink lines darken by at most 38 %. Behind
lists the picture is at 80 % and only darkens, so light text over it reads at least as well as over plain water. The Dark Hour tint applies on top.

**Fuller screens.** Sunlight and glass shards on every sub-screen, shards never over reading text. Then per screen:
- Skill: up to nine lists as the game has party rows (Recent, All, Games, Internet, Media, Office, Development, System, Tools); empty ones left out,
  and the application's own icon in the plate instead of a letter.
- Item: also Downloads, Pictures, Screenshots, Documents, newest first.
- Status: also Swap, Network, GPU.
- Quest: finished tasks stay as dim rows; details of the selected one below, where the game has "Last Sighted".
- Persona: a map of the selected window's workspace beside Makoto, and its application icon.
- Calendar: under the yellow field two cards like the game's jobs: the next two notes, or the next moon phases.
- Social Link: paired Bluetooth devices join the links.
- Titles stay in the game's grey, but rows cover them as in the game; nothing else is laid on them.

**Edges.** Makoto drawn at 1.5x with 2 samples and averaged in linear light, in 8-bit sRGB instead of 16-bit float. Measured: error against a 4x larger
picture falls from 0.030 to 0.018 (2x: 0.012, but 4.8 ms a frame against 2.9 ms on the Intel GPU, over G4). Mipmaps were tried and dropped: no gain, and colours of neighbouring cloth bled into the black ribbon. Upright text and straight edges sit on whole pixels. Fractional scale through `wp_fractional_scale_v1` and
`wp_viewporter`, so the buffer has exactly the screen's pixels.

## How it is judged
Pictures at 100 % and 400 % from the running daemon, beside the game, with four wallpapers: dark, bright, busy, plain. Both screens. The measuring
script for G2 joins the repo. GPU time comes from timestamps, not from the load of a busy machine.

## Result (2026-12-23, live run, nearly empty test session: three clips, one window)
- Empty share, before / now / game: Skill 35/14/9, Item 35/27/6, Equip 30/31/24, Persona 35/12/3, Status 36/21/9, Quest 52/26/19,
  Social Link 36/20/12, Calendar 41/22/13 %. G2 (game + 8) is met by Skill, Equip, Quest and Social Link; Item, Persona, Status and Calendar miss it.
- Intel GPU, `bench_hero`: water 0.6 ms and Makoto 2.5 to 2.9 ms a frame. The whole client from fdinfo: about 8 ms, with the GPU at a lower
  clock. G4's 4 ms is therefore met by the two passes, not proven for the whole frame.
- Memory 237 MB. At rest and hidden: 0 frames.
- Exact pixels at scale 1.25 are covered by `nested_m6_surface`; no picture was judged by eye at that scale.
