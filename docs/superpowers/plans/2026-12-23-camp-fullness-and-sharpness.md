# Camp Fullness and Sharpness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** The wallpaper stands in the water, no sub-screen looks empty, and every edge is clean at the size it is really shown.

**Architecture:** Sharpness first, because later pictures are judged with it. Then the wallpaper, then content per screen. The shell provides a
picture file; the daemon and renderer do the rest.

**Tech Stack:** Rust, ash (Vulkan), GLSL, Quickshell QML, Wayland protocols.

**Spec:** `docs/superpowers/specs/2026-12-23-camp-fullness-and-sharpness-design.md`

## Global Constraints
- Test runs only on the Intel GPU, off-screen (`scripts/off-screen.sh`). Never the real session.
- No commit or push unless the owner says so; the commit step of each task waits for that.
- Moving: at most 4 ms GPU per frame at 1080p, at most +60 MB. Hidden or at rest: 0 frames.
- No FXAA or SMAA. Makoto's colours and poses unchanged. No game assets in the repo.

## Review Focus
- A wallpaper of one colour: percentiles coincide; the water must stay plain, not noisy (Task 3).
- A half-written or damaged wallpaper file: fall back to the snapshot, never fail to open (Task 4).
- Two screens with different wallpapers: each shows its own (Task 4).
- An application without a usable icon: keep the letter plate (Task 5).
- 20 lists' worth of files or tasks: rows scroll and never cover the guide (Task 6).

### Task 1: Makoto without broken lines
**Files:** Modify `crates/p3r-render/src/{hero_pass,vk_util}.rs`, `shaders/chara_blit.frag`. Test `crates/p3r-render/tests/hero_edges.rs`.
**Interfaces:** Produces `HeroPass::set_supersample(f32)` (1.0, 1.5 or 2.0; default 2.0) and `upload_texture_2d_mips(r, tex, srgb)`.
- [x] Test `thin_lines_keep_their_ink`: draw a 0.5 px dark line at 30 degrees; the darkness summed per row varies by less than 15 %.
- [x] Test `average_is_in_linear_light`: a black and white checker of half pixels averages to sRGB 188 +/- 3.
- [x] Run `cargo test --release -p p3r-render --test hero_edges`: both FAIL.
- [x] Implement; both PASS. Measure GPU time with timestamps at 2.0; above the limit, set the default to 1.5 and write the numbers in the spec.
- [x] Look at Equip, Status and Skill at 400 % beside today's pictures.

### Task 2: Exact pixels
**Files:** Modify `crates/p3r-daemon/src/surface.rs`, `crates/p3r-ui/src/art.rs`, `crates/p3r-daemon/src/screens.rs`. Test `tests/nested_m6_surface.rs`.
**Interfaces:** Produces `surface::buffer_size(logical: (u32, u32), scale_120: u32) -> (u32, u32)` and `screens::snap(px: f32) -> f32`.
- [x] Test `buffer_size`: ((1536, 864), 150) gives (1920, 1080); ((1920, 1080), 120) gives (1920, 1080).
- [x] Test `upright_edges_sit_on_whole_pixels`: rows, scrollbars and guide rule at 1080p, 1440p and 2160p have whole y edges.
- [x] Nested test `fractional_scale_gets_an_exact_buffer` at niri scale 1.25.
- [x] Implement with `wp_fractional_scale_v1` and `wp_viewporter`; without them, today's whole-number path. All PASS.

### Task 3: A picture in the water
**Files:** Modify `shaders/{backdrop_mono,backdrop_water}.frag`, `crates/p3r-render/src/backdrop_pass.rs`. Test `tests/backdrop_picture.rs`.
**Interfaces:** Produces `tone_range(&Texture) -> (f32, f32)` (4th and 96th percentile of luminance, at least 0.05 apart) and `BackdropParams.calm: f32`.
- [x] Test `dark_and_bright_pictures_fill_the_same_range`: a gradient times 0.2 and one lifted by 0.7 give water within 3 % of each other.
- [x] Test `one_colour_stays_plain`: difference in one row below 2/255.
- [x] Test `lists_stay_readable`: list cyan against the water at `calm` 0.6 has contrast of at least 4.5 for a black, a white and a checkered picture.
- [x] Implement; PASS; look at four wallpapers.

### Task 4: The wallpaper, not the windows
**Files:** Create `crates/p3r-daemon/src/wallpaper.rs`; modify `app.rs`, `shell/p3r-shell/WallpaperLayer.qml`. Tests in the module and `shell/tests`.
**Interfaces:** Produces `wallpaper::load(dir: &Path, output: &str, size: (u32, u32)) -> Option<Texture>`.
- [x] Tests: right file per output; missing, cut-off and differently shaped file give `None`; a picture of another size but the same shape is scaled.
- [x] Shell test: the file appears by rename and is renewed when day, period or picture changes, not on every frame.
- [x] Implement with `grabToImage`; PASS; live run with a window open shows no window in the water.

### Task 5: Skill, full
**Files:** Modify `crates/p3r-ui/src/skill.rs`; create `crates/p3r-actions/src/icons.rs`, `crates/p3r-daemon/src/icon_sheet.rs`.
**Interfaces:** `categories_from` returns only lists with something in them, plus Recent; `icons::find(name: &str, px: u32) -> Option<PathBuf>`.
- [x] Tests: nine lists in the spec's order; an application in two categories is in both; empty lists absent; unknown icon gives `None` and the letter stays.
- [x] Implement, PNG and SVG (`resvg`), loaded for visible rows only and off the drawing thread. PASS.

### Task 6: The other screens, full
**Files:** Modify `crates/p3r-ui/src/camp_art.rs`, `crates/p3r-actions/src/camp.rs`, `crates/p3r-daemon/src/screens.rs`. Create `scripts/measure-emptiness.py`.
**Interfaces:** Consumes `icons::find`. Produces the extra rows, cards and map listed in the spec; `camp_light` shards for `Screen::Camp(_)` and Skill.
- [x] Tests per screen in `crates/p3r-ui/tests/camp.rs`: the listed content is present, stays inside its area with 0, 1 and 20 entries, no shard touches a text box.
- [x] Implement screen by screen, looking at each beside its game frame. PASS.
- [x] `measure-emptiness.py`: every screen at most 8 points above the game's number in the spec.

### Task 7: Judge the whole
- [x] All test suites, nested tests and script checks.
- [x] Live run on 1080p and at scale 1.25: pictures at 100 % and 400 %, GPU time, memory, 0 frames at rest and hidden.
- [x] Send the owner before, after and game side by side.
