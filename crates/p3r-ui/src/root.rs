//! The Camp Root screen: nine entries placed by the game's layout rows, and the selection wedges.
//!
//! Positions, rotations and scales come only from the data tables. What the tables do not state is passed in
//! as parameters (`RootParams`) and recorded in `data/unknown.json`: the anchor, the polygon unit scale, the
//! byte order of packed colours, the label and wedge colours, and which polygon draws which label.
use crate::Shared;
use crate::art::{Art, GuideLine};
use crate::skill::TextRun;
use p3r_data::{CampParamTop, Plg, TriangularCursor, UiLayout, Uim};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootEntry {
    Skill,
    Item,
    Equip,
    Persona,
    Status,
    Quest,
    Commu,
    Calendar,
    System,
}

impl RootEntry {
    pub const ALL: [RootEntry; 9] = [RootEntry::Skill, RootEntry::Item, RootEntry::Equip, RootEntry::Persona, RootEntry::Status, RootEntry::Quest, RootEntry::Commu, RootEntry::Calendar, RootEntry::System];

    fn upper(self) -> &'static str {
        match self {
            RootEntry::Skill => "SKILL",
            RootEntry::Item => "ITEM",
            RootEntry::Equip => "EQUIP",
            RootEntry::Persona => "PERSONA",
            RootEntry::Status => "STATUS",
            RootEntry::Quest => "QUEST",
            RootEntry::Commu => "COMMU",
            RootEntry::Calendar => "CALENDAR",
            RootEntry::System => "SYSTEM",
        }
    }
    /// Row of `DT_UILayout_CampRoot`, e.g. `TOP_ITEM_SKILL`.
    pub fn layout_row(self) -> String {
        format!("TOP_ITEM_{}", self.upper())
    }
    /// Prefix of the rows of `DT_UITriangularCursor_CampRoot`, e.g. `TOP_SKILL` (`_W` and `_R` follow).
    pub fn cursor_row(self) -> String {
        format!("TOP_{}", self.upper())
    }
    pub fn name(self) -> &'static str {
        match self {
            RootEntry::Skill => "Skill",
            RootEntry::Item => "Item",
            RootEntry::Equip => "Equip",
            RootEntry::Persona => "Persona",
            RootEntry::Status => "Status",
            RootEntry::Quest => "Quest",
            RootEntry::Commu => "Commu",
            RootEntry::Calendar => "Calendar",
            RootEntry::System => "System",
        }
    }
    /// Crisp label sprite index on `T_UI_Camp_00_texture` (`SPR_UI_Camp` indices `15..=23`).
    pub fn crisp_sprite_index(self) -> usize {
        ROOT_CRISP_SPRITES
            .iter()
            .find(|(e, _)| *e == self)
            .map(|(_, idx)| *idx)
            .unwrap_or(15)
    }
    /// 1-based Root menu slot number (`1..=9` for `Top_Num_1`..`Top_Num_9`).
    pub fn slot_number(self) -> usize {
        match self {
            RootEntry::Skill => 1,
            RootEntry::Item => 2,
            RootEntry::Equip => 3,
            RootEntry::Persona => 4,
            RootEntry::Status => 5,
            RootEntry::Quest => 6,
            RootEntry::Commu => 7,
            RootEntry::Calendar => 8,
            RootEntry::System => 9,
        }
    }
}

/// All 9 crisp Root entry label sprite indices on `T_UI_Camp_00_texture` (`SPR_UI_Camp` `15..=23`).
pub const ROOT_CRISP_SPRITES: [(RootEntry, usize); 9] = [
    (RootEntry::Skill, 15),
    (RootEntry::Item, 16),
    (RootEntry::Equip, 17),
    (RootEntry::Persona, 18),
    (RootEntry::Status, 19),
    (RootEntry::Quest, 20),
    (RootEntry::Commu, 21),
    (RootEntry::Calendar, 22),
    (RootEntry::System, 23),
];


/// Which polygon of `PLG_UI_Camp` draws which entry's label. Not in the assets: an entry without a binding is
/// reported by `root_scene` and not drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RootBindings {
    pairs: Vec<(RootEntry, String)>,
}
impl RootBindings {
    pub fn from_pairs(pairs: &[(RootEntry, &str)]) -> RootBindings {
        RootBindings { pairs: pairs.iter().map(|(e, n)| (*e, n.to_string())).collect() }
    }
    pub fn polygon(&self, e: RootEntry) -> Option<&str> {
        self.pairs.iter().find(|(x, _)| *x == e).map(|(_, n)| n.as_str())
    }
}

/// Byte order of the packed `u32` vertex colours (not stated by the assets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourOrder {
    /// `R << 24 | G << 16 | B << 8 | A`
    Rgba,
    /// `A << 24 | B << 16 | G << 8 | R`
    Abgr,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootParams {
    /// Anchor of the layout rows on the 1920x1080 canvas.
    pub anchor: [f32; 2],
    /// Canvas pixels per polygon unit (before the row's own scale).
    pub plg_unit_scale: f32,
    pub colour_order: ColourOrder,
    /// Multiplied into the polygon's vertex colours: unselected and selected labels.
    pub label_tint: [u8; 4],
    pub label_tint_selected: [u8; 4],
    pub wedge_white: [u8; 4],
    pub wedge_red: [u8; 4],
}

pub struct RootData {
    pub plg: Plg,
    pub layout: UiLayout,
    pub cursors: TriangularCursor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub rgba: [u8; 4],
}

/// One flat-coloured triangle list, in draw order, on the 1920x1080 canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneItem {
    pub name: String,
    pub vertices: Shared<SceneVertex>,
    pub indices: Shared<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootScene {
    pub items: Vec<SceneItem>,
    /// Entries with no polygon binding: not drawn.
    pub unbound: Vec<RootEntry>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SceneError {
    #[error("polygon {0} is not in the polygon data")]
    MissingPolygon(String),
    #[error("row {0} is not in its table")]
    MissingRow(String),
    #[error("animation type {0} is not known; its curve is not in the assets")]
    UnknownAnim(String),
}

pub(crate) fn unpack(c: u32, order: ColourOrder) -> [u8; 4] {
    match order {
        ColourOrder::Rgba => [(c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8],
        ColourOrder::Abgr => [c as u8, (c >> 8) as u8, (c >> 16) as u8, (c >> 24) as u8],
    }
}
pub(crate) fn mul(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    let m = |x: u8, y: u8| ((x as u32 * y as u32 + 127) / 255) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
}

/// Builds the Root scene for `selection`: the white and red wedges of the selected entry (at its row), then every
/// bound label at its row (anchor plus offset, rotated by the row angle, scaled by row scale times the polygon unit).
pub fn root_scene(data: &RootData, params: &RootParams, bindings: &RootBindings, selection: RootEntry) -> Result<RootScene, SceneError> {
    let mut items = Vec::new();
    // Wedges first (`_R` larger outer backing before `_W` white foreground), then labels on top
    // (`ui.root_draw_order`, frames 543/4300 show selected red/black label over white wedge with crimson outer rim).
    let sel_row_name = selection.layout_row();
    let sel_row = data.layout.row(&sel_row_name).ok_or_else(|| SceneError::MissingRow(sel_row_name.clone()))?;
    for (suffix, kind, colour) in [("_R", "wedge_red", params.wedge_red), ("_W", "wedge_white", params.wedge_white)] {
        let row_name = format!("{}{suffix}", selection.cursor_row());
        let corners = data.cursors.row(&row_name).ok_or_else(|| SceneError::MissingRow(row_name.clone()))?;
        let vertices: Vec<_> = corners.iter().map(|c| SceneVertex { pos: [params.anchor[0] + sel_row.x + c[0], params.anchor[1] + sel_row.y + c[1]], uv: [0.0, 0.0], rgba: colour }).collect();
        items.push(SceneItem { name: format!("{kind}:{}", selection.name()), vertices: vertices.into(), indices: vec![0, 1, 2].into() });
    }
    let mut unbound = Vec::new();
    for entry in RootEntry::ALL {
        let Some(poly_name) = bindings.polygon(entry) else {
            unbound.push(entry);
            continue;
        };
        let row_name = entry.layout_row();
        let row = data.layout.row(&row_name).ok_or_else(|| SceneError::MissingRow(row_name.clone()))?;
        let poly = data.plg.polygon(poly_name).ok_or_else(|| SceneError::MissingPolygon(poly_name.to_string()))?;
        let (sin, cos) = row.angle.to_radians().sin_cos();
        let k = row.scale * params.plg_unit_scale;
        let tint = if entry == selection { params.label_tint_selected } else { params.label_tint };
        let vertices = poly
            .vertices
            .iter()
            .zip(&poly.colors_packed)
            .map(|(v, c)| {
                let (x, y) = (v[0] * k, v[1] * k);
                SceneVertex { pos: [params.anchor[0] + row.x + x * cos - y * sin, params.anchor[1] + row.y + x * sin + y * cos], uv: [0.0, 0.0], rgba: mul(unpack(*c, params.colour_order), tint) }
            })
            .collect();
        items.push(SceneItem { name: format!("label:{}", entry.name()), vertices, indices: poly.indices.clone().into() });
    }
    Ok(RootScene { items, unbound })
}

const ROOT_MENU_ORIGIN: [f32; 2] = [898.0, 396.0];
/// The words that are not chosen, in the three tones of the game: rows are the chosen entry, columns the words, SKILL to
/// SYSTEM ('-' is the chosen one). Most frequent colour of each word, footage 4d6x1CIgLSc, one frame per chosen entry.
const ROOT_TONES: [&[u8; 9]; 9] =
    [b"-CBACBAAC", b"A-BACBABC", b"AC-ACBAAC", b"ABB-CBABC", b"ABBA-BABC", b"ABBAC-ABC", b"ACBACB-BC", b"ABBACBA-C", b"ABBABBAB-"];
/// While the menu opens the words come out of the water from the lowest up, each `menu_interval` frames after the one below
/// it, and all are whole in this frame (footage frames 138 to 173, good to about a tenth).
const ROOT_WORDS_WHOLE: f32 = 35.0;

fn root_tone(selection: RootEntry, word: usize) -> [u8; 4] {
    match ROOT_TONES[selection.slot_number() - 1][word] {
        b'A' => [104, 251, 252, 255],
        b'B' => [107, 229, 253, 255],
        _ => [12, 201, 253, 255],
    }
}
const ROOT_SELECTED_RED: [u8; 4] = [252, 0, 0, 255];
const ROOT_CURSOR_PINK: [u8; 4] = [249, 45, 180, 255];
const ROOT_BLACK: [u8; 4] = [0, 0, 0, 255];
const ROOT_WHITE: [u8; 4] = [255, 255, 255, 255];
const ROOT_TOP_NUM_GREY: [u8; 4] = [116, 116, 116, 255];
/// The frame in which Makoto's hair enters from the top, and the time the title takes to come down with him.
const ROOT_BODY_WAIT: u32 = 16;
const ROOT_TITLE_FRAMES: u32 = 12;
/// Lower edge of the white, per frame: height at the left side of the canvas and at the column `ROOT_EDGE_X`.
/// It keeps behind the hair (measured on renders), rests while the hair covers everything, then opens the last
/// corner like a fan.
const ROOT_EDGE_X: f32 = 460.0;
const ROOT_EDGE: [(f32, f32, f32); 10] = [
    (16.0, 0.0, 0.0),
    (17.0, 110.0, 130.0),
    (18.0, 340.0, 360.0),
    (19.0, 500.0, 520.0),
    (20.0, 630.0, 650.0),
    (21.0, 715.0, 730.0),
    (22.0, 770.0, 770.0),
    (30.0, 775.0, 770.0),
    (31.0, 1090.0, 830.0),
    (36.0, 2700.0, 1140.0),
];
const ROOT_FPS: f32 = 60.0;

/// Ease-out curve matching `EOneAnimType::CurveUp2`.
pub fn ease_curve_up2(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    1.0 - (1.0 - u) * (1.0 - u)
}

/// Evaluates frame-based wait + duration animation returning progress in `[0.0, 1.0]`.
pub fn evaluate_anim_frames(elapsed_frames: f32, wait_frames: u32, duration_frames: u32) -> f32 {
    let wait = wait_frames as f32;
    if duration_frames == 0 {
        return if elapsed_frames >= wait { 1.0 } else { 0.0 };
    }
    if elapsed_frames <= wait {
        return 0.0;
    }
    ease_curve_up2((elapsed_frames - wait) / duration_frames as f32)
}

/// Animation clocks driving Root entrance and cursor bounce VFX.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootAnimClock {
    pub is_initial_enter: bool,
    pub elapsed_enter_sec: f32,
    pub elapsed_select_sec: f32,
}

impl RootAnimClock {
    /// Settled post-entrance state with zero active bounce/splash (used by Reduced motion & subscreen return).
    pub fn steady() -> Self {
        Self {
            is_initial_enter: false,
            elapsed_enter_sec: 10.0,
            elapsed_select_sec: 10.0,
        }
    }
}

/// Preloaded Root cursor & text bounce UIM curves.
#[derive(Debug, Clone, PartialEq)]
pub struct RootCursorAnim {
    pub bounce: Uim,
    pub pulse: Uim,
    pub txt_on: Uim,
}

impl RootCursorAnim {
    fn uim_bounds_at(uim: &Uim, frame: u32) -> Option<(f32, f32, f32)> {
        let anim = uim.positions_at(frame).ok()?;
        if uim.vertices.is_empty() || anim.is_empty() {
            return None;
        }
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (v, d) in uim.vertices.iter().zip(anim.iter()) {
            let x = v.x + d[0];
            let y = v.y + d[1];
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        Some(((min_x + max_x) * 0.5, max_x - min_x, max_y - min_y))
    }

    /// Returns cursor horizontal bounce `dx` and vertical scale `scale_y` at `elapsed_select_frames`.
    pub fn cursor_bounce(&self, elapsed_select_frames: f32) -> (f32, f32) {
        let dt = elapsed_select_frames.max(0.0);
        let f_idx = dt.floor() as u32;
        if f_idx < self.bounce.frame_count {
            let last = self.bounce.frame_count.saturating_sub(1);
            if let (Some((cx, _, _)), Some((rest_cx, _, _))) = (
                Self::uim_bounds_at(&self.bounce, f_idx),
                Self::uim_bounds_at(&self.bounce, last),
            ) {
                return ((cx - rest_cx).clamp(-60.0, 60.0), 1.0);
            }
            return (0.0, 1.0);
        }
        let pulse_idx = f_idx - self.bounce.frame_count;
        if pulse_idx < self.pulse.frame_count {
            if let (Some((_, _, h0)), Some((_, _, h))) = (
                Self::uim_bounds_at(&self.pulse, 0),
                Self::uim_bounds_at(&self.pulse, pulse_idx),
            ) {
                if h0 > 1e-3 {
                    return (0.0, (h / h0).clamp(0.5, 1.5));
                }
            }
        }
        (0.0, 1.0)
    }

    /// Returns selected-label transient scale factor at `elapsed_select_frames`.
    pub fn selected_text_scale(&self, elapsed_select_frames: f32) -> f32 {
        let f_idx = elapsed_select_frames.max(0.0).floor() as u32;
        if f_idx >= self.txt_on.frame_count {
            return 1.0;
        }
        if let (Some((_, w0, _)), Some((_, w, _))) = (
            Self::uim_bounds_at(&self.txt_on, 0),
            Self::uim_bounds_at(&self.txt_on, f_idx),
        ) {
            if w0 > 1e-3 {
                return (w / w0).clamp(0.8, 1.4);
            }
        }
        1.0
    }
}

/// Crisp desktop status lines rendered inside the top-left white badge box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootStatusText {
    pub primary: String,
    pub secondary: String,
}

/// Canvas placement parameters for one Root sprite label (`T_UI_Camp_00_texture`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootSpritePlacement {
    pub entry: RootEntry,
    pub sprite_index: usize,
    pub center: [f32; 2],
    pub scale: f32,
    pub angle_deg: f32,
    pub rgba: [u8; 4],
}

/// Complete layered M8 Root VFX scene (in 1920x1080 canvas coordinates).
#[derive(Debug, Clone, PartialEq)]
pub struct RootVfxSpec {
    pub pre_hero_shapes: Vec<SceneItem>,
    pub base_labels: Vec<RootSpritePlacement>,
    pub red_cursor: Option<SceneItem>,
    pub white_cursor: Option<SceneItem>,
    pub selected_red_label: RootSpritePlacement,
    pub badge_shapes: Vec<SceneItem>,
    /// What the selected entry does, over the keys, at the lower right.
    pub guide: Vec<SceneItem>,
    pub texts: Vec<TextRun>,
}

fn rect_item(name: &str, x0: f32, y0: f32, x1: f32, y1: f32, rgba: [u8; 4]) -> SceneItem {
    let v = |x, y| SceneVertex { pos: [x, y], uv: [0.0, 0.0], rgba };
    SceneItem {
        name: name.to_string(),
        vertices: vec![v(x0, y0), v(x1, y0), v(x0, y1), v(x1, y1)].into(),
        indices: vec![0, 1, 2, 2, 1, 3].into(),
    }
}

fn plg_item_at(
    plg: &Plg,
    poly_name: &str,
    item_name: &str,
    pos: [f32; 2],
    scale: f32,
    color: [u8; 4],
) -> Result<SceneItem, SceneError> {
    let poly = plg
        .polygon(poly_name)
        .ok_or_else(|| SceneError::MissingPolygon(poly_name.to_string()))?;
    let vertices = poly
        .vertices
        .iter()
        .zip(&poly.colors_packed)
        .map(|(v, packed)| {
            let va = unpack(*packed, ColourOrder::Rgba)[3];
            let rgba = [color[0], color[1], color[2], ((color[3] as u32 * va as u32 + 127) / 255) as u8];
            SceneVertex {
                pos: [pos[0] + v[0] * scale, pos[1] + v[1] * scale],
                uv: [0.0, 0.0],
                rgba,
            }
        })
        .collect();
    Ok(SceneItem {
        name: item_name.to_string(),
        vertices,
        indices: poly.indices.clone().into(),
    })
}

fn cursor_triangle_item(
    cursors: &TriangularCursor,
    row_name: &str,
    item_name: &str,
    cx: f32,
    cy: f32,
    dx: f32,
    scale_y: f32,
    rgba: [u8; 4],
) -> Result<SceneItem, SceneError> {
    let corners = cursors
        .row(row_name)
        .ok_or_else(|| SceneError::MissingRow(row_name.to_string()))?;
    let vertices = corners
        .iter()
        .map(|c| SceneVertex {
            pos: [cx + dx + c[0], cy + c[1] * scale_y],
            uv: [0.0, 0.0],
            rgba,
        })
        .collect();
    Ok(SceneItem {
        name: item_name.to_string(),
        vertices,
        indices: vec![0, 1, 2].into(),
    })
}

/// Heights of the white's lower edge at column 0 and at `ROOT_EDGE_X`; `None` once all of it is there.
fn root_edge(frame: f32) -> Option<[f32; 2]> {
    if frame <= ROOT_EDGE[0].0 {
        // Above the title too, which waits over the screen.
        return Some([f32::MIN / 4.0; 2]);
    }
    let i = ROOT_EDGE.iter().position(|k| k.0 > frame)?;
    let (a, b) = (ROOT_EDGE[i - 1], ROOT_EDGE[i]);
    let t = (frame - a.0) / (b.0 - a.0);
    Some([a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t])
}

/// What of `item` lies above the edge.
fn cut_below(item: SceneItem, [left, right]: [f32; 2]) -> SceneItem {
    let above = |v: &SceneVertex| left + (right - left) * v.pos[0] / ROOT_EDGE_X - v.pos[1];
    let mut out = SceneItem { name: item.name, vertices: Shared::default(), indices: Shared::default() };
    for t in item.indices.chunks_exact(3) {
        let corners = [0, 1, 2].map(|k| item.vertices[t[k] as usize]);
        let mut kept: Vec<SceneVertex> = Vec::with_capacity(4);
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            let (da, db) = (above(&a), above(&b));
            if da > 0.0 {
                kept.push(a);
            }
            if (da > 0.0) != (db > 0.0) {
                let u = da / (da - db);
                let mix = |p: f32, q: f32| p + (q - p) * u;
                kept.push(SceneVertex { pos: [mix(a.pos[0], b.pos[0]), mix(a.pos[1], b.pos[1])], ..a });
            }
        }
        let base = out.vertices.len() as u32;
        out.indices.extend((2..kept.len() as u32).flat_map(|k| [base, base + k - 1, base + k]));
        out.vertices.extend(kept);
    }
    out
}

/// Builds the authentic M8 Root VFX scene: pre-hero white strip/wedge + TitleLogo_MAIN + Top_Num_0X,
/// crisp 9 menu labels with dual-color black/red stencil cutout, animated cursors, status badge,
/// and crisp HUD hints.
pub fn root_vfx_scene(
    data: &RootData,
    param_top: &CampParamTop,
    cursor_anim: &RootCursorAnim,
    selection: RootEntry,
    clock: &RootAnimClock,
    status: &RootStatusText,
    desktop_hint: Option<&str>,
) -> Result<RootVfxSpec, SceneError> {
    let elapsed_enter = clock.elapsed_enter_sec.max(0.0) * ROOT_FPS;
    let elapsed_select = clock.elapsed_select_sec.max(0.0) * ROOT_FPS;

    // The table of the game moves the title by one height of the screen (`TopInDist`): from the top, with Makoto.
    let (title_offset_y, edge) = if clock.is_initial_enter {
        let t = evaluate_anim_frames(elapsed_enter, ROOT_BODY_WAIT, ROOT_TITLE_FRAMES);
        ((1.0 - t) * param_top.in_dist, root_edge(elapsed_enter))
    } else {
        (0.0, None)
    };

    let strip = rect_item(
        "root:left_white_strip",
        0.0,
        0.0,
        225.0,
        1080.0,
        ROOT_WHITE,
    );
    let wedge_verts = [
        [0.0, 0.0],
        [952.0, 0.0],
        [260.0, 1080.0],
        [0.0, 1080.0],
    ];
    let wedge = SceneItem {
        name: "root:left_white_wedge".to_string(),
        vertices: wedge_verts
            .iter()
            .map(|p| SceneVertex {
                pos: *p,
                uv: [0.0, 0.0],
                rgba: ROOT_WHITE,
            })
            .collect(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
    };

    let title_main = plg_item_at(
        &data.plg,
        "TitleLogo_MAIN",
        "root:title_main",
        [267.0, 253.0 + title_offset_y],
        1.0,
        ROOT_BLACK,
    )?;
    let top_num_0 = plg_item_at(
        &data.plg,
        "Top_Num_0",
        "root:top_num_0",
        [238.0, -145.0 + title_offset_y],
        1.12,
        ROOT_TOP_NUM_GREY,
    )?;
    let slot = selection.slot_number();
    let slot_poly_name = format!("Top_Num_{slot}");
    let top_num_slot = plg_item_at(
        &data.plg,
        &slot_poly_name,
        &format!("root:top_num_{slot}"),
        [245.0, 68.0 + title_offset_y],
        1.12,
        ROOT_TOP_NUM_GREY,
    )?;

    let mut pre_hero_shapes = vec![strip, wedge, title_main, top_num_0, top_num_slot];
    if let Some(edge) = edge {
        pre_hero_shapes = pre_hero_shapes.into_iter().map(|s| cut_below(s, edge)).collect();
    }

    // The table lets the white part start 8 frames before the red one; on the footage both are first seen in the same frame.
    let cursor_wait = param_top.red_cursor_wait.max(param_top.white_cursor_wait);
    // Delay cursor-on text/wedge bounce until white cursor is visible during initial entrance.
    let active_select_frames = if clock.is_initial_enter {
        let cursor_visible_frames = (elapsed_enter - cursor_wait as f32).max(0.0);
        elapsed_select.min(cursor_visible_frames)
    } else {
        elapsed_select
    };
    let text_scale = if clock.is_initial_enter && elapsed_enter < cursor_wait as f32 {
        1.0
    } else {
        cursor_anim.selected_text_scale(active_select_frames)
    };

    let mut base_labels = Vec::with_capacity(RootEntry::ALL.len());
    let mut selected_placement = None;
    for (i, entry) in RootEntry::ALL.iter().enumerate() {
        let row_name = entry.layout_row();
        let row = data
            .layout
            .row(&row_name)
            .ok_or_else(|| SceneError::MissingRow(row_name))?;
        let item_t = if clock.is_initial_enter {
            evaluate_anim_frames(elapsed_enter, param_top.menu_wait, param_top.menu_frame)
        } else {
            1.0
        };
        let dx = (1.0 - item_t) * param_top.in_menu_dist;
        let alpha = if clock.is_initial_enter {
            let from = (param_top.menu_wait + (RootEntry::ALL.len() - 1 - i) as u32 * param_top.menu_interval) as f32;
            ((elapsed_enter - from) / (ROOT_WORDS_WHOLE - from).max(1.0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let center = [ROOT_MENU_ORIGIN[0] + row.x + dx, ROOT_MENU_ORIGIN[1] + row.y];
        let is_selected = *entry == selection;
        let placement = RootSpritePlacement {
            entry: *entry,
            sprite_index: entry.crisp_sprite_index(),
            center,
            scale: if is_selected { 1.0 * text_scale } else { row.scale },
            angle_deg: row.angle,
            rgba: {
                let [r, g, b, _] = if is_selected { ROOT_BLACK } else { root_tone(selection, i) };
                [r, g, b, (alpha * 255.0).round() as u8]
            },
        };
        if is_selected {
            selected_placement = Some(RootSpritePlacement {
                rgba: ROOT_SELECTED_RED,
                ..placement
            });
        }
        base_labels.push(placement);
    }
    let selected_red_label =
        selected_placement.ok_or_else(|| SceneError::MissingRow(selection.layout_row()))?;

    let sel_row_name = selection.layout_row();
    let sel_row = data
        .layout
        .row(&sel_row_name)
        .ok_or_else(|| SceneError::MissingRow(sel_row_name))?;
    let active_cx = ROOT_MENU_ORIGIN[0] + sel_row.x;
    let active_cy = ROOT_MENU_ORIGIN[1] + sel_row.y;
    let (white_t, red_t) = if clock.is_initial_enter {
        (
            evaluate_anim_frames(
                elapsed_enter,
                cursor_wait,
                param_top.white_cursor_frame,
            ),
            evaluate_anim_frames(
                elapsed_enter,
                param_top.red_cursor_wait,
                param_top.red_cursor_frame,
            ),
        )
    } else {
        (1.0, 1.0)
    };
    let (bounce_dx, bounce_scale_y) = cursor_anim.cursor_bounce(active_select_frames);

    let red_cursor = if red_t > 0.0 {
        Some(cursor_triangle_item(
            &data.cursors,
            &format!("{}_R", selection.cursor_row()),
            &format!("root:red_cursor:{}", selection.name()),
            active_cx,
            active_cy,
            bounce_dx + (1.0 - red_t) * param_top.in_menu_dist,
            bounce_scale_y,
            ROOT_CURSOR_PINK,
        )?)
    } else {
        None
    };

    let white_cursor = if white_t > 0.0 {
        Some(cursor_triangle_item(
            &data.cursors,
            &format!("{}_W", selection.cursor_row()),
            &format!("root:white_cursor:{}", selection.name()),
            active_cx,
            active_cy,
            bounce_dx + (1.0 - white_t) * param_top.in_menu_dist,
            bounce_scale_y,
            ROOT_WHITE,
        )?)
    } else {
        None
    };

    let money_y = data.layout.row("TOP_MONEY").map(|r| r.y).unwrap_or(-39.0);
    let badge_x = 168.0;
    let badge_y = (91.0 + money_y).max(24.0);
    let badge_w = 328.0;
    let badge_h = 94.0;
    let border = 2.0;
    let mut badge_shapes = vec![
        rect_item("root:badge_border", badge_x, badge_y, badge_x + badge_w, badge_y + badge_h, ROOT_BLACK),
        rect_item(
            "root:badge_fill",
            badge_x + border,
            badge_y + border,
            badge_x + badge_w - border,
            badge_y + badge_h - border,
            ROOT_WHITE,
        ),
    ];

    // As the wallet of the game stands there (footage frame 560): the figure in Amrys, a small slanted word under it.
    let texts = vec![TextRun {
        role: "root_badge_primary",
        text: status.primary.clone(),
        x: badge_x + 17.0,
        y: badge_y + 8.0,
        max_width: badge_w - 30.0,
        h: 50.0,
        px: 40.0,
        color: ROOT_BLACK,
        selected: false,
    }];
    let note = GuideLine { text: &status.secondary, left: badge_x + 18.0, base: badge_y + 79.0, cap: 13.0, upright: false };
    badge_shapes.push(note.plain("root:badge_note", ROOT_BLACK));

    let mut lower = Art::default();
    if let Some(hint) = desktop_hint {
        lower.guide_named("Command", hint, &[("F1", "All keys"), ("Type", "Search"), ("Enter", "Open"), ("Esc", "Close")]);
    }

    Ok(RootVfxSpec {
        pre_hero_shapes,
        base_labels,
        red_cursor,
        white_cursor,
        selected_red_label,
        badge_shapes,
        guide: lower.shapes,
        texts,
    })
}
