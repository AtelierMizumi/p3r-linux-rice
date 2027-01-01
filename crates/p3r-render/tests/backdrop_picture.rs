//! Any wallpaper must work under the water: dark, bright, plain or busy.
use p3r_data::Texture;
use p3r_render::{tone_range, BackdropParams, BackdropPass, BackdropTextures, Blend, Policy, RenderError, Renderer, StencilMode, UiItem, UiVertex};
use std::sync::Arc;

const W: u32 = 480;
const H: u32 = 270;

fn picture(f: impl Fn(u32, u32) -> f32) -> Texture {
    let px = |i: u32| { let v = (f(i % W, i / W).clamp(0.0, 1.0) * 255.0).round() as u8; [v, v, v, 255] };
    Texture { width: W, height: H, srgb: false, rgba8: (0..W * H).flat_map(px).collect() }
}

fn water(pic: &Texture, strength: f32) -> Option<Vec<[f32; 3]>> {
    water_at(pic, strength, 1.0)
}

fn water_at(pic: &Texture, strength: f32, surface: f32) -> Option<Vec<[f32; 3]>> {
    water_with_wave(pic, strength, surface, 128)
}

/// Water whose wave textures hold one value everywhere, so the whole picture is moved by the same distance.
fn water_with_wave(pic: &Texture, strength: f32, surface: f32, wave: u8) -> Option<Vec<[f32; 3]>> {
    let r = match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => r,
        Err(e @ (RenderError::NoLoader(_) | RenderError::Select(_))) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    // Still water: flat waves, no light.
    let grey = Texture { width: 1, height: 1, srgb: false, rgba8: vec![wave, wave, wave, 255] };
    let none = Texture { width: 1, height: 1, srgb: false, rgba8: vec![0; 4] };
    let mut pass = BackdropPass::new(&r, BackdropTextures { wave_warp_0: &grey, wave_warp_1: &grey, caustics: &none, water_light: &none }).unwrap();
    let id = pass.render(Some(1), pic, (W, H), 0.0, &BackdropParams { picture: strength, light: 0.0, surface, ..Default::default() }).unwrap();
    let v = |x: f32, y: f32| UiVertex { pos: [x * W as f32, y * H as f32], uv: [x, y], rgba: [255; 4] };
    let item = UiItem {
        vertices: vec![v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: Arc::new(Texture { width: W, height: H, srgb: false, rgba8: vec![] }),
        texture_id: Some(id),
        blend: Blend::Alpha,
        stencil: StencilMode::None,
    };
    let img = r.draw_ui(W, H, [0.0; 4], &[item]).unwrap();
    Some(img.rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect())
}

fn mean(a: &[[f32; 3]]) -> f32 {
    a.iter().map(|p| p[2]).sum::<f32>() / a.len() as f32
}

/// Diagonal bars of `low` and `high` brightness.
fn bars(low: f32, high: f32) -> Texture {
    picture(|x, y| if (x + y) / 40 % 2 == 0 { low } else { high })
}

#[test]
fn dark_and_bright_pictures_show_equally_strong() {
    let (Some(a), Some(b)) = (water(&bars(0.02, 0.14), 1.0), water(&bars(0.80, 0.98), 1.0)) else { return };
    let far = a.iter().zip(&b).map(|(a, b)| (a[2] - b[2]).abs()).fold(0.0, f32::max);
    assert!(far < 0.03, "{far}");
    let spread = a.iter().zip(water(&picture(|_, _| 0.5), 1.0).unwrap()).map(|(a, p)| (a[1] - p[1]).abs()).fold(0.0, f32::max);
    assert!(spread > 0.1, "the picture must be seen: {spread}");
}

/// Footage 4d6x1CIgLSc: the classroom before the menu opens (frame 136) against the water over it (frames 200 to 560),
/// where neither light nor words lie. The game knows three tones; it changes them at 0.14 and 0.36 of linear red.
#[test]
fn a_picture_with_all_tones_gets_the_colours_of_the_game() {
    // Three broad stripes, each value just beside a threshold (stored 0.41 and 0.64), and black and white in the picture.
    let level = [0.30, 0.36, 0.46, 0.60, 0.70, 0.95];
    let Some(a) = water(&picture(|x, _| level[(x / 80) as usize]), 1.0) else { return };
    // Height of 720, then the dark, the middle and the bright tone.
    for (y, tones) in [
        (228, [[23, 114, 204], [25, 119, 227], [50, 140, 230]]),
        (324, [[15, 87, 186], [18, 89, 204], [37, 108, 208]]),
        (492, [[7, 54, 178], [9, 58, 197], [19, 67, 197]]),
        (540, [[5, 46, 176], [7, 48, 192], [15, 57, 194]]),
    ] {
        for (stripe, _) in level.iter().enumerate() {
            let got = a[(y * H / 720 * W) as usize + stripe * 80 + 40];
            let want = tones[stripe / 2];
            assert!((0..3).all(|c| (got[c] * 255.0 - want[c] as f32).abs() < 7.0), "y {y} stripe {stripe}: {:?}, not {want:?}", got.map(|v| (v * 255.0).round()));
        }
    }
}

#[test]
fn a_picture_of_one_colour_leaves_the_water_plain() {
    for level in [0.0, 0.5, 1.0] {
        // With the grain of a photograph.
        let Some(a) = water(&picture(|x, y| level + ((x * 7 + y * 13) % 5) as f32 / 255.0), 1.0) else { return };
        for row in a.chunks_exact(W as usize) {
            let (lo, hi) = row.iter().fold((1f32, 0f32), |(l, h), p| (l.min(p[2]), h.max(p[2])));
            assert!(hi - lo <= 2.5 / 255.0, "level {level}: {lo} to {hi}");
        }
    }
}

#[test]
fn behind_lists_the_picture_never_makes_text_harder_to_read() {
    let Some(plain) = water(&bars(0.0, 1.0), 0.0) else { return };
    for pic in [bars(0.0, 1.0), picture(|_, _| 1.0), picture(|x, y| ((x / 6 + y / 6) % 2) as f32)] {
        let a = water(&pic, 0.8).unwrap();
        // Text is light, so water that is not lighter than plain water never lowers its contrast.
        assert!(a.iter().zip(&plain).all(|(a, p)| (0..3).all(|c| a[c] <= p[c] + 1.5 / 255.0)));
        assert!(mean(&a) > mean(&plain) * 0.6, "and it must not go black");
    }
}

#[test]
fn the_range_follows_the_picture() {
    let r = tone_range(&bars(0.2, 0.6));
    assert!((r.low - 0.2).abs() < 0.01 && (r.high - 0.6).abs() < 0.01, "{r:?}");
    // A picture that has all three tones of the game is left as it is.
    let whole = tone_range(&picture(|x, _| [0.2, 0.5, 0.8][(x / 160) as usize]));
    assert_eq!((whole.low, whole.high), (0.0, 1.0));
    let flat = tone_range(&picture(|_, _| 0.3));
    assert!((flat.high - flat.low - 0.12).abs() < 1e-4);
}

#[test]
fn night_water_is_darker_and_still_shows_the_picture() {
    let pic = bars(0.1, 0.9);
    let (Some(day), Some(night)) = (water_at(&pic, 0.8, 0.0), water_at(&pic, 0.8, -1.0)) else { return };
    assert!(mean(&night) < mean(&day) * 0.65, "{} {}", mean(&night), mean(&day));
    let row = &night[(H as usize / 2) * W as usize..][..W as usize];
    let (lo, hi) = row.iter().fold((1f32, 0f32), |(l, h), p| (l.min(p[2]), h.max(p[2])));
    assert!(hi > lo * 1.3, "{lo} to {hi}");
}

/// The live screen: a dark window must stand out from a bright one low on the page too, where the game's tones are close.
#[test]
fn above_one_the_tones_lie_further_apart_and_plain_water_stays() {
    let pic = bars(0.1, 0.9);
    let (Some(game), Some(live)) = (water(&pic, 1.0), water(&pic, 3.0)) else { return };
    let spread = |a: &[[f32; 3]]| {
        let row = &a[(H as usize * 4 / 5) * W as usize..][..W as usize];
        let of = |p: &[f32; 3]| p.iter().sum::<f32>();
        row.iter().map(of).fold(0f32, f32::max) - row.iter().map(of).fold(3f32, f32::min)
    };
    assert!(spread(&live) > spread(&game) * 2.0, "{} against {}", spread(&live), spread(&game));
    let grey = picture(|_, _| 0.5);
    let far = water(&grey, 1.0).unwrap().iter().zip(water(&grey, 3.0).unwrap()).flat_map(|(a, b)| [0, 1, 2].map(|c| (a[c] - b[c]).abs())).fold(0.0, f32::max);
    assert!(far < 1.5 / 255.0, "the middle tone is the water itself: {far}");
}

/// The owner found the first sway (3 % of the height from trough to crest) too strong behind the live screen.
#[test]
fn the_waves_move_the_picture_only_a_little() {
    let pic = picture(|_, y| if y < H / 2 { 0.1 } else { 0.9 });
    let plain = picture(|_, _| 0.5);
    let edge = |wave| -> Option<usize> {
        let (a, p) = (water_with_wave(&pic, 3.0, 1.0, wave)?, water_with_wave(&plain, 3.0, 1.0, wave)?);
        (0..H as usize).find(|y| a[y * W as usize][1] > p[y * W as usize][1] + 0.02)
    };
    let (Some(trough), Some(crest)) = (edge(0), edge(255)) else { return };
    let moved = trough.abs_diff(crest) as f32 / H as f32;
    assert!(moved > 0.004, "the water must still move: {moved}");
    assert!(moved < 0.016, "{moved} of the height");
}
