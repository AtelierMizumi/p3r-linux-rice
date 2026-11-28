//! System & Config UI readers against the real extracted assets and dev pack.
//! Skipped without the extract/pack unless P3R_REQUIRE_ASSETS=1.
use p3r_data::{
    root_label_sprite, AnimType, CampParamSystem, Pack, Plg, Spr, SystemSlot, TriangularCursor,
    UiLayout, ROOT_SPRITE_INDICES,
};
use std::path::PathBuf;

fn raw_root() -> PathBuf {
    std::env::var("P3R_RAW").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap())
            .join(".local/state/agent-artifacts/p3r-re/2026-11/r2/raw")
    })
}

fn raw_prefer_en(rel: &str) -> Option<Vec<u8>> {
    let base = raw_root();
    let en_path = base.join("json/L10N/en/Xrd777/UI/Camp").join(rel);
    let path = if en_path.exists() {
        en_path
    } else {
        base.join("json/Xrd777/UI/Camp").join(rel)
    };
    match std::fs::read(&path) {
        Ok(b) => Some(b),
        Err(e) => {
            assert!(
                std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"),
                "asset missing: {}: {e}",
                path.display()
            );
            None
        }
    }
}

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

const CAMP: &str = "Xrd777/UI/Camp";

#[test]
fn system_layout_en_has_all_7_slots_and_help_y_933() {
    let Some(b) = raw_prefer_en("Layout/DT_UILayout_CampSystem.json") else {
        return;
    };
    let layout = UiLayout::from_json(&b).unwrap();
    for slot in SystemSlot::ALL {
        let on = layout
            .row(slot.on_row())
            .unwrap_or_else(|| panic!("missing {}", slot.on_row()));
        assert_eq!(on.scale, 1.0, "{}", slot.on_row());
        assert!(
            layout.row(slot.off_row()).is_some(),
            "missing {}",
            slot.off_row()
        );
        let help = layout
            .row(slot.help_row())
            .unwrap_or_else(|| panic!("missing {}", slot.help_row()));
        assert_eq!(help.y, 933.0, "{}", slot.help_row());
    }
    assert_eq!(
        layout.row("SYSTEM_HELP_CONFIG").map(|r| (r.x, r.y)),
        Some((1531.0, 933.0))
    );
    assert_eq!(
        layout.row("SYSTEM_HELP_BACKTOTITLE").map(|r| (r.x, r.y)),
        Some((1449.0, 933.0))
    );
}

#[test]
fn system_cursor_en_has_system_config_without_typo() {
    let Some(b) = raw_prefer_en("Layout/DT_UITriangularCursor_CampSystem.json") else {
        return;
    };
    let cur = TriangularCursor::from_json(&b).unwrap();
    for slot in SystemSlot::ALL {
        let prefix = slot.cursor_prefix();
        assert!(cur.row(&format!("{prefix}_W")).is_some(), "{prefix}_W");
        assert!(cur.row(&format!("{prefix}_R")).is_some(), "{prefix}_R");
    }
    assert!(cur.row("SYSTEM_CONFIG_W").is_some());
    assert!(cur.row("SYSTEM_CONFIG_R").is_some());
    assert_eq!(cur.row("SYSTEM_CONIG_W"), None);
    assert_eq!(cur.row("SYSTEM_CONIG_R"), None);
}

#[test]
fn config_layout_has_playlist_and_info_offsets() {
    let Some(b) = raw_prefer_en("Layout/DT_UILayout_CampConfig.json") else {
        return;
    };
    let layout = UiLayout::from_json(&b).unwrap();
    assert_eq!(
        layout.row("PLAYLIST_POS").map(|r| (r.x, r.y)),
        Some((-234.0, -90.0))
    );
    assert_eq!(
        layout.row("INFO_POS").map(|r| (r.x, r.y)),
        Some((-54.0, 16.0))
    );
    let Some(col_b) = raw_prefer_en("Layout/DT_UILayout_CampConfigTextCollision.json") else {
        return;
    };
    let col = UiLayout::from_json(&col_b).unwrap();
    assert_eq!(
        col.row("DETAIL_TEXT_COLLISION").map(|r| (r.x, r.y)),
        Some((890.0, 110.0))
    );
}

#[test]
fn camp_param_system_matches_asset() {
    let Some(b) = raw_prefer_en("Param/DT_CampParamSystem.json") else {
        return;
    };
    let p = CampParamSystem::from_json(&b).unwrap();
    assert_eq!(p.in_menu_dist, -50.0);
    assert_eq!(p.ao_ita_anim, AnimType::CurveUp2);
    assert_eq!((p.ao_ita_frame, p.ao_ita_wait), (12, 0));
    assert_eq!(p.title_anim, AnimType::CurveUp2);
    assert_eq!((p.title_frame, p.title_wait), (12, 0));
    assert_eq!(p.cursor_on_text_scale[0], [0.95, 0.92]);
    assert_eq!(p.cursor_on_text_scale[6], [0.75, 0.75]);
    assert_eq!(p.cursor_on_cursor_scale[0], [1.5, 1.3]);
    assert_eq!(
        p.cursor_on_cursor_angle,
        [12.5, 12.0, 5.0, 8.0, 10.0, 8.0, 11.0]
    );
}

#[test]
fn plg_has_system_and_config_polygons() {
    let Some(b) = raw_prefer_en("Root/Plg/PLG_UI_Camp.json") else {
        return;
    };
    let plg = Plg::from_json(&b).unwrap();
    for name in [
        "SYSTEM",
        "white",
        "blue",
        "CONFIG",
        "WhiteBoard",
        "BlueBoard",
    ] {
        assert!(plg.polygon(name).is_some(), "missing polygon {name}");
    }
}

#[test]
fn spr_en_has_missing_root_label_sprites_on_tex12() {
    let Some(p) = pack() else { return };
    let entry = p
        .entry(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json"))
        .expect("SPR_UI_Camp.json entry missing in pack");
    assert_eq!(
        entry.source,
        "P3R/Content/L10N/en/Xrd777/UI/Camp/Root/Texture/SPR_UI_Camp.uasset"
    );
    let spr = Spr::from_json(
        &p.read(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json"))
            .unwrap(),
    )
    .unwrap();
    for (label, idx) in ROOT_SPRITE_INDICES {
        let s = root_label_sprite(&spr, idx)
            .unwrap_or_else(|| panic!("missing sprite {idx} for {label}"));
        assert_eq!(
            (s.width, s.height, s.texture.as_deref()),
            (624.0, 144.0, Some("T_UI_Camp_12_texture")),
            "sprite {idx} ({label}) mismatch"
        );
    }
    // Verify System/Config tables are also packed with L10N/en where applicable.
    let sys_entry = p
        .entry(&format!("{CAMP}/Layout/DT_UILayout_CampSystem.json"))
        .expect("DT_UILayout_CampSystem.json missing in pack");
    assert!(sys_entry.source.starts_with("P3R/Content/L10N/en/"));
    let cur_entry = p
        .entry(&format!("{CAMP}/Layout/DT_UITriangularCursor_CampSystem.json"))
        .expect("DT_UITriangularCursor_CampSystem.json missing in pack");
    assert!(cur_entry.source.starts_with("P3R/Content/L10N/en/"));
    let cur = TriangularCursor::from_json(
        &p.read(&format!("{CAMP}/Layout/DT_UITriangularCursor_CampSystem.json"))
            .unwrap(),
    )
    .unwrap();
    assert!(cur.row("SYSTEM_CONFIG_W").is_some());
    assert_eq!(cur.row("SYSTEM_CONIG_W"), None);
    CampParamSystem::from_json(
        &p.read(&format!("{CAMP}/Param/DT_CampParamSystem.json"))
            .unwrap(),
    )
    .unwrap();
    UiLayout::from_json(
        &p.read(&format!("{CAMP}/Layout/DT_UILayout_CampConfig.json"))
            .unwrap(),
    )
    .unwrap();
    UiLayout::from_json(
        &p.read(&format!(
            "{CAMP}/Layout/DT_UILayout_CampConfigTextCollision.json"
        ))
        .unwrap(),
    )
    .unwrap();
}
