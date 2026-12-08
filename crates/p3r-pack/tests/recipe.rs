use std::path::PathBuf;

fn recipe() -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/pack-recipe.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn committed_recipe_lists_makoto_assets() {
    let r = recipe();
    let entries = r["entries"].as_array().unwrap();
    let ids: Vec<&str> = entries.iter().map(|e| e["id"].as_str().unwrap()).collect();
    let models = "Xrd777/Characters/Player/PC0051/Models";
    let anims = "Xrd777/Characters/Player/PC0051/AnmUI";
    let mut want: Vec<String> = ["BaseSkelton", "C002", "F000", "H000"].iter().map(|n| format!("{models}/SK_PC0051_{n}.glb")).collect();
    for n in ["0005_BASE_CampItemStart", "0006_BASE_CampItemLoop", "0003_BASE_CampSkillStart", "0004_BASE_CampSkillLoop"] {
        want.push(format!("{anims}/A_PC0051_UIA{n}.glb"));
    }
    want.push("Astrea/UI/Camp/Param/DT_CampCameraTable.json".into());
    for w in &want {
        assert!(ids.contains(&w.as_str()), "missing {w}");
    }
    for e in entries {
        let from = e["from"].as_str().unwrap();
        assert!(!from.starts_with('/') && !from.split('/').any(|c| c == ".."), "{from}");
        assert_eq!(e["class"], "asset");
        let src = e["source"].as_str().unwrap();
        let id = e["id"].as_str().unwrap();
        if id.starts_with("audio/cues/") {
            assert_eq!(src, id);
        } else if id == "P3R/Config/DefaultInput.ini" {
            assert_eq!(src, "P3R/Config/DefaultInput.ini");
        } else {
            assert!(src.starts_with("P3R/Content/"), "{src}");
        }
    }
}

#[test]
fn committed_recipe_lists_the_root_screen_assets() {
    let r = recipe();
    let entries = r["entries"].as_array().unwrap();
    let ids: Vec<&str> = entries.iter().map(|e| e["id"].as_str().unwrap()).collect();
    let camp = "Xrd777/UI/Camp";
    let mut want: Vec<String> = ["Root/Plg/PLG_UI_Camp", "Root/Texture/SPR_UI_Camp", "Root/Uim/UIM_UI_Camp_In", "Root/Uim/UIM_UI_Camp_Cursor_On", "Layout/DT_UILayout_CampRoot", "Layout/DT_UITriangularCursor_CampRoot", "Param/DT_CampParamTop"].iter().map(|n| format!("{camp}/{n}.json")).collect();
    for i in 0..16 {
        for ext in ["png", "tex.json"] {
            want.push(format!("{camp}/Root/Texture/T_UI_Camp_{i:02}_texture.{ext}"));
        }
    }
    for w in &want {
        assert!(ids.contains(&w.as_str()), "missing {w}");
    }
    // Textures come from the English variant (the footage is English) and say so in their source.
    let tex = entries.iter().find(|e| e["id"] == format!("{camp}/Root/Texture/T_UI_Camp_00_texture.png")).unwrap();
    assert!(tex["source"].as_str().unwrap().starts_with("P3R/Content/L10N/en/"), "{}", tex["source"]);
}
