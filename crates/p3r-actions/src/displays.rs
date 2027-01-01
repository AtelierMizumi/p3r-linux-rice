//! Screens: refresh rate, resolution, scale, brightness and night light, and what of it is kept over a login.
//!
//! Brightness is kept in thousandths of a percent and never rounded there: the overall brightness multiplies every
//! screen by the same factor, so that a bright and a dim screen stay as far apart as their owner set them.
use crate::runner::{strip_daemon_env, ActionError, CmdRunner};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 100 %.
pub const FULL: u32 = 100_000;
/// 1 %: a screen is never made black.
const LEAST: u32 = 1_000;
pub const KELVIN: std::ops::RangeInclusive<u32> = 2500..=6000;
pub const KELVIN_DEFAULT: u32 = 4500;
/// Long enough for a monitor that is slow to answer.
const DDC_SECONDS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    /// Thousandths of a hertz, as niri counts.
    pub mhz: u32,
}

impl Mode {
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The form `niri msg output NAME mode` takes: all three decimals, or niri finds no such mode.
    pub fn to_niri(&self) -> String {
        format!("{}x{}@{}.{:03}", self.width, self.height, self.mhz / 1000, self.mhz % 1000)
    }

    pub fn parse(s: &str) -> Option<Self> {
        let (size, rate) = s.split_once('@')?;
        let (w, h) = size.split_once('x')?;
        Some(Self { width: w.parse().ok()?, height: h.parse().ok()?, mhz: (rate.parse::<f64>().ok()? * 1000.0).round() as u32 })
    }

    pub fn rate_label(&self) -> String {
        format!("{} Hz", (self.mhz as f64 / 1000.0).round())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// The connector, `HDMI-A-1`.
    pub name: String,
    pub label: String,
    /// The monitor itself, whichever connector it is on.
    pub id: String,
    pub modes: Vec<Mode>,
    pub mode: Option<Mode>,
    /// In hundredths.
    pub scale: u32,
    pub pos: (i32, i32),
    pub width: u32,
    /// Brightness in thousandths of a percent; `None` when the screen cannot be dimmed or was not asked yet.
    pub level: Option<u32>,
    /// Whether the rate follows the picture; `None` when the screen cannot do so.
    pub vrr: Option<bool>,
}

impl Screen {
    pub fn is_laptop(&self) -> bool {
        is_laptop(&self.name)
    }

    pub fn percent(&self) -> Option<u8> {
        self.level.map(percent)
    }

    /// Rates at this size, slowest first; two that read the same are one, the faster.
    pub fn rates(&self, size: (u32, u32)) -> Vec<Mode> {
        let mut v: Vec<Mode> = self.modes.iter().copied().filter(|m| m.size() == size).collect();
        v.sort_by_key(|m| m.mhz);
        let mut out: Vec<Mode> = Vec::new();
        for m in v {
            match out.last_mut() {
                Some(l) if l.rate_label() == m.rate_label() => {
                    // The one in use stays, so that it is found in the list.
                    if self.mode != Some(*l) {
                        *l = m;
                    }
                }
                _ => out.push(m),
            }
        }
        out
    }

    /// Smallest first.
    pub fn sizes(&self) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = self.modes.iter().map(Mode::size).collect();
        v.sort_by_key(|(w, h)| (w * h, *w));
        v.dedup();
        v
    }

    /// Scales that leave a desktop of at least 540 lines, and the one in use.
    pub fn scales(&self, size: (u32, u32)) -> Vec<u32> {
        let mut v: Vec<u32> = [100, 125, 150, 175, 200, 250, 300].into_iter().filter(|s| *s == 100 || size.1 * 100 / s >= 540).collect();
        v.push(self.scale);
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The mode of `size` whose rate is nearest to `mhz`.
    pub fn nearest(&self, size: (u32, u32), mhz: u32) -> Option<Mode> {
        self.rates(size).into_iter().min_by_key(|m| m.mhz.abs_diff(mhz))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Night {
    pub on: bool,
    pub kelvin: u32,
    /// Minutes after midnight between which the light is warm; the same twice is all day.
    pub from: u32,
    pub until: u32,
}

pub const DAY: u32 = 24 * 60;

impl Night {
    pub fn warm_at(&self, minute: u32) -> bool {
        let since = |m: u32| (minute + DAY - m) % DAY;
        self.on && (self.from == self.until || since(self.from) < (self.until + DAY - self.from) % DAY)
    }

    /// "19:00 to 06:00"
    pub fn hours(&self) -> String {
        if self.from == self.until { "all day".into() } else { format!("{} to {}", clock(self.from), clock(self.until)) }
    }
}

pub fn clock(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60 % 24, minute % 60)
}

/// Minutes after midnight, on the clock of this place.
pub fn minute_now(runner: &dyn CmdRunner) -> Option<u32> {
    let out = runner.run("date", &["+%H:%M"]).ok()?.stdout;
    let (h, m) = out.trim().split_once(':')?;
    Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?).filter(|m| *m < DAY)
}

impl Default for Night {
    fn default() -> Self {
        Self { on: false, kelvin: KELVIN_DEFAULT, from: 0, until: 0 }
    }
}

fn is_laptop(name: &str) -> bool {
    ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p))
}

/// Has a cable that carries brightness commands. Nested sessions have none, so they never touch the real monitors.
fn is_monitor(name: &str) -> bool {
    ["HDMI", "DP", "DVI"].iter().any(|p| name.starts_with(p))
}

pub fn percent(level: u32) -> u8 {
    ((level + 500) / 1000).clamp(1, 100) as u8
}

/// The overall brightness is that of the brightest screen: it reaches 100 % without pushing any other over it.
pub fn overall(screens: &[Screen]) -> Option<u8> {
    screens.iter().filter_map(|s| s.level).max().map(percent)
}

/// Multiplies all by the one factor that brings the brightest to `to` percent.
pub fn scale_levels(levels: &mut [u32], to: u8) {
    let Some(top) = levels.iter().copied().max().filter(|t| *t > 0) else { return };
    let to = u64::from(to.clamp(1, 100)) * 1000;
    for l in levels {
        *l = (u64::from(*l) * to).div_ceil(u64::from(top)).min(u64::from(FULL)) as u32;
    }
}

pub fn parse_screens(stdout: &str) -> Result<Vec<Screen>, ActionError> {
    let v: Value = serde_json::from_str(stdout).map_err(|e| ActionError::Parse(format!("niri outputs: {e}")))?;
    let map = v.as_object().ok_or_else(|| ActionError::Parse("niri outputs: not an object".into()))?;
    let mut out = Vec::new();
    for (name, o) in map {
        // Without a logical size the screen is switched off.
        let Some(l) = o.get("logical").filter(|l| l.is_object()) else { continue };
        let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
        let int = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0) as i32;
        let word = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        let modes: Vec<Mode> = o
            .get("modes")
            .and_then(Value::as_array)
            .map(|m| m.iter().map(|m| Mode { width: num(m, "width"), height: num(m, "height"), mhz: num(m, "refresh_rate") }).filter(|m| m.width > 0 && m.mhz > 0).collect())
            .unwrap_or_default();
        let mode = o.get("current_mode").and_then(Value::as_u64).and_then(|i| modes.get(i as usize).copied());
        let (make, model, serial) = (word("make"), word("model"), word("serial"));
        out.push(Screen {
            name: name.clone(),
            label: if is_laptop(name) {
                "Laptop screen".into()
            } else if model.is_empty() || model.starts_with("0x") {
                name.clone()
            } else {
                model.clone()
            },
            id: format!("{make}|{model}|{serial}"),
            modes,
            mode,
            scale: (l.get("scale").and_then(Value::as_f64).unwrap_or(1.0) * 100.0).round() as u32,
            pos: (int(l, "x"), int(l, "y")),
            width: num(l, "width"),
            level: None,
            vrr: o.get("vrr_supported").and_then(Value::as_bool).unwrap_or(false).then(|| o.get("vrr_enabled").and_then(Value::as_bool).unwrap_or(false)),
        });
    }
    // Two monitors of one kind without serial numbers are told apart by their connector.
    let ids: Vec<String> = out.iter().map(|s| s.id.clone()).collect();
    for s in &mut out {
        if ids.iter().filter(|i| **i == s.id).count() > 1 {
            s.id = format!("{}|{}", s.id, s.name);
        }
    }
    out.sort_by_key(|s| (!s.is_laptop(), s.pos, s.name.clone()));
    Ok(out)
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Kept {
    mode: Option<String>,
    scale: Option<u32>,
    vrr: Option<bool>,
    /// The brightness wanted, and the percent last sent to the screen.
    level: Option<u32>,
    sent: Option<u8>,
    /// The i2c bus of a monitor that takes brightness commands.
    bus: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Store {
    screens: BTreeMap<String, Kept>,
    night: Night,
}

impl Store {
    fn load(path: &Path) -> Self {
        let v: Value = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
        let screens = v.get("screens").and_then(Value::as_object).map(|m| {
            m.iter()
                .map(|(id, s)| {
                    let kept = Kept {
                        mode: s.get("mode").and_then(Value::as_str).filter(|m| Mode::parse(m).is_some()).map(str::to_string),
                        scale: num(s, "scale").filter(|s| (50..=400).contains(s)),
                        vrr: s.get("vrr").and_then(Value::as_bool),
                        level: num(s, "level").map(|l| l.min(FULL)),
                        sent: num(s, "sent").map(|p| p.min(100) as u8),
                        bus: num(s, "bus"),
                    };
                    (id.clone(), kept)
                })
                .collect()
        });
        let night = v.get("night").unwrap_or(&Value::Null);
        Store {
            screens: screens.unwrap_or_default(),
            night: Night {
                on: night.get("on").and_then(Value::as_bool).unwrap_or(false),
                kelvin: num(night, "kelvin").unwrap_or(KELVIN_DEFAULT).clamp(*KELVIN.start(), *KELVIN.end()),
                from: num(night, "from").filter(|m| *m < DAY).unwrap_or(0),
                until: num(night, "until").filter(|m| *m < DAY).unwrap_or(0),
            },
        }
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let screens: Map<String, Value> = self
            .screens
            .iter()
            .map(|(id, k)| {
                let mut m = Map::new();
                let mut put = |key: &str, v: Option<Value>| {
                    if let Some(v) = v {
                        m.insert(key.into(), v);
                    }
                };
                put("mode", k.mode.clone().map(Value::from));
                put("scale", k.scale.map(Value::from));
                put("vrr", k.vrr.map(Value::from));
                put("level", k.level.map(Value::from));
                put("sent", k.sent.map(Value::from));
                put("bus", k.bus.map(Value::from));
                (id.clone(), Value::Object(m))
            })
            .collect();
        let v = json!({ "screens": screens, "night": { "on": self.night.on, "kelvin": self.night.kelvin, "from": self.night.from, "until": self.night.until } });
        let tmp = path.with_extension("json.new");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The screens as they are now, and the one file that is kept about them.
pub struct Displays<'a> {
    path: PathBuf,
    runner: &'a dyn CmdRunner,
}

pub fn default_displays_path() -> PathBuf {
    crate::settings::default_settings_path().with_file_name("displays.json")
}

impl<'a> Displays<'a> {
    pub fn new(path: PathBuf, runner: &'a dyn CmdRunner) -> Self {
        Self { path, runner }
    }

    pub fn from_env(runner: &'a dyn CmdRunner) -> Self {
        Self::new(default_displays_path(), runner)
    }

    fn lock(&self, name: &str) -> Result<File, String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let path = self.path.with_extension(name);
        let f = File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        rustix::fs::flock(&f, rustix::fs::FlockOperation::LockExclusive).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(f)
    }

    /// Reads, changes and writes the file while no other process (a brightness key, the menu) does.
    fn change<R>(&self, f: impl FnOnce(&mut Store) -> R) -> Result<R, String> {
        let _held = self.lock("lock")?;
        let mut s = Store::load(&self.path);
        let before = s.clone();
        let r = f(&mut s);
        if s != before {
            s.save(&self.path)?;
        }
        Ok(r)
    }

    /// Asks niri only, not the monitors: what they were last set to is in the file.
    pub fn screens(&self) -> Result<Vec<Screen>, ActionError> {
        let out = self.runner.run("niri", &["msg", "--json", "outputs"])?;
        self.screens_of(&out.stdout, crate::settings::read_brightness_pct(self.runner).unwrap_or(None))
    }

    /// `laptop`: the percent its own screen is at.
    pub(crate) fn screens_of(&self, outputs: &str, laptop: Option<u8>) -> Result<Vec<Screen>, ActionError> {
        let mut screens = parse_screens(outputs)?;
        let store = Store::load(&self.path);
        for s in &mut screens {
            let kept = store.screens.get(&s.id).cloned().unwrap_or_default();
            if s.is_laptop() {
                s.level = laptop_level(&kept, laptop);
            } else {
                s.level = kept.bus.and(kept.level);
            }
        }
        Ok(screens)
    }

    pub fn night(&self) -> Night {
        Store::load(&self.path).night
    }

    pub fn keep_night(&self, night: Night) -> Result<(), String> {
        self.change(|s| s.night = night)
    }

    /// Writes down the wanted brightness of all screens; [`Displays::send_lights`] makes them so. Returns the overall one.
    pub fn want_overall(&self, to: impl Fn(u8) -> u8) -> Result<Option<u8>, String> {
        let screens = self.screens().map_err(|e| e.to_string())?;
        self.change(|store| {
            let mut dim: Vec<(&Screen, u32)> = screens
                .iter()
                .filter_map(|s| {
                    // Another key may have been faster than the reading above.
                    let kept = store.screens.get(&s.id).filter(|k| !k.settled()).and_then(|k| k.level);
                    Some((s, kept.or(s.level)?))
                })
                .collect();
            let mut levels: Vec<u32> = dim.iter().map(|d| d.1).collect();
            let now = percent(levels.iter().copied().max()?);
            let goal = to(now).clamp(1, 100);
            scale_levels(&mut levels, goal);
            for (d, l) in dim.iter_mut().zip(levels) {
                store.screens.entry(d.0.id.clone()).or_default().level = Some(l);
            }
            Some(goal)
        })
    }

    pub fn want_one(&self, id: &str, pct: u8) -> Result<(), String> {
        self.change(|s| s.screens.entry(id.to_string()).or_default().level = Some(u32::from(pct.clamp(1, 100)) * 1000))
    }

    /// Brings the screens to the wanted brightness. A monitor takes a tenth of a second or more, so this never runs
    /// where the menu is drawn; of many calls that wait for each other the first does the work of all.
    pub fn send_lights(&self) -> Result<(), String> {
        let _held = self.lock("sending")?;
        let mut screens = self.screens().map_err(|e| e.to_string())?;
        // The laptop's own is the fast one.
        screens.sort_by_key(|s| !s.is_laptop());
        let mut failed = Ok(());
        for s in &screens {
            // Asked again after each sending: a held key goes on changing it.
            for _ in 0..50 {
                let store = Store::load(&self.path);
                let Some(kept) = store.screens.get(&s.id).filter(|k| !k.settled()) else { break };
                let Some(pct) = kept.level.map(percent) else { break };
                let done = if s.is_laptop() {
                    crate::settings::set_brightness(pct, self.runner)
                } else if let Some(bus) = kept.bus {
                    self.runner.run_within(DDC_SECONDS, "ddcutil", &["--bus", &bus.to_string(), "--noverify", "setvcp", "10", &pct.to_string()]).map(|_| ())
                } else {
                    break;
                };
                if let Err(e) = done {
                    failed = Err(format!("{} did not take the brightness: {e}", s.label));
                    break;
                }
                self.change(|store| store.screens.entry(s.id.clone()).or_default().sent = Some(pct))?;
            }
        }
        failed
    }

    /// Asks the monitors for their brightness. Takes seconds.
    pub fn probe(&self) -> Result<(), String> {
        let screens = self.screens().map_err(|e| e.to_string())?;
        if !screens.iter().any(|s| is_monitor(&s.name)) {
            return Ok(());
        }
        let _held = self.lock("sending")?;
        let found = match self.runner.run_within(3 * DDC_SECONDS, "ddcutil", &["detect", "--brief"]) {
            Ok(o) => parse_ddc(&o.stdout),
            // Not installed, or no right to the bus: the monitor's row says that it cannot be dimmed.
            Err(_) => Vec::new(),
        };
        for s in screens.iter().filter(|s| is_monitor(&s.name)) {
            let bus = ddc_bus(&found, s);
            let now = bus.and_then(|b| {
                let o = self.runner.run_within(DDC_SECONDS, "ddcutil", &["--bus", &b.to_string(), "getvcp", "10", "--brief"]).ok()?;
                parse_vcp(&o.stdout)
            });
            self.change(|store| {
                let k = store.screens.entry(s.id.clone()).or_default();
                k.bus = bus.filter(|_| now.is_some());
                if let Some(pct) = now {
                    if k.level.is_none() || k.sent != Some(pct) && k.settled() {
                        k.level = Some(u32::from(pct) * 1000);
                    }
                    k.sent = Some(pct);
                }
            })?;
        }
        Ok(())
    }

    /// Shows a screen in this mode and scale, without keeping it. The screens beside it move up or make room.
    pub fn show_as(&self, name: &str, mode: Option<Mode>, scale: u32) -> Result<(), String> {
        let before = self.screens().map_err(|e| e.to_string())?;
        let s = before.iter().find(|s| s.name == name).ok_or_else(|| format!("{name} is no longer connected"))?;
        let set = |args: &[&str]| self.runner.run("niri", &[&["msg", "output", name], args].concat()).map_err(|e| e.to_string());
        if let Some(m) = mode.filter(|m| Some(*m) != s.mode) {
            set(&["mode", &m.to_niri()])?;
        }
        if scale != s.scale {
            set(&["scale", &format!("{}.{:02}", scale / 100, scale % 100)])?;
        }
        self.line_up(&before)
    }

    /// Screens in one row stay in one row without gaps or overlaps; any other arrangement is left alone.
    fn line_up(&self, before: &[Screen]) -> Result<(), String> {
        if before.len() < 2 || before.iter().any(|s| s.pos.1 != 0) {
            return Ok(());
        }
        let now = self.screens().map_err(|e| e.to_string())?;
        let mut order: Vec<&Screen> = before.iter().collect();
        order.sort_by_key(|s| s.pos.0);
        let mut x = order[0].pos.0;
        for was in order {
            let Some(s) = now.iter().find(|n| n.name == was.name) else { continue };
            if s.pos != (x, 0) {
                self.runner.run("niri", &["msg", "output", &s.name, "position", "set", &x.to_string(), "0"]).map_err(|e| e.to_string())?;
            }
            x += s.width as i32;
        }
        Ok(())
    }

    pub fn keep_mode(&self, id: &str, mode: Option<Mode>, scale: u32) -> Result<(), String> {
        self.change(|s| {
            let k = s.screens.entry(id.to_string()).or_default();
            k.mode = mode.map(|m| m.to_niri());
            k.scale = Some(scale);
        })
    }

    fn show_vrr(&self, name: &str, on: bool) -> Result<(), String> {
        self.runner.run("niri", &["msg", "output", name, "vrr", if on { "on" } else { "off" }]).map(|_| ()).map_err(|e| e.to_string())
    }

    /// Lets the rate of a screen follow the picture, now and after the next login.
    pub fn set_vrr(&self, id: &str, on: bool) -> Result<(), String> {
        let screens = self.screens().map_err(|e| e.to_string())?;
        let s = screens.iter().find(|s| s.id == id).ok_or("This screen is no longer connected")?;
        self.show_vrr(&s.name, on)?;
        self.change(|store| store.screens.entry(id.to_string()).or_default().vrr = Some(on))
    }

    /// Brings connected screens to the mode and scale that were kept for them.
    pub fn restore(&self) -> Result<(), String> {
        let store = Store::load(&self.path);
        if store.screens.values().all(|k| k.mode.is_none() && k.scale.is_none() && k.vrr.is_none()) {
            return Ok(());
        }
        let screens = self.screens().map_err(|e| e.to_string())?;
        for s in &screens {
            let Some(k) = store.screens.get(&s.id) else { continue };
            // A mode that the screen no longer offers is not forced on it.
            let mode = k.mode.as_deref().and_then(Mode::parse).filter(|m| s.modes.contains(m)).or(s.mode);
            let scale = k.scale.unwrap_or(s.scale);
            if mode != s.mode || scale != s.scale {
                self.show_as(&s.name, mode, scale)?;
            }
            if let Some(on) = k.vrr.filter(|on| s.vrr.is_some_and(|now| now != *on)) {
                self.show_vrr(&s.name, on)?;
            }
        }
        Ok(())
    }
}

impl Kept {
    /// Nothing is waiting to be sent.
    fn settled(&self) -> bool {
        self.level.map(percent) == self.sent
    }
}

/// What the laptop shows now counts, unless a key press is still on its way to it.
fn laptop_level(kept: &Kept, now: Option<u8>) -> Option<u32> {
    let now = now?;
    match kept.level {
        Some(l) if percent(l) == now || !kept.settled() => Some(l),
        _ => Some((u32::from(now) * 1000).max(LEAST)),
    }
}

struct Ddc {
    bus: u32,
    connector: String,
    monitor: String,
}

fn parse_ddc(stdout: &str) -> Vec<Ddc> {
    let mut out: Vec<Ddc> = Vec::new();
    let mut valid = false;
    for line in stdout.lines() {
        if !line.starts_with(' ') {
            // "Display 1"; "Invalid display" and "Phantom display" take no commands.
            valid = line.starts_with("Display ");
            continue;
        }
        let Some((key, value)) = line.trim().split_once(':').filter(|_| valid) else { continue };
        let value = value.trim();
        match key {
            "I2C bus" => {
                if let Some(bus) = value.rsplit('-').next().and_then(|n| n.parse().ok()) {
                    out.push(Ddc { bus, connector: String::new(), monitor: String::new() });
                }
            }
            "DRM connector" => {
                if let Some(d) = out.last_mut() {
                    d.connector = value.split_once('-').map_or(value, |(_, c)| c).to_string();
                }
            }
            "Monitor" => {
                if let Some(d) = out.last_mut() {
                    d.monitor = value.to_string();
                }
            }
            _ => {}
        }
    }
    out
}

fn ddc_bus(found: &[Ddc], s: &Screen) -> Option<u32> {
    let mut id = s.id.split('|').skip(1);
    let (model, serial) = (id.next().unwrap_or(""), id.next().unwrap_or(""));
    let has = |d: &Ddc, w: &str| !w.is_empty() && d.monitor.contains(w);
    found
        .iter()
        .find(|d| d.connector == s.name)
        .or_else(|| found.iter().find(|d| d.connector.is_empty() && has(d, serial)))
        .or_else(|| found.iter().find(|d| d.connector.is_empty() && has(d, model)))
        .map(|d| d.bus)
}

/// `VCP 10 C 33 100`: now and most.
fn parse_vcp(stdout: &str) -> Option<u8> {
    let w: Vec<&str> = stdout.split_whitespace().collect();
    let ["VCP", "10", "C", now, most] = w.as_slice() else { return None };
    let (now, most) = (now.parse::<u32>().ok()?, most.parse::<u32>().ok()?);
    // Commands are sent in percent, which is what nearly every monitor counts in.
    (most == 100 && now <= 100).then_some(now as u8)
}

fn night_pid_file() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join(format!("p3r-wlsunset-{}.pid", std::env::var("WAYLAND_DISPLAY").unwrap_or_default().replace('/', "_"))))
}

/// Ends the night light that this desktop started, and no other.
fn stop_night(pid_file: &Path) {
    let pid = std::fs::read_to_string(pid_file).ok().and_then(|t| t.trim().parse::<i32>().ok());
    let ours = |p: i32| std::fs::read_to_string(format!("/proc/{p}/comm")).is_ok_and(|c| c.trim() == "wlsunset");
    if let Some(p) = pid.filter(|p| *p > 1 && ours(*p)).and_then(rustix::process::Pid::from_raw) {
        let _ = rustix::process::kill_process(p, rustix::process::Signal::TERM);
        let end = Instant::now() + Duration::from_secs(1);
        while ours(p.as_raw_nonzero().get()) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let _ = std::fs::remove_file(pid_file);
}

/// One warmth for as long as it runs; [`Night::warm_at`] says when that is. wlsunset has hours of its own but takes a
/// night that begins after midnight for a day. Only one program may tint a screen, so the one before is ended first.
pub fn show_night(night: Night) -> Result<(), String> {
    let pid_file = night_pid_file().ok_or("XDG_RUNTIME_DIR is not set")?;
    stop_night(&pid_file);
    if !night.on {
        return Ok(());
    }
    let (low, high) = (night.kelvin.to_string(), (night.kelvin + 1).to_string());
    let mut cmd = Command::new("wlsunset");
    cmd.args(["-t", &low, "-T", &high, "-S", "12:00", "-s", "12:01", "-d", "1"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    strip_daemon_env(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "Night light needs the program wlsunset.".to_string(),
        _ => format!("Night light: {e}"),
    })?;
    std::fs::write(&pid_file, child.id().to_string()).map_err(|e| format!("{}: {e}", pid_file.display()))?;
    std::thread::sleep(Duration::from_millis(200));
    if let Ok(Some(_)) = child.try_wait() {
        let _ = std::fs::remove_file(&pid_file);
        return Err("Night light could not start. Another program may be tinting the screen.".into());
    }
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::CmdOutput;
    use std::cell::RefCell;

    /// A laptop screen and a monitor that remember what they are told.
    struct Desk {
        laptop: RefCell<u8>,
        monitor: RefCell<u8>,
        mode: RefCell<usize>,
        scale: RefCell<f64>,
        x: RefCell<i64>,
        log: RefCell<Vec<String>>,
        no_ddc: bool,
        vrr: RefCell<bool>,
    }

    const RATES: [u32; 4] = [119_982, 60_000, 59_940, 119_879];

    impl Desk {
        fn new(laptop: u8, monitor: u8) -> Self {
            Self { laptop: laptop.into(), monitor: monitor.into(), mode: 1.into(), scale: 1.0.into(), x: 1920.into(), log: Default::default(), no_ddc: false, vrr: false.into() }
        }
        fn said(&self, start: &str) -> Vec<String> {
            self.log.borrow().iter().filter(|l| l.starts_with(start)).cloned().collect()
        }
    }

    impl CmdRunner for Desk {
        fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
            self.log.borrow_mut().push(format!("{program} {}", args.join(" ")));
            let modes: Vec<Value> = RATES.iter().map(|r| json!({"width":1920,"height":1080,"refresh_rate":r})).chain([json!({"width":1280,"height":720,"refresh_rate":60000})]).collect();
            let out = match (program, args) {
                ("niri", ["msg", "--json", "outputs"]) => {
                    let w = (1920.0 / *self.scale.borrow()).round() as u32;
                    json!({
                        "eDP-1": {"make":"N","model":"0x004D","serial":null,"current_mode":0,"modes":[{"width":1920,"height":1080,"refresh_rate":144000}],"logical":{"x":0,"y":0,"width":1920,"height":1080,"scale":1.0}},
                        "HDMI-A-1": {"vrr_supported":true,"vrr_enabled":*self.vrr.borrow(),"make":"ASUS","model":"VY249HGR","serial":"S9","current_mode":*self.mode.borrow(),"modes":modes,"logical":{"x":*self.x.borrow(),"y":0,"width":w,"height":1080,"scale":*self.scale.borrow()}},
                        "DP-3": {"make":"Off","model":"Off","serial":null,"current_mode":null,"modes":[],"logical":null},
                    })
                    .to_string()
                }
                ("niri", ["msg", "output", "HDMI-A-1", "mode", m]) => {
                    let m = Mode::parse(m).unwrap();
                    *self.mode.borrow_mut() = RATES.iter().position(|r| *r == m.mhz && m.width == 1920).unwrap_or(RATES.len());
                    String::new()
                }
                ("niri", ["msg", "output", "HDMI-A-1", "scale", s]) => {
                    *self.scale.borrow_mut() = s.parse().unwrap();
                    String::new()
                }
                ("niri", ["msg", "output", "HDMI-A-1", "position", "set", x, "0"]) => {
                    *self.x.borrow_mut() = x.parse().unwrap();
                    String::new()
                }
                ("niri", ["msg", "output", "HDMI-A-1", "vrr", v]) => {
                    *self.vrr.borrow_mut() = *v == "on";
                    String::new()
                }
                ("brightnessctl", ["get"]) => self.laptop.borrow().to_string(),
                ("brightnessctl", ["max"]) => "100".into(),
                ("brightnessctl", ["set", p]) => {
                    *self.laptop.borrow_mut() = p.trim_end_matches('%').parse().unwrap();
                    String::new()
                }
                ("ddcutil", _) if self.no_ddc => return Err(ActionError::Spawn { program: "ddcutil".into(), message: "none".into() }),
                ("ddcutil", ["detect", "--brief"]) => "Invalid display\n   I2C bus:          /dev/i2c-12\n   DRM connector:    card1-eDP-1\n\nDisplay 1\n   I2C bus:          /dev/i2c-16\n   DRM connector:    card2-HDMI-A-1\n   Monitor:          AUS:VY249HGR:S9\n".into(),
                ("ddcutil", ["--bus", "16", "getvcp", "10", "--brief"]) => format!("VCP 10 C {} 100\n", self.monitor.borrow()),
                ("ddcutil", ["--bus", "16", "--noverify", "setvcp", "10", p]) => {
                    *self.monitor.borrow_mut() = p.parse().unwrap();
                    String::new()
                }
                other => panic!("unexpected {other:?}"),
            };
            Ok(CmdOutput { status: Some(0), stdout: out, stderr: String::new() })
        }
    }

    fn at(d: &Desk) -> (u8, u8) {
        (*d.laptop.borrow(), *d.monitor.borrow())
    }

    fn file() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("p3r-desktop/displays.json");
        (t, p)
    }

    #[test]
    fn all_screens_are_dimmed_by_the_same_share_and_come_back_to_where_they_were() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        let d = Displays::new(path, &desk);
        d.probe().unwrap();
        assert_eq!(overall(&d.screens().unwrap()), Some(80), "the brightest is the overall brightness");
        d.want_overall(|_| 40).unwrap();
        d.send_lights().unwrap();
        assert_eq!(at(&desk), (40, 20), "half of each, not 40 off each");
        // Down to the bottom and up again in steps loses nothing to rounding.
        for _ in 0..12 {
            d.want_overall(|p| p.saturating_sub(5)).unwrap();
            d.send_lights().unwrap();
        }
        assert_eq!(at(&desk), (1, 1));
        d.want_overall(|_| 80).unwrap();
        d.send_lights().unwrap();
        assert_eq!(at(&desk), (80, 40));
        d.want_overall(|p| p + 40).unwrap();
        d.send_lights().unwrap();
        assert_eq!(at(&desk), (100, 50), "nothing goes over 100 and the share stays");
    }

    #[test]
    fn many_key_presses_send_the_last_brightness_only() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        let d = Displays::new(path, &desk);
        d.probe().unwrap();
        for _ in 0..6 {
            d.want_overall(|p| p - 5).unwrap();
        }
        for _ in 0..6 {
            d.send_lights().unwrap();
        }
        assert_eq!(at(&desk), (50, 25));
        assert_eq!(desk.said("ddcutil --bus 16 --noverify").len(), 1);
    }

    #[test]
    fn one_screen_alone_changes_how_far_they_are_apart() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        let d = Displays::new(path, &desk);
        d.probe().unwrap();
        let id = d.screens().unwrap()[1].id.clone();
        d.want_one(&id, 60).unwrap();
        d.send_lights().unwrap();
        assert_eq!(at(&desk), (80, 60));
        d.want_overall(|_| 40).unwrap();
        d.send_lights().unwrap();
        assert_eq!(at(&desk), (40, 30));
    }

    #[test]
    fn a_brightness_changed_elsewhere_is_taken_over() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        let d = Displays::new(path, &desk);
        d.probe().unwrap();
        d.want_overall(|_| 60).unwrap();
        d.send_lights().unwrap();
        *desk.laptop.borrow_mut() = 20;
        *desk.monitor.borrow_mut() = 90;
        d.probe().unwrap();
        let s = d.screens().unwrap();
        assert_eq!((s[0].percent(), s[1].percent()), (Some(20), Some(90)));
    }

    #[test]
    fn without_ddcutil_the_laptop_is_still_dimmed() {
        let (_t, path) = file();
        let desk = Desk { no_ddc: true, ..Desk::new(80, 40) };
        let d = Displays::new(path, &desk);
        d.probe().unwrap();
        assert_eq!(d.screens().unwrap()[1].level, None);
        assert_eq!(d.want_overall(|p| p - 5).unwrap(), Some(75));
        d.send_lights().unwrap();
        assert_eq!(at(&desk), (75, 40));
    }

    #[test]
    fn a_screen_lists_each_rate_once_and_the_one_in_use_among_them() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        let s = Displays::new(path, &desk).screens().unwrap();
        assert_eq!(s.len(), 2, "one that is switched off is not listed");
        assert_eq!((s[0].label.as_str(), s[1].label.as_str()), ("Laptop screen", "VY249HGR"));
        let hz: Vec<String> = s[1].rates((1920, 1080)).iter().map(Mode::rate_label).collect();
        assert_eq!(hz, ["60 Hz", "120 Hz"]);
        assert!(s[1].rates((1920, 1080)).contains(&s[1].mode.unwrap()));
        assert_eq!(s[1].sizes(), [(1280, 720), (1920, 1080)]);
        assert_eq!(s[1].scales((1920, 1080)), [100, 125, 150, 175, 200]);
        assert_eq!(s[1].scales((1280, 720)), [100, 125]);
        assert_eq!(s[1].nearest((1280, 720), 119_982).unwrap().mhz, 60_000);
        assert_eq!(RATES.map(|mhz| Mode { width: 1, height: 2, mhz }.to_niri())[2], "1x2@59.940");
    }

    #[test]
    fn a_kept_mode_is_restored_and_one_only_tried_is_not() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        let d = Displays::new(path, &desk);
        let fast = Mode { width: 1920, height: 1080, mhz: 119_982 };
        d.show_as("HDMI-A-1", Some(fast), 125).unwrap();
        assert_eq!((*desk.mode.borrow(), *desk.scale.borrow()), (0, 1.25));
        // Back at login, as if the machine had been switched off: nothing was kept.
        *desk.mode.borrow_mut() = 1;
        *desk.scale.borrow_mut() = 1.0;
        d.restore().unwrap();
        assert_eq!((*desk.mode.borrow(), *desk.scale.borrow()), (1, 1.0));
        let id = d.screens().unwrap()[1].id.clone();
        d.keep_mode(&id, Some(fast), 125).unwrap();
        d.restore().unwrap();
        assert_eq!((*desk.mode.borrow(), *desk.scale.borrow()), (0, 1.25));
        let n = desk.log.borrow().len();
        d.restore().unwrap();
        assert!(desk.log.borrow()[n..].iter().all(|l| l == "niri msg --json outputs" || l.starts_with("brightnessctl")), "nothing is set twice");
    }

    #[test]
    fn screens_in_a_row_stay_side_by_side() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        *desk.x.borrow_mut() = -1920;
        let d = Displays::new(path, &desk);
        // The monitor is on the left: when it gets narrower the laptop's screen has to follow; the stand-in cannot.
        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| d.show_as("HDMI-A-1", None, 150)));
        assert!(err.is_err());
        assert_eq!(desk.said("niri msg output eDP-1"), ["niri msg output eDP-1 position set -640 0"]);
    }

    #[test]
    fn the_night_light_is_kept_beside_the_screens() {
        let (_t, path) = file();
        let desk = Desk::new(80, 40);
        let d = Displays::new(path.clone(), &desk);
        assert_eq!(d.night(), Night::default());
        d.probe().unwrap();
        d.keep_night(Night { on: true, kelvin: 3500, from: 1140, until: 360 }).unwrap();
        assert_eq!(d.night(), Night { on: true, kelvin: 3500, from: 1140, until: 360 });
        assert!(d.screens().unwrap()[1].level.is_some());
        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(d.night(), Night::default());
    }

    #[test]
    fn a_rate_that_follows_the_picture_comes_back_after_a_login() {
        let ((_t, path), desk) = (file(), Desk::new(50, 50));
        let d = Displays::new(path, &desk);
        let screens = d.screens().unwrap();
        assert_eq!(screens.iter().map(|s| s.vrr).collect::<Vec<_>>(), [None, Some(false)]);
        d.set_vrr(&screens[1].id, true).unwrap();
        assert!(*desk.vrr.borrow());
        // The next login: niri starts without it, and nothing else was kept.
        *desk.vrr.borrow_mut() = false;
        d.restore().unwrap();
        assert!(*desk.vrr.borrow());
        assert!(d.set_vrr("gone", true).is_err());
    }

    #[test]
    fn the_light_is_warm_between_its_hours_over_midnight_too() {
        let n = |from, until| Night { on: true, from, until, ..Night::default() };
        let warm = |n: Night| [0, 5 * 60 + 59, 6 * 60, 12 * 60, 18 * 60 + 59, 19 * 60, 23 * 60 + 59].map(|m| n.warm_at(m));
        assert_eq!(warm(n(19 * 60, 6 * 60)), [true, true, false, false, false, true, true]);
        assert_eq!(warm(n(30, 6 * 60)), [false, true, false, false, false, false, false]);
        assert_eq!(warm(n(0, 0)), [true; 7], "the same hour twice is all day");
        assert_eq!(warm(Night { on: false, ..n(0, 0) }), [false; 7]);
        assert_eq!((n(1140, 360).hours(), n(5, 5).hours()), ("19:00 to 06:00".into(), "all day".into()));
    }
}
