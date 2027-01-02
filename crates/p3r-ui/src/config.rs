//! The Config screen: every lasting choice, page by page, from the table in `p3r_actions::desk`.
//!
//! It is built like the settings of a desktop: the pages always at the left, one kind of line, every control ending at
//! the same edge. The letters (`FOT-SkipPro-E`), the white bar with its red edge and the colours are the game's.

use crate::art::*;
use crate::config_front::{front, player};
use crate::config_preview::{preview, Live, PICTURE};
use p3r_actions::desk::{Desk, Entry, Group, Id, Kind};

pub use p3r_actions::desk::Group as ConfigGroup;

const LOCKED: &str = "Set in niri.kdl";

pub mod layout {
    /// The list of pages stands left of this, the page right of it.
    pub const PANEL: [f32; 2] = [380.0, 1392.0];
    pub const NAV_Y: f32 = 170.0;
    pub const NAV_STEP: f32 = 66.0;
    pub const NAV_H: f32 = 58.0;
    pub const NAV_X: f32 = 48.0;
    pub const BOX_X: f32 = 416.0;
    pub const BOX_W: f32 = 940.0;
    pub const TEXT_X: f32 = BOX_X + 28.0;
    /// Every control ends here.
    pub const RIGHT: f32 = BOX_X + BOX_W - 28.0;
    pub const TOP: f32 = 128.0;
    pub const ROW_H: f32 = 78.0;
    pub const HEAD_H: f32 = 48.0;
    /// Between two boxes.
    pub const GAP: f32 = 20.0;
    /// The names of the keys begin at 1010.
    pub const END_Y: f32 = 996.0;
    pub const POPUP_ROWS: usize = 9;
    const POPUP_W: f32 = 320.0;
    const POPUP_H: f32 = 48.0;

    /// The name of a page before one is open.
    pub fn front_rect(slot: usize) -> [f32; 4] {
        [0.0, 199.5 + 78.0 * slot as f32, 688.0, 74.5]
    }

    pub fn group_rect(slot: usize) -> [f32; 4] {
        [0.0, NAV_Y + NAV_STEP * slot as f32, PANEL[0], NAV_H]
    }

    /// The line that begins at `y`.
    pub fn row_rect(y: f32) -> [f32; 4] {
        [BOX_X, y, BOX_W, ROW_H]
    }

    /// Left of its number.
    pub fn track_rect(y: f32) -> [f32; 4] {
        [RIGHT - 400.0, y + ROW_H / 2.0 - 5.0, 264.0, 10.0]
    }

    pub fn switch_rect(y: f32) -> [f32; 4] {
        [RIGHT - 68.0, y + ROW_H / 2.0 - 17.0, 68.0, 34.0]
    }

    /// Part `k` of `n` that stand side by side.
    pub fn part_rect(y: f32, k: usize, n: usize) -> [f32; 4] {
        let w = if n > 2 { 142.0 } else { 200.0 };
        [RIGHT - w * (n - k) as f32, y + 12.0, w, ROW_H - 24.0]
    }

    /// What opens the list of values.
    pub fn drop_rect(y: f32) -> [f32; 4] {
        [RIGHT - 260.0, y + 12.0, 260.0, ROW_H - 24.0]
    }

    /// Row `k` of the `shown` ones of the list that hangs from the line at `y`.
    pub fn popup_rect(y: f32, k: usize, shown: usize) -> [f32; 4] {
        let top = (y + ROW_H - 8.0).min(END_Y - POPUP_H * shown as f32);
        [RIGHT - POPUP_W, top + POPUP_H * k as f32, POPUP_W, POPUP_H]
    }
}

pub(crate) const PANEL: Rgba = [14, 21, 62, 255];
pub(crate) const CARD: Rgba = [27, 38, 92, 255];
pub(crate) const FAINT: Rgba = [66, 82, 146, 255];
/// Descriptions and headings: 7 to 1 on the panel, 5.6 to 1 on a box.
pub(crate) const LABEL: Rgba = [164, 180, 220, 255];
const SIDE: Rgba = [8, 13, 44, 255];
const DARK_BLUE: Rgba = [0, 84, 190, 255];
/// Where nothing can be changed; still to be read.
const DIM: Rgba = [128, 144, 190, 255];
const GREY: Rgba = [82, 90, 116, 255];

/// A line of the page that can be seen now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Counted from the first of the page.
    pub row: usize,
    pub y: f32,
    /// What the lines from here on are about.
    pub head: Option<&'static str>,
}

fn section(id: Id) -> Option<&'static str> {
    Some(match id {
        Id::BrightStep | Id::Vrr(_) => "Screen",
        Id::PadSpeed | Id::ScrollSpeed | Id::EdgeScroll | Id::Tap | Id::NaturalScroll | Id::RestWhileTyping => "Touchpad",
        Id::MouseSpeed | Id::LeftHanded => "Mouse",
        _ => return None,
    })
}

/// How a line is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Track,
    Switch,
    /// Two or three values side by side.
    Parts(&'static [i32]),
    /// A list that opens.
    List,
}

pub fn control(e: &Entry) -> Control {
    match e.kind {
        Kind::Range { .. } => Control::Track,
        Kind::Switch => Control::Switch,
        Kind::Choice(l) if l.len() <= 3 => Control::Parts(l),
        Kind::Choice(_) | Kind::Time { .. } => Control::List,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConfigEvent {
    Up,
    Down,
    Left,
    Right,
    NextGroup,
    PrevGroup,
    /// The keys go to the name of a page.
    SelectGroup(usize),
    /// A page is opened by its name, from the front or from inside another one.
    OpenGroup(usize),
    /// A row of the open group, counted from its first.
    SelectRow(usize),
    /// A row of the open group and how far along its track (0 to 1).
    SetLevel(usize, f32),
    /// A row of the page and the value that was clicked.
    Pick(usize, i32),
    /// The pointer is on this value of the open list.
    Mark(i32),
    Confirm,
    /// Back to what it is without anybody's choice.
    Reset,
    /// A sound off, and on again as it is at first. On other lines the same as `Confirm`.
    Mute,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigCommand {
    Set(Id, i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigOutcome {
    None,
    Back,
    /// The owner's own file has the last word on this line.
    Refused,
    Run(ConfigCommand),
}

#[derive(Debug, Clone)]
pub struct ConfigState {
    selected: usize,
    in_detail: bool,
    row: usize,
    scroll: usize,
    desk: Desk,
    pub live: Live,
    /// Seconds since a line was chosen or changed, as the daemon counts them; at rest everything stands where it belongs.
    pub age: f32,
    /// Counts what `age` is measured from.
    turns: u32,
    /// Where the white bar comes from.
    bar_from: Option<f32>,
    /// The same among the names of the pages.
    pub(crate) front_from: Option<f32>,
    /// How far the page has come over the front, from 0 to 1 and evenly in time. `None`: nobody counts the time.
    open: Option<f32>,
    /// The open list of values, at this place.
    popup: Option<usize>,
}

/// Seconds until a page has come or gone.
const SLIDE: f32 = 0.3;

/// An `age` at which nothing moves any more.
pub const AT_REST: f32 = 60.0;

impl ConfigState {
    pub fn new(desk: Desk) -> Self {
        Self { selected: 0, in_detail: false, row: 0, scroll: 0, desk, live: Live::default(), age: AT_REST, turns: 0, bar_from: None, front_from: None, open: None, popup: None }
    }

    /// With the page chosen and the keys still in the list of pages.
    pub fn at_group(desk: Desk, group: Group) -> Self {
        Self { selected: Group::ALL.iter().position(|g| *g == group).unwrap_or(0), ..Self::new(desk) }
    }

    /// `seconds` have gone by. The page goes on from where it is, also when it is sent back half way.
    pub fn slide(&mut self, seconds: f32) {
        let to = f32::from(u8::from(self.in_detail));
        let at = self.open.unwrap_or(to);
        let step = seconds / SLIDE;
        self.open = Some(if at < to { (at + step).min(to) } else { (at - step).max(to) });
    }

    pub fn sliding(&self) -> bool {
        self.open.is_some_and(|o| o != f32::from(u8::from(self.in_detail)))
    }

    /// How far the page stands over the front, slower at both ends.
    pub fn openness(&self) -> f32 {
        let t = self.open.unwrap_or(f32::from(u8::from(self.in_detail)));
        t * t * (3.0 - 2.0 * t)
    }

    pub fn desk(&self) -> &Desk {
        &self.desk
    }

    /// What is kept has changed elsewhere, or could not be kept.
    pub fn set_desk(&mut self, desk: Desk) {
        self.desk = desk;
        self.choose(self.row.min(self.entries().len().saturating_sub(1)));
    }

    pub fn selected_group(&self) -> Group {
        Group::ALL[self.selected]
    }

    /// The keys are for the lines of the page, not for the list of pages.
    pub fn in_detail(&self) -> bool {
        self.in_detail
    }

    pub fn entries(&self) -> Vec<Entry> {
        self.desk.entries(self.selected_group())
    }

    pub fn setting_row(&self) -> usize {
        self.row
    }

    /// The first row that can be seen.
    pub fn scroll(&self) -> usize {
        self.scroll
    }

    pub fn chosen(&self) -> Option<Entry> {
        self.entries().into_iter().nth(self.row).filter(|_| self.in_detail)
    }

    /// The lines go no further down than this. Under those of Displays the picture of the night light keeps its place.
    fn lines_end(&self) -> f32 {
        match self.selected_group() {
            Group::Screens => layout::END_Y - PICTURE[1] - layout::HEAD_H - layout::GAP,
            _ => layout::END_Y,
        }
    }

    /// The lines that can be seen now, with the headings.
    pub fn lines(&self) -> Vec<Line> {
        let entries = self.entries();
        let end = self.lines_end();
        let (mut out, mut y): (Vec<Line>, f32) = (Vec::new(), layout::TOP);
        for (row, e) in entries.iter().enumerate().skip(self.scroll) {
            // The heading stays above the first line that is seen, also when its own first line is not.
            let head = section(e.id).filter(|d| out.is_empty() || section(entries[row - 1].id) != Some(*d));
            if head.is_some() {
                y += layout::HEAD_H + if out.is_empty() { 0.0 } else { layout::GAP };
            }
            if y + layout::ROW_H > end {
                break;
            }
            out.push(Line { row, y, head });
            y += layout::ROW_H;
        }
        out
    }

    /// The field to try a held key, where the page has one.
    pub fn field(&self) -> Option<[f32; 4]> {
        let y = self.lines().last()?.y + layout::ROW_H + layout::GAP + layout::HEAD_H;
        (self.selected_group() == Group::Keyboard).then_some([layout::BOX_X, y, layout::BOX_W, 64.0])
    }

    /// The rows of the open list that can be seen: value, place, and whether it is the marked one.
    pub fn popup(&self) -> Vec<(i32, [f32; 4], bool)> {
        let (Some(at), Some(y), Some(e)) = (self.popup, self.bar_y(), self.chosen()) else { return Vec::new() };
        let values = e.values();
        let shown = values.len().min(layout::POPUP_ROWS);
        let first = at.saturating_sub(shown / 2).min(values.len() - shown);
        (0..shown).map(|k| (values[first + k], layout::popup_rect(y, k, shown), first + k == at)).collect()
    }

    /// Changes whenever something begins to move.
    pub fn turns(&self) -> u32 {
        self.turns
    }

    fn bar_y(&self) -> Option<f32> {
        self.lines().iter().find(|l| l.row == self.row).map(|l| l.y)
    }

    fn choose(&mut self, row: usize) {
        if row != self.row {
            self.bar_from = self.bar_y();
            self.turns += 1;
        }
        self.popup = None;
        self.row = row;
        self.scroll = self.scroll.min(row);
        while self.bar_y().is_none() && self.scroll < row {
            self.scroll += 1;
        }
    }

    fn turn_to(&mut self, group: usize) {
        self.front_from = (!self.in_detail && group != self.selected).then(|| layout::front_rect(self.selected)[1]);
        self.selected = group;
        (self.row, self.scroll) = (0, 0);
        self.turns += 1;
        (self.bar_from, self.popup) = (None, None);
        self.live.clear();
    }

    pub fn apply(&mut self, e: ConfigEvent) -> ConfigOutcome {
        let groups = Group::ALL.len();
        match e {
            ConfigEvent::SelectGroup(i) => {
                if i < groups {
                    self.turn_to(i);
                    self.in_detail = false;
                }
                return ConfigOutcome::None;
            }
            ConfigEvent::OpenGroup(i) => {
                if i < groups && (i != self.selected || !self.in_detail) {
                    self.turn_to(i);
                    self.in_detail = true;
                }
                return ConfigOutcome::None;
            }
            // The pointer may go straight to a line.
            ConfigEvent::SelectRow(_) | ConfigEvent::SetLevel(..) | ConfigEvent::Pick(..) => self.in_detail = true,
            ConfigEvent::NextGroup => {
                self.turn_to((self.selected + 1) % groups);
                return ConfigOutcome::None;
            }
            ConfigEvent::PrevGroup => {
                self.turn_to((self.selected + groups - 1) % groups);
                return ConfigOutcome::None;
            }
            _ => {}
        }
        if !self.in_detail {
            match e {
                ConfigEvent::Up => self.turn_to((self.selected + groups - 1) % groups),
                ConfigEvent::Down => self.turn_to((self.selected + 1) % groups),
                ConfigEvent::Confirm | ConfigEvent::Right => self.in_detail = true,
                ConfigEvent::Back => return ConfigOutcome::Back,
                _ => {}
            }
            return ConfigOutcome::None;
        }
        let entries = self.entries();
        let n = entries.len();
        if let Some(at) = self.popup {
            let values = entries[self.row].values();
            match e {
                ConfigEvent::Down => self.popup = Some((at + 1).min(values.len() - 1)),
                ConfigEvent::Up => self.popup = Some(at.saturating_sub(1)),
                ConfigEvent::Mark(v) => self.popup = values.iter().position(|x| *x == v).or(self.popup),
                ConfigEvent::Confirm | ConfigEvent::Mute => return self.apply(ConfigEvent::Pick(self.row, values[at])),
                ConfigEvent::Back => self.popup = None,
                _ => {}
            }
            // Only a click or another page goes past the list: with it open, nothing else may change the value.
            if !matches!(e, ConfigEvent::Pick(..) | ConfigEvent::NextGroup | ConfigEvent::PrevGroup | ConfigEvent::SelectRow(_)) {
                return ConfigOutcome::None;
            }
        }
        match e {
            ConfigEvent::Back => {
                self.in_detail = false;
                return ConfigOutcome::None;
            }
            ConfigEvent::Down => self.choose((self.row + 1) % n),
            ConfigEvent::Up => self.choose((self.row + n - 1) % n),
            ConfigEvent::SelectRow(i) if i < n => self.choose(i),
            _ => {}
        }
        let at = match e {
            ConfigEvent::SetLevel(i, _) | ConfigEvent::Pick(i, _) if i < n => i,
            ConfigEvent::Left | ConfigEvent::Right | ConfigEvent::Confirm | ConfigEvent::Reset | ConfigEvent::Mute => self.row,
            _ => return ConfigOutcome::None,
        };
        let entry = &entries[at];
        if matches!(e, ConfigEvent::SetLevel(..)) && !matches!(entry.kind, Kind::Range { .. }) {
            return ConfigOutcome::None;
        }
        self.choose(at);
        if self.desk.locked(entry.id) || !self.desk.enabled(entry.id) {
            return ConfigOutcome::Refused;
        }
        let now = self.desk.get(entry.id);
        let to = match e {
            ConfigEvent::SetLevel(_, along) => entry.along(along).unwrap_or(now),
            ConfigEvent::Pick(_, v) if entry.values().contains(&v) => v,
            ConfigEvent::Pick(..) => now,
            ConfigEvent::Left => entry.step(now, -1),
            ConfigEvent::Right => entry.step(now, 1),
            ConfigEvent::Reset => entry.default,
            ConfigEvent::Mute if is_sound(entry.id) => if now == 0 { entry.default } else { 0 },
            _ if control(entry) == Control::Track => return ConfigOutcome::None,
            _ if control(entry) == Control::List => {
                let values = entry.values();
                // A value of the owner's own is on no list: it opens at its start.
                self.popup = Some(values.iter().position(|v| *v == now).unwrap_or(0));
                return ConfigOutcome::None;
            }
            _ => entry.step(now, 1),
        };
        if to == now {
            return ConfigOutcome::None;
        }
        // Taken over at once: the next key press may come before the command has run.
        self.desk.put(entry.id, to);
        (self.bar_from, self.turns) = (None, self.turns + 1);
        ConfigOutcome::Run(ConfigCommand::Set(entry.id, to))
    }
}

fn is_sound(id: Id) -> bool {
    matches!(id, Id::MenuSound | Id::MessageSound)
}

/// The white bar with the red edge of the Config list.
fn bar(a: &mut Art, [x, y, w, h]: [f32; 4]) {
    a.shapes.push(slab("focus_edge", [x + 4.0, y - 5.0, w, h * 0.8], 0.0, EDGE_RED));
    a.shapes.push(slab("focus", [x, y, w, h], 0.0, WHITE));
}

fn words_start(t: &crate::skill::TextRun) -> f32 {
    if t.role.ends_with("_right") { t.max_width - text_width(&t.text, t.px).min(t.max_width) } else { 0.0 }
}

/// Where the words themselves end, not the room they have, counted from the left of that room.
fn words_end(t: &crate::skill::TextRun) -> f32 {
    let w = text_width(&t.text, t.px).min(t.max_width);
    if t.role.ends_with("_right") {
        t.max_width
    } else if t.role.ends_with("_centre") {
        (t.max_width + w) / 2.0
    } else {
        w
    }
}

/// From 0 to 1 in `over` seconds, fast at first.
pub(crate) fn settle(age: f32, over: f32) -> f32 {
    1.0 - (1.0 - (age / over).clamp(0.0, 1.0)).powi(3)
}

/// The colours of a control: on a white line, on a box, and where nothing can be changed.
struct Look {
    text: Rgba,
    accent: Rgba,
    rest: Rgba,
    other: Rgba,
    /// On the accent.
    over: Rgba,
}

fn draw_control(a: &mut Art, desk: &Desk, e: &Entry, y: f32, on: bool, idle: bool) {
    let c = match (idle, on) {
        (true, true) => Look { text: GREY, accent: [150, 158, 180, 255], rest: [214, 218, 228, 255], other: GREY, over: WHITE },
        (true, false) => Look { text: DIM, accent: FAINT, rest: [42, 54, 112, 255], other: FAINT, over: CARD },
        (false, true) => Look { text: BLACK, accent: DARK_BLUE, rest: [205, 212, 228, 255], other: GREY, over: WHITE },
        (false, false) => Look { text: WHITE, accent: CYAN, rest: FAINT, other: LABEL, over: SIDE },
    };
    let now = desk.get(e.id);
    match control(e) {
        Control::Track => {
            let [x, ty, w, h] = layout::track_rect(y);
            let end = x + w * e.level(now).unwrap_or_default().clamp(0.0, 1.0);
            a.shapes.push(slab("track", [x, ty, w, h], 0.0, c.rest));
            a.shapes.push(slab("track_fill", [x, ty, end - x, h], 0.0, c.accent));
            a.shapes.push(slab("track_end", [end - 3.0, ty - 12.0, 14.0, h + 24.0], -8.0, c.text));
            a.text("setting_value_right", desk.shown(e.id), [x + w + 16.0, y, layout::RIGHT - x - w - 16.0, layout::ROW_H], 28.0, c.text);
        }
        Control::Switch => {
            let [x, sy, w, h] = layout::switch_rect(y);
            a.shapes.push(pill("switch", [x, sy, w, h], h / 2.0, if now != 0 { c.accent } else if on { c.other } else { c.rest }));
            let knob = h - 8.0;
            a.shapes.push(pill("switch_knob", [if now != 0 { x + w - knob - 4.0 } else { x + 4.0 }, sy + 4.0, knob, knob], knob / 2.0, if now != 0 { c.over } else { WHITE }));
        }
        Control::Parts(list) => {
            let [x, py, _, ph] = layout::part_rect(y, 0, list.len());
            a.shapes.push(slab("parts", [x, py, layout::RIGHT - x, ph], 0.0, c.rest));
            for (k, v) in list.iter().enumerate() {
                let r = layout::part_rect(y, k, list.len());
                if *v == now {
                    a.shapes.push(slab("part", [r[0] + 3.0, r[1] + 3.0, r[2] - 6.0, r[3] - 6.0], 0.0, c.accent));
                }
                let (role, tone) = if *v == now { ("setting_value_centre", c.over) } else { ("setting_other_centre", if on { c.other } else if idle { c.other } else { WHITE }) };
                a.text(role, desk.shown_as(e.id, *v), r, 26.0, tone);
            }
        }
        Control::List => {
            let r = layout::drop_rect(y);
            a.shapes.push(slab("drop", r, 0.0, c.rest));
            a.text("setting_value", desk.shown(e.id), [r[0] + 18.0, r[1], r[2] - 62.0, r[3]], 27.0, c.text);
            let (x, my) = (r[0] + r[2] - 28.0, r[1] + r[3] / 2.0);
            a.shapes.push(poly("drop_arrow", &[[x - 9.0, my - 5.0], [x + 9.0, my - 5.0], [x, my + 6.0]], c.text));
        }
    }
}

/// The front, as in the game, and the page that comes over it from the left.
pub fn config_scene(state: &ConfigState) -> Art {
    let mut a = Art::default();
    let open = state.openness();
    player(&mut a, open);
    if open < 1.0 {
        front(&mut a, state, open);
        // Words are drawn over all shapes: those that the page has reached go.
        let edge = layout::PANEL[1] - (layout::PANEL[1] + 10.0) * (1.0 - open);
        a.texts.retain(|t| t.x + words_start(t) >= edge);
        a.sprites.retain(|s| s.pos[0] >= edge);
    }
    if open > 0.0 {
        let mark = a.mark();
        page(&mut a, state);
        let dx = -(layout::PANEL[1] + 10.0) * (1.0 - open);
        a.carry(mark, [dx, 0.0], 1.0);
        if let Some(p) = &mut a.picture {
            p.rect[0] += dx;
        }
    }
    keys(&mut a, state);
    a
}

/// The pages at the left, and the one that is chosen beside them, as in the settings of a desktop.
fn page(a: &mut Art, state: &ConfigState) {
    let (group, desk) = (state.selected_group(), state.desk());
    let [from, to] = layout::PANEL;
    // Over the glass that floats through the water.
    a.shapes.push(slab("side", [0.0, 0.0, from, 1080.0], 0.0, SIDE));
    let w = Word { text: "CONFIG", centre: [layout::NAV_X + Word::width("CONFIG") * 27.0, 80.0], cap: [54.0, 54.0], angle: 0.0 };
    a.shapes.push(w.shape("title", WHITE));
    a.shapes.push(slab("panel", [from, 0.0, to - from, 1080.0], 0.0, PANEL));
    for (i, g) in Group::ALL.iter().enumerate() {
        let r = layout::group_rect(i);
        let here = *g == group;
        if here {
            a.shapes.push(slab("page_here", r, 0.0, CARD));
            a.shapes.push(slab("page_here", [0.0, r[1], 6.0, r[3]], 0.0, CYAN));
        }
        a.text("config_row", g.label(), [layout::NAV_X, r[1], r[2] - layout::NAV_X - 12.0, r[3]], 32.0, WHITE);
        a.texts.last_mut().expect("just added").selected = here;
    }

    a.text("config_title", group.label(), [layout::BOX_X + 4.0, 44.0, layout::BOX_W, 64.0], 46.0, WHITE);
    let (entries, lines) = (state.entries(), state.lines());
    for (k, l) in lines.iter().enumerate() {
        if let Some(head) = l.head {
            a.text("config_head", head, [layout::BOX_X + 4.0, l.y - layout::HEAD_H, 400.0, layout::HEAD_H - 6.0], 25.0, LABEL);
        }
        a.shapes.push(slab("card", layout::row_rect(l.y), 0.0, CARD));
        if k > 0 && l.head.is_none() {
            a.shapes.push(slab("card_line", [layout::TEXT_X, l.y - 1.0, layout::RIGHT - layout::TEXT_X, 2.0], 0.0, [46, 58, 118, 255]));
        }
    }
    if lines.len() < entries.len() {
        a.scrollbar([to - 22.0, layout::TOP, 8.0, state.lines_end() - layout::TOP], 0.0, state.scroll(), lines.len(), entries.len());
    }
    let chosen = state.chosen();
    if let (Some(_), Some(l)) = (&chosen, lines.iter().find(|l| l.row == state.setting_row())) {
        let start = state.bar_from.unwrap_or(l.y);
        bar(a, layout::row_rect(start + (l.y - start) * settle(state.age, 0.12)));
    }
    for l in &lines {
        let (e, y) = (&entries[l.row], l.y);
        let on = chosen.is_some() && l.row == state.setting_row();
        let locked = desk.locked(e.id);
        let idle = locked || !desk.enabled(e.id);
        let info = if locked { LOCKED } else { e.info.as_str() };
        let (name, small) = match (on, idle) {
            (true, false) => (BLACK, GREY),
            (true, true) => (GREY, GREY),
            (false, false) => (WHITE, LABEL),
            (false, true) => (DIM, DIM),
        };
        let (top, tall) = if info.is_empty() { (y, layout::ROW_H) } else { (y + 8.0, 34.0) };
        a.text("setting", &e.label, [layout::TEXT_X, top, 460.0, tall], 30.0, name);
        a.texts.last_mut().expect("just added").selected = on;
        if !info.is_empty() {
            a.text("setting_info", info, [layout::TEXT_X, y + 44.0, 480.0, 26.0], 21.0, small);
        }
        draw_control(a, desk, e, y, on, idle);
    }
    if let Some(last) = lines.last() {
        // On a page that scrolls it stays where it is.
        let under = if lines.len() < entries.len() { state.lines_end() } else { last.y + layout::ROW_H };
        if group == Group::Screens || lines.len() == entries.len() {
            preview(a, state, group, under + layout::GAP);
        }
    }

    let popup = state.popup();
    if let (Some((_, top, _)), Some((_, foot, _)), Some(e)) = (popup.first(), popup.last(), &chosen) {
        let [x, y, w, h] = [top[0], top[1], top[2], foot[1] + foot[3] - top[1]];
        // Words are drawn over all shapes: those under the list go.
        a.texts.retain(|t| t.x + words_end(t) <= x || t.y + t.h * 0.5 < y - 12.0 || t.y + t.h * 0.5 > y + h + 12.0);
        a.shapes.push(slab("popup_edge", [x - 3.0, y - 3.0, w + 6.0, h + 6.0], 0.0, CYAN));
        a.shapes.push(slab("popup", [x, y, w, h], 0.0, SIDE));
        for (v, r, marked) in &popup {
            if *marked {
                a.shapes.push(slab("popup_marked", *r, 0.0, WHITE));
            }
            let c = if *marked { BLACK } else { WHITE };
            a.text("setting_choice", desk.shown_as(e.id, *v), [r[0] + 48.0, r[1], r[2] - 60.0, r[3]], 27.0, c);
            if *v == desk.get(e.id) {
                a.shapes.push(slab("popup_now", [r[0] + 20.0, r[1] + 15.0, 10.0, 18.0], -6.0, if *marked { EDGE_RED } else { CYAN }));
            }
        }
    }
}

fn keys(a: &mut Art, state: &ConfigState) {
    let (desk, chosen) = (state.desk(), state.chosen());
    if !state.popup().is_empty() {
        return a.keys(&[("Enter", "Choose"), ("Esc", "Cancel")]);
    }
    let mut keys = Vec::new();
    match &chosen {
        None => return a.guide("Which do you want to change?", &[("Enter", "Open"), ("Esc", "Back")]),
        Some(e) if desk.locked(e.id) || !desk.enabled(e.id) => {}
        Some(e) => {
            match control(e) {
                Control::List => keys.push(("Enter", "Open")),
                Control::Switch => keys.push(("Enter", "Switch")),
                Control::Track | Control::Parts(_) => keys.push(("\u{2190} \u{2192}", "Adjust")),
            }
            if desk.get(e.id) != e.default {
                keys.push(("Del", "Default"));
            }
        }
    }
    keys.push(("Esc", "Back"));
    a.keys(&keys);
}
