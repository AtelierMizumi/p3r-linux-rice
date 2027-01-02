//! The Shortcuts page: every key of the session and the menu, drawn as keys, and a way to choose others. The board and the
//! title that climbs along it are the Tutorial list's of the game; changing a key there is ours.
use crate::art::{pill, poly, slab, text_width, Art, Piece, Word, TITLE_GREY};


const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const CYAN: [u8; 4] = [48, 245, 253, 255];
const PINK: [u8; 4] = [255, 33, 119, 255];

/// The tabs over the list.
pub const GROUPS: [&str; 3] = ["Menu", "Windows", "Desktop"];

/// Keys that stay where they are, and their tab; a test looks for each `Super` one in `session/p3r-niri.kdl`.
pub const FIXED_KEYS: [(&str, &str, usize); 8] = [
    ("Super+Left / Super+Shift+Left", "Go to the window beside / Move it", 1),
    ("Super+1 / Super+Shift+1", "Go to workspace 1-9 / Take it there", 1),
    ("Super+Ctrl+Left", "Go to the other screen", 1),
    ("Print / Alt+Print", "Picture / Of the window", 2),
    ("Super+Shift+E", "Log out", 2),
    ("Arrows, Tab, 1-9, letters", "Move in the menu; letters search", 0),
    ("F1", "This page, in the menu", 0),
    ("Esc / Right-click", "Back, or straight back to your work", 0),
];

fn group_of(id: &str) -> usize {
    match id {
        "menu" | "search" | "sound" | "network" | "clipboard" | "settings" | "messages" | "quiet" | "keys" => 0,
        "floors" | "overview" | "close" | "maximize" | "fullscreen" | "float" | "center" | "width" | "narrower" | "wider" => 1,
        _ => 2,
    }
}

/// Rows seen at once.
pub const ROWS: usize = 8;
/// An age at which nothing moves any more.
pub const AT_REST: f32 = 60.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRow {
    /// Empty for one that cannot be changed.
    pub id: &'static str,
    pub keys: String,
    pub what: String,
    pub changed: bool,
}

#[derive(Debug, Clone)]
pub struct KeysState {
    /// Tab after tab.
    rows: Vec<KeyRow>,
    /// Where each tab begins, and the end.
    starts: [usize; GROUPS.len() + 1],
    chosen: usize,
    first: usize,
    listening: bool,
    turns: u32,
    /// Which way the last change of the tab went, 0 when a row was chosen since.
    way: f32,
    /// Seconds since the choice changed.
    pub age: f32,
}

impl Default for KeysState {
    fn default() -> Self {
        Self { rows: Vec::new(), starts: [0; GROUPS.len() + 1], chosen: 0, first: 0, listening: false, turns: 0, way: 0.0, age: AT_REST }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysEvent {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    NextGroup,
    PrevGroup,
    Group(usize),
    /// The pointer: takes the row without moving the list.
    Point(usize),
    Confirm,
    Reset,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeysOutcome {
    None,
    Moved,
    /// The next keys pressed are the new ones.
    Listening,
    Stopped,
    /// That row stays as it is.
    Fixed,
    Reset(&'static str),
    Back,
}

impl KeysState {
    /// `changeable` with the keys as they are now; the fixed ones follow by themselves.
    pub fn set_rows(&mut self, changeable: Vec<KeyRow>) {
        let mut all: Vec<(usize, KeyRow)> = changeable.into_iter().map(|r| (group_of(r.id), r)).collect();
        all.extend(FIXED_KEYS.iter().map(|(k, w, g)| (*g, KeyRow { id: "", keys: (*k).into(), what: (*w).into(), changed: false })));
        all.sort_by_key(|r| r.0);
        self.starts = std::array::from_fn(|g| all.iter().filter(|r| r.0 < g).count());
        self.rows = all.into_iter().map(|r| r.1).collect();
        self.chosen = self.chosen.min(self.rows.len() - 1);
        self.listening = false;
    }

    pub fn rows(&self) -> &[KeyRow] {
        &self.rows
    }

    pub fn chosen(&self) -> usize {
        self.chosen
    }

    pub fn listening(&self) -> bool {
        self.listening
    }

    /// Which action waits for its new keys.
    pub fn waiting(&self) -> Option<&'static str> {
        self.listening.then(|| self.rows[self.chosen].id)
    }

    pub fn group(&self) -> usize {
        (0..GROUPS.len()).rev().find(|g| self.starts[*g] <= self.chosen).unwrap_or(0)
    }

    /// How often the choice has changed: the keys of the new one go down then.
    pub fn turns(&self) -> u32 {
        self.turns
    }

    /// The rows of the open tab.
    fn here(&self) -> std::ops::Range<usize> {
        self.starts[self.group()]..self.starts[self.group() + 1]
    }

    fn take(&mut self, to: usize) -> KeysOutcome {
        if to == self.chosen {
            return KeysOutcome::None;
        }
        (self.chosen, self.way) = (to, 0.0);
        self.turns = self.turns.wrapping_add(1);
        KeysOutcome::Moved
    }

    fn go(&mut self, to: usize) -> KeysOutcome {
        let here = self.here();
        let out = self.take(to.clamp(here.start, here.end - 1));
        self.first = self.first.clamp((self.chosen + 1).saturating_sub(ROWS).max(here.start), self.chosen);
        out
    }

    fn open(&mut self, group: usize, way: f32) -> KeysOutcome {
        if group == self.group() || group >= GROUPS.len() || self.starts[group] == self.starts[group + 1] {
            return KeysOutcome::None;
        }
        self.first = self.starts[group];
        let out = self.take(self.first);
        self.way = way;
        out
    }

    pub fn apply(&mut self, e: KeysEvent) -> KeysOutcome {
        if self.rows.is_empty() {
            return if e == KeysEvent::Cancel { KeysOutcome::Back } else { KeysOutcome::None };
        }
        if std::mem::take(&mut self.listening) {
            if let KeysEvent::Point(i) = e {
                let _ = self.take(i.min(self.rows.len() - 1));
            }
            return KeysOutcome::Stopped;
        }
        let (here, n) = (self.here(), GROUPS.len());
        let row = &self.rows[self.chosen];
        match e {
            KeysEvent::Up => self.go(if self.chosen == here.start { here.end - 1 } else { self.chosen - 1 }),
            KeysEvent::Down => self.go(if self.chosen + 1 == here.end { here.start } else { self.chosen + 1 }),
            KeysEvent::PageUp => self.go(self.chosen.saturating_sub(ROWS)),
            KeysEvent::PageDown => self.go(self.chosen + ROWS),
            KeysEvent::First => self.go(0),
            KeysEvent::Last => self.go(here.end),
            KeysEvent::NextGroup => self.open((self.group() + 1) % n, 1.0),
            KeysEvent::PrevGroup => self.open((self.group() + n - 1) % n, -1.0),
            KeysEvent::Group(g) => self.open(g, if g > self.group() { 1.0 } else { -1.0 }),
            KeysEvent::Point(i) if here.contains(&i) => self.take(i),
            KeysEvent::Point(_) => KeysOutcome::None,
            KeysEvent::Confirm | KeysEvent::Reset if row.id.is_empty() => KeysOutcome::Fixed,
            KeysEvent::Confirm => {
                self.listening = true;
                KeysOutcome::Listening
            }
            KeysEvent::Reset => KeysOutcome::Reset(row.id),
            KeysEvent::Cancel => KeysOutcome::Back,
        }
    }
}

const TOP: f32 = 168.0;
const STEP: f32 = 61.0;
/// Where the keys of a row end.
const KEYS_END: f32 = 1150.0;

fn right_of(line: usize) -> f32 {
    1200.0 - 5.0 * line as f32
}

/// The row under `p`.
pub fn key_row_at(state: &KeysState, p: [f32; 2]) -> Option<usize> {
    let line = ((p[1] - TOP) / STEP).floor();
    let i = state.first + line.max(0.0) as usize;
    (line >= 0.0 && line < ROWS as f32 && state.here().contains(&i) && (90.0..=right_of(line as usize)).contains(&p[0])).then_some(i)
}

fn tab_rect(i: usize) -> [f32; 4] {
    [170.0 + 210.0 * i as f32, 62.0, 210.0, 62.0]
}

/// The tab under `p`.
pub fn key_group_at(p: [f32; 2]) -> Option<usize> {
    (0..GROUPS.len()).find(|i| {
        let [x, y, w, h] = tab_rect(*i);
        (x..x + w).contains(&p[0]) && (y..y + h).contains(&p[1])
    })
}

/// A keyboard without its number pad: what each key is called, what stands on it, and its place in widths of a key.
fn board() -> Vec<(&'static str, &'static str, [f32; 3])> {
    const LINES: [&[(&str, &str, f32)]; 6] = [
        &[("Esc", "Esc", 1.0), ("", "", 0.6), ("F1", "F1", 1.0), ("F2", "F2", 1.0), ("F3", "F3", 1.0), ("F4", "F4", 1.0), ("", "", 0.45), ("F5", "F5", 1.0), ("F6", "F6", 1.0), ("F7", "F7", 1.0), ("F8", "F8", 1.0), ("", "", 0.45), ("F9", "F9", 1.0), ("F10", "F10", 1.0), ("F11", "F11", 1.0), ("F12", "F12", 1.0), ("", "", 0.85), ("Print", "Print", 1.5), ("Pause", "Pause", 1.5)],
        &[("Grave", "`", 1.0), ("1", "1", 1.0), ("2", "2", 1.0), ("3", "3", 1.0), ("4", "4", 1.0), ("5", "5", 1.0), ("6", "6", 1.0), ("7", "7", 1.0), ("8", "8", 1.0), ("9", "9", 1.0), ("0", "0", 1.0), ("Minus", "-", 1.0), ("Equal", "=", 1.0), ("Backspace", "Back", 2.0), ("", "", 0.35), ("Insert", "Ins", 1.0), ("Home", "Home", 1.0), ("Page Up", "PgUp", 1.0)],
        &[("Tab", "Tab", 1.5), ("Q", "Q", 1.0), ("W", "W", 1.0), ("E", "E", 1.0), ("R", "R", 1.0), ("T", "T", 1.0), ("Y", "Y", 1.0), ("U", "U", 1.0), ("I", "I", 1.0), ("O", "O", 1.0), ("P", "P", 1.0), ("BracketLeft", "[", 1.0), ("BracketRight", "]", 1.0), ("Backslash", "\\", 1.5), ("", "", 0.35), ("Delete", "Del", 1.0), ("End", "End", 1.0), ("Page Down", "PgDn", 1.0)],
        &[("Caps_Lock", "Caps", 1.75), ("A", "A", 1.0), ("S", "S", 1.0), ("D", "D", 1.0), ("F", "F", 1.0), ("G", "G", 1.0), ("H", "H", 1.0), ("J", "J", 1.0), ("K", "K", 1.0), ("L", "L", 1.0), ("Semicolon", ";", 1.0), ("Apostrophe", "'", 1.0), ("Enter", "Enter", 2.25)],
        &[("Shift", "Shift", 2.25), ("Z", "Z", 1.0), ("X", "X", 1.0), ("C", "C", 1.0), ("V", "V", 1.0), ("B", "B", 1.0), ("N", "N", 1.0), ("M", "M", 1.0), ("Comma", ",", 1.0), ("Period", ".", 1.0), ("Slash", "/", 1.0), ("", "Shift", 2.75), ("", "", 1.35), ("Up", "\u{2191}", 1.0)],
        &[("Ctrl", "Ctrl", 1.5), ("Super", "Super", 1.5), ("Alt", "Alt", 1.5), ("Space", "", 6.5), ("", "Alt", 1.25), ("", "Menu", 1.25), ("", "Ctrl", 1.5), ("", "", 0.35), ("Left", "\u{2190}", 1.0), ("Down", "\u{2193}", 1.0), ("Right", "\u{2192}", 1.0)],
    ];
    let mut out = Vec::new();
    for (line, keys) in LINES.iter().enumerate() {
        let mut x = 0.0;
        for (name, label, w) in *keys {
            if !(name.is_empty() && label.is_empty()) {
                out.push((*name, *label, [x, line as f32, *w]));
            }
            x += w;
        }
    }
    out
}

/// The names on the board that a written key stands for.
fn named(key: &str) -> Vec<String> {
    let one = |k: &str| vec![k.to_string()];
    match key {
        "Arrows" => ["Up", "Left", "Down", "Right"].map(String::from).to_vec(),
        "1-9" => ('1'..='9').map(String::from).collect(),
        "letters" => ('A'..='Z').map(String::from).collect(),
        "Escape" => one("Esc"),
        k if k.chars().count() == 1 => one(&k.to_uppercase()),
        k => one(k),
    }
}

/// Whether every key of `keys`, as a row writes them, is on the keyboard under the list.
pub fn on_the_board(keys: &str) -> bool {
    let board = board();
    keys.split('+').flat_map(named).all(|k| board.iter().any(|b| b.0 == k))
}

/// Every key the row speaks of: which one of its choices it belongs to, and the place in it.
fn lit(row: &KeyRow) -> Vec<(String, usize, usize)> {
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    for (choice, combo) in row.keys.split(" / ").flat_map(|k| k.split(", ")).enumerate() {
        for (place, key) in combo.split('+').enumerate() {
            // "Super+1" stands for all nine workspaces, "Super+Left" for the way back as well.
            let all = match key {
                "1" => named("1-9"),
                "Left" => vec!["Left".into(), "Right".into()],
                k => named(k),
            };
            for k in all {
                if !out.iter().any(|o| o.0 == k) {
                    out.push((k, choice, place));
                }
            }
        }
    }
    out
}

/// The keyboard under the list. The keys of the chosen row go down one after the other, as a hand would press them.
fn keyboard(state: &KeysState, a: &mut Art) {
    const AT: [f32; 2] = [112.0, 716.0];
    const KEY: [f32; 2] = [57.5, 51.0];
    let lit = state.rows.get(state.chosen).filter(|_| !state.listening).map(lit).unwrap_or_default();
    let mix = |a: [u8; 4], b: [u8; 4], t: f32| std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8);
    for (name, label, [x, line, w]) in board() {
        let on = lit.iter().find(|l| l.0 == name && !name.is_empty());
        let t = on.map_or(0.0, |(_, _, place)| ((state.age - 0.07 * *place as f32) / 0.1).clamp(0.0, 1.0));
        // Down and half back up.
        let down = 5.0 * (t * std::f32::consts::PI).sin() + 2.0 * t;
        let r = [AT[0] + x * KEY[0], AT[1] + line * KEY[1], w * KEY[0] - 6.0, KEY[1] - 9.0];
        let first = on.is_some_and(|o| o.1 == 0);
        let (cap, low, ink) = if first { (WHITE, PINK, BLACK) } else { ([104, 238, 236, 255], [30, 120, 190, 255], BLACK) };
        let rest = if state.listening { [44, 58, 136, 255] } else { [27, 37, 98, 255] };
        a.shapes.push(pill("board_low", [r[0], r[1] + 5.0, r[2], r[3]], 7.0, mix([10, 15, 48, 255], low, t)));
        a.shapes.push(pill("board_cap", [r[0], r[1] + down, r[2], r[3]], 7.0, mix(rest, cap, t)));
        if !label.is_empty() {
            a.text("board_key_centre", label, [r[0], r[1] + down, r[2], r[3]], if label.chars().count() > 1 { 17.0 } else { 21.0 }, mix([126, 160, 226, 255], ink, t));
        }
    }
}

fn tabs(state: &KeysState, a: &mut Art) {
    let (l, r) = (tab_rect(0), tab_rect(GROUPS.len() - 1));
    let end = r[0] + r[2];
    a.shapes.push(pill("tab_strip", [l[0] - 8.0, l[1] - 3.0, end - l[0] + 16.0, l[3] + 6.0], 34.0, [7, 6, 65, 235]));
    for (i, label) in GROUPS.iter().enumerate() {
        let on = i == state.group();
        if on {
            a.shapes.push(pill("tab_pill", tab_rect(i), 31.0, WHITE));
        }
        a.text("camp_tab_centre", *label, tab_rect(i), 29.0, if on { BLACK } else { WHITE });
        a.texts.last_mut().expect("just added").selected = on;
    }
    a.chevrons([l[0] - 46.0, l[1] + 31.0], [end + 46.0, l[1] + 31.0], 0.72);
}

/// The caps of a row, ending at `KEYS_END`.
fn caps(row: &KeyRow, y: f32, on: bool, a: &mut Art) {
    let width = |key: &str| (text_width(key, 23.0) + 24.0).max(42.0);
    let combos: Vec<Vec<&str>> = row.keys.split(" / ").flat_map(|k| k.split(", ")).map(|c| c.split('+').collect()).collect();
    let total: f32 = combos.iter().map(|c| c.iter().map(|k| width(k) + 5.0).sum::<f32>() - 5.0 + 20.0).sum::<f32>() - 20.0;
    let mut x = KEYS_END - total;
    for combo in combos {
        for key in combo {
            let w = width(key);
            let (low, cap, ink) = if on { ([92, 112, 176, 255], [13, 20, 60, 255], WHITE) } else { ([92, 112, 176, 255], WHITE, BLACK) };
            a.shapes.push(pill("cap_low", [x, y + 15.0, w, 38.0], 7.0, low));
            a.shapes.push(pill("cap", [x, y + 10.0, w, 38.0], 7.0, cap));
            a.text("shortcut_key_centre", key, [x, y + 10.0, w, 38.0], 23.0, ink);
            x += w + 5.0;
        }
        x += 15.0;
    }
}

pub fn shortcuts_scene(state: &KeysState) -> Art {
    let mut a = Art::default();
    a.under.push(Piece::Shape(poly("board", &[[0.0, 0.0], [1790.0, 0.0], [1140.0, 1080.0], [0.0, 1080.0]], [13, 20, 60, 242])));
    a.under.push(Piece::Shape(poly("wedge", &[[0.0, 0.0], [170.0, 0.0], [0.0, 182.0]], WHITE)));
    let word = "SHORTCUTS";
    let w = Word { text: word, centre: [1545.0, 610.0], cap: [1230.0 / Word::width(word), 215.0], angle: -59.0 };
    a.under.push(Piece::Shape(w.shape(format!("title:{word}"), TITLE_GREY)));
    tabs(state, &mut a);
    let here = state.here();
    // Another tab comes in from its side. The white bar stays solid: faded, its red edge would shine through.
    let t = (state.age / 0.16).clamp(0.0, 1.0);
    let aside = [70.0 * state.way * (1.0 - t) * (1.0 - t), 0.0];
    let mark = a.mark();
    if here.contains(&state.chosen) {
        let line = state.chosen - state.first;
        let y = TOP + STEP * line as f32;
        a.shapes.push(slab("focus_edge", [92.0, y - 2.0, right_of(line) - 90.0, STEP], 0.0, PINK));
        a.shapes.push(slab("focus", [92.0, y + 2.0, right_of(line) - 94.0, STEP], 0.0, WHITE));
    }
    a.carry(mark, aside, 1.0);
    let mark = a.mark();
    for (line, i) in (state.first..here.end).take(ROWS).enumerate() {
        let row = &state.rows[i];
        let y = TOP + STEP * line as f32;
        let on = i == state.chosen;
        if !on && line > 0 && i != state.chosen + 1 {
            a.shapes.push(slab("rule", [110.0, y, right_of(line) - 110.0, 1.5], 0.0, [117, 205, 247, 60]));
        }
        if row.changed {
            a.shapes.push(slab("changed", [96.0, y + 13.0, 6.0, 38.0], 0.0, PINK));
        }
        a.text("shortcut_action", &row.what, [124.0, y, 560.0, 64.0], 30.0, if on { BLACK } else { CYAN });
        if on && state.listening {
            a.text("shortcut_wait", "Press the new keys", [KEYS_END - text_width("Press the new keys", 29.0), y, 400.0, 64.0], 29.0, PINK);
        } else {
            caps(row, y, on, &mut a);
        }
    }
    a.carry(mark, aside, if state.way == 0.0 { 1.0 } else { t });
    a.scrollbar([58.0, TOP + 20.0, 10.0, STEP * ROWS as f32 - 40.0], 0.0, state.first - here.start, ROWS, here.len());
    keyboard(state, &mut a);
    let row = state.rows.get(state.chosen);
    if state.listening {
        a.guide("Which keys should it be?", &[("Esc", "Leave it")]);
    } else if row.is_none_or(|r| r.id.is_empty()) {
        a.guide("This one always stays.", &[("Tab", "Page"), ("Esc", "Back")]);
    } else if row.is_some_and(|r| r.changed) {
        a.guide("Which keys do what?", &[("Tab", "Page"), ("Enter", "Change"), ("Del", "As before"), ("Esc", "Back")]);
    } else {
        a.guide("Which keys do what?", &[("Tab", "Page"), ("Enter", "Change"), ("Esc", "Back")]);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> KeysState {
        let mut s = KeysState::default();
        s.set_rows((0..27).map(|i| KeyRow { id: ["menu", "search"][i % 2], keys: "Super+Shift+V".into(), what: format!("Thing {i}"), changed: i == 1 }).collect());
        s
    }

    fn all_keys(r: &KeyRow) -> usize {
        r.keys.split(" / ").flat_map(|k| k.split(", ")).flat_map(|k| k.split('+')).count()
    }

    #[test]
    fn every_key_is_a_cap_right_of_what_it_does() {
        let mut s = state();
        for _ in 0..GROUPS.len() {
            for _ in 0..5 {
                let sc = shortcuts_scene(&s);
                let caps: Vec<_> = sc.texts.iter().filter(|t| t.role == "shortcut_key_centre").collect();
                let shown = &s.rows()[s.first..(s.first + ROWS).min(s.here().end)];
                assert_eq!(caps.len(), shown.iter().map(all_keys).sum::<usize>());
                assert!(caps.iter().all(|t| t.x + t.max_width <= KEYS_END + 0.5));
                for r in shown {
                    let what = sc.texts.iter().find(|t| t.role == "shortcut_action" && t.text == r.what).unwrap();
                    let first = caps.iter().filter(|c| (c.y - what.y).abs() < 20.0).map(|c| c.x).fold(f32::MAX, f32::min);
                    assert!(what.x + text_width(&r.what, 30.0) + 20.0 < first, "{} runs into its keys", r.what);
                }
                assert!(sc.under.iter().any(|p| matches!(p, Piece::Shape(s) if s.name == "title:SHORTCUTS")));
                s.apply(KeysEvent::PageDown);
            }
            s.apply(KeysEvent::NextGroup);
        }
    }

    #[test]
    fn the_list_follows_the_keys_but_never_the_pointer() {
        let mut s = state();
        // 27 that can change and 3 that stay.
        assert_eq!(s.apply(KeysEvent::Up), KeysOutcome::Moved);
        assert_eq!((s.chosen, s.first), (29, 22), "round to the end of the tab");
        let y = |line: f32| TOP + STEP * (line + 0.5);
        assert_eq!(key_row_at(&s, [300.0, y(0.0)]), Some(22));
        assert_eq!(s.apply(KeysEvent::Point(22)), KeysOutcome::Moved);
        assert_eq!((s.chosen, s.first), (22, 22));
        s.apply(KeysEvent::Up);
        assert_eq!((s.chosen, s.first), (21, 21));
        assert_eq!((key_row_at(&s, [40.0, y(0.0)]), key_row_at(&s, [300.0, 150.0]), key_row_at(&s, [300.0, y(8.0)])), (None, None, None));
    }

    #[test]
    fn tabs_go_round_and_the_pointer_finds_them() {
        let mut s = state();
        s.apply(KeysEvent::Down);
        assert_eq!((s.apply(KeysEvent::NextGroup), s.group(), s.chosen), (KeysOutcome::Moved, 1, 30));
        assert_eq!(key_row_at(&s, [300.0, TOP + STEP * 3.5]), None, "only three rows here");
        s.apply(KeysEvent::NextGroup);
        s.apply(KeysEvent::NextGroup);
        assert_eq!((s.group(), s.chosen), (0, 0));
        s.apply(KeysEvent::PrevGroup);
        assert_eq!(s.group(), 2);
        let [x, y, ..] = tab_rect(1);
        assert_eq!((key_group_at([x + 5.0, y + 5.0]), key_group_at([x, y - 9.0])), (Some(1), None));
        assert_eq!((s.apply(KeysEvent::Group(1)), s.group()), (KeysOutcome::Moved, 1));
        assert_eq!(s.apply(KeysEvent::Group(1)), KeysOutcome::None);
    }

    #[test]
    fn the_board_shows_the_keys_of_every_row() {
        let names: Vec<_> = board().iter().map(|k| k.0).collect();
        let mut rows: Vec<KeyRow> = state().rows;
        rows.extend(["Super+Slash", "Super+Enter", "Super+Backspace", "Super+Alt+Space", "Super+Minus", "Super+Equal", "Super+Escape", "Super+Tab"].map(|k| KeyRow { id: "menu", keys: k.into(), what: String::new(), changed: false }));
        for r in &rows {
            for (key, ..) in lit(r) {
                assert!(key == "Right-click" || names.contains(&key.as_str()), "{key} of {}", r.keys);
            }
        }
        let mut s = state();
        s.age = AT_REST;
        let white = |s: &KeysState| shortcuts_scene(s).shapes.iter().filter(|p| p.name == "board_cap" && p.vertices[0].rgba == WHITE).count();
        assert_eq!(white(&s), 3, "Super, Shift and V");
        s.age = 0.0;
        assert_eq!(white(&s), 0, "they go down one after the other");
        s.age = AT_REST;
        s.apply(KeysEvent::Confirm);
        assert_eq!(white(&s), 0, "it waits for others");
    }

    #[test]
    fn it_waits_for_new_keys_only_where_they_can_change() {
        let mut s = state();
        assert_eq!((s.apply(KeysEvent::Confirm), s.waiting()), (KeysOutcome::Listening, Some("menu")));
        assert!(shortcuts_scene(&s).texts.iter().any(|t| t.role == "shortcut_wait"));
        assert_eq!((s.apply(KeysEvent::Cancel), s.waiting()), (KeysOutcome::Stopped, None), "the first Escape only stops waiting");
        s.apply(KeysEvent::Confirm);
        assert_eq!((s.apply(KeysEvent::Point(3)), s.chosen, s.listening), (KeysOutcome::Stopped, 3, false));
        assert_eq!(s.apply(KeysEvent::Reset), KeysOutcome::Reset("search"));
        s.apply(KeysEvent::Last);
        assert_eq!((s.apply(KeysEvent::Confirm), s.apply(KeysEvent::Reset)), (KeysOutcome::Fixed, KeysOutcome::Fixed));
        assert_eq!(s.apply(KeysEvent::Cancel), KeysOutcome::Back);
    }

    #[test]
    fn the_fixed_keys_are_ones_the_session_binds() {
        let kdl = include_str!("../../../session/p3r-niri.kdl");
        let mut seen = 0;
        for key in FIXED_KEYS.iter().flat_map(|(k, ..)| k.split(" / ")).filter(|k| k.contains('+') || *k == "Print") {
            let key = key.replace("Super", "Mod");
            let same = |k: &str| { let mut p: Vec<_> = k.split('+').collect(); p.sort(); p.join("+") };
            assert!(kdl.lines().any(|l| l.split_whitespace().next().map(same) == Some(same(&key))), "{key}");
            seen += 1;
        }
        assert_eq!(seen, 8);
    }
}
