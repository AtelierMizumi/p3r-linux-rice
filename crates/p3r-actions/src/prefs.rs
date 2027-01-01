//! What the Config page keeps itself: touchpad, mouse and keys, and what happens while nobody is there. The values stand
//! in `settings.json`; niri reads its share from `input.kdl` beside it, which is written from them and never read back.
use serde_json::{json, Value};
use std::path::Path;

/// As `session/p3r-niri.kdl` sets them, so that the page tells the truth before anything was changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefs {
    /// Percent of the way to the fastest (100) or the slowest (-100).
    pub pad_speed: i32,
    pub tap: bool,
    pub natural_scroll: bool,
    /// The touchpad rests while keys are being pressed.
    pub rest_while_typing: bool,
    /// Percent of the usual way that two fingers move the page.
    pub scroll_speed: i32,
    /// Scroll along the right edge instead of with two fingers.
    pub edge_scroll: bool,
    pub mouse_speed: i32,
    pub left_handed: bool,
    /// Read by niri when it starts.
    pub num_lock: bool,
    /// One of [`LAYOUTS`], or a name of the owner's.
    pub layout: String,
    /// Repeats a second of a held key, and milliseconds until the first.
    pub repeat_rate: i32,
    pub repeat_delay: i32,
    /// Minutes without a key or the mouse; 0 is never.
    pub screens_off: i32,
    pub lock: i32,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { pad_speed: 0, tap: true, natural_scroll: true, rest_while_typing: true, scroll_speed: 100, edge_scroll: false, mouse_speed: 0, left_handed: false, num_lock: false, layout: LAYOUTS[0].0.into(), repeat_rate: 30, repeat_delay: 350, screens_off: 0, lock: 0 }
    }
}

/// Layouts to choose from, `us-intl` being the variant `intl` of `us`, and what they are called.
pub const LAYOUTS: [(&str, &str); 9] = [
    ("us", "English (US)"),
    ("us-intl", "English (intl.)"),
    ("gb", "English (UK)"),
    ("vn", "Vietnamese"),
    ("jp", "Japanese"),
    ("kr", "Korean"),
    ("de", "German"),
    ("fr", "French"),
    ("es", "Spanish"),
];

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
            scroll_speed: int("scroll_speed", d.scroll_speed, 25, 300),
            edge_scroll: on("edge_scroll", d.edge_scroll),
            mouse_speed: int("mouse_speed", d.mouse_speed, -100, 100),
            left_handed: on("left_handed", d.left_handed),
            num_lock: on("num_lock", d.num_lock),
            // It goes into a file of niri between quotes.
            layout: v["layout"].as_str().filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))).map_or(d.layout, str::to_string),
            repeat_rate: int("repeat_rate", d.repeat_rate, 5, 80),
            repeat_delay: int("repeat_delay", d.repeat_delay, 100, 1000),
            screens_off: int("screens_off", d.screens_off, 0, 600),
            lock: int("lock", d.lock, 0, 600),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "pad_speed": self.pad_speed, "tap": self.tap, "natural_scroll": self.natural_scroll, "rest_while_typing": self.rest_while_typing,
            "scroll_speed": self.scroll_speed, "edge_scroll": self.edge_scroll, "left_handed": self.left_handed, "num_lock": self.num_lock, "layout": self.layout,
            "mouse_speed": self.mouse_speed, "repeat_rate": self.repeat_rate, "repeat_delay": self.repeat_delay,
            "screens_off": self.screens_off, "lock": self.lock,
        })
    }

    /// niri takes a `touchpad` or `mouse` block of an included file in place of the whole earlier one, so each is
    /// complete and a switch that is off is left out: niri has no word for "off".
    pub fn to_kdl(&self) -> String {
        let flag = |on: bool, name: &str| if on { format!("        {name}\n") } else { String::new() };
        let speed = |pct: i32| format!("        accel-speed {:.2}\n", pct as f32 / 100.0);
        let scroll = if self.scroll_speed == 100 { String::new() } else { format!("        scroll-factor {:.2}\n", self.scroll_speed as f32 / 100.0) };
        // The session's own layout needs no word; any other takes the place of its whole `xkb` block.
        let xkb = match self.layout.split_once('-') {
            _ if self.layout == LAYOUTS[0].0 => String::new(),
            Some((l, v)) => format!("        xkb {{\n            layout \"{l}\"\n            variant \"{v}\"\n        }}\n"),
            None => format!("        xkb {{\n            layout \"{}\"\n        }}\n", self.layout),
        };
        format!(
            "// Written by the Config page of the menu; changes made here are lost. Your own go into niri.kdl.\ninput {{\n    keyboard {{\n        repeat-delay {}\n        repeat-rate {}\n{}{}    }}\n    touchpad {{\n{}{}{}{}{}{}    }}\n    mouse {{\n{}{}    }}\n}}\n",
            self.repeat_delay, self.repeat_rate, flag(self.num_lock, "numlock"), xkb,
            flag(self.tap, "tap"), flag(self.rest_while_typing, "dwt"), flag(self.natural_scroll, "natural-scroll"), flag(self.edge_scroll, "scroll-method \"edge\""), scroll, speed(self.pad_speed),
            flag(self.left_handed, "left-handed"), speed(self.mouse_speed)
        )
    }
}

pub fn load_prefs(settings: &Path) -> Prefs {
    let all = std::fs::read(settings).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    all.map(|v| Prefs::from_json(&v["desk"])).unwrap_or_default()
}

pub fn save_prefs(settings: &Path, prefs: &Prefs) -> Result<(), String> {
    crate::settings::save_key(settings, "desk", prefs.to_json())
}

/// Gives niri its share of what is kept. niri notices the new file by itself; one it would refuse never takes the
/// place of the old. Takes some milliseconds: not for the thread that draws.
pub fn tell_niri(settings: &Path, runner: &dyn crate::runner::CmdRunner) -> Result<(), String> {
    let (path, body) = (settings.with_file_name("input.kdl"), load_prefs(settings).to_kdl());
    if std::fs::read_to_string(&path).is_ok_and(|old| old == body) {
        return Ok(());
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let done = std::fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display())).and_then(|()| {
        runner.run("niri", &["validate", "-c", &tmp.to_string_lossy()]).map_err(|e| format!("niri does not take this: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{ActionError, CmdOutput, CmdRunner};

    /// A niri that takes every file or none.
    struct Niri(bool);

    impl CmdRunner for Niri {
        fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
            assert_eq!((program, args[0]), ("niri", "validate"));
            if self.0 { Ok(CmdOutput { status: Some(0), stdout: String::new(), stderr: String::new() }) } else { Err(ActionError::Unavailable("no".into())) }
        }
    }

    #[test]
    fn a_file_that_niri_refuses_does_not_take_the_place_of_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let (path, kdl) = (dir.path().join("settings.json"), dir.path().join("input.kdl"));
        std::fs::write(&kdl, "// mine").unwrap();
        save_prefs(&path, &Prefs { tap: false, ..Prefs::default() }).unwrap();
        assert!(tell_niri(&path, &Niri(false)).is_err());
        assert_eq!(std::fs::read_to_string(&kdl).unwrap(), "// mine");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2, "nothing is left behind");
        tell_niri(&path, &Niri(true)).unwrap();
        assert!(std::fs::read_to_string(&kdl).unwrap().contains("natural-scroll"));
    }

    #[test]
    fn niri_itself_takes_every_end_of_every_range() {
        if std::process::Command::new("niri").arg("--version").output().is_err() {
            return;
        }
        let d = Prefs::default();
        let mut all = vec![
            d.clone(),
            Prefs { pad_speed: -100, mouse_speed: -100, scroll_speed: 25, repeat_rate: 5, repeat_delay: 100, tap: false, natural_scroll: false, rest_while_typing: false, ..d.clone() },
            Prefs { pad_speed: 100, mouse_speed: 100, scroll_speed: 300, repeat_rate: 80, repeat_delay: 1000, edge_scroll: true, left_handed: true, num_lock: true, ..d.clone() },
        ];
        all.extend(LAYOUTS.iter().map(|l| Prefs { layout: l.0.into(), ..d.clone() }));
        let dir = tempfile::tempdir().unwrap();
        for p in all {
            let f = dir.path().join("input.kdl");
            std::fs::write(&f, p.to_kdl()).unwrap();
            let out = std::process::Command::new("niri").args(["validate", "-c"]).arg(&f).output().unwrap();
            assert!(out.status.success(), "{}\n{}", p.to_kdl(), String::from_utf8_lossy(&out.stderr));
        }
    }

    #[test]
    fn they_are_kept_beside_the_other_settings_and_written_for_niri() {
        let dir = std::env::temp_dir().join(format!("p3r-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"menu_sound": 35, "desk": {"tap": "yes", "repeat_rate": 9000}}"#).unwrap();
        assert_eq!(load_prefs(&path), Prefs { repeat_rate: 80, ..Prefs::default() });
        let p = Prefs { tap: false, pad_speed: 40, mouse_speed: -20, lock: 5, ..Prefs::default() };
        save_prefs(&path, &p).unwrap();
        tell_niri(&path, &Niri(true)).unwrap();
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
