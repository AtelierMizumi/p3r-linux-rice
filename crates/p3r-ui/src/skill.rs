//! The Skill screen: an application launcher state machine and its backend-neutral scene.
//!
//! Placeholders (not game values, listed in data/unknown.json as `render.chosen_constants.m4`): the list and
//! category geometry (taken from the owner-approved mockup, `skill.list_shapes`), the crosshair anchor and scale
//! (`skill.crosshair_anchor`), the rotation easing and its 5-frame duration (`skill.rotation_timing`).
use crate::root::{SceneError, SceneItem, SceneVertex};
use p3r_actions::desktop::App;
use p3r_data::{AnimType, CampParamSkill, Uim};
use std::collections::HashSet;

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

/// The lists after Recent and All apps, with the freedesktop main categories that belong to them.
const LISTS: [(&str, &[&str]); 7] = [
    ("Games", &["Game"]),
    ("Internet", &["Network"]),
    ("Media", &["AudioVideo", "Audio", "Video", "Graphics"]),
    ("Office", &["Office", "Education", "Science"]),
    ("Development", &["Development"]),
    ("System", &["System", "Settings"]),
    ("Tools", &["Utility"]),
];

/// Recent (the ids in `recents` that are still installed, in order), All apps, then `LISTS` without the empty ones. An
/// application is in every list it belongs to. The first two are always there and show the empty state.
pub fn categories_from(apps: &[App], recents: &[String]) -> Vec<Category> {
    let r = |a: &App| AppRef { id: a.id.clone(), name: a.name.clone() };
    let mut seen = std::collections::HashSet::new();
    let recent: Vec<AppRef> = recents.iter().filter(|id| seen.insert((*id).clone())).filter_map(|id| apps.iter().find(|a| &a.id == id)).map(r).collect();
    let mut out = vec![Category { name: "Recent".into(), apps: recent }, Category { name: "All apps".into(), apps: apps.iter().map(r).collect() }];
    for (name, keys) in LISTS {
        let apps: Vec<AppRef> = apps.iter().filter(|a| a.categories.iter().any(|c| keys.contains(&c.as_str()))).map(r).collect();
        if !apps.is_empty() {
            out.push(Category { name: name.into(), apps });
        }
    }
    out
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
    /// Rows that are not applications (windows, desktop pages); only searched, never listed.
    extras: Vec<AppRef>,
    notes: std::collections::HashMap<String, String>,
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
        SkillState { cats, extras: Vec::new(), notes: Default::default(), cat: 0, sel: 0, scroll: 0, rows: rows.max(1), filter: String::new(), preedit: None, crosshair: Crosshair::new(5.0 / 60.0) }
    }

    /// Opens on the first list that has something in it: Recent is empty until an application was started.
    pub fn start_on_filled_list(&mut self) {
        self.cat = self.cats.iter().position(|c| !c.apps.is_empty()).unwrap_or(0);
    }

    /// One line about each application, by id, shown while it is selected.
    pub fn set_notes(&mut self, notes: std::collections::HashMap<String, String>) {
        self.notes = notes;
    }

    pub fn note(&self, id: &str) -> Option<&str> {
        self.notes.get(id).map(String::as_str)
    }

    /// Rows found only while a filter is set on the first tab.
    pub fn set_extras(&mut self, extras: Vec<AppRef>) {
        self.extras = extras;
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

    /// What a filter looks through: the first tab searches every tab (each id once) plus the extras, so an app is
    /// found whether or not it was ever started; the other tabs search only themselves.
    fn candidates(&self) -> Vec<&AppRef> {
        if self.cat != 0 {
            return self.cats.get(self.cat).map_or_else(Vec::new, |c| c.apps.iter().collect());
        }
        let mut seen = HashSet::new();
        self.cats
            .iter()
            .flat_map(|c| &c.apps)
            .chain(&self.extras)
            .filter(|a| seen.insert(a.id.as_str()))
            .collect()
    }

    /// Rows of the current category, or with a filter the matching `candidates`, ranked by fuzzy score.
    pub fn visible(&self) -> Vec<&AppRef> {
        let Some(cat) = self.cats.get(self.cat) else {
            return Vec::new();
        };
        if self.filter.is_empty() {
            return cat.apps.iter().collect();
        }
        let mut scored: Vec<(i32, usize, &AppRef)> = self
            .candidates()
            .into_iter()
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
    /// Behind Makoto.
    pub under: Vec<crate::art::Piece>,
    pub shapes: Vec<SceneItem>,
    pub sprites: Vec<crate::art::SpriteAt>,
    pub icons: Vec<crate::art::IconAt>,
    pub texts: Vec<TextRun>,
}

/// Where things that can be clicked are, measured on footage frame 440.
pub mod layout {
    pub const LIST_X: f32 = 1077.0;
    pub const LIST_W: f32 = 800.0;
    pub const LIST_Y: f32 = 145.0;
    pub const ROW_H: f32 = 56.0;
    pub const ROW_STEP: f32 = 56.0;
    pub const CAT_X: f32 = 0.0;
    pub const CAT_W: f32 = 830.0;
    pub const CAT_Y: f32 = crate::art::LEFT_Y;
    pub const CAT_H: f32 = crate::art::LEFT_H;
    pub const CAT_STEP: f32 = crate::art::LEFT_STEP;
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
    use crate::art::{poly, Art, Piece, BLACK, CYAN, TITLE_GREY, WEDGES, WHITE};
    use layout::*;
    let mut a = Art::default();
    a.under.push(Piece::Plate(poly("wedge_left", &[[0.0, 0.0], [105.0, 0.0], [307.0, 200.0], [0.0, 200.0]], WHITE)));
    a.under.push(Piece::Plate(poly("wedge_bottom", &[[0.0, 1080.0], [0.0, 200.0], [307.0, 200.0], [672.0, 560.0], [1185.0, 900.0], [1410.0, 1080.0]], WHITE)));
    a.under.push(Piece::Plate(poly("wedge_right", &[[1920.0, 491.0], [1920.0, 1080.0], [1446.0, 1080.0]], WHITE)));
    a.under.push(Piece::Plg { name: "Skill", pos: [130.0, 480.0], scale: 1.0, angle: 98.0, tint: TITLE_GREY });

    for (i, c) in state.categories().iter().enumerate() {
        let sel = i == state.category_index();
        let y = CAT_Y + CAT_STEP * i as f32;
        a.left_row(format!("category-{i}"), y, WEDGES[i % WEDGES.len()], &c.name, sel, "category");
        crate::camp_art::left_count(&mut a, c.apps.len(), y, sel, "APPS");
    }

    if !state.filter().is_empty() || state.preedit().is_some() {
        let line = match state.preedit() {
            Some(pre) => format!("Filter: {}[{pre}]", state.filter()),
            None => format!("Filter: {}", state.filter()),
        };
        a.text("filter", line, [1200.0, 78.0, 660.0, 45.0], 31.0, WHITE);
    }
    let visible = state.visible();
    if visible.is_empty() {
        a.text("empty", "No applications in this list", [1305.0, LIST_Y, 531.0, ROW_H], 33.0, CYAN);
    }
    let selected = state.selected();
    let shown = visible.len().saturating_sub(state.scroll()).min(state.rows());
    for slot in 0..shown {
        let idx = state.scroll() + slot;
        let sel = selected == Some(idx);
        let y = LIST_Y + ROW_STEP * slot as f32;
        if sel {
            a.focus([LIST_X, y - 5.0, 1960.0 - LIST_X, ROW_H + 11.0], 0.0);
        }
        let x = 1172.0 - 9.0 * slot as f32;
        a.shapes.push(poly("icon", &[[x + 24.0, y + 10.0], [x + 112.0, y + 10.0], [x + 88.0, y + 46.0], [x, y + 46.0]], [8, 14, 58, 255]));
        a.app_icon(&visible[idx].id, &visible[idx].name, [x + 56.0, y + ROW_H / 2.0], CYAN);
        a.text("row", visible[idx].name.clone(), [x + 133.0, y, 1836.0 - x - 133.0, ROW_H], 34.0, if sel { BLACK } else { CYAN });
        a.texts.last_mut().expect("just added").selected = sel;
    }
    a.scrollbar([1888.0, 170.0, 14.0, 380.0], -40.0, state.scroll(), shown, visible.len());
    if let Some(note) = selected.and_then(|i| state.note(&visible[i].id)) {
        a.info(note, [1215.0, 640.0], 420.0, 3, CYAN);
    }
    a.guide("Which app do you want to start?", &[("Tab", "List"), ("Enter", "Start"), ("Esc", "Back")]);
    // The sights of the Evoker: long hairs that turn about the hand (footage frame 440, rest angle 52 degrees).
    let c = [data.crosshair.anchor[0] + 76.0, data.crosshair.anchor[1] + 21.0];
    let turn = 52.0 + state.crosshair().angle_deg(t) - state.crosshair().target_deg();
    for (quarter, from, len) in [(0.0f32, 70.0, 560.0), (90.0, 90.0, 1500.0), (180.0, 60.0, 420.0), (270.0, 60.0, 620.0)] {
        let (s, k) = (turn + quarter).to_radians().sin_cos();
        let at = |r: f32, w: f32| [c[0] + r * k - w * s, c[1] + r * s + w * k];
        let hair = poly("hair", &[at(from, -0.6), at(from + len * 0.55, -2.2), at(from + len, 0.0), at(from + len * 0.55, 2.2), at(from, 0.6)], [236, 244, 255, 225]);
        // Three of them cross his sleeve, the long one runs behind him. All stay below the list.
        if quarter == 90.0 {
            a.under.push(Piece::Shape(hair));
        } else {
            a.shapes.insert(0, hair);
        }
    }
    let Art { under, mut shapes, sprites, icons, texts } = a;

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
    Ok(SkillScene { under, shapes, sprites, icons, texts })
}
