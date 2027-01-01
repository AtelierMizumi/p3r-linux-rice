//! The Stats page: what its rows and cards say, and where its keys have led. How it looks is in `stats_art.rs`.
//!
//! Each part of the machine has a member of the party: the row shows their profile, the card their portrait and number.
use crate::camp::{CampEvent, CampOutcome};
use p3r_actions::camp::StatusSnapshot;

/// Parts of the machine, each with a card of its own. The row after them is the power profile.
pub const VITALS: usize = 8;
pub const ROWS: usize = VITALS + 1;
pub const POWER: usize = VITALS;
/// An age at which everything has come to rest.
pub const AT_REST: f32 = 1e6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// The page has just opened.
    Enter,
    /// The cursor went from this row to another: the face in the glass changes.
    Face(usize),
    /// A card comes up.
    Open,
    /// From this card to another.
    Change(usize),
    /// The card goes and the list comes back.
    Close,
}

impl Move {
    /// Seconds until nothing moves any more.
    pub fn seconds(self) -> f32 {
        match self {
            Move::Enter => 0.9,
            Move::Face(_) => 0.35,
            Move::Open => 0.9,
            Move::Change(_) => 0.7,
            Move::Close => 1.0,
        }
    }
}

impl Move {
    /// Seconds after which a new portrait must be there.
    pub fn waits_at(self) -> Option<f32> {
        match self {
            Move::Open => Some(0.53),
            Move::Change(_) => Some(0.2),
            _ => None,
        }
    }
}

/// Seconds into [`Move::Close`] at which Makoto and the list are back.
pub const CLOSE_TURNS: f32 = 18.0 / 30.0;
/// Seconds into [`Move::Open`] at which he is gone.
pub const OPEN_TURNS: f32 = 4.0 / 30.0;
/// Seconds a line takes to its new length after a reading.
pub const EASE: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct StatsPage {
    card: bool,
    moved: Move,
    turns: u32,
    /// Seconds since the last move and since the last reading. The daemon sets them before it draws.
    pub age: f32,
    pub read_age: f32,
    /// How full the lines were before the last reading.
    before: [f32; VITALS],
    readings: u32,
}

impl Default for StatsPage {
    fn default() -> Self {
        Self { card: false, moved: Move::Enter, turns: 0, age: AT_REST, read_age: AT_REST, before: [0.0; VITALS], readings: 0 }
    }
}

impl StatsPage {
    pub fn on_card(&self) -> bool {
        self.card
    }

    pub fn moved(&self) -> Move {
        self.moved
    }

    /// Goes up with each move and each reading, for whoever keeps the time.
    pub fn turns(&self) -> u32 {
        self.turns
    }

    pub fn readings(&self) -> u32 {
        self.readings
    }

    /// The card is what is seen, and Makoto is not.
    pub fn shows_card(&self) -> bool {
        match self.moved {
            Move::Open => self.age >= OPEN_TURNS,
            Move::Close => self.age < CLOSE_TURNS,
            _ => self.card,
        }
    }

    fn go(&mut self, m: Move) {
        self.moved = m;
        self.turns += 1;
        // Until the daemon says otherwise this moment is the beginning.
        self.age = 0.0;
    }

    /// What a key does on the page. `None` leaves it to the keys every list has.
    pub(crate) fn key(&mut self, ev: CampEvent, selected: &mut usize) -> Option<CampOutcome> {
        let from = *selected;
        if !self.card {
            return match ev {
                CampEvent::Confirm | CampEvent::Mute if from < VITALS => {
                    self.card = true;
                    self.go(Move::Open);
                    Some(CampOutcome::None)
                }
                CampEvent::Left | CampEvent::Right if from < VITALS => Some(CampOutcome::None),
                _ => None,
            };
        }
        let to = match ev {
            CampEvent::Right | CampEvent::Down | CampEvent::NextTab => (from + 1) % VITALS,
            CampEvent::Left | CampEvent::Up | CampEvent::PrevTab => (from + VITALS - 1) % VITALS,
            CampEvent::First | CampEvent::PageUp => 0,
            CampEvent::Last | CampEvent::PageDown => VITALS - 1,
            CampEvent::JumpSlot(n) | CampEvent::SelectRow(n) if n < VITALS => n,
            CampEvent::Back => {
                self.card = false;
                self.go(Move::Close);
                from
            }
            _ => from,
        };
        if to != from {
            *selected = to;
            self.go(Move::Change(from));
        }
        Some(CampOutcome::None)
    }

    pub(crate) fn cursor_went(&mut self, from: usize) {
        self.go(Move::Face(from));
    }

    pub(crate) fn read_again(&mut self, old: &StatusSnapshot) {
        self.before = std::array::from_fn(|i| self.fill(i, vital(old, i).fill));
        self.readings += 1;
        self.read_age = 0.0;
    }

    /// The length of a line on its way to `now`.
    pub fn fill(&self, i: usize, now: f32) -> f32 {
        if self.readings == 0 {
            return now;
        }
        let t = 1.0 - (1.0 - (self.read_age / EASE).clamp(0.0, 1.0)).powi(3);
        self.before[i] + (now - self.before[i]) * t
    }
}

/// A value over a line on the card.
#[derive(Debug, Clone, PartialEq)]
pub struct Pool {
    pub value: String,
    pub label: &'static str,
    pub fill: f32,
}

/// What a row and a card say about one part of the machine. What this machine does not tell is left out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Vital {
    pub name: &'static str,
    pub value: Option<f32>,
    pub unit: &'static str,
    /// 0 to 1.
    pub fill: f32,
    pub bad: bool,
    /// Small print of the row.
    pub note: String,
    /// On the badge; `calm` draws it grey.
    pub word: &'static str,
    pub calm: bool,
    pub pools: Vec<Pool>,
    /// Name and value: the grey line, the white band, the black bar, and the last line.
    pub line: Option<(&'static str, String)>,
    pub head: Option<(&'static str, String, String)>,
    pub strip: Option<(&'static str, String)>,
    pub pairs: Vec<(&'static str, String)>,
}

fn share(a: f32, b: f32) -> f32 {
    if b > 0.0 { (a / b).clamp(0.0, 1.0) } else { 0.0 }
}

/// Bytes in the units people use, short enough for the card.
pub fn bytes(n: u64) -> String {
    let (mut v, mut unit) = (n as f64, 0);
    while v >= 999.5 && unit < 4 {
        v /= 1024.0;
        unit += 1;
    }
    let unit = ["B", "KiB", "MiB", "GiB", "TiB"][unit];
    if v < 10.0 && unit != "B" { format!("{v:.1} {unit}") } else { format!("{v:.0} {unit}") }
}

fn gib(mib: u64) -> f32 {
    mib as f32 / 1024.0
}

fn time_left(minutes: u32) -> String {
    if minutes >= 60 { format!("{}h {:02}m", minutes / 60, minutes % 60) } else { format!("{minutes}m") }
}

/// At most `most` letters.
fn short(s: &str, most: usize) -> String {
    if s.chars().count() <= most { s.into() } else { s.chars().take(most - 3).collect::<String>().trim_end().to_string() + "..." }
}

/// The name without what every processor says of itself.
pub(crate) fn model(s: &str) -> String {
    let s = s.replace("(R)", "").replace("(TM)", "").replace(" CPU", "").replace(" Processor", "");
    let s = s.split(" @ ").next().unwrap_or(&s);
    short(&s.split_whitespace().collect::<Vec<_>>().join(" "), 34)
}

/// Load of a part of the machine in words, and whether it is too much.
fn strain(pct: f32, busy: f32, bad: f32) -> (&'static str, bool) {
    if pct >= bad { ("STRAINED", true) } else if pct >= busy { ("BUSY", false) } else { ("STEADY", false) }
}

/// What is known of part `i`.
pub fn vital(s: &StatusSnapshot, i: usize) -> Vital {
    let mut v = told(s, i);
    if v.value.is_none() {
        let why = ["Nothing to read", "Nothing to read", "No sensor found", "Nothing to read", "Nothing to read", "Not connected", "No battery", "Not set up"][i];
        v.head.get_or_insert(("This machine", why.into(), String::new()));
    }
    v
}

fn told(s: &StatusSnapshot, i: usize) -> Vital {
    let m = &s.machine;
    let pool = |value: String, label, fill| Pool { value, label, fill };
    match i {
        0 => {
            let pct = s.cpu_pct as f32;
            let (word, bad) = strain(pct, 40.0, 85.0);
            let mut pools = vec![pool(if m.cores > 0 { format!("{:.1} of {}", s.load_avg[0], m.cores) } else { format!("{:.1}", s.load_avg[0]) }, "LOAD", share(s.load_avg[0], m.cores as f32))];
            pools.extend(m.clock_mhz.map(|(now, most)| pool(format!("{:.1} of {:.1}", now as f32 / 1000.0, most as f32 / 1000.0), "GHZ", share(now as f32, most as f32))));
            Vital {
                name: "Processor", value: Some(pct), unit: "%", fill: pct / 100.0, bad, word,
                note: format!("load {:.1}", s.load_avg[0]),
                pools,
                line: Some(("Model", model(&s.cpu_model))),
                head: m.busiest.as_ref().map(|(n, p)| ("Busiest", short(n, 15), format!("{p:.0}%"))),
                strip: Some(("Running for", s.uptime.clone())),
                pairs: [(m.cores, "Cores"), (m.tasks, "Tasks")].into_iter().filter(|p| p.0 > 0).map(|p| (p.1, p.0.to_string())).collect(),
                ..Default::default()
            }
        }
        1 => {
            let pct = s.mem_pct as f32;
            let (word, bad) = strain(pct, 60.0, 85.0);
            let total = s.mem_total_mib as f32;
            Vital {
                name: "Memory", value: Some(pct), unit: "%", fill: pct / 100.0, bad, word,
                note: format!("{:.1} of {:.1} GiB", gib(s.mem_used_mib), gib(s.mem_total_mib)),
                pools: vec![
                    pool(format!("{:.1} of {:.1}", gib(s.mem_used_mib), gib(s.mem_total_mib)), "GIB USED", share(s.mem_used_mib as f32, total)),
                    pool(format!("{:.1}", gib(m.cached_mib)), "GIB CACHED", share(m.cached_mib as f32, total)),
                ],
                line: Some(("Still free", format!("{:.1} GiB", gib(m.available_mib)))),
                head: m.biggest.as_ref().map(|(n, mib)| ("Biggest", short(n, 15), bytes(mib << 20))),
                strip: Some(("Shared", format!("{:.1} GiB", gib(m.shared_mib)))),
                pairs: vec![("Total", format!("{:.1} GiB", gib(s.mem_total_mib)))],
                ..Default::default()
            }
        }
        2 => {
            let t = m.package_c.or(s.temp_c);
            let most = m.crit_c.unwrap_or(100.0);
            let (word, bad) = t.map_or(("NO SENSOR", false), |t| if t >= 85.0 { ("TOO HOT", true) } else if t >= 65.0 { ("WARM", false) } else { ("COOL", false) });
            let mut pools: Vec<Pool> = t.map(|t| pool(format!("{t:.0} of {most:.0}"), "DEGREES", share(t, most))).into_iter().collect();
            pools.extend(m.fans.iter().max().map(|f| pool(f.to_string(), "FAN RPM", share(*f as f32, 6000.0))));
            Vital {
                name: "Heat", value: t, unit: "\u{b0}C", fill: t.map_or(0.0, |t| share(t, most)), bad, word, calm: t.is_none(),
                note: m.fans.iter().max().map(|f| if *f > 0 { format!("fan {f} rpm") } else { "fans stand still".into() }).unwrap_or_default(),
                pools,
                line: m.crit_c.map(|c| ("Shuts down at", format!("{c:.0} degrees"))),
                head: m.hottest.as_ref().map(|(n, c)| ("Hottest", n.clone(), format!("{c:.0}"))),
                strip: (!m.fans.is_empty()).then(|| ("Fans", m.fans.iter().map(u32::to_string).collect::<Vec<_>>().join(", ") + " rpm")),
                ..Default::default()
            }
        }
        3 => {
            let awake = m.gpu_awake_pct;
            let clock = s.gpu_mhz;
            let fill = awake.map(|p| p as f32 / 100.0).or(clock.map(|c| share(c.0 as f32, c.1 as f32))).unwrap_or(0.0);
            let (word, _) = strain(fill * 100.0, 40.0, 101.0);
            let mut pools: Vec<Pool> = clock.map(|(now, most)| pool(format!("{now} of {most}"), "MHZ", share(now as f32, most as f32))).into_iter().collect();
            pools.extend(awake.map(|p| pool(format!("{p}%"), "AWAKE", p as f32 / 100.0)));
            let known = awake.is_some() || clock.is_some();
            Vital {
                name: "Graphics", value: awake.map(f32::from).or(clock.map(|c| c.0 as f32)), unit: if awake.is_some() { "%" } else { "MHz" }, fill,
                word: if !known { "UNKNOWN" } else if fill < 0.05 { "ASLEEP" } else { word }, calm: !known || fill < 0.05,
                note: clock.map(|c| if c.0 == 0 { "clock stopped".into() } else { format!("{} MHz", c.0) }).unwrap_or_default(),
                pools,
                line: m.gpu_driver.as_ref().map(|d| ("Driver", d.clone())),
                head: known.then(|| ("Card", "Intel graphics".into(), String::new())),
                strip: clock.map(|c| ("Fastest", format!("{} MHz", c.1))),
                ..Default::default()
            }
        }
        4 => {
            let d = s.disks.first();
            let pct = d.map(|d| d.pct as f32);
            let (word, bad) = pct.map_or(("UNKNOWN", false), |p| if p >= 90.0 { ("FULL", true) } else if p >= 70.0 { ("FILLING UP", false) } else { ("ROOMY", false) });
            let pools = s.disks.iter().filter(|d| d.total_gib > 0.0).take(2).enumerate().filter(|(i, d)| *i == 0 || (d.used_gib, d.total_gib) != (s.disks[0].used_gib, s.disks[0].total_gib));
            Vital {
                name: "Storage", value: pct, unit: "%", fill: pct.unwrap_or(0.0) / 100.0, bad, word, calm: d.is_none(),
                note: d.map(|d| format!("{:.0} of {:.0} GiB", d.used_gib, d.total_gib)).unwrap_or_default(),
                pools: pools.map(|(i, d)| pool(format!("{:.0} of {:.0}", d.used_gib, d.total_gib), if i == 0 { "GIB USED" } else { "GIB HOME" }, share(d.used_gib, d.total_gib))).collect(),
                line: d.map(|d| ("Still free", format!("{:.0} GiB", d.total_gib - d.used_gib))),
                head: m.disk_device.as_ref().map(|n| ("System", short(n, 16), m.disk_fs.clone().unwrap_or_default())),
                strip: m.disk_rate.map(|r| ("At work", if r.0 + r.1 > 0 { format!("{}/s", bytes(r.0 + r.1)) } else { "no".into() })),
                pairs: m.disk_rate.map(|r| vec![("Read", format!("{}/s", bytes(r.0))), ("Write", format!("{}/s", bytes(r.1)))]).unwrap_or_default(),
                ..Default::default()
            }
        }
        5 => {
            let n = m.net.as_ref();
            // A line that fills at 1 KiB, 100 KiB and 10 MiB a second in equal steps: rates have no natural end.
            let level = |b: u64| ((b.max(1) as f32).log10() / 8.0).clamp(0.0, 1.0);
            let rate = n.map(|n| n.down + n.up);
            let (v, unit) = match rate.unwrap_or(0) {
                r if r >= 1 << 20 => (r as f32 / (1 << 20) as f32, "MiB/s"),
                r => (r as f32 / 1024.0, "KiB/s"),
            };
            let word = match rate { None => "OFFLINE", Some(r) if r >= 1 << 20 => "BUSY", Some(r) if r >= 1 << 10 => "ONLINE", _ => "QUIET" };
            Vital {
                name: "Network", value: n.map(|_| v), unit, fill: rate.map_or(0.0, level), word, calm: n.is_none(),
                note: n.map(|n| n.device.clone()).unwrap_or_default(),
                pools: n.map(|n| vec![pool(bytes(n.down), "DOWN A SECOND", level(n.down)), pool(bytes(n.up), "UP A SECOND", level(n.up))]).unwrap_or_default(),
                line: n.map(|_| ("Since", format!("the start, {} ago", s.uptime))),
                head: n.map(|n| ("Device", short(&n.device, 15), String::new())),
                strip: n.map(|n| ("In all", bytes(n.received + n.sent))),
                pairs: n.map(|n| vec![("Received", bytes(n.received)), ("Sent", bytes(n.sent))]).unwrap_or_default(),
                ..Default::default()
            }
        }
        6 => {
            let b = m.battery.as_ref();
            let pct = s.battery_pct.map(f32::from);
            let charging = s.battery_status == "Charging";
            let bad = !charging && pct.is_some_and(|p| p <= 20.0);
            let health = b.map(|b| share(b.full_wh, b.design_wh) * 100.0);
            Vital {
                name: "Battery", value: pct, unit: "%", fill: pct.unwrap_or(0.0) / 100.0, bad, calm: pct.is_none(),
                word: if pct.is_none() { "PLUGGED IN" } else if charging { "CHARGING" } else if bad { "LOW" } else if s.battery_status == "Discharging" { "IN USE" } else if s.battery_status == "Full" { "CHARGED" } else { "PLUGGED IN" },
                note: if pct.is_some() { s.battery_status.to_lowercase() } else { String::new() },
                pools: b.map(|b| vec![pool(format!("{:.0} of {:.0}", b.now_wh, b.full_wh), "WATT HOURS", share(b.now_wh, b.full_wh)), pool(format!("{:.0}%", health.unwrap_or(0.0)), "HEALTH", health.unwrap_or(0.0) / 100.0)]).unwrap_or_default(),
                line: b.map(|b| ("When new", format!("{:.0} watt hours", b.design_wh))),
                head: b.and_then(|b| b.minutes).map(|t| (if charging { "Full in" } else { "Lasts" }, time_left(t), String::new())).or(pct.map(|_| ("Power", if charging || s.battery_status != "Discharging" { "From the wall".into() } else { "From the battery".into() }, String::new()))),
                strip: b.and_then(|b| b.watts).map(|w| (if charging { "Charging with" } else { "Drawing" }, format!("{w:.1} W"))),
                pairs: b.and_then(|b| b.cycles).map(|c| vec![("Cycles", c.to_string())]).unwrap_or_default(),
                ..Default::default()
            }
        }
        _ => {
            let on = s.swap_total_mib > 0;
            let pct = share(s.swap_used_mib as f32, s.swap_total_mib as f32) * 100.0;
            let (word, bad) = strain(pct, 40.0, 85.0);
            let free = s.swap_total_mib.saturating_sub(s.swap_used_mib);
            Vital {
                name: "Swap", value: on.then_some(pct), unit: "%", fill: pct / 100.0, bad, word: if on { word } else { "NOT SET UP" }, calm: !on,
                note: if on { format!("{:.1} of {:.1} GiB", gib(s.swap_used_mib), gib(s.swap_total_mib)) } else { String::new() },
                pools: if on { vec![pool(format!("{:.1} of {:.1}", gib(s.swap_used_mib), gib(s.swap_total_mib)), "GIB USED", pct / 100.0)] } else { vec![] },
                line: on.then(|| ("Still free", format!("{:.1} GiB", gib(free)))),
                head: m.swap_device.as_ref().filter(|_| on).map(|d| ("Kept on", short(d, 15), if d.starts_with("zram") { "in memory".into() } else { String::new() })),
                strip: m.swap_rate.filter(|_| on).map(|r| ("At work", if r.0 + r.1 > 0 { format!("{}/s", bytes(r.0 + r.1)) } else { "no".into() })),
                pairs: m.swap_rate.filter(|_| on).map(|r| vec![("In", format!("{}/s", bytes(r.0))), ("Out", format!("{}/s", bytes(r.1)))]).unwrap_or_default(),
                ..Default::default()
            }
        }
    }
}
