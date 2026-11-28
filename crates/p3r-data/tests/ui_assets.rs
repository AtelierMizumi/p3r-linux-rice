//! The Camp UI readers against the real extracted assets. Skipped without the extract unless P3R_REQUIRE_ASSETS=1.
use p3r_data::{CampParamTop, Plg, Spr, TriangularCursor, UiLayout, Uim};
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
fn root_polygons_include_the_menu_entries() {
    let Some(b) = raw("Root/Plg/PLG_UI_Camp.json") else { return };
    let p = Plg::from_json(&b).unwrap();
    assert_eq!(p.polygons().len(), 172);
    for n in ["Skill", "Item", "Persona", "TitleLogo_MAIN", "Top_Num_0"] {
        assert!(p.polygon(n).is_some(), "{n}");
    }
}
#[test]
fn the_opening_motion_has_75_frames_of_170_vertices() {
    let Some(b) = raw("Root/Uim/UIM_UI_Camp_In.json") else { return };
    let u = Uim::from_json(&b).unwrap();
    assert_eq!((u.frame_count, u.vertices.len(), u.indices.len()), (75, 170, 864));
    assert_eq!(u.positions_at(74).unwrap().len(), 170);
    assert!(u.positions_at(75).is_err());
}
#[test]
fn the_sprite_atlas_has_16_textures_and_1328_sprites() {
    let Some(b) = raw("Root/Texture/SPR_UI_Camp.json") else { return };
    let s = Spr::from_json(&b).unwrap();
    assert_eq!((s.len(), s.textures.len()), (1328, 16));
}
#[test]
fn root_tables_have_the_menu_rows() {
    let (Some(l), Some(c), Some(t)) = (raw("Layout/DT_UILayout_CampRoot.json"), raw("Layout/DT_UITriangularCursor_CampRoot.json"), raw("Param/DT_CampParamTop.json")) else { return };
    let layout = UiLayout::from_json(&l).unwrap();
    assert_eq!(layout.len(), 30);
    assert_eq!(layout.row("TOP_ITEM_SYSTEM").map(|r| (r.x, r.y, r.angle, r.scale)), Some((55.0, 488.0, 10.0, 0.6)));
    let cur = TriangularCursor::from_json(&c).unwrap();
    assert_eq!(cur.row("TOP_SKILL_W"), Some([[204.0, -135.0], [173.0, -12.0], [-109.0, 69.0]]));
    let top = CampParamTop::from_json(&t).unwrap();
    assert_eq!((top.title_frame, top.menu_frame, top.red_cursor_wait), (10, 24, 28));
}
