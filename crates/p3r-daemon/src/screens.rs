//! Scene-to-GPU item conversion, viewport mapping, Root missing sprites, and text specs.
use crate::app::AppError;
use crate::snapshot::SnapshotImage;
use p3r_data::{root_label_sprite, CampParamSkill, Spr, Texture};
use p3r_render::text::TextSpec;
use p3r_render::{Blend, UiItem, UiVertex};
use p3r_ui::{
    config_scene, root_scene, shortcuts_scene, skill_scene, system_scene, ColourOrder, ConfigData,
    ConfigState, CrosshairParams, RootBindings, RootData, RootEntry, RootParams, SceneItem,
    SkillData, SkillState, SystemData, SystemParams, SystemState, TextRun,
};

/// UI canvas the layout tables are written for.
pub const CANVAS: [f32; 2] = [1920.0, 1080.0];

/// Verified `L10N/en/SPR_UI_Camp` sprite indices on `T_UI_Camp_12_texture` for the 4 Root entries
/// absent from `PLG_UI_Camp` (`ui.root_label_sources`).
pub const ROOT_SPRITE_MAP: [(RootEntry, usize); 4] = [
    (RootEntry::Status, 1041),
    (RootEntry::Commu, 1043),
    (RootEntry::System, 1044),
    (RootEntry::Calendar, 1045),
];

/// Canvas pixels per sprite pixel before `LayoutRow::scale` (`1.0`).
/// Measured on `T_UI_Camp_12_texture.png` opaque glyph bboxes (`351x104`, `610x100`, `445x101`,
/// `602x104` px) vs `PLG_UI_Camp` `Skill` (`1149x300.6 * 0.35 = 402.2x105.2` px; height ratio
/// `0.95..0.99`) and verified against footage frame 543 (`SYSTEM` bottom-half IoU peak `0.619` at
/// `1.00 * row.scale` vs `0.297` at `0.65 * row.scale`).
pub const ROOT_SPRITE_UNIT_SCALE: f32 = 1.0;

/// Crosshair placement: placeholders (`skill.crosshair_anchor`): x and mean y measured from the footage's long
/// streaks (699, 170 of 1280x720) scaled to the 1920x1080 canvas; the scale is `GunRefOffset` (150) over the Loop
/// tick's radius (about 25.35 units), an interpretation of the parameter's name, not a measurement.
pub fn placeholder_crosshair(param: &CampParamSkill) -> CrosshairParams {
    CrosshairParams { anchor: [699.0 * 1.5, 170.0 * 1.5], scale: param.gun_offset / 25.35 }
}

/// Placeholders, not measurements: every number is listed in data/unknown.json
/// (`ui.plg_unit_scale`, `ui.root_anchor`, `ui.root_colours`, `render.chosen_constants.m3`).
pub fn placeholder_params() -> RootParams {
    RootParams {
        anchor: [910.0, 420.0],
        plg_unit_scale: 0.35,
        colour_order: ColourOrder::Rgba,
        label_tint: [127, 233, 255, 255],
        label_tint_selected: [255, 255, 255, 255],
        wedge_white: [255, 255, 255, 255],
        wedge_red: [232, 23, 44, 255],
    }
}

/// Polygon bindings identified by spike render (`ui.root_label_sources`); the remaining 4 entries come from
/// `ROOT_SPRITE_MAP` (`L10N/en/SPR_UI_Camp` + `T_UI_Camp_12_texture`).
pub fn identified_bindings() -> RootBindings {
    RootBindings::from_pairs(&[
        (RootEntry::Skill, "Skill"),
        (RootEntry::Item, "Item"),
        (RootEntry::Equip, "Equip"),
        (RootEntry::Persona, "Persona"),
        (RootEntry::Quest, "QUEST"),
    ])
}

/// Canvas to output mapping: fit to height, centred horizontally (`daemon.output_fit`, resolved in M5).
/// Returns the viewport `[x, y, w, h]` in output pixels; the backdrop still covers `[0..out.0, 0..out.1]`.
pub fn fit_viewport(out: (u32, u32)) -> [f32; 4] {
    let s = out.1 as f32 / CANVAS[1];
    let (w, h) = (CANVAS[0] * s, out.1 as f32);
    [(out.0 as f32 - w) / 2.0, 0.0, w, h]
}

/// A quad textured with the desktop snapshot that covers the whole output, in output pixels.
pub fn backdrop_item(snap: &SnapshotImage, out: (u32, u32)) -> UiItem {
    let (w, h) = (out.0 as f32, out.1 as f32);
    let v = |x, y, u, t| UiVertex { pos: [x, y], uv: [u, t], rgba: [255; 4] };
    UiItem {
        vertices: vec![v(0.0, 0.0, 0.0, 0.0), v(w, 0.0, 1.0, 0.0), v(w, h, 1.0, 1.0), v(0.0, h, 0.0, 1.0)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: Texture { width: snap.width, height: snap.height, srgb: false, rgba8: snap.rgba.clone() },
        texture_id: None,
        blend: Blend::Alpha,
    }
}

/// Canvas position to output pixel, for the viewport from `fit_viewport`.
pub fn to_output(pos: [f32; 2], viewport: [f32; 4]) -> [f32; 2] {
    let s = viewport[2] / CANVAS[0];
    [pos[0] * s + viewport[0], pos[1] * s + viewport[1]]
}

fn shape_to_item(shape: &SceneItem, white: &Texture, viewport: [f32; 4]) -> UiItem {
    UiItem {
        vertices: shape
            .vertices
            .iter()
            .map(|v| UiVertex { pos: to_output(v.pos, viewport), uv: v.uv, rgba: v.rgba })
            .collect(),
        indices: shape.indices.clone(),
        texture: white.clone(),
        texture_id: Some(1),
        blend: Blend::Alpha,
    }
}

fn shapes_to_items(shapes: &[SceneItem], white: &Texture, viewport: [f32; 4]) -> Vec<UiItem> {
    shapes.iter().map(|s| shape_to_item(s, white, viewport)).collect()
}

fn maybe_push_banner_bg(items: &mut Vec<UiItem>, banner: Option<&str>, white: &Texture, viewport: [f32; 4]) {
    if banner.is_none() {
        return;
    }
    let p = |x: f32, y: f32| UiVertex {
        pos: to_output([x, y], viewport),
        uv: [0.0, 0.0],
        rgba: [12, 20, 48, 235],
    };
    items.push(UiItem {
        vertices: vec![p(44.0, 980.0), p(1876.0, 980.0), p(44.0, 1040.0), p(1876.0, 1040.0)],
        indices: vec![0, 1, 2, 2, 1, 3],
        texture: white.clone(),
        texture_id: Some(1),
        blend: Blend::Alpha,
    });
}

/// Builds the Root scene GPU items: white and red selection wedges first, then all 9 entry labels in
/// `RootEntry::ALL` order (5 `PLG_UI_Camp` polygons with `texture_id: Some(1)`, 4 `SPR_UI_Camp`
/// sprites on `T_UI_Camp_12_texture` with `texture_id: Some(2)`).
pub fn build_root_items(
    data: &RootData,
    spr: &Spr,
    tex12: &Texture,
    params: &RootParams,
    sel: RootEntry,
    white: &Texture,
    viewport: [f32; 4],
) -> Result<Vec<UiItem>, AppError> {
    let scene = root_scene(data, params, &identified_bindings(), sel).map_err(|e| AppError::Render(e.to_string()))?;
    let mut items = Vec::with_capacity(2 + RootEntry::ALL.len());
    for item in scene.items.iter().filter(|i| i.name.starts_with("wedge_")) {
        items.push(shape_to_item(item, white, viewport));
    }
    for entry in RootEntry::ALL {
        let label_name = format!("label:{}", entry.name());
        if let Some(poly_item) = scene.items.iter().find(|i| i.name == label_name) {
            items.push(shape_to_item(poly_item, white, viewport));
            continue;
        }
        let &(_, spr_idx) = ROOT_SPRITE_MAP
            .iter()
            .find(|(e, _)| *e == entry)
            .ok_or_else(|| AppError::Render(format!("no label source for Root entry {}", entry.name())))?;
        let sprite = root_label_sprite(spr, spr_idx)
            .ok_or_else(|| AppError::Render(format!("missing Root sprite {spr_idx} for {}", entry.name())))?;
        if sprite.texture.as_deref() != Some("T_UI_Camp_12_texture") {
            return Err(AppError::Render(format!(
                "Root sprite {spr_idx} ({}) expected T_UI_Camp_12_texture, got {:?}",
                entry.name(),
                sprite.texture
            )));
        }
        let row_name = entry.layout_row();
        let row = data
            .layout
            .row(&row_name)
            .ok_or_else(|| AppError::Render(format!("missing layout row {row_name}")))?;
        let sprite_scale = row.scale * ROOT_SPRITE_UNIT_SCALE;
        let hw = sprite.width * 0.5 * sprite_scale;
        let hh = sprite.height * 0.5 * sprite_scale;
        let (sin, cos) = row.angle.to_radians().sin_cos();
        let cx = params.anchor[0] + row.x;
        let cy = params.anchor[1] + row.y;
        let tint = if entry == sel { params.label_tint_selected } else { params.label_tint };
        let [u0, v0, u1, v1] = sprite.uv;
        let pt = |lx: f32, ly: f32, uv: [f32; 2]| UiVertex {
            pos: to_output([cx + lx * cos - ly * sin, cy + lx * sin + ly * cos], viewport),
            uv,
            rgba: tint,
        };
        items.push(UiItem {
            vertices: vec![pt(-hw, -hh, [u0, v0]), pt(hw, -hh, [u1, v0]), pt(-hw, hh, [u0, v1]), pt(hw, hh, [u1, v1])],
            indices: vec![0, 1, 2, 2, 1, 3],
            texture: tex12.clone(),
            texture_id: Some(2),
            blend: Blend::Alpha,
        });
    }
    Ok(items)
}

/// Text runs of a scene as specs in output pixels: centred vertically in their box, the selected Skill row
/// scrolling when `marquee_clock` is `Some`, all other runs cut with an ellipsis.
pub fn text_specs(
    runs: &[TextRun],
    viewport: [f32; 4],
    marquee_clock: Option<f32>,
    banner: Option<&str>,
) -> Vec<TextSpec> {
    let s = viewport[2] / CANVAS[0];
    let mut v: Vec<TextSpec> = runs
        .iter()
        .map(|t| {
            let [x, y] = to_output([t.x, t.y + (t.h - t.px * 1.25) / 2.0], viewport);
            TextSpec {
                text: t.text.clone(),
                x,
                y,
                max_width: t.max_width * s,
                px: t.px * s,
                color: t.color,
                marquee_t: marquee_clock.filter(|_| t.role == "row" && t.selected),
            }
        })
        .collect();
    if let Some(m) = banner {
        let [x, y] = to_output([60.0, 992.0], viewport);
        v.push(TextSpec {
            text: m.to_string(),
            x,
            y,
            max_width: 1800.0 * s,
            px: 30.0 * s,
            color: [255, 214, 122, 255],
            marquee_t: None,
        });
    }
    v
}

pub fn build_skill_items(
    state: &SkillState,
    data: &SkillData,
    clock: f32,
    loop_t: f32,
    banner: Option<&str>,
    white: &Texture,
    viewport: [f32; 4],
) -> Result<(Vec<UiItem>, Vec<TextSpec>), AppError> {
    let scene = skill_scene(state, data, clock, loop_t).map_err(|e| AppError::Render(e.to_string()))?;
    let mut items = shapes_to_items(&scene.shapes, white, viewport);
    maybe_push_banner_bg(&mut items, banner, white, viewport);
    let specs = text_specs(&scene.texts, viewport, Some(clock), banner);
    Ok((items, specs))
}

pub fn build_system_items(
    state: &SystemState,
    data: &SystemData,
    params: &SystemParams,
    banner: Option<&str>,
    white: &Texture,
    viewport: [f32; 4],
) -> Result<(Vec<UiItem>, Vec<TextSpec>), AppError> {
    let scene = system_scene(state, data, params).map_err(|e| AppError::Render(e.to_string()))?;
    let mut items = shapes_to_items(&scene.shapes, white, viewport);
    maybe_push_banner_bg(&mut items, banner, white, viewport);
    let specs = text_specs(&scene.texts, viewport, None, banner);
    Ok((items, specs))
}

pub fn build_config_items(
    state: &ConfigState,
    data: &ConfigData,
    banner: Option<&str>,
    white: &Texture,
    viewport: [f32; 4],
) -> Result<(Vec<UiItem>, Vec<TextSpec>), AppError> {
    let scene = config_scene(state, data).map_err(|e| AppError::Render(e.to_string()))?;
    let mut items = shapes_to_items(&scene.shapes, white, viewport);
    maybe_push_banner_bg(&mut items, banner, white, viewport);
    let specs = text_specs(&scene.texts, viewport, None, banner);
    Ok((items, specs))
}

pub fn build_shortcuts_items(
    data: &ConfigData,
    banner: Option<&str>,
    white: &Texture,
    viewport: [f32; 4],
) -> Result<(Vec<UiItem>, Vec<TextSpec>), AppError> {
    let scene = shortcuts_scene(data).map_err(|e| AppError::Render(e.to_string()))?;
    let mut items = shapes_to_items(&scene.shapes, white, viewport);
    maybe_push_banner_bg(&mut items, banner, white, viewport);
    let specs = text_specs(&scene.texts, viewport, None, banner);
    Ok((items, specs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_data::{AnimType, CampParamSystem, Plg, SystemSlot, TriangularCursor, UiLayout};

    fn root_test_fixture() -> (RootData, Spr, Texture, Texture) {
        let poly = |name: &str| {
            format!(
                r#"{{"Vertices":[{{"X":-10.0,"Y":-5.0,"Z":0.0}},{{"X":10.0,"Y":-5.0,"Z":0.0}},{{"X":0.0,"Y":5.0,"Z":0.0}}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"{name}","MinX":-10.0,"MinY":-5.0,"MaxX":10.0,"MaxY":5.0}}"#
            )
        };
        let polys: Vec<String> = ["Skill", "Item", "Equip", "Persona", "QUEST"].into_iter().map(poly).collect();
        let plg_json = format!(r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#, polys.join(","));
        let plg = Plg::from_json(plg_json.as_bytes()).unwrap();

        let mut layout_rows = String::new();
        let mut cursor_rows = String::new();
        for (i, e) in RootEntry::ALL.iter().enumerate() {
            let y = i as f32 * 50.0;
            let ang = if *e == RootEntry::System { 10.0 } else { 0.0 };
            layout_rows += &format!(r#""{}":{{"X":10.0,"Y":{y},"Angle":{ang},"Scale":0.6}},"#, e.layout_row());
            let p = e.cursor_row();
            cursor_rows += &format!(r#""{p}_W":{{"X0":0.0,"Y0":0.0,"X1":10.0,"Y1":0.0,"X2":0.0,"Y2":10.0}},"{p}_R":{{"X0":0.0,"Y0":0.0,"X1":8.0,"Y1":0.0,"X2":0.0,"Y2":8.0}},"#);
        }
        let tbl = |s: &str| format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#, s.trim_end_matches(','));
        let layout = UiLayout::from_json(tbl(&layout_rows).as_bytes()).unwrap();
        let cursors = TriangularCursor::from_json(tbl(&cursor_rows).as_bytes()).unwrap();

        let mut spr_entries = Vec::new();
        for i in 0..=1045 {
            if matches!(i, 1041 | 1043 | 1044 | 1045) {
                spr_entries.push(r#"{"Width":624.0,"Height":144.0,"U0":0.1,"V0":0.2,"U1":0.4,"V1":0.35,"Texture":{"ObjectName":"Texture2D'T_UI_Camp_12_texture'"},"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#.to_string());
            } else {
                spr_entries.push(r#"{"Width":0.0,"Height":0.0,"U0":0.0,"V0":0.0,"U1":0.0,"V1":0.0,"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#.to_string());
            }
        }
        let spr_json = format!(
            r#"{{"exports":[{{"Type":"SprAsset","Properties":{{"mTexArray":[{{"ObjectName":"Texture2D'T_UI_Camp_12_texture'"}}],"SprDatas":[{{"Key":"0","Value":{{"SprDatas":[{}]}}}}]}}}}]}}"#,
            spr_entries.join(",")
        );
        let spr = Spr::from_json(spr_json.as_bytes()).unwrap();
        let tex12 = Texture { width: 2, height: 2, srgb: true, rgba8: vec![255; 16] };
        let white = Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] };
        (RootData { plg, layout, cursors }, spr, tex12, white)
    }

    #[test]
    fn root_items_draw_wedges_then_all_9_labels_in_order_with_sprites_for_missing_4() {
        let (data, spr, tex12, white) = root_test_fixture();
        let params = placeholder_params();
        let vp = fit_viewport((1920, 1080));
        let items = build_root_items(&data, &spr, &tex12, &params, RootEntry::System, &white, vp).unwrap();
        assert_eq!(items.len(), 11, "2 wedges + 9 labels");
        assert_eq!(items[0].texture_id, Some(1));
        assert_eq!(items[1].texture_id, Some(1));
        // Order of the 9 labels corresponds to RootEntry::ALL:
        // 0..3 Skill, Item, Equip, Persona -> PLG (id 1); 4 Status -> Sprite (id 2); 5 Quest -> PLG (id 1); 6..8 Commu, Calendar, System -> Sprite (id 2).
        let ids: Vec<Option<u64>> = items[2..].iter().map(|i| i.texture_id).collect();
        assert_eq!(ids, vec![Some(1), Some(1), Some(1), Some(1), Some(2), Some(1), Some(2), Some(2), Some(2)]);
        // Unselected sprite Status (index 2 + 4 = 6) uses label_tint; selected System (index 2 + 8 = 10) uses label_tint_selected.
        assert_eq!(items[6].vertices[0].rgba, params.label_tint);
        assert_eq!(items[10].vertices[0].rgba, params.label_tint_selected);
        // Sprite UV matches sprite.uv [0.1, 0.2, 0.4, 0.35].
        assert_eq!(items[6].vertices[0].uv, [0.1, 0.2]);
        assert_eq!(items[6].vertices[3].uv, [0.4, 0.35]);
        // Rotated System quad centre matches params.anchor + (10, 400).
        let cx = items[10].vertices.iter().map(|v| v.pos[0]).sum::<f32>() / 4.0;
        let cy = items[10].vertices.iter().map(|v| v.pos[1]).sum::<f32>() / 4.0;
        assert!((cx - (params.anchor[0] + 10.0)).abs() < 1e-3);
        assert!((cy - (params.anchor[1] + 400.0)).abs() < 1e-3);
    }

    #[test]
    fn text_specs_handles_marquee_only_when_clock_present_and_adds_banner() {
        let runs = vec![
            TextRun { role: "row", text: "Selected".into(), x: 100.0, y: 200.0, max_width: 400.0, h: 60.0, px: 30.0, color: [255; 4], selected: true },
            TextRun { role: "system_item", text: "CONFIG".into(), x: 100.0, y: 300.0, max_width: 400.0, h: 50.0, px: 40.0, color: [255; 4], selected: true },
        ];
        let vp = fit_viewport((1920, 1080));
        let skill_specs = text_specs(&runs, vp, Some(1.5), Some("boom"));
        assert_eq!(skill_specs.len(), 3);
        assert_eq!(skill_specs[0].marquee_t, Some(1.5));
        assert_eq!(skill_specs[1].marquee_t, None);
        assert_eq!(skill_specs[2].text, "boom");
        assert_eq!(skill_specs[2].x, 60.0);
        assert_eq!(skill_specs[2].y, 992.0);

        let sys_specs = text_specs(&runs, vp, None, None);
        assert_eq!(sys_specs.len(), 2);
        assert_eq!(sys_specs[0].marquee_t, None);
    }

    fn system_test_fixture() -> (SystemData, Texture) {
        let poly = |name: &str| {
            format!(
                r#"{{"Vertices":[{{"X":-10.0,"Y":-5.0,"Z":0.0}},{{"X":10.0,"Y":-5.0,"Z":0.0}},{{"X":0.0,"Y":5.0,"Z":0.0}}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"{name}","MinX":-10.0,"MinY":-5.0,"MaxX":10.0,"MaxY":5.0}}"#
            )
        };
        let polys: Vec<String> = ["blue", "white", "SYSTEM"].into_iter().map(poly).collect();
        let plg_json = format!(
            r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#,
            polys.join(",")
        );
        let plg = Plg::from_json(plg_json.as_bytes()).unwrap();

        let mut layout_rows = String::new();
        let mut cursor_rows = String::new();
        for (i, slot) in SystemSlot::ALL.iter().enumerate() {
            let y = i as f32 * 70.0;
            layout_rows += &format!(
                r#""{}":{{"X":0.0,"Y":{y},"Angle":0.0,"Scale":1.0}},"{}":{{"X":0.0,"Y":{y},"Angle":0.0,"Scale":0.65}},"{}":{{"X":1626.0,"Y":933.0,"Angle":0.0,"Scale":1.0}},"#,
                slot.on_row(),
                slot.off_row(),
                slot.help_row(),
            );
            let p = slot.cursor_prefix();
            cursor_rows += &format!(
                r#""{p}_W":{{"X0":0.0,"Y0":0.0,"X1":10.0,"Y1":0.0,"X2":0.0,"Y2":10.0}},"{p}_R":{{"X0":0.0,"Y0":0.0,"X1":8.0,"Y1":0.0,"X2":0.0,"Y2":8.0}},"#
            );
        }
        let tbl = |s: &str| format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#, s.trim_end_matches(','));
        let layout = UiLayout::from_json(tbl(&layout_rows).as_bytes()).unwrap();
        let cursors = TriangularCursor::from_json(tbl(&cursor_rows).as_bytes()).unwrap();
        let param = CampParamSystem {
            in_menu_dist: -50.0,
            ao_ita_anim: AnimType::CurveUp2,
            ao_ita_frame: 12,
            ao_ita_wait: 0,
            title_anim: AnimType::CurveUp2,
            title_frame: 12,
            title_wait: 0,
            cursor_on_text_scale: [[1.0, 1.0]; 7],
            cursor_on_cursor_scale: [[1.0, 1.0]; 7],
            cursor_on_cursor_angle: [0.0; 7],
        };
        let white = Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] };
        (SystemData { plg, layout, cursors, param }, white)
    }

    #[test]
    fn banner_does_not_overlap_system_help_bar() {
        let (data, white) = system_test_fixture();
        let state = SystemState::new();
        let params = SystemParams::default();
        let vp = fit_viewport((1920, 1080));

        let scene = system_scene(&state, &data, &params).unwrap();
        let help_bar = scene.shapes.iter().find(|s| s.name == "system:help_bar").unwrap();
        let help_max_y = help_bar.vertices.iter().map(|v| v.pos[1]).fold(f32::NEG_INFINITY, f32::max);
        assert_eq!(help_max_y, 969.0);

        let (items_without, _) = build_system_items(&state, &data, &params, None, &white, vp).unwrap();
        let (items, specs) = build_system_items(&state, &data, &params, Some("Lock failed"), &white, vp).unwrap();
        assert_eq!(items.len(), items_without.len() + 1);

        let banner_bg = items.last().unwrap();
        let banner_y0 = banner_bg.vertices.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
        let banner_y1 = banner_bg.vertices.iter().map(|v| v.pos[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!(
            banner_y0 > help_max_y,
            "banner y0 ({banner_y0}) must be strictly greater than system:help_bar max y ({help_max_y})"
        );
        assert!(banner_y1 <= 1080.0, "banner y1 ({banner_y1}) must stay inside 1080.0");

        let banner_spec = specs.last().unwrap();
        assert_eq!(banner_spec.text, "Lock failed");
        assert!(banner_spec.y >= 980.0, "banner TextSpec.y ({}) must be >= 980.0", banner_spec.y);
        assert!(
            banner_spec.y + banner_spec.px * 1.25 <= 1080.0,
            "banner text must stay inside 1080.0"
        );
    }
}
