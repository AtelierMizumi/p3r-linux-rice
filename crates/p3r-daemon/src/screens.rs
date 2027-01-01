//! Scene-to-GPU item conversion, viewport mapping, Root missing sprites, and text specs.
use crate::app::AppError;
use crate::party::Party;
use p3r_render::{CardPose, GlassFace};
use p3r_ui::detail::{Detail, Move as Turned};
use p3r_ui::stats::Move;
use p3r_ui::MEMBERS;
use crate::policy::Screen;
use crate::snapshot::SnapshotImage;
use p3r_data::{
    root_label_sprite, CampCameraTable, CampCharaLookAdjust, CampCharaLookAdjustEntry,
    CampParamSkill, CampParamTop, Clip, Pack, Spr, Sprite, Texture, Uim,
};
use crate::icon_sheet::IconSheet;
use crate::sheet::Sheet;
use crate::crisp::crisp;
use p3r_render::text::{Align, TextSpec};
use p3r_render::camp_light::{bake_water_light, shard_mask, shard_quad, shard_rows, shard_sheet, shard_window, ShardOn, ShardRow, ShardWindow, WATER_LIGHT_FRAMES};
use p3r_render::{
    BackdropParams, BackdropPass, BackdropTextures, Blend, HeroAssets, HeroBlitParams, HeroCamera,
    HeroPass, StencilMode, UiItem, UiVertex, FLAT_U,
};
use p3r_ui::art::{sprite, SHADOW_GREY};
use p3r_ui::{
    camp_scene, plg_shape, Art, Piece, SpriteAt, config_scene, root_scene, root_vfx_scene, shortcuts_scene, skill_scene,
    system_scene, CampScreenKind, CampState, ColourOrder, ConfigState,
    CrosshairParams, RootAnimClock, RootBindings, RootCursorAnim, RootData, RootEntry, RootParams,
    RootStatusText, SceneItem, SkillData, SkillState, SystemData, SystemParams, SystemState,
    TextRun, };
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::collections::HashMap;
use std::sync::Arc;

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

/// Root parameters: anchor and unit scale remain chosen placeholders (`ui.plg_unit_scale`, `ui.root_anchor`),
/// while tints use the footage-measured clusters from `data/measured/reference-frames.json` (`measured.ui.colours`
/// frame 543: unselected cyan `[106,248,253]`, selected label red `[254,0,0]`, foreground white wedge `[255,255,255]`;
/// and `measured.config.row_bounds` / crimson rim `[250,29,73]`).
pub fn placeholder_params() -> RootParams {
    RootParams {
        anchor: [910.0, 420.0],
        plg_unit_scale: 0.35,
        colour_order: ColourOrder::Rgba,
        label_tint: [106, 248, 253, 255],
        label_tint_selected: [254, 0, 0, 255],
        wedge_white: [255, 255, 255, 255],
        wedge_red: [250, 29, 73, 255],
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

/// Canvas to output mapping: the whole canvas, as large as it fits, in the middle (`daemon.output_fit`).
/// Returns the viewport `[x, y, w, h]` in output pixels; the backdrop still covers `[0..out.0, 0..out.1]`, and planes that
/// end at the rim of the canvas go on to the rim of the screen (`reach_the_rim`).
pub fn fit_viewport(out: (u32, u32)) -> [f32; 4] {
    let s = (out.0 as f32 / CANVAS[0]).min(out.1 as f32 / CANVAS[1]);
    let (w, h) = (CANVAS[0] * s, CANVAS[1] * s);
    [(out.0 as f32 - w) / 2.0, (out.1 as f32 - h) / 2.0, w, h]
}

/// On a screen that is not 16:9 a plane cut off at the rim of the canvas goes on along its own edges to the rim of the
/// screen. Only plain polygons, whose corners stand in order; everything else keeps its place, and so does what is named
/// `far:`, which is drawn beyond every rim.
fn reach_the_rim(shape: &SceneItem, viewport: [f32; 4]) -> Vec<[f32; 2]> {
    let mut pos: Vec<[f32; 2]> = shape.vertices.iter().map(|v| v.pos).collect();
    let n = pos.len();
    let s = viewport[2] / CANVAS[0];
    let fan = (3..=48).contains(&n) && shape.indices.len() == 3 * (n - 2) && shape.indices.chunks_exact(3).enumerate().all(|(i, t)| t == [0, i as u32 + 1, i as u32 + 2]);
    if s <= 0.0 || n < 3 || shape.name.starts_with("far:") {
        return pos;
    }
    if !fan {
        // The disc of the System page and its rim end a little above the canvas and to the right of it; there they go on
        // straight.
        if ["camp_plg:blue", "camp_plg:white"].contains(&shape.name.as_str()) {
            let up = -viewport[1] / s;
            let top = pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            pos.iter_mut().filter(|p| top > up && p[1] - top < 6.0).for_each(|p| p[1] = up);
            let side = CANVAS[0] + viewport[0] / s;
            let right = pos.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
            pos.iter_mut().filter(|p| right < side && right - p[0] < 6.0).for_each(|p| p[0] = side);
        }
        return pos;
    }
    for axis in [0, 1] {
        let room = viewport[axis] / s;
        if room < 0.5 {
            continue;
        }
        let from = pos.clone();
        for (low, rim) in [(true, 0.0), (false, CANVAS[axis])] {
            // A leaning bar has one corner at the rim and the other a few pixels off: both belong to its end.
            let touches = from.iter().any(|p| (p[axis] - rim).abs() < 8.0 && if low { p[axis] <= rim + 0.01 } else { p[axis] >= rim - 0.01 });
            let slack = if touches && n == 4 { 12.0 } else { 0.01 };
            let out = |p: [f32; 2]| if low { p[axis] <= rim + slack } else { p[axis] >= rim - slack };
            let goal = if low { rim - room } else { rim + room };
            for i in (0..n).filter(|i| out(from[*i])) {
                let v = from[i];
                let (a, b) = (from[(i + n - 1) % n], from[(i + 1) % n]);
                if (low && v[axis] <= goal) || (!low && v[axis] >= goal) {
                    continue; // it is there already
                }
                let other = 1 - axis;
                pos[i][axis] = goal;
                match (out(a), out(b)) {
                    (true, true) => {}
                    (false, false) => pos[i] = v, // a tip that only touches the rim
                    (a_out, _) => {
                        let inner = if a_out { b } else { a };
                        pos[i][other] = v[other] + (v[other] - inner[other]) * (goal - v[axis]) / (v[axis] - inner[axis]);
                    }
                }
            }
        }
    }
    pos
}

/// Converts a captured `SnapshotImage` into a shareable `Arc<Texture>` (avoids per-frame pixel clones).
pub fn snapshot_texture(snap: SnapshotImage) -> Arc<Texture> {
    Arc::new(Texture {
        width: snap.width,
        height: snap.height,
        srgb: false,
        rgba8: snap.rgba,
    })
}

/// A quad textured with a cached desktop snapshot (`texture_id: Some(id)`) covering the whole output.
pub fn backdrop_item_cached(tex: &Arc<Texture>, texture_id: Option<u64>, out: (u32, u32)) -> UiItem {
    let (w, h) = (out.0 as f32, out.1 as f32);
    let v = |x, y, u, t| UiVertex { pos: [x, y], uv: [u, t], rgba: [255; 4] };
    UiItem {
        vertices: vec![v(0.0, 0.0, 0.0, 0.0), v(w, 0.0, 1.0, 0.0), v(w, h, 1.0, 1.0), v(0.0, h, 0.0, 1.0)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: Arc::clone(tex),
        texture_id,
        blend: Blend::Alpha,
        stencil: StencilMode::None,
    }
}

/// A quad textured with the desktop snapshot that covers the whole output, in output pixels.
pub fn backdrop_item(snap: &SnapshotImage, out: (u32, u32)) -> UiItem {
    let tex = Arc::new(Texture {
        width: snap.width,
        height: snap.height,
        srgb: false,
        rgba8: snap.rgba.clone(),
    });
    backdrop_item_cached(&tex, None, out)
}

/// Canvas position to output pixel, for the viewport from `fit_viewport`.
pub fn to_output(pos: [f32; 2], viewport: [f32; 4]) -> [f32; 2] {
    let s = viewport[2] / CANVAS[0];
    [pos[0] * s + viewport[0], pos[1] * s + viewport[1]]
}

/// GPU cache IDs for M8 Root textures (distinct from `white=1`, `tex12=2`, font atlas `1<<40`, and pass IDs).
pub const ROOT_TEX00_ID: u64 = 100;
pub const ROOT_TEX03_ID: u64 = 101;
pub const ROOT_TEX04_ID: u64 = 102;
pub const ROOT_TEX05_ID: u64 = 103;
/// The four masks of the glass follow each other from here.
pub const SHARD_MASK_ID: u64 = 107;
pub const SHEET_ID: u64 = 106;
pub const CLASSROOM_ID: u64 = 108;
/// Plus the generation of the sheet of application pictures.
pub const ICONS_ID_BASE: u64 = 1 << 58;

/// Pixels of an application's picture on an output.
pub fn icon_px(viewport: [f32; 4]) -> u32 {
    (p3r_ui::ICON_SIDE * viewport[2] / CANVAS[0]).round().clamp(8.0, 256.0) as u32
}

fn shape_to_item_stencil(
    shape: &SceneItem,
    white: &Arc<Texture>,
    viewport: [f32; 4],
    stencil: StencilMode,
) -> UiItem {
    // The sinking words are twenty thousand corners each and always aslant: no edge of theirs is level.
    let loose = shape.name.starts_with("sinking:");
    let corners = if loose { shape.vertices.iter().map(|v| v.pos).collect() } else { reach_the_rim(shape, viewport) };
    let mut vertices: Vec<UiVertex> = shape.vertices.iter().zip(corners).map(|(v, p)| UiVertex { pos: to_output(p, viewport), uv: v.uv, rgba: v.rgba }).collect();
    if !loose {
        snap_upright(&mut vertices);
    }
    UiItem {
        vertices,
        indices: shape.indices.to_vec(),
        texture: Arc::clone(white),
        texture_id: Some(1),
        blend: Blend::Alpha,
        stencil,
    }
}

/// Puts the level top and bottom and the upright sides of a shape on whole pixels, so they are sharp and not a blurred
/// row of half-covered ones. Slanted and round edges keep their place; a thin bar keeps at least one pixel.
fn snap_upright(vertices: &mut [UiVertex]) {
    for axis in [0, 1] {
        let (lo, hi) = vertices.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v.pos[axis]), h.max(v.pos[axis])));
        let is = |v: &UiVertex, at: f32| (v.pos[axis] - at).abs() < 0.01;
        // An edge is two corners at the same height, some way apart.
        let edge = |at: f32| {
            let across = |f: fn(f32, f32) -> f32, from: f32| vertices.iter().filter(|v| is(v, at)).map(|v| v.pos[1 - axis]).fold(from, f);
            across(f32::max, f32::MIN) - across(f32::min, f32::MAX) > 2.0
        };
        let (low, high) = (edge(lo), edge(hi));
        let to_lo = lo.round();
        let to_hi = if low { hi.round().max(to_lo + 1.0) } else { hi.round() };
        for v in vertices.iter_mut() {
            if high && is(v, hi) {
                v.pos[axis] = to_hi;
            } else if low && is(v, lo) {
                v.pos[axis] = to_lo;
            }
        }
    }
}

fn shape_to_item(shape: &SceneItem, white: &Arc<Texture>, viewport: [f32; 4]) -> UiItem {
    // The large words of a menu are the same list in every frame once they stand.
    if shape.vertices.len() < 300 {
        return shape_to_item_stencil(shape, white, viewport, StencilMode::None);
    }
    type Known = HashMap<(usize, usize, [u32; 4]), (SceneItem, UiItem)>;
    thread_local!(static KNOWN: RefCell<Known> = RefCell::default());
    let key = (shape.vertices.address(), shape.indices.address(), viewport.map(f32::to_bits));
    KNOWN.with_borrow_mut(|known| {
        if known.len() > 60 {
            known.clear();
        }
        // The shape is kept with it, so that its address stays its own.
        known.entry(key).or_insert_with(|| (shape.clone(), shape_to_item_stencil(shape, white, viewport, StencilMode::None))).1.clone()
    })
}

fn shapes_to_items(shapes: &[SceneItem], white: &Arc<Texture>, viewport: [f32; 4]) -> Vec<UiItem> {
    joined(crisp(shapes.iter(), viewport, |s| shape_to_item(s, white, viewport)).into_iter())
}

/// Joins flat pieces drawn one after the other in the same way. Each item gets two buffers of its own in every frame, so
/// many small ones cost far more than their triangles. The order of the triangles, and so the picture, stays.
fn joined(items: impl Iterator<Item = UiItem>) -> Vec<UiItem> {
    let mut out: Vec<UiItem> = Vec::new();
    for i in items {
        match out.last_mut() {
            Some(o) if i.texture_id.is_some() && o.texture_id == i.texture_id && o.blend == i.blend && o.stencil == i.stencil => {
                let first = o.vertices.len() as u32;
                o.vertices.extend(i.vertices);
                o.indices.extend(i.indices.iter().map(|k| first + k));
            }
            _ => out.push(i),
        }
    }
    out
}

fn canvas_rect_item(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    rgba: [u8; 4],
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> UiItem {
    let p = |x: f32, y: f32| UiVertex {
        pos: to_output([x, y], viewport),
        uv: [0.0, 0.0],
        rgba,
    };
    UiItem {
        vertices: vec![p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1)],
        indices: vec![0, 1, 2, 2, 1, 3],
        texture: Arc::clone(white),
        texture_id: Some(1),
        blend: Blend::Alpha,
        stencil: StencilMode::None,
    }
}

fn maybe_push_banner_bg(items: &mut Vec<UiItem>, banner: Option<&str>, white: &Arc<Texture>, viewport: [f32; 4]) {
    if banner.is_none() {
        return;
    }
    items.push(canvas_rect_item(44.0, 980.0, 1876.0, 1040.0, [12, 20, 48, 235], white, viewport));
}

pub fn root_entry_hint(entry: RootEntry) -> &'static str {
    match entry {
        RootEntry::Skill => "Search apps, windows and pages",
        RootEntry::Item => "View the clipboard and recent files",
        RootEntry::Equip => "Set sound, displays and Bluetooth",
        RootEntry::Persona => "Switch windows and workspaces",
        RootEntry::Status => "Check how the machine is doing",
        RootEntry::Quest => "Check tasks, services and packages",
        RootEntry::Commu => "Connect to a network",
        RootEntry::Calendar => "View the calendar and the moon",
        RootEntry::System => "Settings, lock, sleep and shut down",
    }
}

/// Translucent P3R navy scrim drawn between the desktop snapshot and Root geometry.
pub fn build_root_scrim(white: &Arc<Texture>, viewport: [f32; 4]) -> UiItem {
    canvas_rect_item(0.0, 0.0, CANVAS[0], CANVAS[1], [9, 18, 48, 136], white, viewport)
}

/// Bottom Root context bar + optional error banner drawn on top of Root labels.
pub fn build_root_hud(
    sel: RootEntry,
    banner: Option<&str>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> (Vec<UiItem>, Vec<TextSpec>) {
    let mut items = Vec::new();
    let mut runs = Vec::new();
    if banner.is_some() {
        maybe_push_banner_bg(&mut items, banner, white, viewport);
    } else {
        items.push(canvas_rect_item(44.0, 1014.0, 1876.0, 1060.0, [12, 22, 56, 228], white, viewport));
        items.push(canvas_rect_item(44.0, 1014.0, 1876.0, 1016.0, [106, 248, 253, 255], white, viewport));
        runs.push(TextRun {
            role: "root_hint",
            text: root_entry_hint(sel).to_string(),
            x: 68.0,
            y: 1018.0,
            max_width: 1120.0,
            h: 40.0,
            px: 24.0,
            color: [106, 248, 253, 255],
            selected: false,
        });
        runs.push(TextRun {
            role: "root_controls",
            text: "Up/Down: Select   Enter: Open   Esc: Close".to_string(),
            x: 1260.0,
            y: 1018.0,
            max_width: 590.0,
            h: 40.0,
            px: 22.0,
            color: [232, 246, 255, 255],
            selected: false,
        });
    }
    let specs = text_specs(&runs, viewport, None, banner);
    (items, specs)
}

/// Builds the Root scene GPU items: white and red selection wedges first, then all 9 entry labels in
/// `RootEntry::ALL` order (5 `PLG_UI_Camp` polygons with `texture_id: Some(1)`, 4 `SPR_UI_Camp`
/// sprites on `T_UI_Camp_12_texture` with `texture_id: Some(2)`).
pub fn build_root_items(
    data: &RootData,
    spr: &Spr,
    tex12: &Arc<Texture>,
    params: &RootParams,
    sel: RootEntry,
    white: &Arc<Texture>,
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
            texture: Arc::clone(tex12),
            texture_id: Some(2),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        });
    }
    Ok(items)
}

fn centered_sprite_item(
    sprite: &Sprite,
    center: [f32; 2],
    scale_x: f32,
    scale_y: f32,
    angle_deg: f32,
    rgba: [u8; 4],
    stencil: StencilMode,
    tex: &Arc<Texture>,
    tex_id: u64,
    viewport: [f32; 4],
) -> UiItem {
    let hw = sprite.width * 0.5 * scale_x;
    let hh = sprite.height * 0.5 * scale_y;
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    let [u0, v0, u1, v1] = sprite.uv;
    let pt = |lx: f32, ly: f32, uv: [f32; 2]| UiVertex {
        pos: to_output([center[0] + lx * cos - ly * sin, center[1] + lx * sin + ly * cos], viewport),
        uv,
        rgba,
    };
    UiItem {
        vertices: vec![pt(-hw, -hh, [u0, v0]), pt(hw, -hh, [u1, v0]), pt(-hw, hh, [u0, v1]), pt(hw, hh, [u1, v1])],
        indices: vec![0, 1, 2, 2, 1, 3],
        texture: Arc::clone(tex),
        texture_id: Some(tex_id),
        blend: Blend::Alpha,
        stencil,
    }
}

fn require_sprite<'a>(spr: &'a Spr, idx: usize, expected_tex: &str, label: &str) -> Result<&'a Sprite, AppError> {
    let sprite = root_label_sprite(spr, idx)
        .ok_or_else(|| AppError::Render(format!("missing Root sprite {idx} ({label})")))?;
    if sprite.texture.as_deref() != Some(expected_tex) {
        return Err(AppError::Render(format!(
            "Root sprite {idx} ({label}) expected {expected_tex}, got {:?}",
            sprite.texture
        )));
    }
    Ok(sprite)
}

/// Crisp M8 Root VFX textures, entrance timings, and UIM bounce curves loaded once from `Pack`.
pub struct RootVfxAssets {
    pub tex00: Arc<Texture>,
    pub tex03: Arc<Texture>,
    pub tex04: Arc<Texture>,
    pub tex05: Arc<Texture>,
    pub param_top: CampParamTop,
    pub cursor_anim: RootCursorAnim,
}

impl RootVfxAssets {
    pub fn load(pack: &Pack) -> Result<Self, AppError> {
        let root_dir = "Xrd777/UI/Camp/Root";
        let load_uim = |name: &str| -> Result<Uim, AppError> {
            let path = format!("{root_dir}/Uim/{name}");
            let bytes = pack.read(&path).map_err(|e| AppError::Pack(format!("{path}: {e}")))?;
            Uim::from_json(&bytes).map_err(|e| AppError::Pack(format!("{path}: {e}")))
        };
        let top_bytes = pack
            .read("Xrd777/UI/Camp/Param/DT_CampParamTop.json")
            .map_err(|e| AppError::Pack(e.to_string()))?;
        Ok(Self {
            tex00: Arc::new(load_tex(pack, &format!("{root_dir}/Texture/T_UI_Camp_00_texture"))?),
            tex03: Arc::new(load_tex(pack, &format!("{root_dir}/Texture/T_UI_Camp_03_texture"))?),
            tex04: Arc::new(load_tex(pack, &format!("{root_dir}/Texture/T_UI_Camp_04_texture"))?),
            tex05: Arc::new(load_tex(pack, &format!("{root_dir}/Texture/T_UI_Camp_05_texture"))?),
            param_top: CampParamTop::from_json(&top_bytes).map_err(|e| AppError::Pack(e.to_string()))?,
            cursor_anim: RootCursorAnim {
                bounce: load_uim("UIM_UI_Camp_Cursor_In_Bounce.json")?,
                pulse: load_uim("UIM_UI_Camp_Cursor_On.json")?,
                txt_on: load_uim("UIM_UI_Camp_Txt_Cursor_On.json")?,
            },
        })
    }

    /// Picture `n` of the ten of the foam that opens the menu (`suiteki`, sprites 140 to 149).
    pub fn foam(&self, spr: &Spr, n: usize) -> Result<crate::wipe::Foam, AppError> {
        let index = 140 + n;
        let (name, texture, id) = match n {
            0..=3 => ("T_UI_Camp_03_texture", &self.tex03, ROOT_TEX03_ID),
            4..=7 => ("T_UI_Camp_04_texture", &self.tex04, ROOT_TEX04_ID),
            8..=9 => ("T_UI_Camp_05_texture", &self.tex05, ROOT_TEX05_ID),
            _ => return Err(AppError::Render(format!("the foam has no picture {n}"))),
        };
        Ok(crate::wipe::Foam { texture: texture.clone(), id, uv: require_sprite(spr, index, name, "foam")?.uv })
    }
}

/// Builds M8 Root `(pre_hero_items, post_hero_items, text_specs)` layered cleanly around `HeroPass`.
#[allow(clippy::too_many_arguments)]
pub fn build_root_vfx_layers(
    data: &RootData,
    spr: &Spr,
    assets: &RootVfxAssets,
    sel: RootEntry,
    clock: &RootAnimClock,
    status: &RootStatusText,
    banner: Option<&str>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> Result<(Vec<UiItem>, Vec<UiItem>, Vec<TextSpec>), AppError> {
    let hint = banner.is_none().then(|| root_entry_hint(sel));
    let spec = root_vfx_scene(data, &assets.param_top, &assets.cursor_anim, sel, clock, status, hint)
        .map_err(|e| AppError::Render(e.to_string()))?;

    let mut pre_hero_items = shapes_to_items(&spec.pre_hero_shapes, white, viewport);
    pre_hero_items.iter_mut().for_each(|i| i.stencil = StencilMode::WriteRef(SHAPE_STENCIL));
    let mut post_hero_items = Vec::with_capacity(24);

    // 1. 8 unselected cyan crisp labels behind the selection cursors.
    let mut selected_black = None;
    for lbl in &spec.base_labels {
        if lbl.entry == sel {
            selected_black = Some(*lbl);
            continue;
        }
        let sprite = require_sprite(spr, lbl.sprite_index, "T_UI_Camp_00_texture", lbl.entry.name())?;
        post_hero_items.push(centered_sprite_item(
            sprite,
            lbl.center,
            lbl.scale,
            lbl.scale,
            lbl.angle_deg,
            lbl.rgba,
            StencilMode::None,
            &assets.tex00,
            ROOT_TEX00_ID,
            viewport,
        ));
    }

    // 2. Pink outer cursor (`_R`) then white inner cursor (`_W`, simultaneously writing stencil 1).
    if let Some(ref red) = spec.red_cursor {
        post_hero_items.push(shape_to_item(red, white, viewport));
    }
    if let Some(ref w) = spec.white_cursor {
        post_hero_items.push(shape_to_item_stencil(w, white, viewport, StencilMode::WriteRef(1)));
    }

    // 3. Selected label drawn after `_W`: black pass outside `_W` (`TestNotEqual(1)`) so pink `_R` never slashes letters,
    // plus crimson-red pass clipped inside `_W` (`TestEqual(1)`). When `_W` is not yet visible, draw black un-stenciled.
    if let Some(black_lbl) = selected_black {
        let sel_spr = require_sprite(
            spr,
            black_lbl.sprite_index,
            "T_UI_Camp_00_texture",
            black_lbl.entry.name(),
        )?;
        let black_stencil = if spec.white_cursor.is_some() {
            StencilMode::TestNotEqual(1)
        } else {
            StencilMode::None
        };
        post_hero_items.push(centered_sprite_item(
            sel_spr,
            black_lbl.center,
            black_lbl.scale,
            black_lbl.scale,
            black_lbl.angle_deg,
            black_lbl.rgba,
            black_stencil,
            &assets.tex00,
            ROOT_TEX00_ID,
            viewport,
        ));
    }
    if spec.white_cursor.is_some() {
        let sel_spr = require_sprite(
            spr,
            spec.selected_red_label.sprite_index,
            "T_UI_Camp_00_texture",
            spec.selected_red_label.entry.name(),
        )?;
        post_hero_items.push(centered_sprite_item(
            sel_spr,
            spec.selected_red_label.center,
            spec.selected_red_label.scale,
            spec.selected_red_label.scale,
            spec.selected_red_label.angle_deg,
            spec.selected_red_label.rgba,
            StencilMode::TestEqual(1),
            &assets.tex00,
            ROOT_TEX00_ID,
            viewport,
        ));
    }

    // 4. Top-left desktop status badge box.
    post_hero_items.extend(shapes_to_items(&spec.badge_shapes, white, viewport));

    // 5. What the entry does and the keys, bottom right.
    post_hero_items.extend(shapes_to_items(&spec.guide, white, viewport));

    maybe_push_banner_bg(&mut post_hero_items, banner, white, viewport);

    let specs = text_specs(&spec.texts, viewport, None, banner);
    Ok((pre_hero_items, post_hero_items, specs))
}

/// Text runs of a scene as specs in output pixels: centred vertically in their box, the selected Skill row
/// scrolling when `marquee_clock` is `Some`, all other runs cut with an ellipsis.
/// The name of a text's role says how it stands in its box: `..._right`, `..._centre`, else at the left.
fn align_of(role: &str) -> Align {
    if role.ends_with("_right") {
        Align::Right
    } else if role.ends_with("_centre") {
        Align::Centre
    } else {
        Align::Left
    }
}

/// The Config page of the game has heavier, narrower letters than its other lists (footage frame 7950).
fn is_narrow(role: &str) -> bool {
    ["config_", "front_", "setting", "strip_", "preview_"].iter().any(|p| role.starts_with(p))
}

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
                align: align_of(t.role),
                narrow: is_narrow(t.role),
                // On the sheet of a Persona the lines lie as the sheet does.
                angle: if t.role.starts_with("tilt_") { p3r_ui::SHEET_ANGLE } else { 0.0 },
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
            align: Align::Left,
            narrow: false,
            angle: 0.0,
        });
    }
    v
}

/// What a sub-screen draws around Makoto: `under` behind him, `over` and `specs` in front.
pub struct CampLayers {
    pub under: Vec<UiItem>,
    /// Where the pictures of people begin in it: his shadow falls on what is before them.
    pub people: usize,
    pub over: Vec<UiItem>,
    pub specs: Vec<TextSpec>,
}

/// Stencil value of the planes that catch Makoto's shadow (1 belongs to the Root cursor).
pub const PLATE_STENCIL: u32 = 7;
/// Every other plane behind him. Glass on the planes stays inside them, see `ShardOn::Shapes`.
pub const SHAPE_STENCIL: u32 = 8;

fn camp_layers(
    art: Art,
    plg: &p3r_data::Plg,
    sheet: &Sheet,
    icons: &IconSheet,
    marquee_clock: Option<f32>,
    banner: Option<&str>,
    party: Option<&Party>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> Result<CampLayers, AppError> {
    let sprite = |s: &SpriteAt| {
        // An older pack has no pictures of items.
        let Some(quad) = sheet.quad(s) else {
            return if s.id >= sprite::ITEM_ICON { Ok(None) } else { Err(AppError::Render(format!("sprite {} is not in the sheet", s.id))) };
        };
        Ok::<_, AppError>(Some(UiItem {
            vertices: quad.map(|(pos, uv)| UiVertex { pos: to_output(pos, viewport), uv, rgba: s.tint }).to_vec(),
            indices: vec![0, 1, 2, 2, 1, 3],
            texture: Arc::clone(&sheet.texture),
            texture_id: Some(SHEET_ID),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        }))
    };
    let mut under = Vec::with_capacity(art.under.len());
    let mut plates = false;
    for p in &art.under {
        under.push(match p {
            Piece::Plate(s) => {
                plates = true;
                shape_to_item_stencil(s, white, viewport, StencilMode::WriteRef(PLATE_STENCIL))
            }
            // Later planes cover the earlier ones, so they also take the shadow away.
            Piece::Shape(s) => shape_to_item_stencil(s, white, viewport, StencilMode::WriteRef(SHAPE_STENCIL)),
            Piece::OnPlate(s) => shape_to_item_stencil(s, white, viewport, StencilMode::TestEqual(PLATE_STENCIL)),
            Piece::Sprite(s) => match sprite(s)? {
                Some(i) => i,
                None => continue,
            },
            Piece::Picture(which, s) => {
                let Some(c) = party.and_then(|p| p.picture(*which)) else { continue };
                let size = [c.texture.width as f32, c.texture.height as f32];
                let mut i = shape_to_item_stencil(s, white, viewport, StencilMode::None);
                // Not the corners `reach_the_rim` may have moved: the picture would be stretched.
                for (v, from) in i.vertices.iter_mut().zip(s.vertices.iter()) {
                    *v = UiVertex { pos: to_output(from.pos, viewport), uv: [0, 1].map(|k| (from.uv[k] - c.from[k]) / c.scale / size[k]), rgba: from.rgba };
                }
                (i.texture, i.texture_id) = (Arc::clone(&c.texture), Some(c.id));
                i
            }
            Piece::Plg { name, pos, scale, angle, tint } => {
                let s = plg_shape(plg, name, *pos, *scale, *angle, *tint).map_err(|e| AppError::Render(e.to_string()))?;
                // One that may lie on a plate leaves its mark, so that the shadow still falls on both.
                shape_to_item_stencil(&s, white, viewport, if plates { StencilMode::None } else { StencilMode::WriteRef(SHAPE_STENCIL) })
            }
        });
    }
    // The banner lies where the keys are.
    let covered = |s: &SceneItem| banner.is_some() && ["help", "key", "guide_l"].iter().any(|n| s.name.starts_with(n));
    let mut over: Vec<UiItem> = art.front.iter().filter_map(|s| sprite(s).transpose()).collect::<Result<_, _>>()?;
    over.extend(joined(crisp(art.shapes.iter().filter(|s| !covered(s)), viewport, |s| shape_to_item(s, white, viewport)).into_iter()));
    for s in &art.sprites {
        over.extend(sprite(s)?);
    }
    let mut texts = art.texts;
    let mut quads = Vec::new();
    for i in art.icons {
        let Some([u0, v0, u1, v1]) = icons.uv(&i.key) else {
            texts.push(i.letter);
            continue;
        };
        // Whole pixels, so the picture is shown exactly as it was drawn.
        let side = icons.px as f32;
        let [x, y] = to_output(i.centre, viewport).map(|c| (c - side / 2.0).round());
        let v = |x, y, u, v| UiVertex { pos: [x, y], uv: [u, v], rgba: [255; 4] };
        quads.extend([v(x, y, u0, v0), v(x + side, y, u1, v0), v(x, y + side, u0, v1), v(x + side, y + side, u1, v1)]);
    }
    if let Some(tex) = icons.texture.as_ref().filter(|_| !quads.is_empty()) {
        over.push(UiItem {
            indices: (0..quads.len() as u32 / 4).flat_map(|k| [0, 1, 2, 2, 1, 3].map(|i| k * 4 + i)).collect(),
            vertices: quads,
            texture: Arc::clone(tex),
            texture_id: Some(ICONS_ID_BASE + icons.generation),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        });
    }
    maybe_push_banner_bg(&mut over, banner, white, viewport);
    let people = art.under.iter().position(|p| matches!(p, Piece::Picture(..))).unwrap_or(under.len()).min(under.len());
    Ok(CampLayers { under, people, over, specs: text_specs(&texts, viewport, marquee_clock, banner) })
}

#[allow(clippy::too_many_arguments)]
pub fn build_skill_items(
    state: &SkillState,
    data: &SkillData,
    plg: &p3r_data::Plg,
    sheet: &Sheet,
    icons: &IconSheet,
    clock: f32,
    banner: Option<&str>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> Result<CampLayers, AppError> {
    let s = skill_scene(state, data, clock).map_err(|e| AppError::Render(e.to_string()))?;
    let art = Art { under: s.under, front: s.front, shapes: s.shapes, sprites: s.sprites, icons: s.icons, texts: s.texts, picture: None };
    camp_layers(art, plg, sheet, icons, Some(clock), banner, None, white, viewport)
}

#[allow(clippy::too_many_arguments)]
pub fn build_system_items(
    state: &SystemState,
    data: &SystemData,
    params: &SystemParams,
    sheet: &Sheet,
    icons: &IconSheet,
    banner: Option<&str>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> Result<CampLayers, AppError> {
    let art = system_scene(state, data, params).map_err(|e| AppError::Render(e.to_string()))?;
    camp_layers(art, &data.plg, sheet, icons, None, banner, None, white, viewport)
}

/// `classroom`: the picture of the game's brightness setting; without it the light is shown on plain white.
pub fn build_config_items(
    state: &ConfigState,
    plg: &p3r_data::Plg,
    classroom: Option<&Arc<Texture>>,
    sheet: &Sheet,
    icons: &IconSheet,
    banner: Option<&str>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> Result<CampLayers, AppError> {
    let art = config_scene(state);
    let picture = art.picture;
    let mut layers = camp_layers(art, plg, sheet, icons, None, banner, None, white, viewport)?;
    if let Some(p) = picture {
        layers.over.extend(day_and_evening(&p, classroom.unwrap_or(white), viewport));
    }
    Ok(layers)
}

/// The picture by day at the left of a slanted line and in the light of the evening at its right.
fn day_and_evening(p: &p3r_ui::PictureAt, texture: &Arc<Texture>, viewport: [f32; 4]) -> [UiItem; 2] {
    let [x, y, w, h] = p.rect;
    let (top, foot) = (0.5 + 0.06, 0.5 - 0.06);
    let part = |ends: [[f32; 2]; 2], light: [f32; 3]| {
        let [r, g, b] = light.map(|c| (c * 255.0).round() as u8);
        let v = |u: f32, v: f32| UiVertex { pos: to_output([x + p.lean * (1.0 - v) + (w - p.lean) * u, y + h * v], viewport), uv: [u, v], rgba: [r, g, b, 255] };
        UiItem {
            vertices: vec![v(ends[0][0], 0.0), v(ends[0][1], 0.0), v(ends[1][0], 1.0), v(ends[1][1], 1.0)],
            indices: vec![0, 1, 2, 2, 1, 3],
            texture: Arc::clone(texture),
            texture_id: Some(CLASSROOM_ID),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        }
    };
    [part([[0.0, top], [0.0, foot]], p.day), part([[top, 1.0], [foot, 1.0]], p.light)]
}

/// The changeable keys as they are now, for the Shortcuts page.
pub fn key_rows(settings: &std::path::Path) -> Vec<p3r_ui::KeyRow> {
    let row = |k: p3r_actions::keys::SessionKey| p3r_ui::KeyRow { id: k.id, keys: p3r_actions::keys::shown(&k.key), what: k.what.into(), changed: k.key != k.usual };
    p3r_actions::keys::load_keys(settings).into_iter().map(row).collect()
}

pub fn build_shortcuts_items(
    keys: &p3r_ui::KeysState,
    plg: &p3r_data::Plg,
    sheet: &Sheet,
    icons: &IconSheet,
    banner: Option<&str>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> Result<CampLayers, AppError> {
    camp_layers(shortcuts_scene(keys), plg, sheet, icons, None, banner, None, white, viewport)
}

pub fn build_camp_items(
    state: &CampState,
    plg: &p3r_data::Plg,
    sheet: &Sheet,
    icons: &IconSheet,
    banner: Option<&str>,
    party: Option<&Party>,
    preview: Option<(&Arc<Texture>, u64)>,
    white: &Arc<Texture>,
    viewport: [f32; 4],
) -> Result<CampLayers, AppError> {
    let art = camp_scene(state, plg).map_err(|e| AppError::Render(e.to_string()))?;
    let at = art.picture;
    let mut l = camp_layers(art, plg, sheet, icons, None, banner, party, white, viewport)?;
    if let (Some(p), Some((t, id))) = (at, preview) {
        let [x, y, w, h] = p.rect;
        // On whole pixels: the picture was made small for just this place.
        let [x0, y0] = to_output([x, y], viewport).map(f32::round);
        let k = viewport[2] / CANVAS[0];
        let (x1, y1) = (x0 + (w * k).round(), y0 + (h * k).round());
        let c = p.light.map(|c| (c * 255.0) as u8);
        let v = |pos, uv| UiVertex { pos, uv, rgba: [c[0], c[1], c[2], 255] };
        l.over.push(UiItem {
            vertices: vec![v([x0, y0], [0.0, 0.0]), v([x1, y0], [1.0, 0.0]), v([x0, y1], [0.0, 1.0]), v([x1, y1], [1.0, 1.0])],
            indices: vec![0, 1, 2, 2, 1, 3],
            texture: Arc::clone(t),
            texture_id: Some(id),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        });
    }
    Ok(l)
}

/// The sprite sheet of the sub-screens.
pub fn load_sheet(pack: &Pack, spr: &Spr) -> Result<Sheet, AppError> {
    const ICONS: &str = "Xrd777/UI/Common/ItemIcon/Platforms/_XSX";
    let icons = pack.read(&format!("{ICONS}/SPR_UI_ItemIcon_00.json")).ok().and_then(|b| Spr::from_json(&b).ok());
    Sheet::build(spr, icons.as_ref(), |name| {
        load_tex(pack, &if name.starts_with("T_UI_ItemIcon") { format!("{ICONS}/{name}") } else { format!("Xrd777/UI/Camp/Root/Texture/{name}") })
    })
}

/// An open page of Config needs the room: he goes further right than he lies in the game. `open` is how far it has come.
pub fn stand_aside(his: &mut [UiItem], open: f32, viewport: [f32; 4]) {
    if open > 0.0 {
        let by = 380.0 * open * viewport[2] / CANVAS[0];
        his.iter_mut().flat_map(|i| i.vertices.iter_mut()).for_each(|v| v.pos[0] += by);
    }
}

/// Whose face the glass in his hand shows on Stats: that of the chosen row, which comes out of a white flash.
pub fn glass_face(state: &CampState) -> GlassFace {
    let page = state.stats();
    let f = page.age * 60.0;
    let ramp = |wait: f32| ((f - wait) / 5.0).clamp(0.0, 1.0);
    let chosen = MEMBERS[state.selected().min(MEMBERS.len() - 1)] - 1;
    match page.moved() {
        Move::Face(from) => GlassFace { who: if f < 9.0 { MEMBERS[from] - 1 } else { chosen }, white: ramp(3.0), shown: ramp(13.0) },
        Move::Close => GlassFace { who: chosen, white: 1.0, shown: ramp(46.0) },
        _ => GlassFace { who: chosen, ..Default::default() },
    }
}

/// How Makoto stands on a screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeroStyle {
    /// Off on Calendar, where the game leaves him out.
    pub visible: bool,
    /// Canvas offset of the grey shadow he throws on the white planes.
    pub shadow: Option<[f32; 2]>,
    /// Canvas box (left, top, right, bottom) the shadow is kept to: his jacket and sleeves are meant to vanish, and so
    /// must their shadow.
    pub shadow_box: [f32; 4],
    /// Only a dark figure behind the list.
    pub silhouette: bool,
}

pub fn hero_style(screen: Screen) -> HeroStyle {
    let (visible, shadow, silhouette) = match screen {
        Screen::Skill => (true, Some([45.0, 150.0]), false),
        // DT_CampParamItem ItemSilhouette*.
        Screen::Camp(CampScreenKind::Item) => (true, Some([-90.0, -110.0]), true),
        Screen::Camp(CampScreenKind::Equip) => (true, Some([60.0, 0.0]), false),
        Screen::Camp(CampScreenKind::Status) => (true, Some([-70.0, -50.0]), false),
        Screen::Camp(CampScreenKind::Commu) => (true, Some([90.0, 10.0]), false),
        Screen::Camp(CampScreenKind::Calendar) | Screen::Shortcuts => (false, None, false),
        Screen::Config => (true, Some([34.0, 42.0]), false),
        _ => (true, None, false),
    };
    let [w, h] = CANVAS;
    let shadow_box = match screen {
        Screen::Skill => [892.0, 0.0, 1330.0, h],
        _ => [0.0, 0.0, w, h],
    };
    HeroStyle { visible, shadow, shadow_box, silhouette }
}

fn load_tex(pack: &Pack, stem: &str) -> Result<Texture, AppError> {
    let png = pack
        .read(&format!("{stem}.png"))
        .map_err(|e| AppError::Pack(format!("{stem}.png: {e}")))?;
    let meta = pack
        .read(&format!("{stem}.tex.json"))
        .map_err(|e| AppError::Pack(format!("{stem}.tex.json: {e}")))?;
    Texture::from_png_and_meta(&png, &meta).map_err(|e| AppError::Pack(e.to_string()))
}

fn load_clip(pack: &Pack, path: &str) -> Result<Clip, AppError> {
    let bytes = pack
        .read(path)
        .map_err(|e| AppError::Pack(format!("{path}: {e}")))?;
    Clip::from_glb(&bytes).map_err(|e| AppError::Pack(format!("{path}: {e}")))
}

/// The sunlight on the water and the glass shards of the Root menu.
pub struct CampLight {
    pub water: Texture,
    /// The glass for his hair and clothes, for `HeroPass::set_glass`.
    pub sheet: Texture,
    masks: [Arc<Texture>; 4],
}

impl CampLight {
    /// Reads 34 MB of shapes and bakes them: call it off the UI thread. A pack made before 2026-12-23 lacks the files;
    /// the menu then works without them.
    pub fn load(pack: &Pack) -> Result<Self, AppError> {
        let layer = |l: char| {
            (0..WATER_LIGHT_FRAMES)
                .map(|i| {
                    let path = format!("Xrd777/UI/Camp/Root/Uim/UIM_UI_Camp_Top_WaterLight_{l}_{i:02}.json");
                    let bytes = pack.read(&path).map_err(|e| AppError::Pack(format!("{path}: {e}")))?;
                    Uim::from_json(&bytes).map_err(|e| AppError::Pack(format!("{path}: {e}")))
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let water = bake_water_light(&layer('a')?, &layer('b')?).map_err(|e| AppError::Render(e.to_string()))?;
        let mask = |m: char| load_tex(pack, &format!("Xrd777/UI/Camp/Material/Textures/Hologram/T_UI_HologramMask_{m}_00_Alp"));
        let curve = load_tex(pack, "Xrd777/UI/Camp/Material/CA_UI_CampColorCurve")?;
        let glass = |m: char| shard_mask(&mask(m)?, &curve).map(Arc::new).map_err(|e| AppError::Render(e.to_string()));
        let masks = [glass('A')?, glass('B')?, glass('C')?, glass('D')?];
        let sheet = shard_sheet([&*masks[0], &*masks[1], &*masks[2], &*masks[3]]).map_err(|e| AppError::Render(e.to_string()))?;
        Ok(Self { water, sheet, masks })
    }

    /// How far the glass has flown `seconds` after its screen opened: 16 frames of `DT_CampParamHolog` after a wait of 3
    /// (30 fps), then it stands still; with `still` it is there from the start.
    fn flown(seconds: f32, still: bool) -> f32 {
        let t = if still { 1.0 } else { ((seconds * 30.0 - 3.0) / 16.0).clamp(0.0, 1.0) };
        1.0 - (1.0 - t) * (1.0 - t)
    }

    /// The glass inside his hair and clothes on `screen`, for `HeroPass::set_window`.
    pub fn window(&self, screen: Screen, seconds: f32, still: bool, viewport: [f32; 4], out: (u32, u32)) -> ShardWindow {
        shard_window(shard_row(screen), Self::flown(seconds, still), viewport, out)
    }

    /// The glass that belongs to one layer of `screen`: on the water before anything else is drawn, on the planes before
    /// his shadow. That of `ShardOn::Dark` is drawn with him, see `window`.
    pub fn shard_items(&self, screen: Screen, on: ShardOn, seconds: f32, still: bool, viewport: [f32; 4]) -> Vec<UiItem> {
        let rate = Self::flown(seconds, still);
        let row = shard_row(screen);
        let [x, y, w, h] = viewport;
        let mut out = Vec::new();
        for (i, mask) in self.masks.iter().enumerate() {
            let Some(quad) = shard_quad(row, i, row.owned[i][on as usize], rate) else { continue };
            for blend in [Blend::GlassShade, Blend::GlassLight] {
                out.push(UiItem {
                    vertices: quad.iter().map(|v| UiVertex { pos: [x + v.at[0] * w, y + v.at[1] * h], uv: v.uv, rgba: v.rgba }).collect(),
                    indices: vec![0, 1, 2, 2, 1, 3],
                    texture: Arc::clone(mask),
                    texture_id: Some(SHARD_MASK_ID + i as u64),
                    blend,
                    stencil: if on == ShardOn::Shapes { StencilMode::TestNotEqual(0) } else { StencilMode::None },
                });
            }
        }
        out
    }
}

fn shard_row(screen: Screen) -> &'static ShardRow {
    match screen {
        Screen::Root => &shard_rows::TOP,
        Screen::Skill => &shard_rows::SKILL,
        Screen::System => &shard_rows::SYSTEM,
        Screen::Config => &shard_rows::CONFIG,
        Screen::Shortcuts => &shard_rows::TUTORIAL,
        Screen::Camp(kind) => match kind {
            CampScreenKind::Item => &shard_rows::ITEM,
            CampScreenKind::Equip => &shard_rows::EQUIP,
            CampScreenKind::Persona => &shard_rows::PERSONA,
            CampScreenKind::Status => &shard_rows::STATUS,
            CampScreenKind::Quest => &shard_rows::QUEST,
            CampScreenKind::Commu => &shard_rows::COMMU,
            CampScreenKind::Calendar => &shard_rows::CALENDAR,
        },
    }
}

/// Shared Camp backdrop & Makoto 3D stage assets loaded once from the pack.
pub struct CampStageAssets {
    pub wave_warp_0: Texture,
    pub wave_warp_1: Texture,
    pub caustics: Texture,
    /// Stands in for the sunlight until [`CampLight`] is baked.
    no_light: Texture,
    pub hero: HeroAssets,
    pub cam_table: CampCameraTable,
    pub look_table: CampCharaLookAdjust,
    pub mask_top: Texture,
    pub mask_skill: Texture,
    pub mask_system: Texture,
    pub mask_config: Texture,
    pub top_start: Clip,
    pub top_loop: Clip,
    pub item_start: Clip,
    pub item_loop: Clip,
    pub skill_start: Clip,
    pub skill_loop: Clip,
    pub system_top: Clip,
    pub system_loop: Clip,
    pub config_start: Clip,
    pub config_loop: Clip,
    /// Start and loop of Equip, Stats, Quest, Persona and Social Link. A pack made before 2026-12-23 lacks them: those screens
    /// then borrow the pose of another one.
    own: [Option<(Clip, Clip)>; 5],
    /// He takes the card back. Absent from packs made before 2027-01-02.
    link_back: Option<Clip>,
    /// The card has fronts to show.
    fronts: bool,
}

/// Seconds of `A_PC0051_UIA0019_BASE_SYSTEMTOP`: Makoto sinks past the menu, the number in his hand, and is gone.
pub const SYSTEM_FALL: f32 = 14.0;

/// The game plays it straight through, from the moment the page opens (footage 7084 to 7456), and leaves the page empty.
fn system_clip_time(elapsed: f32) -> f32 {
    elapsed.min(SYSTEM_FALL)
}

/// Since when a page is open. The water of System goes on while the settings or the keys are looked at, as in the game:
/// coming back from them does not bring Makoto and the words down once more.
#[derive(Default)]
pub struct SystemClock {
    since: Option<std::time::Instant>,
}

impl SystemClock {
    /// `from` was open since `since` and gives way to `to` at `now`. Tells since when `to` counts as open.
    pub fn entered(&mut self, from: Screen, to: Screen, since: std::time::Instant, now: std::time::Instant) -> std::time::Instant {
        let aside = |s| matches!(s, Screen::Config | Screen::Shortcuts);
        if from == Screen::System {
            self.since = aside(to).then_some(since);
        }
        match (to, self.since) {
            (Screen::System, Some(t)) if aside(from) => t,
            _ => now,
        }
    }
}

/// Metres, right and up.
const PERSONA_STAND: [f32; 2] = [0.25, 0.0];

impl CampStageAssets {
    pub fn load(pack: &Pack) -> Result<Self, AppError> {
        let anm = "Xrd777/Characters/Player/PC0051/AnmUI";
        let gmask = "Xrd777/UI/Camp/Textures/HeroGaussMask";
        let cam_json = pack
            .read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json")
            .map_err(|e| AppError::Pack(e.to_string()))?;
        let look_json = pack
            .read("Astrea/UI/Camp/Param/DT_CampCharaLookAdjust.json")
            .map_err(|e| AppError::Pack(e.to_string()))?;
        let own = |start: &str, lp: &str| {
            let r = load_clip(pack, &format!("{anm}/A_PC0051_UIA{start}.glb")).and_then(|a| Ok((a, load_clip(pack, &format!("{anm}/A_PC0051_UIA{lp}.glb"))?)));
            r.map_err(|e| eprintln!("p3r-daemon: a pose is missing, run scripts/install-assets.sh: {e}")).ok()
        };
        Ok(Self {
            own: [
                own("0007_BASE_Campequip", "0008_BASE_CampequipLoop"),
                own("0009_BASE_CampSTATUSStart", "0010_BASE_CampSTATUSLoop"),
                own("0011_BASE_CampQUEST", "0012_BASE_CampQUESTLoop"),
                own("0015_BASE_CommuListStart", "0016_BASE_CommuListLoop"),
                own("0013_BASE_CommuStart", "0014_BASE_CommuLoop"),
            ],
            link_back: load_clip(pack, &format!("{anm}/A_PC0051_UIA0025_BASE_CommuListCancel.glb")).ok(),
            fronts: false,
            wave_warp_0: load_tex(
                pack,
                "Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_00",
            )?,
            wave_warp_1: load_tex(
                pack,
                "Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_01",
            )?,
            caustics: load_tex(pack, "Xrd777/UI/Camp/Root/Texture/T_UI_Camp_Caustics_00")?,
            no_light: Texture { width: 1, height: 1, srgb: false, rgba8: vec![0; 4] },
            hero: HeroAssets::load(pack).map_err(|e| AppError::Render(e.to_string()))?,
            cam_table: CampCameraTable::from_json(&cam_json)
                .map_err(|e| AppError::Pack(e.to_string()))?,
            look_table: CampCharaLookAdjust::from_json(&look_json)
                .map_err(|e| AppError::Pack(e.to_string()))?,
            mask_top: load_tex(pack, &format!("{gmask}/T_UI_HeroGaussMaskTop"))?,
            mask_skill: load_tex(pack, &format!("{gmask}/T_UI_HeroGaussMaskSkill"))?,
            mask_system: load_tex(pack, &format!("{gmask}/T_UI_HeroGaussMaskSystem"))?,
            mask_config: load_tex(pack, &format!("{gmask}/T_UI_HeroGaussMaskConfig"))?,
            top_start: load_clip(pack, &format!("{anm}/A_PC0051_UIA0001_BASE_CampTopStart.glb"))?,
            top_loop: load_clip(pack, &format!("{anm}/A_PC0051_UIA0002_BASE_CampTopLoop.glb"))?,
            item_start: load_clip(pack, &format!("{anm}/A_PC0051_UIA0005_BASE_CampItemStart.glb"))?,
            item_loop: load_clip(pack, &format!("{anm}/A_PC0051_UIA0006_BASE_CampItemLoop.glb"))?,
            skill_start: load_clip(pack, &format!("{anm}/A_PC0051_UIA0003_BASE_CampSkillStart.glb"))?,
            skill_loop: load_clip(pack, &format!("{anm}/A_PC0051_UIA0004_BASE_CampSkillLoop.glb"))?,
            system_top: load_clip(pack, &format!("{anm}/A_PC0051_UIA0019_BASE_SYSTEMTOP.glb"))?,
            system_loop: load_clip(pack, &format!("{anm}/A_PC0051_UIA0024_BASE_SYSTEMTOPLOOP.glb"))?,
            config_start: load_clip(pack, &format!("{anm}/A_PC0051_UIA0020_BASE_SYSTEMCONFIG.glb"))?,
            config_loop: load_clip(pack, &format!("{anm}/A_PC0051_UIA0021_BASE_SYSTEMCONFIGLOOP.glb"))?,
        })
    }

    /// Puts the tarot card in his hand on Social Link. Before the 3D pass is made.
    pub fn give_card(&mut self, soul: &crate::soul::Soul) -> Result<(), AppError> {
        let card = soul.card()?;
        self.fronts = card.fronts.is_some();
        self.hero.add_card(card.mesh, card.back, card.fronts, card.clips);
        Ok(())
    }

    /// How he and the card stand on the page of one link: the card leaves his hand and shows its front; on the way back
    /// he takes it again. `open_for` is how long the page has been open. `None` while only the list has been seen.
    pub fn link_pose(&self, d: &Detail, arcana: [usize; 2], open_for: f32) -> Option<(&Clip, f32, Option<CardPose>)> {
        let (own, back) = (self.own[3].as_ref()?, self.link_back.as_ref()?);
        let along = |start: &Clip, lp: &Clip, t: f32| if t < start.duration { (true, t) } else { (false, lp.looped(t - start.duration)) };
        let pick = |start, lp, t| {
            let (first, t) = along(start, lp, t);
            (if first { start } else { lp }, t)
        };
        let [before, now] = arcana;
        // Footage: some frames after the words have changed it turns once round, and has the new picture when it is back.
        let spin = match d.moved() {
            Turned::Turn { on, .. } if before != now => p3r_ui::ease_out(((d.age * 60.0 - 5.0) / 20.0).clamp(0.0, 1.0)) * if on { TAU } else { -TAU },
            _ => 0.0,
        };
        let front = if matches!(d.moved(), Turned::Turn { .. }) && d.age * 60.0 < 9.0 { before } else { now };
        match d.moved() {
            Turned::Enter => None,
            Turned::Open | Turned::Turn { .. } => {
                let (clip, t) = pick(&own.0, &own.1, open_for);
                Some((clip, t, self.fronts.then_some(CardPose { clips: [2, 3], t: open_for, front, spin: if spin.abs() < TAU { spin } else { 0.0 } })))
            }
            Turned::Close => {
                let (clip, t) = pick(back, &self.own[4].as_ref()?.1, d.age);
                Some((clip, t, self.fronts.then_some(CardPose { clips: [4, 1], t: d.age, front: now, spin: 0.0 })))
            }
        }
    }

    pub fn backdrop_textures(&self) -> BackdropTextures<'_> {
        BackdropTextures {
            wave_warp_0: &self.wave_warp_0,
            wave_warp_1: &self.wave_warp_1,
            caustics: &self.caustics,
            water_light: &self.no_light,
        }
    }

    pub fn pose_for(
        &self,
        screen: Screen,
        elapsed_in_screen: f32,
    ) -> (&Clip, f32, HeroCamera, Option<&CampCharaLookAdjustEntry>, u64, &Texture) {
        let (start, lp, cam_key, look_key, mask_id, mask_tex) = match screen {
            Screen::Root => (&self.top_start, &self.top_loop, "Top", "Top", 1, &self.mask_top),
            Screen::Skill => (&self.skill_start, &self.skill_loop, "Skill", "Skill", 2, &self.mask_skill),
            Screen::System => (&self.system_top, &self.system_loop, "System", "System", 3, &self.mask_system),
            Screen::Config | Screen::Shortcuts => (
                &self.config_start,
                &self.config_loop,
                "Top",
                "Config",
                4,
                &self.mask_config,
            ),
            Screen::Camp(CampScreenKind::Item) => (
                &self.item_start,
                &self.item_loop,
                "Item",
                "Item",
                1,
                &self.mask_top,
            ),
            Screen::Camp(CampScreenKind::Equip) => (
                &self.item_start,
                &self.item_loop,
                "Equip",
                "Equip",
                4,
                &self.mask_config,
            ),
            Screen::Camp(CampScreenKind::Persona) => (
                &self.skill_start,
                &self.skill_loop,
                "Persona",
                "Persona",
                2,
                &self.mask_skill,
            ),
            Screen::Camp(CampScreenKind::Status) => (
                &self.top_start,
                &self.top_loop,
                "Status",
                "Status",
                4,
                &self.mask_config,
            ),
            Screen::Camp(CampScreenKind::Quest) => (
                &self.top_start,
                &self.top_loop,
                "Quest",
                "Quest",
                3,
                &self.mask_system,
            ),
            Screen::Camp(CampScreenKind::Commu) => (
                &self.top_start,
                &self.top_loop,
                "Commu",
                "Commu",
                3,
                &self.mask_system,
            ),
            Screen::Camp(CampScreenKind::Calendar) => (
                &self.top_start,
                &self.top_loop,
                "Calender",
                "Calendar",
                4,
                &self.mask_config,
            ),
        };
        let (start, lp) = match self.own_pose(screen) {
            Some((a, b)) => (a, b),
            None => (start, lp),
        };
        let (clip, t) = if screen == Screen::System {
            (start, system_clip_time(elapsed_in_screen).min(start.duration))
        } else if elapsed_in_screen < start.duration {
            (start, elapsed_in_screen)
        } else {
            let over = elapsed_in_screen - start.duration;
            let lt = if lp.duration > 0.0 { over % lp.duration } else { 0.0 };
            (lp, lt)
        };
        let look = self.look_table.for_screen(look_key);
        let mut cam = self
            .cam_table
            .row(cam_key)
            .or_else(|| self.cam_table.row("Top"))
            .map(|r| HeroCamera::from_camp_row(r, look_key))
            .unwrap_or_default();
        if screen == Screen::Camp(CampScreenKind::Persona) {
            // The game shows the Persona itself here. Makoto stands in its place, to the right of the list.
            cam.chara_pos.x += PERSONA_STAND[0];
            cam.chara_pos.y += PERSONA_STAND[1];
        }
        if screen == Screen::Camp(CampScreenKind::Commu) && self.own_pose(screen).is_some() {
            cam.card = Some(CardPose::held(elapsed_in_screen));
        }
        (clip, t, cam, look, mask_id, mask_tex)
    }

    fn own_pose(&self, screen: Screen) -> Option<&(Clip, Clip)> {
        let Screen::Camp(kind) = screen else { return None };
        let i = match kind {
            CampScreenKind::Equip => 0,
            CampScreenKind::Status => 1,
            CampScreenKind::Quest => 2,
            CampScreenKind::Persona => 3,
            CampScreenKind::Commu => 4,
            _ => return None,
        };
        self.own[i].as_ref()
    }

    /// Elapsed seconds that place Makoto in his steady loop pose for `screen` (used in `MotionMode::Reduced`).
    pub fn steady_elapsed(&self, screen: Screen) -> f32 {
        if let Some((start, _)) = self.own_pose(screen) {
            return start.duration + 0.1;
        }
        let start_dur = match screen {
            Screen::Root => self.top_start.duration,
            Screen::Skill => self.skill_start.duration,
            // Without motion the water is empty: nothing hangs in it half way down.
            Screen::System => SYSTEM_FALL.max(p3r_ui::system::WORDS_SINK),
            Screen::Config | Screen::Shortcuts => self.config_start.duration,
            Screen::Camp(CampScreenKind::Item | CampScreenKind::Equip) => self.item_start.duration,
            Screen::Camp(CampScreenKind::Persona) => self.skill_start.duration,
            Screen::Camp(
                CampScreenKind::Status
                | CampScreenKind::Quest
                | CampScreenKind::Commu
                | CampScreenKind::Calendar,
            ) => self.top_start.duration,
        };
        start_dur + 0.1
    }
}

/// Where Makoto's raised hand is on the System screen, on the canvas.
pub fn project_raised_hand(hero_pass: &HeroPass<'_>, stage: &CampStageAssets, clip: &Clip, t: f32, cam: &HeroCamera, out: (u32, u32), vp: [f32; 4]) -> Option<[f32; 2]> {
    let p = hero_pass.project_bone_to_canvas(&stage.hero, Some(clip), t, cam, "Jnt_R_Hand_00", (out.0 as f32, out.1 as f32))?;
    (vp[2] > 0.0 && vp[3] > 0.0).then(|| [(p[0] - vp[0]) / vp[2] * CANVAS[0], (p[1] - vp[1]) / vp[3] * CANVAS[1]])
}

/// Projects Makoto's Evoker hand bone to 1920x1080 canvas coordinates for `CrosshairParams.anchor`.
pub fn project_evoker_canvas(
    hero_pass: &HeroPass<'_>,
    stage: &CampStageAssets,
    clip: &Clip,
    t: f32,
    cam: &HeroCamera,
    out: (u32, u32),
    vp: [f32; 4],
) -> Option<[f32; 2]> {
    let dim = (out.0 as f32, out.1 as f32);
    let out_pt = hero_pass
        .project_bone_to_canvas(&stage.hero, Some(clip), t, cam, "Jnt_L_AttachHand01_00", dim)
        .or_else(|| {
            hero_pass.project_bone_to_canvas(&stage.hero, Some(clip), t, cam, "Jnt_L_Hand_00", dim)
        })?;
    if vp[2] <= 0.0 || vp[3] <= 0.0 {
        return None;
    }
    Some([
        (out_pt[0] - vp[0]) / vp[2] * CANVAS[0],
        (out_pt[1] - vp[1]) / vp[3] * CANVAS[1],
    ])
}

/// How bright the water surface is behind `screen`: full on Root, fainter where text is read near the top.
pub fn water_surface(screen: Screen) -> f32 {
    match screen {
        Screen::Root => 1.0,
        Screen::Camp(CampScreenKind::Item) => 0.3,
        Screen::Camp(_) => 0.7,
        Screen::Skill | Screen::System | Screen::Shortcuts => 0.2,
        // Dark, as in the game: there the light comes from the player in his hand.
        Screen::Config => -1.0,
    }
}

/// The picture is at full strength on Root and calmer where lists are read. The game's tones suit a lit room; windows
/// would drown in them, so on Root the live screen gets tones further apart. Judged by eye, not from the game.
fn picture_strength(surface: f32, live: bool) -> f32 {
    match (surface >= 1.0, live) {
        (true, true) => 2.5,
        (true, false) => 1.0,
        (false, _) => 0.8,
    }
}

/// Executes `BackdropPass` and appends its full-output compositor quad.
#[allow(clippy::too_many_arguments)]
pub fn push_m7_backdrop(
    backdrop_pass: &mut BackdropPass<'_>,
    snap_id: Option<u64>,
    snap_tex: &Arc<Texture>,
    white: &Arc<Texture>,
    out: (u32, u32),
    time_sec: f32,
    surface: f32,
    live: bool,
    items: &mut Vec<UiItem>,
) -> Result<(), AppError> {
    let bg_id = backdrop_pass
        .render(snap_id, snap_tex, out, time_sec, &BackdropParams { surface, picture: picture_strength(surface, live), ..Default::default() })
        .map_err(|e| AppError::Render(e.to_string()))?;
    items.push(backdrop_item_cached(white, Some(bg_id), out));
    Ok(())
}

/// Executes `HeroPass` (Makoto 3D with background refraction) and appends its full-output quad.
#[allow(clippy::too_many_arguments)]
pub fn push_m7_hero(
    backdrop_pass: &BackdropPass<'_>,
    hero_pass: &mut HeroPass<'_>,
    stage: &CampStageAssets,
    white: &Arc<Texture>,
    out: (u32, u32),
    style: HeroStyle,
    clip: &Clip,
    clip_t: f32,
    cam: &HeroCamera,
    look: Option<&CampCharaLookAdjustEntry>,
    mask_id: u64,
    mask_tex: &Texture,
    items: &mut Vec<UiItem>,
) -> Result<(), AppError> {
    if !style.visible {
        return Ok(());
    }
    hero_pass
        .upload_hero_mask(mask_id, mask_tex)
        .map_err(|e| AppError::Render(e.to_string()))?;
    let hero_id = hero_pass
        .render(
            &stage.hero,
            Some(clip),
            clip_t,
            cam,
            look,
            backdrop_pass.final_view().map(|(v, _)| v),
            &HeroBlitParams { silhouette: if style.silhouette { 1.0 } else { 0.0 }, ..Default::default() },
            out,
        )
        .map_err(|e| AppError::Render(e.to_string()))?;
    if let Some([dx, dy]) = style.shadow {
        let s = fit_viewport(out)[2] / CANVAS[0];
        let mut q = backdrop_item_cached(white, Some(hero_id), out);
        let (w, h, fit) = (out.0 as f32, out.1 as f32, fit_viewport(out));
        // An edge at the rim of the canvas moves with the shadow, one inside it stays.
        let place = |edge: f32, full: f32, at: f32, by: f32, origin: f32| if edge <= 0.0 || edge >= full { at + by * s } else { origin + edge * s };
        let b = style.shadow_box;
        for v in &mut q.vertices {
            let x = place(if v.uv[0] < 0.5 { b[0] } else { b[2] }, CANVAS[0], v.pos[0], dx, fit[0]);
            let y = place(if v.uv[1] < 0.5 { b[1] } else { b[3] }, CANVAS[1], v.pos[1], dy, fit[1]);
            v.pos = [x, y];
            v.uv = [(x - dx * s) / w + FLAT_U, (y - dy * s) / h];
            v.rgba = SHADOW_GREY;
        }
        q.stencil = StencilMode::TestEqual(PLATE_STENCIL);
        items.push(q);
    }
    items.push(backdrop_item_cached(white, Some(hero_id), out));
    Ok(())
}

/// The page of a link has somebody else before the white: Makoto's shadow falls behind them.
pub fn put_under_people(under: &mut Vec<UiItem>, people: usize, his: &mut Vec<UiItem>, screen: Screen) {
    if screen == Screen::Camp(CampScreenKind::Commu) && people < under.len() && his.len() > 1 {
        under.insert(people, his.remove(0));
    }
}

/// The fronts of the tarot card before and after the last move of the page, by the arcana of the rows.
pub fn link_fronts(state: &CampState) -> [usize; 2] {
    let now = state.link_arcana(state.selected()).unwrap_or(0);
    let before = match state.detail().moved() {
        Turned::Turn { from, .. } => state.link_arcana(from).unwrap_or(now),
        _ => now,
    };
    [before, now]
}

/// Executes `BackdropPass` + `HeroPass` and appends their full-output compositor quads.
#[allow(clippy::too_many_arguments)]
pub fn push_m7_backdrop_and_hero(
    backdrop_pass: &mut BackdropPass<'_>,
    hero_pass: &mut HeroPass<'_>,
    stage: &CampStageAssets,
    snap_id: Option<u64>,
    snap_tex: &Arc<Texture>,
    white: &Arc<Texture>,
    out: (u32, u32),
    time_sec: f32,
    surface: f32,
    style: HeroStyle,
    clip: &Clip,
    clip_t: f32,
    cam: &HeroCamera,
    look: Option<&CampCharaLookAdjustEntry>,
    mask_id: u64,
    mask_tex: &Texture,
    items: &mut Vec<UiItem>,
) -> Result<(), AppError> {
    push_m7_backdrop(backdrop_pass, snap_id, snap_tex, white, out, time_sec, surface, false, items)?;
    push_m7_hero(
        backdrop_pass,
        hero_pass,
        stage,
        white,
        out,
        style,
        clip,
        clip_t,
        cam,
        look,
        mask_id,
        mask_tex,
        items,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kept_texture_has_an_id_of_its_own() {
        let mut ids = vec![1, 2, ROOT_TEX00_ID, ROOT_TEX03_ID, ROOT_TEX04_ID, ROOT_TEX05_ID, SHEET_ID];
        ids.extend((0..4).map(|i| SHARD_MASK_ID + i));
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }


    #[test]
    fn planes_go_on_to_the_rim_of_a_screen_of_another_shape() {
        use p3r_ui::art::poly;
        let at = |pts: &[[f32; 2]], out| {
            let vp = fit_viewport(out);
            let s = vp[2] / CANVAS[0];
            reach_the_rim(&poly("p", pts, [0; 4]), vp).iter().map(|p| to_output(*p, vp)).map(|[x, y]| [(x / s).round(), (y / s).round()]).collect::<Vec<_>>()
        };
        // A corner plane at the lower right on 21:9: the slope goes on, 760 to the right for every 1000 down.
        let wide = at(&[[1920.0, 500.0], [1920.0, 1080.0], [1340.0, 1080.0]], (2560, 1080));
        assert_eq!(wide, vec![[2560.0, 180.0], [2560.0, 1080.0], [1660.0, 1080.0]]);
        // On 16:10 the same plane reaches the lower rim, and its upright side stays at the right one.
        let tall = at(&[[1920.0, 500.0], [1920.0, 1080.0], [1340.0, 1080.0]], (1920, 1200));
        assert_eq!(tall, vec![[1920.0, 560.0], [1920.0, 1200.0], [1280.0, 1200.0]]);
        // What is named `far:` is drawn beyond every rim already.
        let far = poly("far:bar", &[[0.0, 0.0], [300.0, 0.0], [0.0, 200.0]], [0; 4]);
        assert_eq!(reach_the_rim(&far, fit_viewport((1080, 1920))), far.vertices.iter().map(|v| v.pos).collect::<Vec<_>>());
        // A plane in the middle, and any plane on 16:9, stays as it is.
        let inside = [[100.0, 100.0], [300.0, 100.0], [300.0, 200.0]];
        assert_eq!(at(&inside, (2560, 1080))[0], [420.0, 100.0]);
        assert_eq!(at(&[[0.0, 0.0], [300.0, 0.0], [0.0, 200.0]], (1920, 1080)), vec![[0.0, 0.0], [300.0, 0.0], [0.0, 200.0]]);
    }

    #[test]
    fn the_glass_flies_in_and_then_stands_still() {
        let mask = || Texture { width: 64, height: 4, srgb: false, rgba8: vec![255; 64 * 4 * 4] };
        let curve = Texture { width: 64, height: 64, srgb: false, rgba8: vec![255; 64 * 64 * 4] };
        let tex = || Arc::new(shard_mask(&mask(), &curve).unwrap());
        let l = CampLight { sheet: Texture { width: 1, height: 1, srgb: false, rgba8: vec![0; 4] }, water: Texture { width: 1, height: 1, srgb: false, rgba8: vec![0; 4] }, masks: [tex(), tex(), tex(), tex()] };
        let vp = [0.0, 0.0, 1920.0, 1080.0];
        let at = |s: f32| l.shard_items(Screen::Root, ShardOn::Shapes, s, false, vp);
        assert_eq!(at(0.0).len(), 6, "three masks with a piece on the planes, each takes light away and adds some, there from the first frame");
        assert_eq!((at(1.0)[0].blend, at(1.0)[1].blend), (Blend::GlassShade, Blend::GlassLight));
        let place = |s: f32| at(s).iter().map(|i| i.vertices.iter().map(|v| (v.pos, v.uv, v.rgba)).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_ne!(place(0.0), place(0.3));
        // Footage 4d6x1CIgLSc, frames 1000 to 9120 of the Equip page: no piece moves by a pixel.
        assert_eq!(place(19.0 / 30.0), place(60.0));
        // Without motion they are in place from the start.
        let still = |s: f32| l.shard_items(Screen::Root, ShardOn::Shapes, s, true, vp)[0].vertices[0].uv;
        assert_eq!(still(0.0), at(60.0)[0].vertices[0].uv);
        // Equip leaves mask B out.
        // Two passes for each mask with a piece in that layer; glass on the planes stays inside them.
        let equip = |on| l.shard_items(Screen::Camp(CampScreenKind::Equip), on, 1.0, false, vp);
        assert_eq!((equip(ShardOn::Shapes).len(), equip(ShardOn::Water).len()), (6, 0));
        assert!(equip(ShardOn::Shapes).iter().all(|i| i.stencil == StencilMode::TestNotEqual(0)));
    }

    #[test]
    fn behind_a_persona_the_glass_lies_on_the_water_alone() {
        let row = shard_row(Screen::Camp(CampScreenKind::Persona));
        assert!(row.owned.iter().all(|[dark, shapes, _]| (*dark, *shapes) == (0, 0)));
    }
    use p3r_data::{AnimType, CampParamSystem, Plg, SystemSlot, TriangularCursor, UiLayout};

    #[test]
    fn upright_edges_sit_on_whole_pixels_and_slanted_ones_stay() {
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        for out in [(1920, 1080), (2560, 1440), (3840, 2160), (1600, 900)] {
            let vp = fit_viewport(out);
            let bar = shape_to_item(&p3r_ui::art::slab("bar", [100.3, 50.4, 300.0, 1.1], -20.0, [255; 4]), &white, vp);
            let ys: Vec<f32> = bar.vertices.iter().map(|v| v.pos[1]).collect();
            assert!(ys.iter().all(|y| y.fract() == 0.0), "{out:?} {ys:?}");
            assert!(ys[2] - ys[0] >= 1.0, "a thin bar must not vanish: {ys:?}");
            assert_eq!(bar.vertices[0].pos[0], to_output([100.3, 50.4], vp)[0], "a slanted side has no upright edge to move");
        }
    }

    #[test]
    fn roles_place_text_and_calendar_leaves_makoto_out() {
        assert_eq!((align_of("count_right"), align_of("icon_centre"), align_of("row")), (Align::Right, Align::Centre, Align::Left));
        assert!(!hero_style(Screen::Camp(CampScreenKind::Calendar)).visible);
        assert!(hero_style(Screen::Camp(CampScreenKind::Item)).silhouette);
        for k in CampScreenKind::ALL {
            let s = hero_style(Screen::Camp(k));
            assert!(k == CampScreenKind::Calendar || s.visible, "{k:?}");
        }
        assert_eq!(hero_style(Screen::Root), HeroStyle { visible: true, shadow: None, shadow_box: [0.0, 0.0, CANVAS[0], CANVAS[1]], silhouette: false });
    }

    fn root_test_fixture() -> (RootData, Spr, Arc<Texture>, Arc<Texture>) {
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
        let tex12 = Arc::new(Texture { width: 2, height: 2, srgb: true, rgba8: vec![255; 16] });
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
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

    fn system_test_fixture() -> (SystemData, Arc<Texture>) {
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
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        (SystemData { plg, layout, cursors, param }, white)
    }

    #[test]
    fn makoto_falls_past_the_menu_and_is_gone() {
        // The game plays his 14 seconds straight through: he hangs on the number like on a balloon and sinks out of sight.
        for t in [0.0, 2.4, 6.2, 9.0, 13.5] {
            assert_eq!(system_clip_time(t), t, "never held back");
        }
        assert_eq!(system_clip_time(60.0), SYSTEM_FALL, "he does not come round again");
    }

    #[test]
    fn a_look_at_the_settings_does_not_start_the_fall_again() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut c = SystemClock::default();
        assert_eq!(c.entered(Screen::Root, Screen::System, t0, at(20)), at(20));
        assert_eq!(c.entered(Screen::System, Screen::Config, at(20), at(23)), at(23));
        assert_eq!(c.entered(Screen::Config, Screen::System, at(23), at(30)), at(20), "the water went on meanwhile");
        assert_eq!(c.entered(Screen::System, Screen::Root, at(20), at(31)), at(31));
        assert_eq!(c.entered(Screen::Root, Screen::System, at(31), at(40)), at(40), "from the menu it is a new fall");
    }

    #[test]
    fn flat_pieces_are_joined_in_their_order() {
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        let vp = fit_viewport((1920, 1080));
        let rect = |x, id, stencil| UiItem { texture_id: id, stencil, ..canvas_rect_item(x, 0.0, x + 9.0, 9.0, [255; 4], &white, vp) };
        let n = StencilMode::None;
        let out = joined([rect(0.0, Some(1), n), rect(20.0, Some(1), n), rect(40.0, Some(2), n), rect(60.0, Some(1), n), rect(80.0, Some(1), StencilMode::WriteRef(1))].into_iter());
        assert_eq!(out.iter().map(|i| i.vertices.len()).collect::<Vec<_>>(), [8, 4, 4, 4]);
        assert_eq!(out[0].vertices[out[0].indices[6] as usize].pos[0], 20.0, "the second piece keeps its own corners");
    }

    #[test]
    fn a_banner_shares_its_line_with_no_other_text() {
        let (data, white) = system_test_fixture();
        let (state, params, vp) = (SystemState::new(), SystemParams::default(), fit_viewport((1920, 1080)));
        let build = |banner| build_system_items(&state, &data, &params, &Sheet::blank(), &IconSheet::default(), banner, &white, vp).unwrap();
        let (without, with) = (build(None), build(Some("Lock failed")));
        let ys = |i: &UiItem| i.vertices.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.pos[1]), b.max(v.pos[1])));
        let (y0, y1) = ys(with.over.last().unwrap());
        assert!(y0 >= 980.0 && y1 <= 1080.0);
        let (banner, rest) = with.specs.split_last().unwrap();
        assert_eq!(banner.text, "Lock failed");
        assert!(banner.y >= y0 && banner.y + banner.px * 1.25 <= y1 + 1.0);
        for t in rest {
            assert!(t.y + t.px * 1.25 <= y0 + 2.0 || t.y >= y1, "{:?} at {} lies on the banner", t.text, t.y);
        }
        let keys = |items: &[UiItem]| items.iter().flat_map(|i| &i.vertices).filter(|v| v.pos[1] > y0 + 6.0).count();
        assert_eq!(keys(&with.over[..with.over.len() - 1]), 0, "a piece of the guide shows round the banner");
        assert!(keys(&without.over) > 0, "the keys come back with the next frame");
    }

    #[test]
    fn hidpi_2x_scales_viewport_and_text_specs_to_physical_pixels() {
        let out = crate::surface::physical_size((1920, 1080), 2);
        assert_eq!(out, (3840, 2160));

        let vp = fit_viewport(out);
        assert_eq!(vp, [0.0, 0.0, 3840.0, 2160.0]);

        let snap = SnapshotImage {
            width: 3840,
            height: 2160,
            rgba: vec![255; 3840 * 2160 * 4],
        };
        let bg = backdrop_item(&snap, out);
        assert_eq!(bg.vertices[0].pos, [0.0, 0.0]);
        assert_eq!(bg.vertices[2].pos, [3840.0, 2160.0]);

        let (data, spr, tex12, white) = root_test_fixture();
        let params = placeholder_params();
        let vp_1x = fit_viewport((1920, 1080));
        let items_1x = build_root_items(&data, &spr, &tex12, &params, RootEntry::Skill, &white, vp_1x).unwrap();
        let items_2x = build_root_items(&data, &spr, &tex12, &params, RootEntry::Skill, &white, vp).unwrap();
        assert_eq!(items_1x.len(), items_2x.len());
        for (a, b) in items_1x.iter().zip(items_2x.iter()) {
            for (va, vb) in a.vertices.iter().zip(b.vertices.iter()) {
                assert!((vb.pos[0] - va.pos[0] * 2.0).abs() < 1e-3);
                assert!((vb.pos[1] - va.pos[1] * 2.0).abs() < 1e-3);
            }
        }

        let runs = vec![TextRun {
            role: "row",
            text: "Selected".into(),
            x: 100.0,
            y: 200.0,
            max_width: 400.0,
            h: 60.0,
            px: 30.0,
            color: [255; 4],
            selected: true,
        }];
        let specs_1x = text_specs(&runs, vp_1x, Some(0.5), Some("Warn"));
        let specs_2x = text_specs(&runs, vp, Some(0.5), Some("Warn"));
        assert_eq!(specs_2x.len(), 2);
        assert!((specs_2x[0].x - specs_1x[0].x * 2.0).abs() < 1e-3);
        assert!((specs_2x[0].y - specs_1x[0].y * 2.0).abs() < 1e-3);
        assert!((specs_2x[0].px - specs_1x[0].px * 2.0).abs() < 1e-3);
        assert!((specs_2x[0].max_width - specs_1x[0].max_width * 2.0).abs() < 1e-3);
        assert!((specs_2x[1].px - specs_1x[1].px * 2.0).abs() < 1e-3);
    }

    fn root_vfx_test_fixture() -> (RootData, Spr, RootVfxAssets, Arc<Texture>) {
        let poly = |name: &str| {
            format!(
                r#"{{"Vertices":[{{"X":-10.0,"Y":-5.0,"Z":0.0}},{{"X":10.0,"Y":-5.0,"Z":0.0}},{{"X":0.0,"Y":5.0,"Z":0.0}}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"{name}","MinX":-10.0,"MinY":-5.0,"MaxX":10.0,"MaxY":5.0}}"#
            )
        };
        let mut poly_names: Vec<String> = vec!["TitleLogo_MAIN".into()];
        for i in 0..=9 {
            poly_names.push(format!("Top_Num_{i}"));
        }
        let polys: Vec<String> = poly_names.iter().map(|n| poly(n)).collect();
        let plg_json = format!(
            r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#,
            polys.join(",")
        );
        let plg = Plg::from_json(plg_json.as_bytes()).unwrap();

        let mut layout_rows = String::from(r#""TOP_MONEY":{"X":0.0,"Y":-39.0,"Angle":0.0,"Scale":1.0},"#);
        let mut cursor_rows = String::new();
        for (i, e) in RootEntry::ALL.iter().enumerate() {
            let y = i as f32 * 50.0;
            layout_rows += &format!(r#""{}":{{"X":10.0,"Y":{y},"Angle":0.0,"Scale":0.6}},"#, e.layout_row());
            let p = e.cursor_row();
            cursor_rows += &format!(r#""{p}_W":{{"X0":0.0,"Y0":0.0,"X1":10.0,"Y1":0.0,"X2":0.0,"Y2":10.0}},"{p}_R":{{"X0":0.0,"Y0":0.0,"X1":8.0,"Y1":0.0,"X2":0.0,"Y2":8.0}},"#);
        }
        let tbl = |s: &str| format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#, s.trim_end_matches(','));
        let layout = UiLayout::from_json(tbl(&layout_rows).as_bytes()).unwrap();
        let cursors = TriangularCursor::from_json(tbl(&cursor_rows).as_bytes()).unwrap();

        let mut spr_entries = Vec::new();
        for i in 0..=149 {
            let entry = match i {
                15..=23 | 26 | 28 => r#"{"Width":320.0,"Height":100.0,"U0":0.05,"V0":0.1,"U1":0.25,"V1":0.2,"Texture":{"ObjectName":"Texture2D'T_UI_Camp_00_texture'"},"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#,
                140..=143 => r#"{"Width":960.0,"Height":948.0,"U0":0.0,"V0":0.0,"U1":0.5,"V1":0.5,"Texture":{"ObjectName":"Texture2D'T_UI_Camp_03_texture'"},"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#,
                144..=147 => r#"{"Width":960.0,"Height":948.0,"U0":0.0,"V0":0.0,"U1":0.5,"V1":0.5,"Texture":{"ObjectName":"Texture2D'T_UI_Camp_04_texture'"},"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#,
                148..=149 => r#"{"Width":960.0,"Height":948.0,"U0":0.0,"V0":0.0,"U1":0.5,"V1":0.5,"Texture":{"ObjectName":"Texture2D'T_UI_Camp_05_texture'"},"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#,
                _ => r#"{"Width":0.0,"Height":0.0,"U0":0.0,"V0":0.0,"U1":0.0,"V1":0.0,"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#,
            };
            spr_entries.push(entry.to_string());
        }
        let spr_json = format!(
            r#"{{"exports":[{{"Type":"SprAsset","Properties":{{"mTexArray":[{{"ObjectName":"Texture2D'T_UI_Camp_00_texture'"}},{{"ObjectName":"Texture2D'T_UI_Camp_03_texture'"}},{{"ObjectName":"Texture2D'T_UI_Camp_04_texture'"}},{{"ObjectName":"Texture2D'T_UI_Camp_05_texture'"}}],"SprDatas":[{{"Key":"0","Value":{{"SprDatas":[{}]}}}}]}}}}]}}"#,
            spr_entries.join(",")
        );
        let spr = Spr::from_json(spr_json.as_bytes()).unwrap();

        let top_json = br#"{"exports":[{"Type":"DataTable","Rows":{"NewRow":{"TopInTitleFrame":10,"TopInTitleWait":8,"TopInMenuFrame":24,"TopInMenuWait":0,"TopInMenuInterval":2,"TopInWhiteCursorFrame":10,"TopInWhiteCursorWait":20,"TopInRedCursorFrame":10,"TopInRedCursorWait":28,"TopInDist":-1150.0,"TopInMenuDist":-50.0}}}]}"#;
        let param_top = p3r_data::CampParamTop::from_json(top_json).unwrap();
        let uim_box = br#"{"exports":[{"Type":"UimAsset","Properties":{"UimData":{"frameNum":4,"vertexNum":4,"polygonNum":2,"indexNum":6,"geomFormat":1,"animFormat":1,"p2DGeomVertex":[{"x":-100.0,"y":50.0},{"x":100.0,"y":50.0},{"x":-100.0,"y":-50.0},{"x":100.0,"y":-50.0}],"p2DAnimVertex":[{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":10.0,"y":5.0},{"x":10.0,"y":5.0},{"x":10.0,"y":-5.0},{"x":10.0,"y":-5.0},{"x":5.0,"y":2.0},{"x":5.0,"y":2.0},{"x":5.0,"y":-2.0},{"x":5.0,"y":-2.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0}],"Indices":[0,1,2,2,1,3]}}}]}"#;
        let cursor_anim = p3r_ui::RootCursorAnim {
            bounce: p3r_data::Uim::from_json(uim_box).unwrap(),
            pulse: p3r_data::Uim::from_json(uim_box).unwrap(),
            txt_on: p3r_data::Uim::from_json(uim_box).unwrap(),
        };
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        let assets = RootVfxAssets {
            tex00: Arc::new(Texture { width: 4, height: 4, srgb: true, rgba8: vec![255; 64] }),
            tex03: Arc::new(Texture { width: 4, height: 4, srgb: true, rgba8: vec![255; 64] }),
            tex04: Arc::new(Texture { width: 4, height: 4, srgb: true, rgba8: vec![255; 64] }),
            tex05: Arc::new(Texture { width: 4, height: 4, srgb: true, rgba8: vec![255; 64] }),
            param_top,
            cursor_anim,
        };
        (RootData { plg, layout, cursors }, spr, assets, white)
    }

    #[test]
    fn build_root_vfx_layers_stencils_white_cursor_and_selected_red_label() {
        let (data, spr, assets, white) = root_vfx_test_fixture();
        let vp = fit_viewport((1920, 1080));
        let status = p3r_ui::RootStatusText {
            primary: "THU 12/03  05:20".into(),
            secondary: "BAT 100% · VOL 50%".into(),
        };
        let (pre_hero, post_hero, specs) = build_root_vfx_layers(
            &data,
            &spr,
            &assets,
            RootEntry::System,
            &p3r_ui::RootAnimClock::steady(),
            &status,
            None,
            &white,
            vp,
        )
        .unwrap();
        assert_eq!(pre_hero.len(), 1, "strip, wedge, title and both digits are drawn in one go");
        let w_idx = post_hero.iter().position(|i| i.stencil == StencilMode::WriteRef(1)).unwrap();
        let not_eq_idx = post_hero.iter().position(|i| i.stencil == StencilMode::TestNotEqual(1)).unwrap();
        let eq_idx = post_hero.iter().position(|i| i.stencil == StencilMode::TestEqual(1)).unwrap();
        assert!(w_idx < not_eq_idx && w_idx < eq_idx, "selected black/red passes must draw after _W cursor");
        assert_eq!(
            post_hero.iter().filter(|i| i.texture_id == Some(ROOT_TEX00_ID)).map(|i| i.indices.len() / 6).sum::<usize>(),
            10,
            "8 unselected labels + selected TestNotEqual(1) + selected TestEqual(1)"
        );
        assert!(post_hero.iter().all(|i| !matches!(
            i.texture_id,
            Some(ROOT_TEX03_ID | ROOT_TEX04_ID | ROOT_TEX05_ID)
        )));
        assert!(specs.iter().any(|s| s.text.contains("THU 12/03")));
    }
}
