//! M7 packed asset and DataTable reader verification against the real dev pack.
use p3r_data::{CampCameraTable, CampCharaLookAdjust, Clip, Pack, Texture};
use std::path::PathBuf;

fn pack() -> Option<Pack> {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    match Pack::open(&dir) {
        Ok(p) => Some(p),
        Err(e) => {
            assert!(
                std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"),
                "pack missing: {e}"
            );
            None
        }
    }
}

#[test]
fn m7_backdrop_and_hero_assets_load_from_pack() {
    let Some(p) = pack() else { return };
    for stem in [
        "Xrd777/UI/Camp/Material/CA_UI_CampColorCurve",
        "Xrd777/UI/Camp/Root/Texture/T_UI_Camp_Caustics_00",
        "Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_00",
        "Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_01",
        "Xrd777/UI/Camp/Material/Textures/Hologram/T_UI_HologramMask_A_00_Alp",
        "Xrd777/UI/Common/Material/T_UI_Common_Dummy_00_Alp",
        "Xrd777/UI/Camp/Textures/HeroGaussMask/T_UI_HeroGaussMaskTop",
        "Xrd777/UI/Camp/Textures/HeroGaussMask/T_UI_HeroGaussMaskSkill",
        "Xrd777/UI/Camp/Textures/HeroGaussMask/T_UI_HeroGaussMaskSystem",
        "Xrd777/UI/Camp/Textures/HeroGaussMask/T_UI_HeroGaussMaskConfig",
        "Xrd777/Characters/Player/PC0051/Models/T_PC0051_E000_00_Col",
    ] {
        let png = p.read(&format!("{stem}.png")).unwrap_or_else(|e| panic!("{stem}.png: {e}"));
        let meta = p.read(&format!("{stem}.tex.json")).unwrap_or_else(|e| panic!("{stem}.tex.json: {e}"));
        let tex = Texture::from_png_and_meta(&png, &meta).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert!(tex.width > 0 && tex.height > 0);
    }

    for clip_id in [
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0001_BASE_CampTopStart.glb",
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0002_BASE_CampTopLoop.glb",
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0003_BASE_CampSkillStart.glb",
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0004_BASE_CampSkillLoop.glb",
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0019_BASE_SYSTEMTOP.glb",
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0024_BASE_SYSTEMTOPLOOP.glb",
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0020_BASE_SYSTEMCONFIG.glb",
        "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0021_BASE_SYSTEMCONFIGLOOP.glb",
    ] {
        let bytes = p.read(clip_id).unwrap_or_else(|e| panic!("{clip_id}: {e}"));
        let clip = Clip::from_glb(&bytes).unwrap_or_else(|e| panic!("{clip_id}: {e}"));
        assert!(clip.duration > 0.0, "{clip_id} duration");
    }

    let look = CampCharaLookAdjust::from_json(
        &p.read("Astrea/UI/Camp/Param/DT_CampCharaLookAdjust.json").unwrap(),
    )
    .unwrap();
    for key in ["Top", "Skill", "Item", "Equip", "Status", "Quest", "System", "Config"] {
        let entry = look.for_screen(key).unwrap_or_else(|| panic!("missing LookAdjust {key}"));
        assert!(entry.rim_light_color[2] > 0.5, "{key} rim_light_color");
    }

    let cam_tbl = CampCameraTable::from_json(
        &p.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap(),
    )
    .unwrap();
    let skill_cam = cam_tbl.row("Skill").expect("Skill row");
    assert_eq!(skill_cam.camera_pos[2], 5.0);
    assert!((skill_cam.chara_pos[0] - 6.868873).abs() < 1e-4);
}
