//! The Shortcuts page: every key of the session and the menu, drawn as keys, and a way to choose others. The board and the
//! title that climbs along it are the Tutorial list's of the game; changing a key there is ours.
use crate::art::{pill, poly, slab, text_width, Art, Piece, Word, TITLE_GREY};


const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const CYAN: [u8; 4] = [48, 245, 253, 255];
const PINK: [u8; 4] = [255, 33, 119, 255];

/// Keys that stay where they are; a test looks for each `Super` one in `session/p3r-niri.kdl`.
pub const FIXED_KEYS: [(&str, &str); 8] = [
    ("Super+Left / Super+Shift+Left", "Go to the window beside / Move it"),
    ("Super+1 / Super+Shift+1", "Go to workspace 1-9 / Take it there"),
    ("Super+Ctrl+Left", "Go to the other screen"),
    ("Print / Alt+Print", "Picture / Of the window"),
    ("Super+Shift+E", "Log out"),
    ("Arrows, Tab, 1-9, letters", "Move in the menu; letters search"),
    ("F1", "This page, in the menu"),
    ("Esc / Right-click", "Back, or straight back to your work"),
];

/// Rows seen at once.
pub const ROWS: usize = 14;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRow {
    /// Empty for one that cannot be changed.
    pub id: &'static str,
    pub keys: String,
    pub what: String,
    pub changed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct KeysState {
    rows: Vec<KeyRow>,
    chosen: usize,
    first: usize,
    listening: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysEvent {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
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
        self.rows = changeable;
        self.rows.extend(FIXED_KEYS.iter().map(|(k, w)| KeyRow { id: "", keys: (*k).into(), what: (*w).into(), changed: false }));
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

    fn go(&mut self, to: usize) -> KeysOutcome {
        let to = to.min(self.rows.len().saturating_sub(1));
        let moved = to != self.chosen;
        self.chosen = to;
        self.first = self.first.clamp((to + 1).saturating_sub(ROWS), to);
        if moved { KeysOutcome::Moved } else { KeysOutcome::None }
    }

    pub fn apply(&mut self, e: KeysEvent) -> KeysOutcome {
        if self.rows.is_empty() {
            return if e == KeysEvent::Cancel { KeysOutcome::Back } else { KeysOutcome::None };
        }
        if std::mem::take(&mut self.listening) {
            if let KeysEvent::Point(i) = e {
                self.chosen = i.min(self.rows.len() - 1);
            }
            return KeysOutcome::Stopped;
        }
        let n = self.rows.len();
        let row = &self.rows[self.chosen];
        match e {
            KeysEvent::Up => self.go((self.chosen + n - 1) % n),
            KeysEvent::Down => self.go((self.chosen + 1) % n),
            KeysEvent::PageUp => self.go(self.chosen.saturating_sub(ROWS)),
            KeysEvent::PageDown => self.go(self.chosen + ROWS),
            KeysEvent::First => self.go(0),
            KeysEvent::Last => self.go(n - 1),
            KeysEvent::Point(i) if i < n && i != self.chosen => {
                self.chosen = i;
                KeysOutcome::Moved
            }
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

const TOP: f32 = 88.0;
const STEP: f32 = 63.0;

fn right_of(line: usize) -> f32 {
    1200.0 - 5.0 * line as f32
}

/// The row under `p`.
pub fn key_row_at(state: &KeysState, p: [f32; 2]) -> Option<usize> {
    let line = ((p[1] - TOP) / STEP).floor();
    let i = state.first + line.max(0.0) as usize;
    (line >= 0.0 && line < ROWS as f32 && i < state.rows.len() && (90.0..=right_of(line as usize)).contains(&p[0])).then_some(i)
}

pub fn shortcuts_scene(state: &KeysState) -> Art {
    let mut a = Art::default();
    a.under.push(Piece::Shape(poly("board", &[[0.0, 0.0], [1790.0, 0.0], [1140.0, 1080.0], [0.0, 1080.0]], [13, 20, 60, 242])));
    a.under.push(Piece::Shape(poly("wedge", &[[0.0, 0.0], [170.0, 0.0], [0.0, 182.0]], WHITE)));
    let word = "SHORTCUTS";
    let w = Word { text: word, centre: [1545.0, 610.0], cap: [1230.0 / Word::width(word), 215.0], angle: -59.0 };
    a.under.push(Piece::Shape(w.shape(format!("title:{word}"), TITLE_GREY)));
    for (line, (i, row)) in state.rows.iter().enumerate().skip(state.first).take(ROWS).enumerate() {
        let y = TOP + STEP * line as f32;
        let on = i == state.chosen;
        if on {
            a.shapes.push(slab("focus_edge", [92.0, y - 2.0, right_of(line) - 90.0, STEP], 0.0, PINK));
            a.shapes.push(slab("focus", [92.0, y + 2.0, right_of(line) - 94.0, STEP], 0.0, WHITE));
        } else if line > 0 && i != state.chosen + 1 {
            a.shapes.push(slab("rule", [110.0, y, right_of(line) - 110.0, 1.5], 0.0, [117, 205, 247, 60]));
        }
        if row.changed {
            a.shapes.push(slab("changed", [96.0, y + 14.0, 6.0, 38.0], 0.0, PINK));
        }
        if on && state.listening {
            a.text("shortcut_wait", "Press the new keys", [112.0, y, 560.0, 66.0], 29.0, PINK);
        } else {
            let mut x = 112.0;
            for (k, combo) in row.keys.split(" / ").flat_map(|k| k.split(", ")).enumerate() {
                if k > 0 {
                    x += 20.0;
                }
                for (j, key) in combo.split('+').enumerate() {
                    if j > 0 {
                        x += 5.0;
                    }
                    let w = (text_width(key, 23.0) + 24.0).max(42.0);
                    let (low, cap, ink) = if on { ([92, 112, 176, 255], [13, 20, 60, 255], WHITE) } else { ([92, 112, 176, 255], WHITE, BLACK) };
                    a.shapes.push(pill("cap_low", [x, y + 17.0, w, 40.0], 7.0, low));
                    a.shapes.push(pill("cap", [x, y + 12.0, w, 40.0], 7.0, cap));
                    a.text("shortcut_key_centre", key, [x, y + 12.0, w, 40.0], 23.0, ink);
                    x += w;
                }
            }
        }
        a.text("shortcut_action", &row.what, [690.0, y, right_of(line) - 700.0, 66.0], 27.0, if on { BLACK } else { CYAN });
    }
    if state.rows.len() > ROWS {
        let (y, h) = (TOP + STEP * 2.0, STEP * (ROWS as f32 - 2.0));
        let part = |n: usize| h * n as f32 / state.rows.len() as f32;
        a.shapes.push(slab("scroll", [58.0, y, 8.0, h], 0.0, [50, 66, 128, 255]));
        a.shapes.push(slab("scroll_part", [58.0, y + part(state.first), 8.0, part(ROWS)], 0.0, WHITE));
    }
    let row = state.rows.get(state.chosen);
    if state.listening {
        a.guide("Which keys should it be?", &[("Esc", "Leave it")]);
    } else if row.is_none_or(|r| r.id.is_empty()) {
        a.guide("This one always stays.", &[("Esc", "Back")]);
    } else if row.is_some_and(|r| r.changed) {
        a.guide("Which keys do what?", &[("Enter", "Change"), ("Del", "As before"), ("Esc", "Back")]);
    } else {
        a.guide("Which keys do what?", &[("Enter", "Change"), ("Esc", "Back")]);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> KeysState {
        let mut s = KeysState::default();
        s.set_rows((0..27).map(|i| KeyRow { id: ["one", "two"][i % 2], keys: "Super+Shift+V".into(), what: format!("Thing {i}"), changed: i == 1 }).collect());
        s
    }

    #[test]
    fn every_key_is_a_cap_left_of_what_it_does() {
        let mut s = state();
        for _ in 0..3 {
            let sc = shortcuts_scene(&s);
            let caps: Vec<_> = sc.texts.iter().filter(|t| t.role == "shortcut_key_centre").collect();
            let shown = &s.rows()[s.first..s.first + ROWS];
            assert_eq!(caps.len(), shown.iter().map(|r| r.keys.split(" / ").flat_map(|k| k.split(", ")).flat_map(|k| k.split('+')).count()).sum::<usize>());
            assert!(caps.iter().all(|t| t.x >= 60.0 && t.x + t.max_width < 690.0));
            assert!(shown.iter().all(|r| sc.texts.iter().any(|t| t.role == "shortcut_action" && t.text == r.what)));
            assert!(sc.under.iter().any(|p| matches!(p, Piece::Shape(s) if s.name == "title:SHORTCUTS")));
            s.apply(KeysEvent::PageDown);
        }
    }

    #[test]
    fn the_list_follows_the_keys_but_never_the_pointer() {
        let mut s = state();
        assert_eq!(s.apply(KeysEvent::Up), KeysOutcome::Moved);
        assert_eq!((s.chosen, s.first), (34, 21), "round to the end");
        let y = |line: f32| TOP + STEP * (line + 0.5);
        assert_eq!(key_row_at(&s, [300.0, y(0.0)]), Some(21));
        assert_eq!(s.apply(KeysEvent::Point(21)), KeysOutcome::Moved);
        assert_eq!((s.chosen, s.first), (21, 21));
        s.apply(KeysEvent::Up);
        assert_eq!((s.chosen, s.first), (20, 20));
        assert_eq!((key_row_at(&s, [40.0, y(0.0)]), key_row_at(&s, [300.0, 60.0]), key_row_at(&s, [300.0, y(14.0)])), (None, None, None));
    }

    #[test]
    fn it_waits_for_new_keys_only_where_they_can_change() {
        let mut s = state();
        assert_eq!((s.apply(KeysEvent::Confirm), s.waiting()), (KeysOutcome::Listening, Some("one")));
        assert!(shortcuts_scene(&s).texts.iter().any(|t| t.role == "shortcut_wait"));
        assert_eq!((s.apply(KeysEvent::Cancel), s.waiting()), (KeysOutcome::Stopped, None), "the first Escape only stops waiting");
        s.apply(KeysEvent::Confirm);
        assert_eq!((s.apply(KeysEvent::Point(3)), s.chosen, s.listening), (KeysOutcome::Stopped, 3, false));
        assert_eq!(s.apply(KeysEvent::Reset), KeysOutcome::Reset("two"));
        s.apply(KeysEvent::Last);
        assert_eq!((s.apply(KeysEvent::Confirm), s.apply(KeysEvent::Reset)), (KeysOutcome::Fixed, KeysOutcome::Fixed));
        assert_eq!(s.apply(KeysEvent::Cancel), KeysOutcome::Back);
    }

    #[test]
    fn the_fixed_keys_are_ones_the_session_binds() {
        let kdl = include_str!("../../../session/p3r-niri.kdl");
        let mut seen = 0;
        for key in FIXED_KEYS.iter().flat_map(|(k, _)| k.split(" / ")).filter(|k| k.contains('+') || *k == "Print") {
            let key = key.replace("Super", "Mod");
            let same = |k: &str| { let mut p: Vec<_> = k.split('+').collect(); p.sort(); p.join("+") };
            assert!(kdl.lines().any(|l| l.split_whitespace().next().map(same) == Some(same(&key))), "{key}");
            seen += 1;
        }
        assert_eq!(seen, 8);
    }
}
