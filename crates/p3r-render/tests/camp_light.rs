//! The light on the water and the glass shards of the Camp menu, baked from the game's own shapes.
use p3r_data::{Pack, Texture, Uim};
use p3r_render::camp_light::{bake_shards, bake_water_light, water_light_frame, LIGHT_TILE, WATER_LIGHT_FRAMES};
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
    let s = bake_shards(&masks, &curve, 960, 540);
    // Share of pixels that change the picture, in canvas pixels of 1920x1080.
    let share = |x0: usize, x1: usize| {
        let hit = (0..540).flat_map(|y| (x0 / 2..x1 / 2).map(move |x| (y * 960 + x) * 4)).filter(|i| s.absorb.rgba8[*i..*i + 3].iter().any(|c| *c > 25)).count();
        hit as f32 / ((x1 - x0) / 2 * 540) as f32
    };
    let (date, menu) = (share(0, 500), share(800, 1200));
    assert!(date > 0.01 && date < 0.4, "date {date}");
    assert!(menu < date, "menu {menu} date {date}");
    // On black only the light part shows, and it is purple or crimson: almost no green.
    let (mut r, mut g, mut n) = (0u32, 0u32, 0);
    for p in s.light.rgba8.chunks_exact(4).filter(|p| p[0] > 40) { r += p[0] as u32; g += p[1] as u32; n += 1; }
    assert!(n > 50 && g * 3 < r, "red {r} green {g} of {n}");
}
