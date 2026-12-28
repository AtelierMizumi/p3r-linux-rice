//! The light on the water and the glass shards of the Camp menu, baked from the game's own shapes.
use p3r_data::{Pack, Texture, Uim};
use p3r_render::camp_light::{bake_water_light, shard_mask, shard_quad, shard_sheet, shard_rows, water_light_frame, ShardRow, LIGHT_TILE, WATER_LIGHT_FRAMES};
use p3r_render::{Blend, Policy, RenderedImage, Renderer, StencilMode, UiItem, UiVertex};
use std::path::PathBuf;
use std::sync::Arc;

fn square(x0: f32, y0: f32, x1: f32, y1: f32) -> Uim {
    let v = |x: f32, y: f32| format!(r#"{{"x":{x:.1},"y":{y:.1}}}"#);
    let z = r#"{"x":0.0,"y":0.0}"#;
    Uim::from_json(format!(
        r#"{{"exports":[{{"Type":"UimAsset","Properties":{{"UimData":{{"frameNum":1,"vertexNum":4,"p2DGeomVertex":[{},{},{},{}],"p2DAnimVertex":[{z},{z},{z},{z}],"Indices":[0,1,2,0,2,3]}}}}}}]}}"#,
        v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)
    ).as_bytes()).unwrap()
}

#[test]
fn the_light_steps_six_times_a_second_and_loops() {
    let at = |s: f32| water_light_frame(s);
    assert_eq!(at(0.0), 1, "13 frames of phase are already past the first shape");
    assert_eq!(at(1.0) - at(0.0), 6);
    assert_eq!(at(5.0), at(0.0), "30 shapes of 1/6 s");
    assert!((0..2000).all(|i| at(i as f32 * 0.37) < WATER_LIGHT_FRAMES));
}

#[test]
fn a_shape_lands_where_the_game_table_puts_it() {
    // NamiTopA: scale 0.75, offset (0, -150) from the centre of the 1920x1080 canvas; stored at half size.
    let a: Vec<Uim> = (0..2).map(|_| square(400.0, -400.0, 480.0, -320.0)).collect();
    let b: Vec<Uim> = (0..2).map(|_| square(-400.0, -200.0, -320.0, -120.0)).collect();
    let t = bake_water_light(&a, &b).unwrap();
    let px = |x: f32, y: f32, c: usize| t.rgba8[(((y / 2.0) as u32 * t.width + (x / 2.0) as u32) * 4) as usize + c];
    assert_eq!(px(960.0 + 440.0 * 0.75, 540.0 - 150.0 - 360.0 * 0.75, 0), 255, "layer A in red");
    assert_eq!(px(960.0 - 360.0, 540.0 - 120.0 - 160.0, 1), 255, "layer B in green");
    assert_eq!(px(960.0 - 360.0, 540.0 - 120.0 - 160.0, 2 + 1), 255, "the next shape shares the tile");
    assert_eq!(px(20.0, 20.0, 0), 0);
    assert_eq!((t.width % LIGHT_TILE.0, t.height % LIGHT_TILE.1), (0, 0));
}

/// The four masks with the colour curve, as the menu draws them.
fn glass() -> Option<[Arc<Texture>; 4]> {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    let base = "Xrd777/UI/Camp/Material";
    let tex = |p: &Pack, s: &str| Texture::from_png_and_meta(&p.read(&format!("{base}/{s}.png")).ok()?, &p.read(&format!("{base}/{s}.tex.json")).ok()?).ok();
    let loaded = Pack::open(&dir).ok().and_then(|p| {
        let curve = tex(&p, "CA_UI_CampColorCurve")?;
        let m = |l: char| Some(Arc::new(shard_mask(&tex(&p, &format!("Textures/Hologram/T_UI_HologramMask_{l}_00_Alp"))?, &curve).unwrap()));
        Some([m('A')?, m('B')?, m('C')?, m('D')?])
    });
    assert!(loaded.is_some() || std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "shard assets missing from the pack");
    loaded
}

/// The glass of `row` at rest on a page of one colour (0 to 255), 1280x720 like the footage.
fn page(r: &Renderer, masks: &[Arc<Texture>; 4], row: &ShardRow, ground: [f32; 3]) -> RenderedImage {
    let mut items = Vec::new();
    for (i, mask) in masks.iter().enumerate() {
        let Some(quad) = shard_quad(row, i, u16::MAX, 1.0) else { continue };
        for blend in [Blend::GlassShade, Blend::GlassLight] {
            let vertices = quad.iter().map(|v| UiVertex { pos: [v.at[0] * 1280.0, v.at[1] * 720.0], uv: v.uv, rgba: v.rgba }).collect();
            items.push(UiItem { vertices, indices: vec![0, 1, 2, 2, 1, 3], texture: Arc::clone(mask), texture_id: None, blend, stencil: StencilMode::None });
        }
    }
    let [a, b, c] = ground.map(|c| c / 255.0);
    r.draw_ui(1280, 720, [a, b, c, 1.0], &items).unwrap()
}

fn pixel(img: &RenderedImage, x: u32, y: u32) -> [f32; 3] {
    let i = ((y * img.width + x) * 4) as usize;
    [0, 1, 2].map(|c| img.rgba[i + c] * 255.0)
}

fn gpu() -> Option<Renderer> {
    match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => Some(r),
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "P3R_REQUIRE_GPU=1 but no GPU: {e}");
            None
        }
    }
}

#[test]
fn the_glass_has_the_colours_of_the_footage() {
    let (Some(r), Some(masks)) = (gpu(), glass()) else { return };
    // Page, its ground, a place, and what frame 9060, 8045 or 7610 of footage 4d6x1CIgLSc shows there. The orange piece of
    // Equip was a flat red here, the one of Config too dark, when the colour did not follow the strength of the glass.
    for (row, ground, (x, y), want) in [
        (&shard_rows::EQUIP, [12.0, 31.0, 91.0], (973, 432), [228.0, 117.0, 79.0]),
        (&shard_rows::CONFIG, [21.0, 30.0, 74.0], (744, 108), [94.0, 59.0, 72.0]),
        (&shard_rows::TUTORIAL, [0.0, 2.0, 29.0], (1084, 536), [197.0, 8.0, 40.0]),
    ] {
        let got = pixel(&page(&r, &masks, row, ground), x, y);
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 10.0), "at {x},{y}: {got:?}, the game has {want:?}");
    }
}

#[test]
fn the_glass_is_lost_on_white_and_leaves_most_of_the_page_alone() {
    let (Some(r), Some(masks)) = (gpu(), glass()) else { return };
    // On black it glows red or purple; on white the red of the same piece cannot be seen, because light has nothing to add.
    let row = &shard_rows::TUTORIAL;
    let (dark, light) = (page(&r, &masks, row, [0.0; 3]), page(&r, &masks, row, [255.0; 3]));
    assert!(pixel(&dark, 1084, 536)[0] > 180.0);
    assert!(pixel(&light, 1084, 536)[0] > 253.0);
    for row in [&shard_rows::TOP, &shard_rows::EQUIP, &shard_rows::CALENDAR, &shard_rows::TUTORIAL] {
        let img = page(&r, &masks, row, [128.0; 3]);
        let touched = (0..720).step_by(4).flat_map(|y| (0..1280).step_by(4).map(move |x| (x, y))).filter(|&(x, y)| pixel(&img, x, y).iter().any(|c| (c - 128.0).abs() > 8.0)).count();
        let share = touched as f32 / (180.0 * 320.0);
        assert!(share > 0.005 && share < 0.06, "{share}");
    }
}

#[test]
fn a_piece_at_the_edge_of_its_mask_does_not_run_on_forever() {
    let white = |w, h| Texture { width: w, height: h, srgb: false, rgba8: vec![255; (w * h * 4) as usize] };
    let m = shard_mask(&white(64, 4), &white(64, 64)).unwrap();
    assert_eq!((m.width, m.height), (64, 6), "the mask, an empty row and the curve");
    for i in 0..64 * 5 {
        let inside = (1..63).contains(&(i % 64)) && (1..3).contains(&(i / 64));
        assert_eq!(m.rgba8[i * 4] > 0, inside, "pixel {i}");
    }
    assert!(m.rgba8[64 * 5 * 4..].iter().all(|b| *b == 255));
    assert!(shard_mask(&white(64, 4), &white(32, 64)).is_err(), "the shader counts on 64 colours");
}

const ROWS: [&ShardRow; 12] = [
    &shard_rows::TOP, &shard_rows::SKILL, &shard_rows::ITEM, &shard_rows::EQUIP, &shard_rows::PERSONA, &shard_rows::STATUS,
    &shard_rows::QUEST, &shard_rows::COMMU, &shard_rows::CALENDAR, &shard_rows::SYSTEM, &shard_rows::CONFIG, &shard_rows::TUTORIAL,
];

#[test]
fn every_piece_of_glass_lies_in_one_layer_only() {
    let Some(masks) = glass() else { return };
    let pieces = masks.clone().map(|m| m.rgba8.chunks_exact(4).take(512 * 512).map(|p| p[1]).max().unwrap());
    assert_eq!(pieces, [9, 7, 13, 11], "the numbers in `owned` count on these");
    for (n, row) in ROWS.iter().enumerate() {
        assert!(row.owned.iter().flatten().any(|p| *p != 0), "page {n} has no glass");
        for (i, [dark, shapes, water]) in row.owned.iter().enumerate() {
            assert_eq!(dark & shapes | dark & water | shapes & water, 0, "page {n}, mask {i}: a piece in two layers");
            assert_eq!((dark | shapes | water) >> pieces[i], 0, "page {n}, mask {i}: no such piece");
        }
    }
}

#[test]
fn a_page_shows_only_the_pieces_asked_for() {
    let (Some(r), Some(masks)) = (gpu(), glass()) else { return };
    // The orange piece of Equip on the planes, and the purple one that belongs to his hair.
    let row = &shard_rows::EQUIP;
    let drawn = |layer: usize| {
        let mut items = Vec::new();
        for (i, mask) in masks.iter().enumerate() {
            let Some(quad) = shard_quad(row, i, row.owned[i][layer], 1.0) else { continue };
            let vertices = quad.iter().map(|v| UiVertex { pos: [v.at[0] * 1280.0, v.at[1] * 720.0], uv: v.uv, rgba: v.rgba }).collect();
            items.push(UiItem { vertices, indices: vec![0, 1, 2, 2, 1, 3], texture: Arc::clone(mask), texture_id: None, blend: Blend::GlassLight, stencil: StencilMode::None });
        }
        r.draw_ui(1280, 720, [0.0, 0.0, 0.0, 1.0], &items).unwrap()
    };
    let (dark, shapes) = (drawn(0), drawn(1));
    let lit = |img: &RenderedImage, x, y| pixel(img, x, y).iter().any(|c| *c > 60.0);
    assert!(lit(&shapes, 973, 432) && !lit(&dark, 973, 432), "orange");
    assert!(lit(&dark, 800, 615) && !lit(&shapes, 800, 615), "purple");
}

#[test]
fn the_sheet_keeps_masks_numbers_and_colours() {
    let Some(masks) = glass() else { return };
    let s = shard_sheet([&*masks[0], &*masks[1], &*masks[2], &*masks[3]]).unwrap();
    assert_eq!((s.width, s.height), (512, 1026));
    for i in (0..512 * 512).step_by(97) {
        for (c, m) in masks.iter().enumerate() {
            assert_eq!((s.rgba8[i * 4 + c], s.rgba8[(512 * 512 + i) * 4 + c]), (m.rgba8[i * 4], m.rgba8[i * 4 + 1]));
        }
    }
    assert_eq!(s.rgba8[512 * 1025 * 4..], masks[0].rgba8[512 * 513 * 4..]);
}
