//! The Skill screen: an application launcher state machine and its backend-neutral scene.
//!
//! Placeholders (not game values, listed in data/unknown.json as `render.chosen_constants.m4`): the list and
//! category geometry (taken from the owner-approved mockup, `skill.list_shapes`), the crosshair anchor and scale
//! (`skill.crosshair_anchor`), the rotation easing and its 5-frame duration (`skill.rotation_timing`).
use crate::root::{SceneError, SceneItem, SceneVertex};
use p3r_actions::desktop::App;
use p3r_data::{AnimType, CampParamSkill, Uim};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub apps: Vec<AppRef>,
}

/// Recent (the ids in `recents` that are still installed, in order), All apps, Games, Tools. A category with no
/// apps is kept: it shows the empty state.
pub fn categories_from(apps: &[App], recents: &[String]) -> Vec<Category> {
    let r = |a: &App| AppRef { id: a.id.clone(), name: a.name.clone() };
    let mut seen = std::collections::HashSet::new();
    let recent: Vec<AppRef> = recents.iter().filter(|id| seen.insert((*id).clone())).filter_map(|id| apps.iter().find(|a| &a.id == id)).map(r).collect();
    let has = |a: &App, keys: &[&str]| a.categories.iter().any(|c| keys.contains(&c.as_str()));
    vec![
        Category { name: "Recent".into(), apps: recent },
        Category { name: "All apps".into(), apps: apps.iter().map(r).collect() },
        Category { name: "Games".into(), apps: apps.iter().filter(|a| has(a, &["Game"])).map(r).collect() },
        Category { name: "Tools".into(), apps: apps.iter().filter(|a| has(a, &["Utility", "System", "Development"])).map(r).collect() },
    ]
}

/// The crosshair's turning: 90 degrees per selection change, continuous when changes overlap.
#[derive(Debug, Clone)]
pub struct Crosshair {
    duration: f32,
    from: f32,
    target: f32,
    start: f32,
}

impl Crosshair {
    pub fn new(duration_seconds: f32) -> Crosshair {
        Crosshair { duration: duration_seconds.max(1e-3), from: 0.0, target: 0.0, start: 0.0 }
    }

    pub fn target_deg(&self) -> f32 {
        self.target
    }

    /// Angle at `t` seconds. The easing is a smoothstep placeholder: `ui.anim_curves` (EaseInOut) is unknown.
    pub fn angle_deg(&self, t: f32) -> f32 {
        let u = (t - self.start) / self.duration;
        if u >= 0.999_999 {
            return self.target;
        }
        if u <= 0.0 {
            return self.from;
        }
        let s = u * u * (3.0 - 2.0 * u);
        self.from + (self.target - self.from) * s
    }

    pub fn change(&mut self, t: f32) {
        self.from = self.angle_deg(t);
        self.target += 90.0;
        self.start = t;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillEvent {
    /// Replaces the search text; the selection goes back to the first match.
    Filter(String),
    Up,
    Down,
    NextCategory,
    PrevCategory,
    Confirm,
    Back,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillOutcome {
    None,
    Launch(String),
    Back,
}

#[derive(Debug, Clone)]
pub struct SkillState {
    cats: Vec<Category>,
    cat: usize,
    sel: usize,
    scroll: usize,
    rows: usize,
    filter: String,
    crosshair: Crosshair,
}

impl SkillState {
    /// `rows` is how many list rows fit on screen. The state starts on the first category.
    pub fn new(cats: Vec<Category>, rows: usize) -> SkillState {
        SkillState { cats, cat: 0, sel: 0, scroll: 0, rows: rows.max(1), filter: String::new(), crosshair: Crosshair::new(5.0 / 60.0) }
    }

    pub fn set_rotation_seconds(&mut self, seconds: f32) {
        self.crosshair = Crosshair::new(seconds);
    }

    pub fn categories(&self) -> &[Category] {
        &self.cats
    }
    pub fn category_index(&self) -> usize {
        self.cat
    }
    pub fn category_name(&self) -> &str {
        self.cats.get(self.cat).map(|c| c.name.as_str()).unwrap_or("")
    }
    pub fn filter(&self) -> &str {
        &self.filter
    }
    pub fn scroll(&self) -> usize {
        self.scroll
    }
    pub fn rows(&self) -> usize {
        self.rows
    }
    pub fn crosshair(&self) -> &Crosshair {
        &self.crosshair
    }

    /// Apps of the current category that match the filter (case-insensitive substring).
    pub fn visible(&self) -> Vec<&AppRef> {
        let f = self.filter.to_lowercase();
        self.cats.get(self.cat).map(|c| c.apps.iter().filter(|a| f.is_empty() || a.name.to_lowercase().contains(&f)).collect()).unwrap_or_default()
    }

    /// Index of the selected app within `visible()`, `None` when the list is empty.
    pub fn selected(&self) -> Option<usize> {
        let n = self.visible().len();
        (n > 0).then(|| self.sel.min(n - 1))
    }

    fn fix_scroll(&mut self) {
        let n = self.visible().len();
        if n == 0 {
            self.sel = 0;
            self.scroll = 0;
            return;
        }
        self.sel = self.sel.min(n - 1);
        if self.sel < self.scroll {
            self.scroll = self.sel;
        } else if self.sel >= self.scroll + self.rows {
            self.scroll = self.sel + 1 - self.rows;
        }
        self.scroll = self.scroll.min(n.saturating_sub(self.rows));
    }

    /// `now` is seconds on the screen's own clock (the crosshair turns against it).
    pub fn apply(&mut self, e: SkillEvent, now: f32) -> SkillOutcome {
        let n = self.visible().len();
        match e {
            SkillEvent::Down | SkillEvent::Up if n > 0 => {
                let next = if e == SkillEvent::Down { (self.sel + 1) % n } else { (self.sel + n - 1) % n };
                if n > 1 && next != self.sel {
                    self.crosshair.change(now);
                }
                self.sel = next;
                self.fix_scroll();
            }
            SkillEvent::Down | SkillEvent::Up => {}
            SkillEvent::NextCategory | SkillEvent::PrevCategory if !self.cats.is_empty() => {
                let k = self.cats.len();
                self.cat = if e == SkillEvent::NextCategory { (self.cat + 1) % k } else { (self.cat + k - 1) % k };
                self.sel = 0;
                self.scroll = 0;
            }
            SkillEvent::NextCategory | SkillEvent::PrevCategory => {}
            SkillEvent::Filter(text) => {
                self.filter = text;
                self.sel = 0;
                self.scroll = 0;
            }
            SkillEvent::Confirm => {
                if let Some(i) = self.selected() {
                    return SkillOutcome::Launch(self.visible()[i].id.clone());
                }
            }
            SkillEvent::Back => {
                if self.filter.is_empty() {
                    return SkillOutcome::Back;
                }
                self.filter.clear();
                self.sel = 0;
                self.scroll = 0;
            }
        }
        SkillOutcome::None
    }
}

/// Where the crosshair is drawn and how big a game unit is (both unknown: `skill.crosshair_anchor`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosshairParams {
    /// Canvas position (1920x1080).
    pub anchor: [f32; 2],
    /// Canvas pixels per Gun-motion unit.
    pub scale: f32,
}

pub struct SkillData {
    pub param: CampParamSkill,
    /// `UIM_UI_Camp_Skill_Gun_Loop`: a tick whose four vertices move frame by frame; four copies turned 90 degrees
    /// apart make the four streaks.
    pub gun_loop: Uim,
    pub crosshair: CrosshairParams,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    /// "row", "category", "filter" or "empty".
    pub role: &'static str,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub max_width: f32,
    /// Height of the box the line is centred in (the row or category shape behind it).
    pub h: f32,
    pub px: f32,
    pub color: [u8; 4],
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillScene {
    pub shapes: Vec<SceneItem>,
    pub texts: Vec<TextRun>,
}

/// Placeholder geometry on the 1920x1080 canvas, the owner-approved mockup scaled from 1280x720 (`skill.list_shapes`).
mod layout {
    pub const LIST_X: f32 = 1110.0;
    pub const LIST_W: f32 = 720.0;
    pub const LIST_Y: f32 = 129.0;
    pub const ROW_H: f32 = 60.0;
    pub const ROW_STEP: f32 = 69.0;
    pub const CAT_X: f32 = 0.0;
    pub const CAT_W: f32 = 780.0;
    pub const CAT_Y: f32 = 105.0;
    pub const CAT_H: f32 = 78.0;
    pub const CAT_STEP: f32 = 91.5;
    pub const TEXT_PAD: f32 = 84.0;
    pub const ROW_PX: f32 = 30.0;
    pub const CAT_PX: f32 = 33.0;
}

pub(crate) fn rect(name: String, x: f32, y: f32, w: f32, h: f32, rgba: [u8; 4]) -> SceneItem {
    let v = |px, py| SceneVertex { pos: [px, py], uv: [0.0, 0.0], rgba };
    SceneItem { name, vertices: vec![v(x, y), v(x + w, y), v(x, y + h), v(x + w, y + h)], indices: vec![0, 1, 2, 2, 1, 3] }
}

pub const SKILL_FPS: f32 = 60.0;

/// `t` is the screen's clock (the crosshair turns against it); `loop_t` is the time inside the crosshair's Loop
/// motion (0 is its rest pose, so the caller lets it run one cycle after each input and then stops asking for frames).
pub fn skill_scene(state: &SkillState, data: &SkillData, t: f32, loop_t: f32) -> Result<SkillScene, SceneError> {
    if let AnimType::Other(name) = &data.param.gun_rot_anim {
        return Err(SceneError::UnknownAnim(name.clone()));
    }
    use layout::*;
    let mut shapes = Vec::new();
    let mut texts = Vec::new();
    let (dark, red) = ([5, 20, 90, 153], [232, 23, 44, 255]);

    for (i, c) in state.categories().iter().enumerate() {
        let sel = i == state.category_index();
        let y = CAT_Y + CAT_STEP * i as f32;
        shapes.push(rect(format!("category-{i}"), CAT_X, y, CAT_W, CAT_H, if sel { red } else { dark }));
        texts.push(TextRun { role: "category", text: c.name.clone(), x: CAT_X + TEXT_PAD, y, max_width: CAT_W - TEXT_PAD - 30.0, h: CAT_H, px: CAT_PX, color: [255, 255, 255, 255], selected: sel });
    }

    if !state.filter().is_empty() {
        // Placeholder position and style (`render.chosen_constants.m4`): a line above the list showing what was typed.
        texts.push(TextRun { role: "filter", text: format!("Filter: {}", state.filter()), x: LIST_X, y: LIST_Y - 54.0, max_width: LIST_W, h: 45.0, px: 27.0, color: [127, 233, 255, 255], selected: false });
    }
    let visible = state.visible();
    if visible.is_empty() {
        texts.push(TextRun { role: "empty", text: "No applications in this list".into(), x: LIST_X, y: LIST_Y, max_width: LIST_W, h: ROW_H, px: ROW_PX, color: [207, 234, 255, 255], selected: false });
    }
    let selected = state.selected();
    for (slot, idx) in (state.scroll()..visible.len().min(state.scroll() + state.rows())).enumerate() {
        let sel = selected == Some(idx);
        let y = LIST_Y + ROW_STEP * slot as f32;
        shapes.push(rect(format!("row-{slot}"), LIST_X, y, LIST_W, ROW_H, if sel { red } else { dark }));
        texts.push(TextRun { role: "row", text: visible[idx].name.clone(), x: LIST_X + TEXT_PAD, y, max_width: LIST_W - TEXT_PAD - 24.0, h: ROW_H, px: ROW_PX, color: if sel { [255, 255, 255, 255] } else { [232, 246, 255, 255] }, selected: sel });
    }

    // Crosshair: the Gun loop's tick at this frame (rest + animated offset), four copies a quarter turn apart.
    let frame = ((loop_t.max(0.0) * SKILL_FPS).floor() as u32) % data.gun_loop.frame_count;
    let offs = data.gun_loop.positions_at(frame).map_err(|e| SceneError::MissingRow(e.to_string()))?;
    let angle = state.crosshair().angle_deg(t).to_radians();
    for k in 0..4 {
        let a = angle + k as f32 * std::f32::consts::FRAC_PI_2;
        let (s, c) = a.sin_cos();
        let vertices = data
            .gun_loop
            .vertices
            .iter()
            .zip(&offs)
            .map(|(v, o)| {
                let (x, y) = (v.x + o[0], v.y + o[1]);
                SceneVertex { pos: [data.crosshair.anchor[0] + data.crosshair.scale * (x * c - y * s), data.crosshair.anchor[1] + data.crosshair.scale * (x * s + y * c)], uv: [0.0, 0.0], rgba: [255; 4] }
            })
            .collect();
        shapes.push(SceneItem { name: format!("crosshair-{k}"), vertices, indices: data.gun_loop.indices.clone() });
    }
    Ok(SkillScene { shapes, texts })
}
