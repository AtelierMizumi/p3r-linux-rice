//! The table of everything that the Config page changes: what a line is called, what it says, which values it takes, what
//! it is without anybody's choice, and where the choice is kept.
use crate::displays::{clock, Displays, Night, Screen, KELVIN, KELVIN_DEFAULT};
use crate::prefs::{load_prefs, save_prefs, Prefs, LAYOUTS, MINUTES};
use crate::runner::CmdRunner;
use crate::settings::{drop_key, load_menu_backdrop, load_menu_sound, load_motion_mode, save_key, save_menu_sound, save_motion_mode, MenuBackdrop, MotionMode, MENU_SOUND_DEFAULT};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Desktop,
    Sound,
    Screens,
    Pointer,
    Keyboard,
    Away,
}

impl Group {
    pub const ALL: [Group; 6] = [Group::Desktop, Group::Sound, Group::Screens, Group::Pointer, Group::Keyboard, Group::Away];

    pub fn label(self) -> &'static str {
        match self {
            Group::Desktop => "Menu",
            Group::Sound => "Sound",
            Group::Screens => "Displays",
            Group::Pointer => "Mouse & touchpad",
            Group::Keyboard => "Keyboard",
            Group::Away => "Power",
        }
    }

    pub fn has(self, id: Id) -> bool {
        Desk::default().entries(self).iter().any(|e| e.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Id {
    Motion,
    Backdrop,
    MenuSound,
    MessageSound,
    VolumeStep,
    NightOn,
    Warmth,
    WarmFrom,
    WarmUntil,
    /// Of the screen with this place in the list of those that can.
    Vrr(u8),
    BrightStep,
    PadSpeed,
    ScrollSpeed,
    EdgeScroll,
    Tap,
    NaturalScroll,
    RestWhileTyping,
    MouseSpeed,
    LeftHanded,
    RepeatRate,
    RepeatDelay,
    NumLock,
    Layout,
    ScreensOff,
    Lock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Switch,
    Range { min: i32, max: i32, step: i32 },
    /// Goes round at its ends.
    Choice(&'static [i32]),
    /// Minutes after midnight; goes round.
    Time { step: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: Id,
    pub label: String,
    pub info: String,
    pub kind: Kind,
    pub default: i32,
}

const THREE: [i32; 3] = [0, 1, 2];
const TWO: [i32; 2] = [0, 1];
const STEPS: [i32; 4] = [1, 2, 5, 10];
const LAYOUT_AT: [i32; LAYOUTS.len()] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
const MOTIONS: [MotionMode; 3] = [MotionMode::Reduced, MotionMode::Balanced, MotionMode::Full];

pub const STEP_DEFAULT: i32 = 5;
const DAY: i32 = crate::displays::DAY as i32;

impl Entry {
    /// `by` steps from `now`; numbers stop at their ends.
    pub fn step(&self, now: i32, by: i32) -> i32 {
        match self.kind {
            Kind::Switch => i32::from(now == 0),
            Kind::Range { min, max, step } => (now + by * step).clamp(min, max),
            Kind::Time { step } => (now + by * step).rem_euclid(DAY),
            Kind::Choice(list) => {
                // A value of the owner's own that is not on the list: the arrows go to the first or the last.
                let at = match list.iter().position(|v| *v == now) {
                    Some(i) => i as i32,
                    None if list.iter().any(|v| *v < now) && now >= 0 => list.iter().rposition(|v| *v < now).unwrap_or(0) as i32 + i32::from(by < 0),
                    None => i32::from(by < 0) - 1,
                };
                list[(at + by).rem_euclid(list.len() as i32) as usize]
            }
        }
    }

    /// Everything the line can be set to, in order; nothing for numbers on a track.
    pub fn values(&self) -> Vec<i32> {
        match self.kind {
            Kind::Switch => vec![0, 1],
            Kind::Range { .. } => Vec::new(),
            Kind::Choice(list) => list.to_vec(),
            Kind::Time { step } => (0..DAY / step).map(|i| i * step).collect(),
        }
    }

    /// The value `at` of the way (0 to 1) along the track.
    pub fn along(&self, at: f32) -> Option<i32> {
        let Kind::Range { min, max, step } = self.kind else { return None };
        Some((min + ((max - min) as f32 * at.clamp(0.0, 1.0) / step as f32).round() as i32 * step).clamp(min, max))
    }

    pub fn level(&self, v: i32) -> Option<f32> {
        let Kind::Range { min, max, .. } = self.kind else { return None };
        Some((v - min) as f32 / (max - min) as f32)
    }
}

/// The values themselves.
#[derive(Debug, Clone, PartialEq)]
pub struct Desk {
    motion: MotionMode,
    backdrop: MenuBackdrop,
    menu_sound: u8,
    /// `None`: as loud as the menu.
    message_sound: Option<u8>,
    volume_step: i32,
    bright_step: i32,
    prefs: Prefs,
    night: Night,
    /// Screens whose rate can follow the picture.
    vrr: Vec<Screen>,
    /// What the owner's own `niri.kdl` sets under `input`: it is read last, so a line about the same would do nothing.
    theirs: Vec<String>,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            motion: MotionMode::default(),
            backdrop: MenuBackdrop::default(),
            menu_sound: MENU_SOUND_DEFAULT,
            message_sound: None,
            volume_step: STEP_DEFAULT,
            bright_step: STEP_DEFAULT,
            prefs: Prefs::default(),
            night: Night::default(),
            vrr: Vec::new(),
            theirs: Vec::new(),
        }
    }
}

/// How far one press of a volume or brightness key goes, in percent.
pub fn load_step(settings: &Path, key: &str) -> i32 {
    let v = std::fs::read(settings).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    v.and_then(|v| v[key].as_i64()).and_then(|n| i32::try_from(n).ok()).filter(|n| STEPS.contains(n)).unwrap_or(STEP_DEFAULT)
}

fn displays<'a>(settings: &Path, runner: &'a dyn CmdRunner) -> Displays<'a> {
    Displays::new(settings.with_file_name("displays.json"), runner)
}

impl Desk {
    /// `screens`: those connected now.
    pub fn load(settings: &Path, screens: &[Screen], runner: &dyn CmdRunner) -> Self {
        let message = std::fs::read(settings).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["message_sound"].as_u64());
        Self {
            motion: load_motion_mode(settings),
            backdrop: load_menu_backdrop(settings),
            menu_sound: load_menu_sound(settings),
            message_sound: message.map(|p| p.min(100) as u8),
            volume_step: load_step(settings, "volume_step"),
            bright_step: load_step(settings, "bright_step"),
            prefs: load_prefs(settings),
            night: displays(settings, runner).night(),
            vrr: screens.iter().filter(|s| s.vrr.is_some()).cloned().collect(),
            theirs: std::fs::read_to_string(settings.with_file_name("niri.kdl")).map(|t| nodes(&t)).unwrap_or_default(),
        }
    }

    pub fn motion(&self) -> MotionMode {
        self.motion
    }

    pub fn night(&self) -> Night {
        self.night
    }

    pub fn prefs(&self) -> &Prefs {
        &self.prefs
    }

    pub fn entries(&self, g: Group) -> Vec<Entry> {
        let e = |id, label: &str, info: &str, kind, default| Entry { id, label: label.into(), info: info.into(), kind, default };
        let range = |min, max, step| Kind::Range { min, max, step };
        let d = Prefs::default();
        match g {
            Group::Desktop => vec![
                e(Id::Motion, "Animation", "Full never pauses and uses more power", Kind::Choice(&THREE), 1),
                e(Id::Backdrop, "Background", "What you see behind the menu", Kind::Choice(&TWO), 0),
            ],
            Group::Sound => vec![
                e(Id::MenuSound, "Menu sounds", "", range(0, 100, 5), i32::from(MENU_SOUND_DEFAULT)),
                e(Id::MessageSound, "Message sound", "Same as the menu sounds until you change it", range(0, 100, 5), i32::from(self.menu_sound)),
                e(Id::VolumeStep, "Volume key step", "How much one key press changes", Kind::Choice(&STEPS), STEP_DEFAULT),
            ],
            Group::Screens => {
                let mut v = vec![
                    e(Id::NightOn, "Night light", "Warmer colors that are easier on the eyes", Kind::Switch, 0),
                    e(Id::Warmth, "Color temperature", "Lower is warmer", range(*KELVIN.start() as i32, *KELVIN.end() as i32, 250), KELVIN_DEFAULT as i32),
                    e(Id::WarmFrom, "Start time", "", Kind::Time { step: 30 }, 0),
                    e(Id::WarmUntil, "End time", "On all day if it equals the start time", Kind::Time { step: 30 }, 0),
                ];
                v.extend(self.vrr.iter().enumerate().map(|(i, s)| {
                    let name = if self.vrr.len() == 1 { "Variable refresh rate".into() } else { format!("Variable refresh, {}", s.label) };
                    e(Id::Vrr(i as u8), &name, "Smoother games; can flicker on some screens", Kind::Switch, 0)
                }));
                v.push(e(Id::BrightStep, "Brightness key step", "How much one key press changes", Kind::Choice(&STEPS), STEP_DEFAULT));
                v
            }
            Group::Pointer => vec![
                e(Id::PadSpeed, "Pointer speed", "", range(-100, 100, 10), d.pad_speed),
                e(Id::ScrollSpeed, "Scrolling speed", "", range(25, 300, 25), d.scroll_speed),
                e(Id::EdgeScroll, "Scroll with", "", Kind::Choice(&TWO), 0),
                e(Id::NaturalScroll, "Natural scrolling", "Content follows your fingers", Kind::Switch, i32::from(d.natural_scroll)),
                e(Id::Tap, "Tap to click", "", Kind::Switch, i32::from(d.tap)),
                e(Id::RestWhileTyping, "Disable while typing", "Prevents accidental touches", Kind::Switch, i32::from(d.rest_while_typing)),
                e(Id::MouseSpeed, "Pointer speed", "", range(-100, 100, 10), d.mouse_speed),
                e(Id::LeftHanded, "Primary button", "", Kind::Choice(&TWO), 0),
            ],
            Group::Keyboard => vec![
                e(Id::Layout, "Layout", "", Kind::Choice(&LAYOUT_AT), 0),
                e(Id::NumLock, "Num Lock at login", "Takes effect at the next login", Kind::Switch, 0),
                e(Id::RepeatDelay, "Repeat delay", "How long to hold a key before it repeats", range(100, 1000, 50), d.repeat_delay),
                e(Id::RepeatRate, "Repeat rate", "", range(5, 80, 5), d.repeat_rate),
            ],
            Group::Away => vec![
                e(Id::ScreensOff, "Turn off screen after", "Videos keep the screen on", Kind::Choice(&MINUTES), 0),
                e(Id::Lock, "Lock screen after", "Asks for your password; videos delay it", Kind::Choice(&MINUTES), 0),
            ],
        }
    }

    pub fn get(&self, id: Id) -> i32 {
        let p = &self.prefs;
        match id {
            Id::Motion => MOTIONS.iter().position(|m| *m == self.motion).unwrap_or(1) as i32,
            Id::Backdrop => i32::from(self.backdrop == MenuBackdrop::Wallpaper),
            Id::MenuSound => self.menu_sound.into(),
            Id::MessageSound => self.message_sound.unwrap_or(self.menu_sound).into(),
            Id::VolumeStep => self.volume_step,
            Id::NightOn => self.night.on.into(),
            Id::Warmth => self.night.kelvin as i32,
            Id::WarmFrom => self.night.from as i32,
            Id::WarmUntil => self.night.until as i32,
            Id::Vrr(i) => i32::from(self.vrr.get(usize::from(i)).and_then(|s| s.vrr) == Some(true)),
            Id::BrightStep => self.bright_step,
            Id::PadSpeed => p.pad_speed,
            Id::ScrollSpeed => p.scroll_speed,
            Id::EdgeScroll => p.edge_scroll.into(),
            Id::Tap => p.tap.into(),
            Id::NaturalScroll => p.natural_scroll.into(),
            Id::RestWhileTyping => p.rest_while_typing.into(),
            Id::MouseSpeed => p.mouse_speed,
            Id::LeftHanded => p.left_handed.into(),
            Id::RepeatRate => p.repeat_rate,
            Id::RepeatDelay => p.repeat_delay,
            Id::NumLock => p.num_lock.into(),
            Id::Layout => LAYOUTS.iter().position(|l| l.0 == p.layout).map_or(-1, |i| i as i32),
            Id::ScreensOff => p.screens_off,
            Id::Lock => p.lock,
        }
    }

    /// The value in words.
    pub fn shown(&self, id: Id) -> String {
        let v = self.get(id);
        let percent = |v: i32| if v == 0 { "Off".into() } else { format!("{v} %") };
        match id {
            Id::Motion => ["Reduced", "Balanced", "Full"][v as usize].into(),
            Id::Backdrop => ["Open windows", "Wallpaper"][v as usize].into(),
            Id::MenuSound | Id::MessageSound => percent(v),
            Id::VolumeStep | Id::BrightStep => format!("{v} %"),
            Id::Warmth => format!("{v} K"),
            Id::WarmFrom | Id::WarmUntil => clock(v as u32),
            Id::PadSpeed | Id::MouseSpeed if v == 0 => "Normal".into(),
            Id::PadSpeed | Id::MouseSpeed => format!("{v:+} %"),
            Id::ScrollSpeed => format!("{v} %"),
            Id::EdgeScroll => ["Two fingers", "Edge"][v as usize].into(),
            Id::RepeatRate => format!("{v}/s"),
            Id::RepeatDelay => format!("{v} ms"),
            Id::Layout => LAYOUTS.iter().find(|l| l.0 == self.prefs.layout).map_or(self.prefs.layout.clone(), |l| l.1.into()),
            Id::ScreensOff | Id::Lock => match v {
                0 => "Never".into(),
                1 => "1 minute".into(),
                60 => "1 hour".into(),
                m => format!("{m} minutes"),
            },
            Id::LeftHanded => ["Left", "Right"][v as usize].into(),
            Id::NightOn | Id::Vrr(_) | Id::Tap | Id::NaturalScroll | Id::RestWhileTyping | Id::NumLock => if v == 0 { "Off" } else { "On" }.into(),
        }
    }

    /// What the line would say with the value `v`.
    pub fn shown_as(&self, id: Id, v: i32) -> String {
        let mut d = self.clone();
        d.put(id, v);
        d.shown(id)
    }

    /// The screen that a line about variable refresh is for.
    pub fn screen(&self, id: Id) -> Option<&Screen> {
        let Id::Vrr(i) = id else { return None };
        self.vrr.get(usize::from(i))
    }

    /// Whether the line does anything now.
    pub fn enabled(&self, id: Id) -> bool {
        self.night.on || !matches!(id, Id::Warmth | Id::WarmFrom | Id::WarmUntil)
    }

    /// The owner's `niri.kdl` has the last word on this. niri takes a `touchpad`, `mouse` or `xkb` block as a whole.
    pub fn locked(&self, id: Id) -> bool {
        let at = match id {
            Id::PadSpeed | Id::ScrollSpeed | Id::EdgeScroll | Id::Tap | Id::NaturalScroll | Id::RestWhileTyping => "input/touchpad",
            Id::MouseSpeed | Id::LeftHanded => "input/mouse",
            Id::RepeatRate => "input/keyboard/repeat-rate",
            Id::RepeatDelay => "input/keyboard/repeat-delay",
            Id::NumLock => "input/keyboard/numlock",
            Id::Layout => "input/keyboard/xkb",
            _ => return false,
        };
        self.theirs.iter().any(|n| n == at)
    }

    /// Takes a value over without keeping it anywhere, so that the page answers at once.
    pub fn put(&mut self, id: Id, v: i32) {
        let p = &mut self.prefs;
        let on = v != 0;
        match id {
            Id::Motion => self.motion = MOTIONS[v.clamp(0, 2) as usize],
            Id::Backdrop => self.backdrop = if on { MenuBackdrop::Wallpaper } else { MenuBackdrop::Screen },
            Id::MenuSound => self.menu_sound = v.clamp(0, 100) as u8,
            Id::MessageSound => self.message_sound = Some(v.clamp(0, 100) as u8).filter(|v| *v != self.menu_sound),
            Id::VolumeStep => self.volume_step = v,
            Id::BrightStep => self.bright_step = v,
            Id::NightOn => self.night.on = on,
            Id::Warmth => self.night.kelvin = v as u32,
            Id::WarmFrom => self.night.from = v as u32,
            Id::WarmUntil => self.night.until = v as u32,
            Id::Vrr(i) => {
                if let Some(s) = self.vrr.get_mut(usize::from(i)) {
                    s.vrr = Some(on);
                }
            }
            Id::PadSpeed => p.pad_speed = v,
            Id::ScrollSpeed => p.scroll_speed = v,
            Id::EdgeScroll => p.edge_scroll = on,
            Id::Tap => p.tap = on,
            Id::NaturalScroll => p.natural_scroll = on,
            Id::RestWhileTyping => p.rest_while_typing = on,
            Id::MouseSpeed => p.mouse_speed = v,
            Id::LeftHanded => p.left_handed = on,
            Id::RepeatRate => p.repeat_rate = v,
            Id::RepeatDelay => p.repeat_delay = v,
            Id::NumLock => p.num_lock = on,
            Id::Layout => {
                if let Some(l) = usize::try_from(v).ok().and_then(|i| LAYOUTS.get(i)) {
                    p.layout = l.0.into();
                }
            }
            Id::ScreensOff => p.screens_off = v,
            Id::Lock => p.lock = v,
        }
    }

    /// Keeps the value of one line. What niri and the warm light make of it is for the keeper's thread.
    pub fn keep(&self, id: Id, settings: &Path, runner: &dyn CmdRunner) -> Result<(), String> {
        let number = |key: &str, v: i32| save_key(settings, key, Value::from(v));
        match id {
            Id::Motion => save_motion_mode(settings, self.motion),
            Id::Backdrop => save_key(settings, "menu_backdrop", Value::from(if self.backdrop == MenuBackdrop::Wallpaper { "wallpaper" } else { "screen" })),
            Id::MenuSound => save_menu_sound(settings, self.menu_sound),
            Id::MessageSound => match self.message_sound {
                Some(v) => number("message_sound", v.into()),
                None => drop_key(settings, "message_sound"),
            },
            Id::VolumeStep => number("volume_step", self.volume_step),
            Id::BrightStep => number("bright_step", self.bright_step),
            Id::Warmth | Id::WarmFrom | Id::WarmUntil => {
                // Equip has the same switch, and may have turned it since this was read.
                let d = displays(settings, runner);
                d.keep_night(Night { on: d.night().on, ..self.night })
            }
            Id::NightOn => displays(settings, runner).keep_night(self.night),
            Id::Vrr(i) => match self.vrr.get(usize::from(i)) {
                Some(s) => displays(settings, runner).set_vrr(&s.id, s.vrr == Some(true)),
                None => Err("This screen is no longer connected".into()),
            },
            _ => save_prefs(settings, &self.prefs),
        }
    }
}

/// Every node of a KDL text as its path, `input/touchpad/tap`, without those that are commented out.
fn nodes(text: &str) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut path): (Vec<String>, Vec<Option<String>>) = (Vec::new(), Vec::new());
    let at = |i: usize, s: &str| s.chars().enumerate().all(|(k, ch)| c.get(i + k) == Some(&ch));
    // `name`: the node whose arguments or children are being read. `None` inside of it: it is commented out by `/-`.
    let (mut i, mut name, mut fresh, mut off): (usize, Option<String>, bool, bool) = (0, None, true, false);
    while i < c.len() {
        if at(i, "//") {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if at(i, "/*") {
            let mut deep = 1;
            i += 2;
            while i < c.len() && deep > 0 {
                (deep, i) = if at(i, "/*") { (deep + 1, i + 2) } else if at(i, "*/") { (deep - 1, i + 2) } else { (deep, i + 1) };
            }
        } else if at(i, "/-") {
            // Before a node it hides the node; behind one, an argument or the children, which cannot be told apart
            // here: then nothing of it counts.
            off = true;
            i += 2;
        } else if at(i, "\\\n") {
            i += 2;
        } else if c[i] == '\n' || c[i] == ';' {
            (fresh, name, off) = (true, None, off && fresh);
            i += 1;
        } else if c[i] == '{' {
            path.push(name.take().filter(|_| !off));
            (fresh, off) = (true, false);
            i += 1;
        } else if c[i] == '}' {
            path.pop();
            (fresh, name, off) = (true, None, false);
            i += 1;
        } else if c[i].is_whitespace() {
            i += 1;
        } else {
            let start = i;
            let hashes = if c[i] == 'r' { c[i + 1..].iter().take_while(|h| **h == '#').count() } else { 0 };
            if c[i] == 'r' && c.get(i + 1 + hashes) == Some(&'"') {
                i += 2 + hashes;
                let end = format!("\"{}", "#".repeat(hashes));
                while i < c.len() && !at(i, &end) {
                    i += 1;
                }
                i += 1 + hashes;
            } else {
                while i < c.len() && !c[i].is_whitespace() && !"{};".contains(c[i]) && !at(i, "//") && !at(i, "/*") {
                    if c[i] == '"' {
                        i += 1;
                        while i < c.len() && c[i] != '"' {
                            i += if c[i] == '\\' { 2 } else { 1 };
                        }
                    }
                    i += 1;
                }
            }
            if fresh {
                let word: String = c[start..i.min(c.len())].iter().collect::<String>().trim_matches('"').into();
                if !off && path.iter().all(Option::is_some) {
                    out.push(path.iter().flatten().chain([&word]).cloned().collect::<Vec<_>>().join("/"));
                }
                (name, fresh) = (Some(word), false);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{ActionError, CmdOutput};
    use std::cell::RefCell;

    #[derive(Default)]
    struct Log(RefCell<Vec<String>>);

    const OUTPUTS: &str = r#"{"eDP-1":{"make":"N","model":"M","serial":"1","vrr_supported":true,"vrr_enabled":false,"modes":[],"current_mode":null,"logical":{"x":0,"y":0,"width":1920,"height":1080,"scale":1.0}},
        "HDMI-A-1":{"make":"A","model":"B","serial":"2","vrr_supported":false,"vrr_enabled":false,"modes":[],"current_mode":null,"logical":{"x":1920,"y":0,"width":1920,"height":1080,"scale":1.0}}}"#;

    impl CmdRunner for Log {
        fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
            let line = format!("{program} {}", args.join(" "));
            let stdout = match line.as_str() {
                "niri msg --json outputs" => OUTPUTS.into(),
                l if l.starts_with("brightnessctl") => return Err(ActionError::Unavailable("none".into())),
                _ => {
                    self.0.borrow_mut().push(line);
                    String::new()
                }
            };
            Ok(CmdOutput { status: Some(0), stdout, stderr: String::new() })
        }
    }

    fn load(dir: &tempfile::TempDir, run: &Log) -> Desk {
        let p = dir.path().join("settings.json");
        Desk::load(&p, &crate::displays::parse_screens(OUTPUTS).unwrap(), run)
    }

    fn every() -> Vec<Entry> {
        let d = Desk { vrr: crate::displays::parse_screens(OUTPUTS).unwrap().into_iter().filter(|s| s.vrr.is_some()).collect(), ..Desk::default() };
        Group::ALL.into_iter().flat_map(|g| d.entries(g)).collect()
    }

    #[test]
    fn every_line_says_what_it_does_and_begins_at_its_default() {
        let d = Desk::default();
        let all = every();
        assert_eq!(all.iter().filter(|e| matches!(e.id, Id::Vrr(_))).count(), 1, "one screen can");
        for e in &all {
            assert!(!e.label.is_empty() && e.info.chars().count() < 50, "{e:?}");
            assert_eq!(d.get(e.id), e.default, "{e:?}");
            assert!(all.iter().filter(|o| o.id == e.id).count() == 1);
            match e.kind {
                Kind::Range { min, max, step } => assert!(min < max && (e.default - min) % step == 0 && (min..=max).contains(&e.default) && (max - min) % step == 0, "{e:?}"),
                Kind::Choice(l) => assert!(l.contains(&e.default), "{e:?}"),
                Kind::Switch => assert!((0..=1).contains(&e.default)),
                Kind::Time { step } => assert_eq!(e.default % step, 0),
            }
        }
    }

    #[test]
    fn every_line_is_kept_and_comes_back() {
        for e in every() {
            let (dir, run) = (tempfile::tempdir().unwrap(), Log::default());
            let path = dir.path().join("settings.json");
            let mut d = load(&dir, &run);
            let new = e.step(e.default, 1);
            assert_ne!(new, e.default, "{e:?}");
            let before = d.shown(e.id);
            d.put(e.id, new);
            d.keep(e.id, &path, &run).unwrap();
            assert_eq!(d.get(e.id), new, "{e:?}");
            assert_ne!(d.shown(e.id), before, "{e:?}");
            if e.id == Id::Vrr(0) {
                assert_eq!(*run.0.borrow(), ["niri msg output eDP-1 vrr on"]);
            } else {
                assert_eq!(load(&dir, &run), d, "{e:?}");
            }
        }
    }

    #[test]
    fn numbers_stop_and_the_rest_goes_round() {
        let find = |id| every().into_iter().find(|e| e.id == id).unwrap();
        assert_eq!((find(Id::PadSpeed).step(100, 1), find(Id::PadSpeed).step(-100, -1)), (100, -100));
        assert_eq!((find(Id::WarmFrom).step(0, -1), find(Id::WarmFrom).step(23 * 60 + 30, 1)), (23 * 60 + 30, 0));
        assert_eq!((find(Id::Lock).step(60, 1), find(Id::Lock).step(0, -1)), (0, 60));
        assert_eq!((find(Id::Lock).step(7, 1), find(Id::Lock).step(7, -1)), (10, 5), "a number of the owner's own");
        assert_eq!((find(Id::Layout).step(-1, 1), find(Id::Layout).step(-1, -1)), (0, 8), "a layout of the owner's own");
        assert_eq!((find(Id::Warmth).along(0.0), find(Id::Warmth).along(1.0), find(Id::Tap).along(0.5)), (Some(2500), Some(6000), None));
    }

    #[test]
    fn a_message_is_as_loud_as_the_menu_until_it_is_changed() {
        let (dir, run) = (tempfile::tempdir().unwrap(), Log::default());
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"menu_sound": 70}"#).unwrap();
        let mut d = load(&dir, &run);
        assert_eq!(d.get(Id::MessageSound), 70);
        d.put(Id::MessageSound, 20);
        d.keep(Id::MessageSound, &path, &run).unwrap();
        assert_eq!(load(&dir, &run).get(Id::MessageSound), 20);
        // Back to its default, which is the menu's: it follows again.
        d.put(Id::MessageSound, 70);
        d.keep(Id::MessageSound, &path, &run).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("message_sound"));
    }

    #[test]
    fn the_hours_do_not_switch_the_light() {
        let (dir, run) = (tempfile::tempdir().unwrap(), Log::default());
        let path = dir.path().join("settings.json");
        let mut d = load(&dir, &run);
        displays(&path, &run).keep_night(Night { on: true, ..Night::default() }).unwrap();
        d.put(Id::WarmFrom, 19 * 60);
        d.keep(Id::WarmFrom, &path, &run).unwrap();
        assert_eq!(displays(&path, &run).night(), Night { on: true, from: 19 * 60, ..Night::default() });
    }

    #[test]
    fn night_light_is_the_same_switch_as_on_equip() {
        let (dir, run) = (tempfile::tempdir().unwrap(), Log::default());
        let path = dir.path().join("settings.json");
        let mut d = load(&dir, &run);
        for on in [true, false] {
            d.put(Id::NightOn, on.into());
            d.keep(Id::NightOn, &path, &run).unwrap();
            assert_eq!(displays(&path, &run).night().on, on);
            assert_eq!(load(&dir, &run).get(Id::NightOn), i32::from(on));
        }
    }

    #[test]
    fn odd_values_in_the_file_are_as_at_first() {
        let (dir, run) = (tempfile::tempdir().unwrap(), Log::default());
        std::fs::write(dir.path().join("settings.json"), r#"{"volume_step": 7, "bright_step": "x", "message_sound": -3, "desk": {"layout": "us\" }", "scroll_speed": 9999, "num_lock": 1}}"#).unwrap();
        let d = load(&dir, &run);
        assert_eq!((d.get(Id::VolumeStep), d.get(Id::BrightStep), d.get(Id::MessageSound), d.get(Id::Layout), d.get(Id::ScrollSpeed), d.get(Id::NumLock)), (5, 5, 40, 0, 300, 0));
        std::fs::write(dir.path().join("settings.json"), r#"{"desk": {"layout": "cz-qwerty"}}"#).unwrap();
        assert_eq!(load(&dir, &run).shown(Id::Layout), "cz-qwerty");
    }

    #[test]
    fn what_the_owners_file_sets_is_locked_and_what_it_only_mentions_is_not() {
        let locked = |kdl: &str| {
            let d = Desk { theirs: nodes(kdl), ..Desk::default() };
            every().into_iter().filter(|e| d.locked(e.id)).map(|e| e.id).collect::<Vec<_>>()
        };
        let pad = [Id::PadSpeed, Id::ScrollSpeed, Id::EdgeScroll, Id::NaturalScroll, Id::Tap, Id::RestWhileTyping];
        assert_eq!(locked("input {\n  touchpad { tap; }\n}"), pad, "niri takes the block as a whole");
        assert_eq!(locked("input { mouse {\n accel-speed 0.2\n} ; keyboard { numlock\n xkb { layout \"jp\"; } } }"), [Id::MouseSpeed, Id::LeftHanded, Id::Layout, Id::NumLock]);
        for kdl in [
            "// input { touchpad { tap; } }",
            "/* input { /* x */ touchpad { tap; } } */",
            "/-input { touchpad { tap; } }",
            "/- input {\n touchpad { tap; }\n}",
            "input {\n /-touchpad { tap; }\n}",
            "spawn-at-startup \"input { touchpad { tap; } }\"",
            "spawn-at-startup r#\"input { \"touchpad\" { tap; } }\"#",
            "binds { Mod+T { spawn \"touchpad\" ; } }",
            "touchpad { tap; }",
            "window-rule { match title=\"a\\\" { input\"; }",
            "input { keyboard { track-layout \"window\"; }",
            "",
        ] {
            assert_eq!(locked(kdl), [], "{kdl}");
        }
        assert_eq!(locked("/-binds { a; }\ninput {\n keyboard {\n repeat-rate 40 // x\n }\n}"), [Id::RepeatRate]);
    }
}
