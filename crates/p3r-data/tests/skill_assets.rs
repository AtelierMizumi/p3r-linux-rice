//! The Skill-screen assets against the real extract. Skipped without it unless P3R_REQUIRE_ASSETS=1.
use p3r_data::{AnimType, CampParamSkill, UiLayout, Uim};
use std::path::PathBuf;

fn raw(rel: &str) -> Option<Vec<u8>> {
    let base = std::env::var("P3R_RAW").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap()).join(".local/state/agent-artifacts/p3r-re/2026-11/r2/raw"));
    match std::fs::read(base.join("json/Xrd777/UI/Camp").join(rel)) {
        Ok(b) => Some(b),
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "asset missing: {rel}: {e}");
            None
        }
    }
}

#[test]
fn the_skill_param_row_matches_the_asset() {
    let Some(b) = raw("Param/DT_CampParamSkill.json") else { return };
    let p = CampParamSkill::from_json(&b).unwrap();
    assert_eq!(p.gun_pos, [120.0, 15.0]);
    assert_eq!((p.gun_offset, p.gun_in_frame, p.gun_in_wait, p.gun_next_frame), (150.0, 8, 8, 5));
    assert_eq!(p.gun_rot_anim, AnimType::EaseInOut);
    assert_eq!(p.list_anim, AnimType::CurveUp1);
}

#[test]
fn the_gun_loop_is_201_frames_of_a_two_triangle_streak() {
    let Some(b) = raw("Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json") else { return };
    let u = Uim::from_json(&b).unwrap();
    assert_eq!((u.frame_count, u.vertices.len(), u.indices.len(), u.has_uv), (201, 4, 6, false));
}

#[test]
fn the_in_motions_are_empty_in_the_extract() {
    // Their Properties are {} in the extract JSON (431 bytes each): nothing to read. Recorded as `skill.gun_in_assets`.
    for n in ["Skill/Uim/UIM_UI_Camp_Skill_Gun_S_In.json", "Skill/Uim/UIM_UI_Camp_Skill_Gun_L_In.json"] {
        let Some(b) = raw(n) else { return };
        assert!(matches!(Uim::from_json(&b), Err(p3r_data::UiDataError::Missing(_))), "{n} unexpectedly has data");
    }
}

#[test]
fn the_skill_layouts_load() {
    let Some(b) = raw("Layout/DT_UILayout_CampSkill.json") else { return };
    let l = UiLayout::from_json(&b).unwrap();
    assert_eq!(l.row("SKILL_HELP1").map(|r| (r.x, r.y)), Some((1536.0, 932.0)));
    let Some(b) = raw("Layout/DT_UILayout_CampSkill2.json") else { return };
    assert_eq!(UiLayout::from_json(&b).unwrap().row("SKILL_COST").map(|r| (r.x, r.y)), Some((547.0, -59.0)));
}
