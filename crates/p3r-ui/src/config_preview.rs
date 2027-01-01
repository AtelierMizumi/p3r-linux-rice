//! What can be tried or judged by eye on a page of Config, under its lines: the game's classroom in the warm light
//! (`T_UI_Camp_Config_Brightness`), what is playing, a field for a held key and the letters of a layout.
use crate::art::*;
use crate::config::{layout, ConfigState, CARD, FAINT, LABEL};
use p3r_actions::desk::{Desk, Group, Id};
use p3r_actions::prefs::LAYOUTS;

pub const BARS: usize = 24;
const TYPED: usize = 40;

/// What the pages show of this moment. Nothing of it is kept.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    /// How loud each band is, low notes first, 0 to 1.
    pub heard: [f32; BARS],
    /// The screens are being warmed right now, this picture with them: to so many kelvin.
    pub warmed: Option<i32>,
    typed: String,
}

impl Live {
    /// Another page: what was tried is forgotten.
    pub(crate) fn clear(&mut self) {
        self.typed.clear();
    }

    pub fn type_in(&mut self, text: &str) {
        self.typed.push_str(text);
        let over = self.typed.chars().count().saturating_sub(TYPED);
        self.typed = self.typed.chars().skip(over).collect();
    }
}

/// The white of a light of `kelvin`, in the numbers that wlsunset 0.4 gives the screen.
pub fn warm_white(kelvin: i32) -> [f32; 3] {
    let t = f64::from(kelvin);
    let daylight = |t: f64| {
        let t = t.max(2500.0);
        let x = 0.244063 + 0.09911e3 / t + 2.9678e6 / t.powi(2) - 4.6070e9 / t.powi(3);
        (x, -3.0 * x * x + 2.870 * x - 0.275)
    };
    let black_body = |t: f64| {
        let x = -0.2661239e9 / t.powi(3) - 0.2343589e6 / t.powi(2) + 0.8776956e3 / t + 0.179910;
        (x, -0.9549476 * x.powi(3) - 1.37418593 * x * x + 2.09137015 * x - 0.16748867)
    };
    let (mut x, mut y) = daylight(t);
    if t < 4000.0 {
        let f = (((4000.0 - t) / 1500.0 * std::f64::consts::PI).cos() + 1.0) / 2.0;
        let (bx, by) = black_body(t);
        (x, y) = (x * f + bx * (1.0 - f), y * f + by * (1.0 - f));
    }
    let z = 1.0 - x - y;
    let gamma = |v: f64| if v.clamp(0.0, 1.0) <= 0.0031308 { 12.92 * v.clamp(0.0, 1.0) } else { (1.055 * v.clamp(0.0, 1.0)).powf(1.0 / 2.2) - 0.055 };
    let c = [3.2404542 * x - 1.5371385 * y - 0.4985314 * z, -0.9692660 * x + 1.8760108 * y + 0.0415560 * z, 0.0556434 * x - 0.2040259 * y + 1.0572252 * z].map(gamma);
    let top = c.iter().copied().fold(0.0, f64::max);
    c.map(|v| (v / top) as f32)
}

/// The night light's picture is this tall, and as wide as it may be beside an open list of hours.
pub(crate) const PICTURE: [f32; 2] = [536.0, 260.0];
/// A picture drawn against the warm screen is at least this bright: its strongest colour is taken back no further.
const DIMMEST: f32 = 0.55;

/// What the picture's halves are multiplied by, so that day and the light of `kelvin` are seen on a screen that is itself
/// warmed to `warmed`. On a very warm screen some of its tint stays in both.
fn halves(kelvin: i32, warmed: Option<i32>) -> [[f32; 3]; 2] {
    let day = warmed.map_or([1.0; 3], |k| {
        let w = warm_white(k);
        let least = w.iter().copied().fold(1.0, f32::min).max(0.001);
        let p = if least < DIMMEST { DIMMEST.ln() / least.ln() } else { 1.0 };
        w.map(|c| (least / c.max(0.001)).powf(p))
    });
    let eve = warm_white(kelvin);
    [day, std::array::from_fn(|i| day[i] * eve[i])]
}

/// The space under the lines, from `y` down.
pub(crate) fn preview(a: &mut Art, state: &ConfigState, group: Group, y: f32) {
    let (desk, live) = (state.desk(), &state.live);
    let (x, w) = (layout::BOX_X, layout::BOX_W);
    let title = |a: &mut Art, t: &str| a.text("config_head", t, [x + 4.0, y, 400.0, layout::HEAD_H - 6.0], 25.0, LABEL);
    let y = y + layout::HEAD_H;
    match group {
        Group::Sound => {
            title(a, "Now playing");
            a.shapes.push(slab("card", [x, y, w, 132.0], 0.0, CARD));
            let step = (w - 56.0) / BARS as f32;
            for (i, v) in live.heard.iter().enumerate() {
                let tall = (92.0 * v.clamp(0.0, 1.0)).max(3.0);
                a.shapes.push(slab("band", [x + 28.0 + step * i as f32, y + 112.0 - tall, step - 8.0, tall], 0.0, if *v < 0.02 { FAINT } else { CYAN }));
            }
        }
        // Always there, also while the light is off or shines already: it is what the temperature is chosen by.
        Group::Screens => {
            title(a, "Preview");
            let [pw, h] = PICTURE;
            let [day, light] = halves(desk.get(Id::Warmth), live.warmed);
            a.picture = Some(PictureAt { rect: [x, y, pw, h], lean: 0.0, light, day });
            let now = match (desk.get(Id::NightOn) != 0, live.warmed) {
                (false, _) => "Off".to_string(),
                (true, Some(_)) => "On".into(),
                (true, None) if desk.get(Id::WarmFrom) == desk.get(Id::WarmUntil) => "Turning on".into(),
                (true, None) => format!("Off until {}", desk.shown(Id::WarmFrom)),
            };
            let lines = [("Left", "Without night light".to_string()), ("Right", desk.shown(Id::Warmth)), ("Right now", now)];
            for (i, (head, words)) in lines.into_iter().enumerate() {
                let top = y + 88.0 * i as f32;
                a.text("config_head", head, [x + pw + 28.0, top, 300.0, 30.0], 22.0, LABEL);
                a.text("preview_words", words, [x + pw + 28.0, top + 30.0, layout::RIGHT - x - pw - 28.0, 38.0], 26.0, WHITE);
            }
        }
        Group::Desktop => {
            title(a, "Since your last key");
            // As `AnimationPolicy` in the daemon keeps it.
            match desk.get(Id::Motion) {
                0 => strip(a, y, &[("Still, only changes are drawn", FAINT)], &["Now".into()]),
                1 => strip(a, y, &[("Smooth", CYAN), ("30 a second", BLUE), ("Still", FAINT)], &["Now".into(), "1.5 s".into(), "3 s".into()]),
                _ => strip(a, y, &[("Always smooth", CYAN)], &["Now".into()]),
            }
        }
        Group::Away => {
            title(a, "While you are away");
            let (off, lock) = (desk.get(Id::ScreensOff), desk.get(Id::Lock));
            let mut at: Vec<i32> = [off, lock].into_iter().filter(|m| *m > 0).collect();
            at.sort_unstable();
            at.dedup();
            let (mut parts, mut marks) = (vec![("On", CYAN)], vec!["Now".to_string()]);
            for m in at {
                parts.push(match (off > 0 && off <= m, lock > 0 && lock <= m) {
                    (true, true) => ("Off and locked", FAINT),
                    (true, false) => ("Screen off", FAINT),
                    _ => ("Locked", BLUE),
                });
                marks.push(desk.shown_as(Id::Lock, m));
            }
            strip(a, y, &parts, &marks);
        }
        Group::Keyboard => {
            title(a, "Try it");
            a.shapes.push(slab("field_edge", [x, y, w, 64.0], 0.0, FAINT));
            a.shapes.push(slab("field", [x + 2.0, y + 2.0, w - 4.0, 60.0], 0.0, [8, 13, 46, 255]));
            let (words, c) = if live.typed.is_empty() { (if state.in_detail() { "Hold a letter key" } else { "Click here, then hold a letter key" }, LABEL) } else { (live.typed.as_str(), WHITE) };
            a.text("preview_typed", words, [layout::TEXT_X, y, w - 56.0, 64.0], 29.0, c);
            letters(a, desk, y + 88.0);
        }
        _ => {}
    }
}

const BLUE: Rgba = [0, 100, 214, 255];

/// What happens one after the other, in leaning pieces of the same length, and when each begins.
fn strip(a: &mut Art, y: f32, parts: &[(&str, Rgba)], marks: &[String]) {
    let (x, w) = (layout::BOX_X, layout::BOX_W);
    a.shapes.push(slab("card", [x, y, w, 158.0], 0.0, CARD));
    let (left, step) = (x + 40.0, (w - 68.0) / parts.len() as f32);
    for (i, ((words, c), mark)) in parts.iter().zip(marks).enumerate() {
        let at = left + step * i as f32;
        a.shapes.push(slab("strip", [at, y + 28.0, step - 6.0, 62.0], -12.0, *c));
        a.text("strip_centre", *words, [at, y + 28.0, step - 18.0, 62.0], 27.0, if *c == CYAN { BLACK } else { WHITE });
        a.shapes.push(slab("strip_tick", [at - 13.0, y + 94.0, 3.0, 14.0], 0.0, LABEL));
        a.text("strip_mark", mark, [at - 12.0, y + 108.0, step - 18.0, 32.0], 23.0, LABEL);
    }
}

/// What the keys write without Shift, row by row, as `xkbcli` tells it; in the order of `LAYOUTS`.
const LETTERS: [[&str; 4]; LAYOUTS.len()] = [
    ["1234567890-=", "qwertyuiop[]", "asdfghjkl;'", "zxcvbnm,./"],
    ["1234567890-=", "qwertyuiop[]", "asdfghjkl;\u{b4}", "zxcvbnm,./"],
    ["1234567890-=", "qwertyuiop[]", "asdfghjkl;'", "zxcvbnm,./"],
    ["\u{103}\u{e2}\u{ea}\u{f4}`?~\u{b4}.\u{111}-\u{20ab}", "qwertyuiop\u{1b0}\u{1a1}", "asdfghjkl;'", "zxcvbnm,./"],
    ["1234567890-^", "qwertyuiop@[", "asdfghjkl;:", "zxcvbnm,./"],
    ["1234567890-=", "qwertyuiop[]", "asdfghjkl;'", "zxcvbnm,./"],
    ["1234567890\u{df}\u{b4}", "qwertzuiop\u{fc}+", "asdfghjkl\u{f6}\u{e4}", "yxcvbnm,.-"],
    ["&\u{e9}\"'(-\u{e8}_\u{e7}\u{e0})=", "azertyuiop^$", "qsdfghjklm\u{f9}", "wxcvbn,;:!"],
    ["1234567890'\u{a1}", "qwertyuiop`+", "asdfghjkl\u{f1}\u{b4}", "zxcvbnm,.-"],
];

fn letters(a: &mut Art, desk: &Desk, y: f32) {
    let Some(rows) = usize::try_from(desk.get(Id::Layout)).ok().and_then(|i| LETTERS.get(i)) else { return };
    let (key, step) = (54.0, 60.0);
    // As far to the right as each row stands on a keyboard.
    let left = layout::BOX_X + (layout::BOX_W - step * 13.6) / 2.0;
    for (r, row) in rows.iter().enumerate() {
        for (k, c) in row.chars().enumerate() {
            let [x, y] = [left + step * ([0.0, 0.5, 0.75, 1.25][r] + k as f32), y + step * r as f32];
            // A sharp s has no capital of its own on the key.
            let t = if c.is_alphabetic() && c != '\u{df}' { c.to_uppercase().to_string() } else { c.to_string() };
            a.shapes.push(pill("key", [x, y, key, key], 5.0, CARD));
            a.text("preview_key_centre", t, [x, y, key, key], 26.0, WHITE);
        }
    }
}
