//! The light on the water and the glass shards of the Camp menu, baked from the game's own shapes.
use p3r_data::{Pack, Texture, Uim};
use p3r_render::camp_light::{bake_water_light, shard_mask, shard_rows, shard_strip, water_light_frame, LIGHT_TILE, WATER_LIGHT_FRAMES};
use std::path::PathBuf;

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

#[test]
fn shards_float_over_the_black_date_and_leave_the_menu_alone() {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    let base = "Xrd777/UI/Camp/Material";
    let tex = |p: &Pack, s: &str| Texture::from_png_and_meta(&p.read(&format!("{base}/{s}.png")).ok()?, &p.read(&format!("{base}/{s}.tex.json")).ok()?).ok();
    let loaded = Pack::open(&dir).ok().and_then(|p| {
        let m = |l: char| tex(&p, &format!("Textures/Hologram/T_UI_HologramMask_{l}_00_Alp"));
        Some(([m('A')?, m('B')?, m('C')?, m('D')?], tex(&p, "CA_UI_CampColorCurve")?))
    });
    let Some((masks, curve)) = loaded else {
        assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "shard assets missing from the pack");
        return;
    };
    // What the four masks of the Root row do to the picture, in steps of 8 canvas pixels.
    let strips: Vec<_> = (0..4).filter_map(|i| shard_strip(&shard_rows::TOP, i, &curve, 1.0, 0.0).map(|v| (v, &masks[i]))).collect();
    assert_eq!(strips.len(), 4);
    let (mut date, mut menu) = ((0, 0), (0, 0));
    let (mut r, mut g, mut n) = (0.0, 0.0, 0);
    for y in (0..1080).step_by(8) {
        for x in (0..1200).step_by(8) {
            let (u, v) = (x as f32 / 1920.0, y as f32 / 1080.0);
            let mut hit = false;
            for (strip, mask) in &strips {
                let k = (u * 48.0) as usize * 2;
                let (a, b, c) = (&strip[k], &strip[k + 1], &strip[k + 2]);
                let f = u * 48.0 - (k / 2) as f32;
                let uv = [0, 1].map(|i| a.uv[i] + (b.uv[i] - a.uv[i]) * v + (c.uv[i] - a.uv[i]) * f);
                let px = |t: f32, n: u32| ((t * n as f32) as i32).clamp(0, n as i32 - 1) as usize;
                let m = mask.rgba8[(px(uv[1], mask.height) * mask.width as usize + px(uv[0], mask.width)) * 4] as f32 / 255.0;
                hit |= a.absorb.iter().any(|c| c * m * m > 0.1);
                if a.light[0] * m * m > 0.16 { r += a.light[0]; g += a.light[1]; n += 1; }
            }
            if x < 500 { date.0 += hit as i32; date.1 += 1; }
            if x >= 800 { menu.0 += hit as i32; menu.1 += 1; }
        }
    }
    let (date, menu) = (date.0 as f32 / date.1 as f32, menu.0 as f32 / menu.1 as f32);
    assert!(date > 0.01 && date < 0.4, "date {date}");
    assert!(menu < date, "menu {menu} date {date}");
    // On black only the light part shows, and it is purple or crimson: almost no green.
    assert!(n > 5 && g * 3.0 < r, "red {r} green {g} of {n}");
}

#[test]
fn a_piece_at_the_edge_of_its_mask_does_not_run_on_forever() {
    let m = shard_mask(&Texture { width: 4, height: 4, srgb: false, rgba8: vec![255; 64] });
    for i in 0..16 {
        let inside = (1..3).contains(&(i % 4)) && (1..3).contains(&(i / 4));
        assert_eq!(m.rgba8[i * 4] > 0, inside, "pixel {i}");
    }
}

#[test]
fn the_glass_has_the_colours_of_the_footage() {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    let base = "Xrd777/UI/Camp/Material/CA_UI_CampColorCurve";
    let Some(curve) = Pack::open(&dir).ok().and_then(|p| Texture::from_png_and_meta(&p.read(&format!("{base}.png")).ok()?, &p.read(&format!("{base}.tex.json")).ok()?).ok()) else {
        assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "colour curve missing from the pack");
        return;
    };
    // Over navy (12, 31, 91) at 0.72 of the width, frame 9000 of the Equip page: (227, 39, 97). It was blue here once.
    let red = &shard_strip(&shard_rows::EQUIP, 0, &curve, 1.0, 0.0).unwrap()[(0.72 * 48.0) as usize * 2];
    let over = |base: [f32; 3]| [0, 1, 2].map(|i| (base[i] * (1.0 - red.absorb[i]) + red.light[i]) * 255.0);
    let got = over([12.0 / 255.0, 31.0 / 255.0, 91.0 / 255.0]);
    assert!(got[0] > 200.0 && got[1] < 80.0 && got[2] < 140.0, "{got:?}");
    // The Item page, frame 700: orange and red pieces in the middle, none of them blue.
    let item = &shard_strip(&shard_rows::ITEM, 0, &curve, 1.0, 0.0).unwrap()[(0.55 * 48.0) as usize * 2];
    assert!(item.light[0] > 0.5 && item.light[2] < item.light[0], "{:?}", item.light);
}
