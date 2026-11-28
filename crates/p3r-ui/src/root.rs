//! The Camp Root screen: nine entries placed by the game's layout rows, and the selection wedges.
//!
//! Positions, rotations and scales come only from the data tables. What the tables do not state is passed in
//! as parameters (`RootParams`) and recorded in `data/unknown.json`: the anchor, the polygon unit scale, the
//! byte order of packed colours, the label and wedge colours, and which polygon draws which label.
use p3r_data::{Plg, TriangularCursor, UiLayout};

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
}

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
    pub vertices: Vec<SceneVertex>,
    pub indices: Vec<u32>,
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
    // Wedges first: the footage shows the selected label on top of its red wedge. The offset of a wedge's corners is
    // the selected entry's own row (checked on footage frame 4300, STATS selected), not the anchor alone.
    let sel_row_name = selection.layout_row();
    let sel_row = data.layout.row(&sel_row_name).ok_or_else(|| SceneError::MissingRow(sel_row_name.clone()))?;
    for (suffix, kind, colour) in [("_W", "wedge_white", params.wedge_white), ("_R", "wedge_red", params.wedge_red)] {
        let row_name = format!("{}{suffix}", selection.cursor_row());
        let corners = data.cursors.row(&row_name).ok_or_else(|| SceneError::MissingRow(row_name.clone()))?;
        let vertices = corners.iter().map(|c| SceneVertex { pos: [params.anchor[0] + sel_row.x + c[0], params.anchor[1] + sel_row.y + c[1]], uv: [0.0, 0.0], rgba: colour }).collect();
        items.push(SceneItem { name: format!("{kind}:{}", selection.name()), vertices, indices: vec![0, 1, 2] });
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
        items.push(SceneItem { name: format!("label:{}", entry.name()), vertices, indices: poly.indices.clone() });
    }
    Ok(RootScene { items, unbound })
}
