//! The Camp Root assets as read through the dev pack. Skipped without the pack unless P3R_REQUIRE_ASSETS=1.
use p3r_data::{Pack, Plg, Spr, UiLayout};
use std::path::PathBuf;

fn pack() -> Option<Pack> {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    match Pack::open(&dir) {
        Ok(p) => Some(p),
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "pack missing: {e}");
            None
        }
    }
}

const CAMP: &str = "Xrd777/UI/Camp";

#[test]
fn root_json_assets_parse_from_the_pack() {
    let Some(p) = pack() else { return };
    let plg = Plg::from_json(&p.read(&format!("{CAMP}/Root/Plg/PLG_UI_Camp.json")).unwrap()).unwrap();
    assert!(plg.polygon("Skill").is_some());
    let layout = UiLayout::from_json(&p.read(&format!("{CAMP}/Layout/DT_UILayout_CampRoot.json")).unwrap()).unwrap();
    assert!(layout.row("TOP_ITEM_SKILL").is_some());
}

#[test]
fn every_texture_the_sprite_atlas_names_is_in_the_pack_with_its_metadata() {
    let Some(p) = pack() else { return };
    let spr = Spr::from_json(&p.read(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json")).unwrap()).unwrap();
    assert_eq!(spr.textures.len(), 16);
    for t in &spr.textures {
        for ext in ["png", "tex.json"] {
            let id = format!("{CAMP}/Root/Texture/{t}.{ext}");
            assert!(p.entry(&id).is_some(), "pack lacks {id}");
        }
    }
}

#[test]
fn skill_assets_parse_from_the_pack() {
    let Some(p) = pack() else { return };
    let param = p3r_data::CampParamSkill::from_json(&p.read(&format!("{CAMP}/Param/DT_CampParamSkill.json")).unwrap()).unwrap();
    assert_eq!(param.gun_pos, [120.0, 15.0]);
    let gun = p3r_data::Uim::from_json(&p.read(&format!("{CAMP}/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json")).unwrap()).unwrap();
    assert_eq!(gun.frame_count, 201);
    for t in ["DT_UILayout_CampSkill", "DT_UILayout_CampSkill2"] {
        UiLayout::from_json(&p.read(&format!("{CAMP}/Layout/{t}.json")).unwrap()).unwrap();
    }
}
