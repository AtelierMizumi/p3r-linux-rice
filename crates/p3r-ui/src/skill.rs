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
    ClearFilter,
    DeleteWord,
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    SelectIndex(usize),
    NextCategory,
    PrevCategory,
    SelectCategory(usize),
    Confirm,
    Back,
}

/// Removes the last word (and any trailing spaces before it) from `s`, UTF-8 safely (`Ctrl+W`).
pub fn delete_last_word(s: &str) -> String {
    let trimmed = s.trim_end();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut end = 0;
    for (idx, ch) in trimmed.char_indices() {
        if ch.is_whitespace() {
            end = idx + ch.len_utf8();
        }
    }
    trimmed[..end].to_string()
}

/// Ranks `candidate` against `query` (`Some(score)` higher is better, `None` = no match).
/// Tiers: exact > prefix > word-boundary substring / full-word acronym > mid-word substring > subsequence.
pub fn fuzzy_score(candidate: &str, query: &str) -> Option<i32> {
    let query_chars: Vec<char> = query.chars().flat_map(|c| c.to_lowercase()).collect();
    if query_chars.is_empty() {
        return Some(0);
    }
    let mut cand_chars: Vec<(char, bool)> = Vec::new();
    let mut prev_sep = true;
    let mut prev_upper = false;
    for (i, ch) in candidate.chars().enumerate() {
        let is_sep = ch.is_whitespace() || matches!(ch, '-' | '_' | '.' | '/');
        let is_upper = ch.is_uppercase();
        let boundary = i == 0 || prev_sep || (is_upper && !prev_upper);
        for (j, lc) in ch.to_lowercase().enumerate() {
            cand_chars.push((lc, j == 0 && boundary));
        }
        prev_sep = is_sep;
        prev_upper = is_upper;
    }

    let qlen = query_chars.len();
    let clen = cand_chars.len();
    if qlen > clen {
        return None;
    }
    if qlen == clen && cand_chars.iter().map(|c| c.0).eq(query_chars.iter().copied()) {
        return Some(10_000);
    }
    if cand_chars[..qlen].iter().map(|c| c.0).eq(query_chars.iter().copied()) {
        return Some(5_000);
    }

    // Check contiguous substring match, preferring word-boundary start.
    let mut best_sub: Option<(bool, usize)> = None;
    for start in 0..=clen - qlen {
        if cand_chars[start..start + qlen]
            .iter()
            .map(|c| c.0)
            .eq(query_chars.iter().copied())
        {
            let at_boundary = cand_chars[start].1;
            match best_sub {
                None => best_sub = Some((at_boundary, start)),
                Some((prev_b, _)) if at_boundary && !prev_b => {
                    best_sub = Some((true, start));
                    break;
                }
                _ => {}
            }
            if at_boundary {
                break;
            }
        }
    }

    // Greedy ordered subsequence score (also rewards acronym hits across multiple words).
    let mut qi = 0;
    let mut subseq_score = 1_000i32;
    let mut prev_match_idx: Option<usize> = None;
    let mut boundary_hits = 0usize;
    for (ci, &(c, boundary)) in cand_chars.iter().enumerate() {
        if qi >= qlen {
            break;
        }
        if c == query_chars[qi] {
            if boundary {
                boundary_hits += 1;
                subseq_score += 220;
            }
            if let Some(pm) = prev_match_idx {
                let gap = ci - pm - 1;
                if gap == 0 {
                    subseq_score += 40;
                } else {
                    subseq_score -= (gap as i32 * 5).min(80);
                }
            }
            prev_match_idx = Some(ci);
            qi += 1;
        }
    }
    if qi < qlen {
        return None;
    }

    // Full multi-word acronym match (all query chars start words/tokens) beats mid-word substring.
    let acronym_bonus = if boundary_hits == qlen && qlen >= 2 { 1_300 } else { 0 };
    let seq_total = subseq_score + acronym_bonus - (clen - qlen).min(200) as i32;

    let sub_total = best_sub.map(|(at_boundary, pos)| {
        let base = if at_boundary { 3_000 } else { 2_000 };
        base - pos.min(400) as i32 - (clen - qlen).min(200) as i32
    });

    Some(sub_total.map_or(seq_total, |st| st.max(seq_total)))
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
    preedit: Option<String>,
    crosshair: Crosshair,
}

impl SkillState {
    /// `rows` is how many list rows fit on screen. The state starts on the first category.
    pub fn new(cats: Vec<Category>, rows: usize) -> SkillState {
        SkillState { cats, cat: 0, sel: 0, scroll: 0, rows: rows.max(1), filter: String::new(), preedit: None, crosshair: Crosshair::new(5.0 / 60.0) }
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
    pub fn preedit(&self) -> Option<&str> {
        self.preedit.as_deref()
    }
    pub fn set_preedit(&mut self, preedit: Option<String>) {
        self.preedit = preedit.filter(|s| !s.is_empty());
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

    /// Apps of the current category that match the filter, ranked by fuzzy score.
    pub fn visible(&self) -> Vec<&AppRef> {
        let Some(cat) = self.cats.get(self.cat) else {
            return Vec::new();
        };
        if self.filter.is_empty() {
            return cat.apps.iter().collect();
        }
        let mut scored: Vec<(i32, usize, &AppRef)> = cat
            .apps
            .iter()
            .enumerate()
            .filter_map(|(i, a)| fuzzy_score(&a.name, &self.filter).map(|s| (s, i, a)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, a)| a).collect()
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

    fn move_sel_to(&mut self, next: usize, now: f32) {
        if next != self.sel {
            self.crosshair.change(now);
            self.sel = next;
        }
        self.fix_scroll();
    }

    /// `now` is seconds on the screen's own clock (the crosshair turns against it).
    pub fn apply(&mut self, e: SkillEvent, now: f32) -> SkillOutcome {
        let n = self.visible().len();
        match e {
            SkillEvent::Down | SkillEvent::Up if n > 0 => {
                let next = if e == SkillEvent::Down { (self.sel + 1) % n } else { (self.sel + n - 1) % n };
                if n > 1 {
                    self.move_sel_to(next, now);
                } else {
                    self.sel = next;
                    self.fix_scroll();
                }
            }
            SkillEvent::PageDown if n > 0 => {
                let step = self.rows.saturating_sub(1).max(1);
                let next = (self.sel + step).min(n - 1);
                self.move_sel_to(next, now);
            }
            SkillEvent::PageUp if n > 0 => {
                let step = self.rows.saturating_sub(1).max(1);
                let next = self.sel.saturating_sub(step);
                self.move_sel_to(next, now);
            }
            SkillEvent::First if n > 0 => self.move_sel_to(0, now),
            SkillEvent::Last if n > 0 => self.move_sel_to(n - 1, now),
            SkillEvent::SelectIndex(i) if i < n => self.move_sel_to(i, now),
            SkillEvent::Down | SkillEvent::Up | SkillEvent::PageDown | SkillEvent::PageUp | SkillEvent::First | SkillEvent::Last | SkillEvent::SelectIndex(_) => {}
            SkillEvent::NextCategory | SkillEvent::PrevCategory if !self.cats.is_empty() => {
                let k = self.cats.len();
                self.cat = if e == SkillEvent::NextCategory { (self.cat + 1) % k } else { (self.cat + k - 1) % k };
                self.sel = 0;
                self.scroll = 0;
                self.preedit = None;
            }
            SkillEvent::SelectCategory(c) if c < self.cats.len() => {
                if c != self.cat {
                    self.cat = c;
                    self.sel = 0;
                    self.scroll = 0;
                    self.preedit = None;
                }
            }
            SkillEvent::NextCategory | SkillEvent::PrevCategory | SkillEvent::SelectCategory(_) => {}
            SkillEvent::Filter(text) => {
                self.filter = text;
                self.sel = 0;
                self.scroll = 0;
            }
            SkillEvent::ClearFilter => {
                self.filter.clear();
                self.preedit = None;
                self.sel = 0;
                self.scroll = 0;
            }
            SkillEvent::DeleteWord => {
                self.filter = delete_last_word(&self.filter);
                self.preedit = None;
                self.sel = 0;
                self.scroll = 0;
            }
            SkillEvent::Confirm => {
                if let Some(i) = self.selected() {
                    return SkillOutcome::Launch(self.visible()[i].id.clone());
                }
            }
            SkillEvent::Back => {
                let had_preedit = self.preedit.take().is_some();
                if self.filter.is_empty() && !had_preedit {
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
pub mod layout {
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
    let (dark_bar, selected_bar) = ([5, 20, 90, 153], [255, 255, 255, 255]);
    let cyan_text = [106, 248, 253, 255];
    let dark_text = [0, 0, 0, 255];
    let crimson = [250, 29, 73, 255];

    shapes.push(rect("skill:scrim".into(), 0.0, 0.0, 1920.0, 1080.0, [9, 18, 48, 165]));

    for (i, c) in state.categories().iter().enumerate() {
        let sel = i == state.category_index();
        let y = CAT_Y + CAT_STEP * i as f32;
        shapes.push(rect(format!("category-{i}"), CAT_X, y, CAT_W, CAT_H, if sel { selected_bar } else { dark_bar }));
        if sel {
            shapes.push(rect("category-accent".into(), CAT_X, y, 8.0, CAT_H, crimson));
        }
        texts.push(TextRun {
            role: "category",
            text: c.name.clone(),
            x: CAT_X + TEXT_PAD,
            y,
            max_width: CAT_W - TEXT_PAD - 30.0,
            h: CAT_H,
            px: CAT_PX,
            color: if sel { dark_text } else { [255, 255, 255, 255] },
            selected: sel,
        });
    }

    if !state.filter().is_empty() || state.preedit().is_some() {
        // Placeholder position (`render.chosen_constants.m4`): a line above the list showing what was typed.
        let line = match state.preedit() {
            Some(pre) => format!("Filter: {}[{pre}]", state.filter()),
            None => format!("Filter: {}", state.filter()),
        };
        texts.push(TextRun { role: "filter", text: line, x: LIST_X, y: LIST_Y - 54.0, max_width: LIST_W, h: 45.0, px: 27.0, color: cyan_text, selected: false });
    }
    let visible = state.visible();
    if visible.is_empty() {
        texts.push(TextRun { role: "empty", text: "No applications in this list".into(), x: LIST_X, y: LIST_Y, max_width: LIST_W, h: ROW_H, px: ROW_PX, color: [207, 234, 255, 255], selected: false });
    }
    let selected = state.selected();
    for (slot, idx) in (state.scroll()..visible.len().min(state.scroll() + state.rows())).enumerate() {
        let sel = selected == Some(idx);
        let y = LIST_Y + ROW_STEP * slot as f32;
        shapes.push(rect(format!("row-{slot}"), LIST_X, y, LIST_W, ROW_H, if sel { selected_bar } else { dark_bar }));
        if sel {
            shapes.push(rect("row-accent".into(), LIST_X, y, 8.0, ROW_H, crimson));
        }
        texts.push(TextRun {
            role: "row",
            text: visible[idx].name.clone(),
            x: LIST_X + TEXT_PAD,
            y,
            max_width: LIST_W - TEXT_PAD - 24.0,
            h: ROW_H,
            px: ROW_PX,
            color: if sel { dark_text } else { cyan_text },
            selected: sel,
        });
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
    shapes.push(rect("skill:help_bar".into(), 44.0, 924.0, 1832.0, 44.0, [12, 22, 56, 232]));
    shapes.push(rect("skill:help_stripe".into(), 44.0, 924.0, 1832.0, 2.0, cyan_text));
    texts.push(TextRun {
        role: "help",
        text: "Up/Down/Ctrl+J/K: Select   Tab: Category   Ctrl+W/U: Edit   Enter: Launch   Esc: Back".into(),
        x: 68.0,
        y: 926.0,
        max_width: 1784.0,
        h: 40.0,
        px: 23.0,
        color: [232, 246, 255, 255],
        selected: false,
    });
    Ok(SkillScene { shapes, texts })
}
