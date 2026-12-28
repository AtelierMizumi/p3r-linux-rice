use p3r_data::{CampCameraTable, CampCharaLookAdjust, Clip, Pack, Texture};
use p3r_render::{
    Blend, HeroAssets, HeroBlitParams, HeroCamera, HeroPass, Policy, RenderError, Renderer,
    StencilMode, UiItem, UiVertex, HERO_FINAL_UI_ID,
};
use std::path::PathBuf;
use std::sync::Arc;

fn setup() -> Option<(Pack, Renderer)> {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    let pack = match Pack::open(&dir) {
        Ok(p) => p,
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "pack missing: {e}");
            return None;
        }
    };
    match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => Some((pack, r)),
        Err(e @ (RenderError::NoLoader(_) | RenderError::Select(_))) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
            None
        }
        Err(e) => panic!("unexpected renderer error: {e}"),
    }
}

fn quad(w: f32, h: f32) -> (Vec<UiVertex>, Vec<u32>) {
    let c = [255u8; 4];
    let v = vec![
        UiVertex { pos: [0.0, 0.0], uv: [0.0, 0.0], rgba: c },
        UiVertex { pos: [w, 0.0], uv: [1.0, 0.0], rgba: c },
        UiVertex { pos: [w, h], uv: [1.0, 1.0], rgba: c },
        UiVertex { pos: [0.0, h], uv: [0.0, 1.0], rgba: c },
    ];
    (v, vec![0, 1, 2, 0, 2, 3])
}

#[test]
fn hero_pass_renders_makoto_with_eyes_and_outline_non_empty() {
    let Some((pack, r)) = setup() else { return };
    let assets = HeroAssets::load(&pack).unwrap();
    let cam_table =
        CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap())
            .unwrap();
    let look_table = CampCharaLookAdjust::from_json(
        &pack.read("Astrea/UI/Camp/Param/DT_CampCharaLookAdjust.json").unwrap(),
    )
    .unwrap();

    let clip_top =
        Clip::from_glb(&pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0002_BASE_CampTopLoop.glb").unwrap())
            .unwrap();
    let clip_skill =
        Clip::from_glb(&pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0004_BASE_CampSkillLoop.glb").unwrap())
            .unwrap();
    let clip_system = Clip::from_glb(
        &pack
            .read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0019_BASE_SYSTEMTOP.glb")
            .unwrap(),
    )
    .unwrap();
    let clip_config = Clip::from_glb(
        &pack
            .read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0021_BASE_SYSTEMCONFIGLOOP.glb")
            .unwrap(),
    )
    .unwrap();

    let mut pass = HeroPass::new(&r, &assets).unwrap();

    let render_pose = |pass: &mut HeroPass<'_>, clip: &Clip, t: f32, cam_key: &str, look_key: &str| {
        let cam = HeroCamera::from_camp_row(
            cam_table.row(cam_key).unwrap(),
            look_key,
        );
        let ui_id = pass
            .render(
                &assets,
                Some(clip),
                t,
                &cam,
                look_table.for_screen(look_key),
                None,
                &HeroBlitParams::default(),
                (320, 180),
            )
            .unwrap();
        assert_eq!(ui_id, HERO_FINAL_UI_ID);

        let (vertices, indices) = quad(320.0, 180.0);
        let item = UiItem {
            vertices,
            indices,
            texture_id: Some(ui_id),
            texture: Arc::new(Texture { width: 320, height: 180, srgb: false, rgba8: vec![] }),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        };
        r.draw_ui(320, 180, [0.0, 0.0, 0.0, 1.0], &[item]).unwrap()
    };

    let top_img = render_pose(&mut pass, &clip_top, 0.0, "Top", "Top");
    let skill_img = render_pose(&mut pass, &clip_skill, 0.0, "Skill", "Skill");
    let sys_img = render_pose(&mut pass, &clip_system, 4.2, "System", "System");
    let cfg_img = render_pose(&mut pass, &clip_config, 0.0, "Top", "Config");

    let count_non_black = |rgba: &[f32]| -> (usize, usize) {
        let mut lit = 0usize;
        let mut cyan = 0usize;
        for px in rgba.chunks_exact(4) {
            assert!(px.iter().all(|c| c.is_finite()), "non-finite pixel in hero output");
            if px[0] > 0.02 || px[1] > 0.02 || px[2] > 0.02 {
                lit += 1;
            }
            if px[2] > 0.25 && px[1] > 0.15 {
                cyan += 1;
            }
        }
        (lit, cyan)
    };

    let total = (320 * 180) as usize;
    let (top_lit, top_cyan) = count_non_black(&top_img.rgba);
    let (skill_lit, _) = count_non_black(&skill_img.rgba);
    let (sys_lit, _) = count_non_black(&sys_img.rgba);
    let (cfg_lit, _) = count_non_black(&cfg_img.rgba);

    assert!(top_lit * 100 / total >= 3, "Root Makoto coverage too small: {top_lit}/{total}");
    assert!(skill_lit * 100 / total >= 3, "Skill Makoto coverage too small: {skill_lit}/{total}");
    assert!(sys_lit >= 100, "System Makoto should draw non-empty pixels: {sys_lit}");
    assert!(cfg_lit * 100 / total >= 2, "Config Makoto should draw non-empty pixels: {cfg_lit}/{total}");
    assert!(top_cyan > 50, "Root Makoto should contain cyan/cobalt tones: {top_cyan}");

    // The face and shirt of the Root pose are paper white, as in the game. Cyan cloth (red near 0) is a colour of its own;
    // pale blue skin (red between) is the tint that must stay a small shade.
    let white = top_img.rgba.chunks_exact(4).filter(|p| p[0] > 0.9 && p[1] > 0.9 && p[2] > 0.9).count();
    let tinted = top_img.rgba.chunks_exact(4).filter(|p| p[0] > 0.5 && p[0] <= 0.9 && p[1] > 0.7 && p[2] > 0.7).count();
    assert!(white > tinted * 3, "skin is tinted: {tinted} pale blue against {white} white pixels");

    // Root and Skill poses must differ significantly.
    let diff: f32 = top_img
        .rgba
        .chunks_exact(4)
        .zip(skill_img.rgba.chunks_exact(4))
        .map(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs())
        .sum::<f32>()
        / total as f32;
    assert!(diff > 0.05, "Root and Skill poses look identical: diff={diff}");
}

#[test]
fn evoker_bone_projects_inside_skill_canvas() {
    let Some((pack, r)) = setup() else { return };
    let assets = HeroAssets::load(&pack).unwrap();
    let cam_table =
        CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap())
            .unwrap();
    let clip_skill =
        Clip::from_glb(&pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0004_BASE_CampSkillLoop.glb").unwrap())
            .unwrap();

    let pass = HeroPass::new(&r, &assets).unwrap();
    let cam = HeroCamera::from_camp_row(
        cam_table.row("Skill").unwrap(),
        "Skill",
    );

    let pt = pass
        .project_bone_to_canvas(&assets, Some(&clip_skill), 0.0, &cam, "Jnt_L_AttachHand01_00", (1920.0, 1080.0))
        .or_else(|| {
            pass.project_bone_to_canvas(&assets, Some(&clip_skill), 0.0, &cam, "Jnt_L_Hand_00", (1920.0, 1080.0))
        })
        .expect("Evoker hand bone should project in front of camera");

    assert!(
        (600.0..=1350.0).contains(&pt[0]) && (80.0..=520.0).contains(&pt[1]),
        "Projected Evoker hand {:?} outside expected Skill crosshair region [600..1350, 80..520]",
        pt
    );
}

#[test]
fn the_hole_under_his_hand_on_status_shows_his_other_face() {
    let Some((pack, r)) = setup() else { return };
    let assets = HeroAssets::load(&pack).unwrap();
    let cams = CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap()).unwrap();
    let clip = Clip::from_glb(
        &pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0010_BASE_CampSTATUSLoop.glb").unwrap(),
    )
    .unwrap();
    let mut pass = HeroPass::new(&r, &assets).unwrap();
    let cam = HeroCamera::from_camp_row(cams.row("Status").unwrap(), "Status");
    let ui_id = pass
        .render(&assets, Some(&clip), 0.0, &cam, None, None, &HeroBlitParams::default(), (1920, 1080))
        .unwrap();
    let (vertices, indices) = quad(1920.0, 1080.0);
    let item = UiItem {
        vertices,
        indices,
        texture_id: Some(ui_id),
        texture: Arc::new(Texture { width: 1920, height: 1080, srgb: false, rgba8: vec![] }),
        blend: Blend::Alpha,
        stencil: StencilMode::None,
    };
    let img = r.draw_ui(1920, 1080, [0.0, 0.0, 0.0, 1.0], &[item]).unwrap();
    // The eye of the face in the broken glass, at the place the game's frame has it.
    let cyan = (340..420)
        .flat_map(|y| (1320..1400).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = &img.rgba[(y * 1920 + x) * 4..];
            p[0] < 0.3 && p[1] > 0.6 && p[2] > 0.75
        })
        .count();
    assert!(cyan > 150, "no eye in the glass: {cyan} cyan pixels");
    // The hair beside it is black in the game's frame, not the grey the picture is stored in.
    let hair = &img.rgba[(420 * 1920 + 1400) * 4..];
    assert!(hair[..3].iter().all(|&c| c < 0.15), "hair in the glass is {:?}", &hair[..3]);
}

#[test]
fn the_face_stays_in_the_glass_while_his_hand_moves() {
    let Some((pack, r)) = setup() else { return };
    let assets = HeroAssets::load(&pack).unwrap();
    let cams = CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap()).unwrap();
    let clip = Clip::from_glb(
        &pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0009_BASE_CampSTATUSStart.glb").unwrap(),
    )
    .unwrap();
    let mut pass = HeroPass::new(&r, &assets).unwrap();
    let cam = HeroCamera::from_camp_row(cams.row("Status").unwrap(), "Status");
    let ui_id = pass
        .render(&assets, Some(&clip), 0.2, &cam, None, None, &HeroBlitParams::default(), (1920, 1080))
        .unwrap();
    let (vertices, indices) = quad(1920.0, 1080.0);
    let item = UiItem {
        vertices,
        indices,
        texture_id: Some(ui_id),
        texture: Arc::new(Texture { width: 1920, height: 1080, srgb: false, rgba8: vec![] }),
        blend: Blend::Alpha,
        stencil: StencilMode::None,
    };
    // A blue ground, so that pure black can only be a part of the glass the picture does not reach.
    let img = r.draw_ui(1920, 1080, [0.1, 0.3, 0.7, 1.0], &[item]).unwrap();
    // Only around the glass: the cable further right is black by design.
    let bare = (180..630)
        .flat_map(|y| (1000..1660).map(move |x| (x, y)))
        .filter(|&(x, y)| img.rgba[(y * 1920 + x) * 4..][..3].iter().all(|&c| c == 0.0))
        .count();
    assert!(bare < 200, "{bare} bare pixels in the glass while the hand is moving");
}

fn soul(name: &str) -> Option<Vec<u8>> {
    std::fs::read(PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/soul").join(name)).ok()
}

fn soul_picture(name: &str) -> Option<Texture> {
    let png = soul(name)?;
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    let meta = format!(r#"{{"width":{},"height":{},"srgb":true}}"#, side(16), side(20));
    Some(Texture::from_png_and_meta(&png, meta.as_bytes()).unwrap())
}

#[test]
fn the_card_is_in_his_hand_only_when_asked_and_a_persona_takes_his_place_until_it_goes() {
    use p3r_data::SkinnedMesh;
    let Some((pack, r)) = setup() else { return };
    let Some(card) = soul("card.glb") else { return };
    let clip = |n: &str| Clip::from_glb(&soul(n).unwrap()).unwrap();
    let mut makoto = HeroAssets::load(&pack).unwrap();
    makoto.add_card(SkinnedMesh::from_glb(&card).unwrap(), soul_picture("card.png").unwrap(), [clip("card-start.glb"), clip("card-loop.glb")]);
    let table = CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap()).unwrap();
    let pose = Clip::from_glb(&pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0014_BASE_CommuLoop.glb").unwrap()).unwrap();
    let mut pass = HeroPass::new(&r, &makoto).unwrap();
    let shot = |pass: &mut HeroPass<'_>, who: &HeroAssets, clip: &Clip, cam: &HeroCamera| {
        let id = pass.render(who, Some(clip), 0.5, cam, None, None, &HeroBlitParams::default(), (320, 180)).unwrap();
        let (vertices, indices) = quad(320.0, 180.0);
        let texture = Arc::new(Texture { width: 320, height: 180, srgb: false, rgba8: vec![] });
        r.draw_ui(320, 180, [0.0, 0.0, 0.0, 1.0], &[UiItem { vertices, indices, texture_id: Some(id), texture, blend: Blend::Alpha, stencil: StencilMode::None }]).unwrap().rgba
    };
    let differ = |a: &[f32], b: &[f32]| a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 0.02)).count();

    let mut cam = HeroCamera::from_camp_row(table.row("Commu").unwrap(), "Commu");
    let without = shot(&mut pass, &makoto, &pose, &cam);
    cam.card = Some(3.0);
    let with = shot(&mut pass, &makoto, &pose, &cam);
    assert!(differ(&without, &with) > 10, "no card");
    cam.card = None;
    assert_eq!(differ(&without, &shot(&mut pass, &makoto, &pose, &cam)), 0, "the card stays");

    let guest = HeroAssets::persona(SkinnedMesh::from_glb(&soul("0106.glb").unwrap()).unwrap(), soul_picture("0106.png").unwrap());
    let idle = clip("0106-idle.glb");
    let far = HeroCamera { fov_h_deg: 70.0, chara_pos: glam::Vec3::new(0.0, -1.0, -4.0), chara_rot_deg: [0.0; 3], contour: None, ..Default::default() };
    pass.set_guest(Some(&guest)).unwrap();
    let frost = shot(&mut pass, &guest, &idle, &far);
    assert!(frost.chunks_exact(4).filter(|p| p[0] + p[1] + p[2] > 0.02).count() > 300, "nobody came");
    pass.set_guest(None).unwrap();
    assert_eq!(differ(&without, &shot(&mut pass, &makoto, &pose, &cam)), 0, "he is not as he was");
}

#[test]
fn the_glass_in_his_hair_never_reaches_his_skin_or_ribbon() {
    use p3r_render::camp_light::{shard_mask, shard_rows, shard_sheet, shard_window};
    let Some((pack, r)) = setup() else { return };
    let assets = HeroAssets::load(&pack).unwrap();
    let clip = Clip::from_glb(&pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0008_BASE_CampequipLoop.glb").unwrap()).unwrap();
    let cams = CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap()).unwrap();
    let cam = HeroCamera::from_camp_row(cams.row("Equip").unwrap(), "Equip");
    let tex = |s: &str| Texture::from_png_and_meta(&pack.read(&format!("Xrd777/UI/Camp/Material/{s}.png")).unwrap(), &pack.read(&format!("Xrd777/UI/Camp/Material/{s}.tex.json")).unwrap()).unwrap();
    let curve = tex("CA_UI_CampColorCurve");
    let masks = ["A", "B", "C", "D"].map(|m| shard_mask(&tex(&format!("Textures/Hologram/T_UI_HologramMask_{m}_00_Alp")), &curve).unwrap());
    let (w, h) = (1280u32, 720u32);
    let mut pass = HeroPass::new(&r, &assets).unwrap();
    let draw = |pass: &mut HeroPass<'_>| {
        let id = pass.render(&assets, Some(&clip), 0.0, &cam, None, None, &HeroBlitParams::default(), (w, h)).unwrap();
        let (vertices, indices) = quad(w as f32, h as f32);
        let item = UiItem { vertices, indices, texture_id: Some(id), texture: Arc::new(Texture { width: w, height: h, srgb: false, rgba8: vec![] }), blend: Blend::Alpha, stencil: StencilMode::None };
        r.draw_ui(w, h, [0.0, 0.0, 0.0, 1.0], &[item]).unwrap().rgba
    };
    let plain = draw(&mut pass);
    pass.set_window(Some(shard_window(&shard_rows::EQUIP, 1.0, [0.0, 0.0, w as f32, h as f32], (w, h))));
    assert!(draw(&mut pass) == plain, "there is no glass before it is handed over");
    pass.set_glass(&shard_sheet([&masks[0], &masks[1], &masks[2], &masks[3]]).unwrap()).unwrap();
    let glass = draw(&mut pass);
    let moved = |a: &[f32], b: &[f32]| (0..3).any(|c| (a[c] - b[c]).abs() > 0.03);
    // Skin and shirt are near white, the ribbon is black; hair and clothes are blue. A pixel on the line between them is a
    // mixture of both, so only those with their own kind all around count as skin or ribbon.
    let kind = |x: u32, y: u32| {
        let p = &plain[((y * w + x) * 4) as usize..][..3];
        if p[0] > 0.75 && p[1] > 0.75 { 1 } else if p.iter().all(|c| *c < 0.03) { 2 } else { 0 }
    };
    let (mut hair, mut other, mut line) = (0, 0, 0);
    for (x, y) in (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y))) {
        let i = ((y * w + x) * 4) as usize;
        if !moved(&plain[i..], &glass[i..]) {
            continue;
        }
        let k = kind(x, y);
        match k {
            0 => hair += 1,
            _ if (y - 1..=y + 1).all(|b| (x - 1..=x + 1).all(|a| kind(a, b) == k)) => other += 1,
            _ => line += 1,
        }
    }
    println!("hair {hair}, line {line}, other {other}");
    assert!(line < 40, "{line} pixels on the line");
    assert!(hair > 1500, "no glass in his hair: {hair}");
    assert_eq!(other, 0, "glass on skin, shirt, ribbon or outside him");
}
