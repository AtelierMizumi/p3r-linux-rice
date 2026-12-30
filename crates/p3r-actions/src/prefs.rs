//! What the Config page keeps itself: touchpad, mouse and keys, and what happens while nobody is there. The values stand
//! in `settings.json`; niri reads its share from `input.kdl` beside it, which is written from them and never read back.
use serde_json::{json, Value};
use std::path::Path;

/// As `session/p3r-niri.kdl` sets them, so that the page tells the truth before anything was changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefs {
    /// Percent of the way to the fastest (100) or the slowest (-100).
    pub pad_speed: i32,
    pub tap: bool,
    pub natural_scroll: bool,
    /// The touchpad rests while keys are being pressed.
    pub rest_while_typing: bool,
    pub mouse_speed: i32,
    /// Repeats a second of a held key, and milliseconds until the first.
    pub repeat_rate: i32,
    pub repeat_delay: i32,
    /// Minutes without a key or the mouse; 0 is never.
    pub screens_off: i32,
    pub lock: i32,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { pad_speed: 0, tap: true, natural_scroll: true, rest_while_typing: true, mouse_speed: 0, repeat_rate: 30, repeat_delay: 350, screens_off: 0, lock: 0 }
    }
}

/// The minutes that can be chosen.
pub const MINUTES: [i32; 8] = [0, 1, 2, 5, 10, 15, 30, 60];

impl Prefs {
    /// Anything missing or odd in the file is as at first.
    fn from_json(v: &Value) -> Self {
        let d = Self::default();
        let int = |k: &str, or: i32, low: i64, high: i64| v[k].as_i64().map_or(or, |n| n.clamp(low, high) as i32);
        let on = |k: &str, or: bool| v[k].as_bool().unwrap_or(or);
        Self {
            pad_speed: int("pad_speed", d.pad_speed, -100, 100),
            tap: on("tap", d.tap),
            natural_scroll: on("natural_scroll", d.natural_scroll),
            rest_while_typing: on("rest_while_typing", d.rest_while_typing),
            mouse_speed: int("mouse_speed", d.mouse_speed, -100, 100),
            repeat_rate: int("repeat_rate", d.repeat_rate, 5, 80),
            repeat_delay: int("repeat_delay", d.repeat_delay, 100, 1000),
            screens_off: int("screens_off", d.screens_off, 0, 600),
            lock: int("lock", d.lock, 0, 600),
        }
    }

    fn to_json(self) -> Value {
        json!({
            "pad_speed": self.pad_speed, "tap": self.tap, "natural_scroll": self.natural_scroll, "rest_while_typing": self.rest_while_typing,
            "mouse_speed": self.mouse_speed, "repeat_rate": self.repeat_rate, "repeat_delay": self.repeat_delay,
            "screens_off": self.screens_off, "lock": self.lock,
        })
    }

    /// niri takes a `touchpad` or `mouse` block of an included file in place of the whole earlier one, so each is
    /// complete and a switch that is off is left out: niri has no word for "off".
    pub fn to_kdl(self) -> String {
        let flag = |on: bool, name: &str| if on { format!("        {name}\n") } else { String::new() };
        let speed = |pct: i32| format!("        accel-speed {:.2}\n", pct as f32 / 100.0);
        format!(
            "// Written by the Config page of the menu; changes made here are lost. Your own go into niri.kdl.\ninput {{\n    keyboard {{\n        repeat-delay {}\n        repeat-rate {}\n    }}\n    touchpad {{\n{}{}{}{}    }}\n    mouse {{\n{}    }}\n}}\n",
            self.repeat_delay, self.repeat_rate, flag(self.tap, "tap"), flag(self.rest_while_typing, "dwt"), flag(self.natural_scroll, "natural-scroll"), speed(self.pad_speed), speed(self.mouse_speed)
        )
    }
}

pub fn load_prefs(settings: &Path) -> Prefs {
    let all = std::fs::read(settings).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    all.map(|v| Prefs::from_json(&v["desk"])).unwrap_or_default()
}

/// niri notices the new file by itself.
pub fn save_prefs(settings: &Path, prefs: Prefs) -> Result<(), String> {
    let old = load_prefs(settings);
    crate::settings::save_key(settings, "desk", prefs.to_json())?;
    let of_niri = Prefs { screens_off: old.screens_off, lock: old.lock, ..prefs };
    let path = settings.with_file_name("input.kdl");
    if of_niri == old && path.exists() {
        return Ok(());
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, prefs.to_kdl()).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_kept_beside_the_other_settings_and_written_for_niri() {
        let dir = std::env::temp_dir().join(format!("p3r-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"menu_sound": 35, "desk": {"tap": "yes", "repeat_rate": 9000}}"#).unwrap();
        assert_eq!(load_prefs(&path), Prefs { repeat_rate: 80, ..Prefs::default() });
        let p = Prefs { tap: false, pad_speed: 40, mouse_speed: -20, lock: 5, ..Prefs::default() };
        save_prefs(&path, p).unwrap();
        assert_eq!(load_prefs(&path), p);
        assert_eq!(crate::settings::load_menu_sound(&path), 35);
        let kdl = std::fs::read_to_string(dir.join("input.kdl")).unwrap();
        assert!(!kdl.contains(" tap") && kdl.contains("natural-scroll\n") && kdl.contains("accel-speed 0.40\n") && kdl.contains("accel-speed -0.20\n"), "{kdl}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_a_file_they_are_what_the_session_sets() {
        let kdl = include_str!("../../../session/p3r-niri.kdl");
        let d = Prefs::default();
        assert!(kdl.contains(&format!("repeat-delay {}\n", d.repeat_delay)) && kdl.contains(&format!("repeat-rate {}\n", d.repeat_rate)));
        for on in ["\n        tap\n", "\n        dwt\n", "\n        natural-scroll\n"] {
            assert!(kdl.contains(on), "{on}");
        }
        // The owner's own file is read last and so has the last word.
        let at = |f: &str| kdl.find(&format!("include optional=true \"~/.config/p3r-desktop/{f}\"")).unwrap();
        assert!(at("input.kdl") < at("niri.kdl"));
    }
}
