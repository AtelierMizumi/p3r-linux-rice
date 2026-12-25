//! The Makoto outline takes its colour and widths from `MI_PC0051_OlOpCamp` as extracted:
//! no darkening factor, no invented minimum width, no fallback when a parameter is missing.

use p3r_data::MaterialInstance;
use p3r_render::hero_pass::{camp_light_offset, is_outline_material, outline_params, OutlineParams};
use std::collections::BTreeMap;

fn outline_material(scalars: &[(&str, f32)], colors: &[(&str, [f32; 4])]) -> MaterialInstance {
    MaterialInstance {
        name: "MI_PC0051_OlOpCamp".into(),
        parent: "MM_CH_CampOutline_OpMk".into(),
        scalars: scalars
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<BTreeMap<_, _>>(),
        colors: colors
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<BTreeMap<_, _>>(),
        textures: BTreeMap::new(),
        shading_model: None,
    }
}

#[test]
fn outline_uses_extracted_fill_colour_and_widths_without_clamps() {
    // Values as extracted for MI_PC0051_OlOpCamp (LineWidth* in centimetres).
    let m = outline_material(
        &[("LineWidthNear", 0.05), ("LineWidthFar", 0.65)],
        &[("FillColor", [0.468262, 0.550695, 0.65625, 1.0])],
    );
    let p: OutlineParams = outline_params(&m).expect("complete outline material");
    assert_eq!(p.color_linear, [0.468262, 0.550695, 0.65625]);
    assert!(
        (p.near_width_m - 0.0005).abs() < 1e-9,
        "near {}",
        p.near_width_m
    );
    assert!(
        (p.far_width_m - 0.0065).abs() < 1e-9,
        "far {}",
        p.far_width_m
    );
}

#[test]
fn outline_refuses_missing_parameters_instead_of_defaulting() {
    let no_colour = outline_material(&[("LineWidthNear", 0.05), ("LineWidthFar", 0.65)], &[]);
    let err = outline_params(&no_colour).unwrap_err().to_string();
    assert!(err.contains("FillColor"), "{err}");

    let no_far = outline_material(
        &[("LineWidthNear", 0.05)],
        &[("FillColor", [0.5, 0.5, 0.5, 1.0])],
    );
    let err = outline_params(&no_far).unwrap_err().to_string();
    assert!(err.contains("LineWidthFar"), "{err}");
}

#[test]
fn outline_unknowns_are_recorded_and_current() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/unknown.json");
    let text = std::fs::read_to_string(p).unwrap();
    let entry = |id: &str| -> String {
        let start = text
            .find(&format!("\"id\": \"{id}\""))
            .unwrap_or_else(|| panic!("missing {id}"));
        let end = text[start..].find('}').map(|e| start + e).unwrap();
        text[start..end].to_string()
    };
    for id in ["outline.distance_curve", "outline.section_rule", "outline.composite"] {
        assert!(entry(id).contains("\"question\""), "{id} has no question");
    }
    // M7 draws a hand-written outline, so the entry must not claim that none is drawn.
    assert!(!entry("shader.outline_not_rendered").contains("no outline is drawn"));
}

#[test]
fn only_the_models_own_outline_geometry_is_a_line() {
    // Hair, jacket, cables and ties are flat shapes in the game: a line around them is ours, not the artist's.
    assert!(is_outline_material("MI_PC0051_OlOpCamp"));
    for flat in [
        "MI_PC0051_H000_00_CaRtOp",
        "MI_PC0051_H000_00_CaBaOp",
        "MI_PC0051_C002_00_CaRtOp",
        "MI_PC0051_C002_00_CaBaOp",
        "MI_PC0051_C002_03_CaFiOp",
        "MI_PC0051_C002_01_CaFiOpTxRs",
        "MI_PC0051_F000_00_CaBaOp",
        "MI_PC0051_F000_00_CaEyOp",
    ] {
        assert!(!is_outline_material(flat), "{flat}");
    }
}

#[test]
fn each_screen_has_the_games_light_offset() {
    // DT_CampParamCommon LightVecOfs*: R right, G up, B forward; ours looks down -Z.
    assert_eq!(camp_light_offset("Top").to_array(), [0.019, 0.2, -0.8]);
    assert_eq!(camp_light_offset("Item").to_array(), [0.0, 0.0, -0.0]);
    assert_eq!(camp_light_offset("Status").to_array(), [0.030713, 1.0, -0.029557]);
}
