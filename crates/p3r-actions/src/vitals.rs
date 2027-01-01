//! Live readings of the Stats page. Rates come from two samples of the kernel's counters. Only files that the kernel
//! answers from memory are read: no program is started, and a card of another maker or one that sleeps is left alone.
use crate::settings::find_battery_dir;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Linux reports processor time in hundredths of a second to programs, whatever the kernel uses inside.
const TICKS_PER_SECOND: f32 = 100.0;
const PAGE: u64 = 4096;
const SECTOR: u64 = 512;
/// Two samples closer than this say little.
const SHORTEST: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq)]
pub struct Net {
    pub device: String,
    /// Bytes a second.
    pub down: u64,
    pub up: u64,
    /// Bytes since the machine started.
    pub received: u64,
    pub sent: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    pub now_wh: f32,
    pub full_wh: f32,
    pub design_wh: f32,
    pub watts: Option<f32>,
    pub cycles: Option<u32>,
    /// Until empty, or until full while charging.
    pub minutes: Option<u32>,
}

/// What the machine is doing now. A reading this machine does not give is `None` or empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Machine {
    pub cpu_pct: Option<u8>,
    pub cores: usize,
    /// Mean clock of the cores now, and the highest any core reaches.
    pub clock_mhz: Option<(u32, u32)>,
    /// The program that works most, in percent of one core.
    pub busiest: Option<(String, f32)>,
    pub tasks: usize,
    pub cached_mib: u64,
    pub available_mib: u64,
    pub shared_mib: u64,
    /// The program with the most memory of its own, in MiB.
    pub biggest: Option<(String, u64)>,
    pub package_c: Option<f32>,
    pub crit_c: Option<f32>,
    pub hottest: Option<(String, f32)>,
    /// Turns a minute.
    pub fans: Vec<u32>,
    pub gpu_awake_pct: Option<u8>,
    pub gpu_driver: Option<String>,
    pub disk_device: Option<String>,
    pub disk_fs: Option<String>,
    /// Bytes read and written a second.
    pub disk_rate: Option<(u64, u64)>,
    pub net: Option<Net>,
    pub battery: Option<Battery>,
    pub swap_device: Option<String>,
    /// Bytes brought back and put away a second.
    pub swap_rate: Option<(u64, u64)>,
}

#[derive(Debug, Clone)]
struct Process {
    name: String,
    ticks: u64,
    own_pages: u64,
}

/// The counters at one moment.
#[derive(Debug, Clone, Default)]
pub struct Sample {
    /// Working and all processor time.
    cpu: Option<(u64, u64)>,
    cores: usize,
    processes: HashMap<u32, Process>,
    disk: Option<(u64, u64)>,
    swap: Option<(u64, u64)>,
    net: Vec<(String, u64, u64)>,
    rc6_ms: Option<u64>,
}

fn text(p: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn number<T: std::str::FromStr>(p: impl AsRef<Path>) -> Option<T> {
    text(p)?.parse().ok()
}

fn dir(p: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    v
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn field(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse().ok())
}

/// The name stands in brackets and may hold spaces and brackets itself.
fn process(dir: &Path) -> Option<Process> {
    let stat = text(dir.join("stat"))?;
    let (name, rest) = (stat.get(stat.find('(')? + 1..stat.rfind(')')?)?, stat.get(stat.rfind(')')? + 1..)?);
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks = f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?;
    let statm = text(dir.join("statm")).unwrap_or_default();
    let pages: Vec<u64> = statm.split_whitespace().take(3).filter_map(|v| v.parse().ok()).collect();
    let own_pages = pages.get(1).zip(pages.get(2)).map_or(0, |(all, shared)| all.saturating_sub(*shared));
    Some(Process { name: name.to_string(), ticks, own_pages })
}

/// A disk itself: no part of one, and no layer that passes the same bytes on.
fn is_whole_disk(name: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(rest) = name.strip_prefix("nvme").or_else(|| name.strip_prefix("mmcblk")) {
        return !rest.contains('p');
    }
    ["sd", "vd", "hd"].iter().any(|p| name.starts_with(p)) && !digits(&name[name.len() - 1..])
}

/// The Intel card. The file of a card of another maker is never opened.
fn intel_card(sys: &Path) -> Option<PathBuf> {
    dir(sys.join("class/drm")).into_iter().filter(|c| !file_name(c).contains('-')).find(|c| text(c.join("device/vendor")).as_deref() == Some("0x8086"))
}

impl Sample {
    pub fn take(proc: &Path, sys: &Path) -> Self {
        let stat = text(proc.join("stat")).unwrap_or_default();
        let times: Vec<u64> = stat.lines().next().filter(|l| l.starts_with("cpu ")).into_iter().flat_map(|l| l.split_whitespace().skip(1).take(8).filter_map(|v| v.parse().ok())).collect();
        let all: u64 = times.iter().sum();
        let idle: u64 = times.iter().skip(3).take(2).sum();
        let disks = text(proc.join("diskstats")).unwrap_or_default();
        let disk = disks.lines().filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (is_whole_disk(f.get(2)?)).then_some(())?;
            Some((f.get(5)?.parse::<u64>().ok()? * SECTOR, f.get(9)?.parse::<u64>().ok()? * SECTOR))
        });
        let vm = text(proc.join("vmstat")).unwrap_or_default();
        Self {
            cpu: (times.len() >= 4).then_some((all - idle, all)),
            cores: stat.lines().filter(|l| l.starts_with("cpu") && !l.starts_with("cpu ")).count(),
            processes: dir(proc).iter().filter_map(|d| Some((file_name(d).parse().ok()?, process(d)?))).collect(),
            disk: disk.reduce(|a, b| (a.0 + b.0, a.1 + b.1)),
            swap: field(&vm, "pswpin ").zip(field(&vm, "pswpout ")).map(|(i, o)| (i * PAGE, o * PAGE)),
            net: dir(sys.join("class/net"))
                .iter()
                .filter(|d| d.join("device").exists())
                .filter_map(|d| Some((file_name(d), number(d.join("statistics/rx_bytes"))?, number(d.join("statistics/tx_bytes"))?)))
                .collect(),
            rc6_ms: intel_card(sys).and_then(|c| number(c.join("gt/gt0/rc6_residency_ms"))),
        }
    }
}

impl Machine {
    /// Readings now, with the rates of the `secs` seconds between two samples.
    pub fn between(proc: &Path, sys: &Path, a: &Sample, b: &Sample, secs: f32) -> Self {
        let per_second = |from: u64, to: u64| if secs > 0.0 { (to.saturating_sub(from) as f32 / secs) as u64 } else { 0 };
        let pair = |from: Option<(u64, u64)>, to: Option<(u64, u64)>| from.zip(to).map(|(f, t)| (per_second(f.0, t.0), per_second(f.1, t.1)));
        let mem = text(proc.join("meminfo")).unwrap_or_default();
        let mib = |key: &str| field(&mem, key).unwrap_or(0) / 1024;
        let (package_c, crit_c, hottest, fans) = heat(sys);
        let root = text(proc.join("mounts")).unwrap_or_default().lines().find_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f.get(1) == Some(&"/")).then(|| (disk_name(f[0]), f.get(2).unwrap_or(&"").to_string()))
        });
        let card = intel_card(sys);
        Self {
            cpu_pct: a.cpu.zip(b.cpu).filter(|(a, b)| b.1 > a.1).map(|(a, b)| (b.0.saturating_sub(a.0) as f32 / (b.1 - a.1) as f32 * 100.0).round().min(100.0) as u8),
            cores: b.cores,
            clock_mhz: clock(sys),
            busiest: top(proc, b, |pid, p| p.ticks.saturating_sub(a.processes.get(&pid).map_or(p.ticks, |q| q.ticks))).filter(|_| secs > 0.0).map(|(n, t)| (n, t as f32 / TICKS_PER_SECOND / secs * 100.0)),
            tasks: b.processes.len(),
            cached_mib: mib("Cached:"),
            available_mib: mib("MemAvailable:"),
            shared_mib: mib("Shmem:"),
            biggest: top(proc, b, |_, p| p.own_pages).map(|(n, pages)| (n, pages * PAGE / (1 << 20))),
            package_c,
            crit_c,
            hottest,
            fans,
            gpu_awake_pct: a.rc6_ms.zip(b.rc6_ms).filter(|_| secs > 0.0).map(|(a, b)| (100.0 - b.saturating_sub(a) as f32 / (secs * 10.0)).round().clamp(0.0, 100.0) as u8),
            gpu_driver: card.and_then(|c| std::fs::read_link(c.join("device/driver")).ok()).map(|d| file_name(&d)),
            disk_rate: pair(a.disk, b.disk),
            disk_device: root.as_ref().map(|r| r.0.clone()),
            disk_fs: root.map(|r| r.1),
            net: net(a, b, per_second),
            battery: battery(sys),
            swap_device: text(proc.join("swaps")).unwrap_or_default().lines().nth(1).and_then(|l| Some(l.split_whitespace().next()?.rsplit('/').next()?.to_string())),
            swap_rate: pair(a.swap, b.swap),
        }
    }
}

/// An encrypted disk is named after its identifier, which says nothing and is nobody else's business.
fn disk_name(source: &str) -> String {
    let name = source.rsplit('/').next().unwrap_or(source);
    if name.starts_with("luks-") { "encrypted disk".into() } else { name.to_string() }
}

/// The device that has carried the most since the machine started is the one in use.
fn net(a: &Sample, b: &Sample, per_second: impl Fn(u64, u64) -> u64) -> Option<Net> {
    let (device, received, sent) = b.net.iter().max_by_key(|n| n.1 + n.2)?.clone();
    let (_, rx, tx) = a.net.iter().find(|n| n.0 == device).cloned().unwrap_or((String::new(), received, sent));
    Some(Net { down: per_second(rx, received), up: per_second(tx, sent), device, received, sent })
}

/// The program with the most of something, all its processes together.
fn top(proc: &Path, s: &Sample, of: impl Fn(u32, &Process) -> u64) -> Option<(String, u64)> {
    let mut sums: HashMap<&str, (u64, u64, u32)> = HashMap::new();
    for (pid, p) in &s.processes {
        let n = of(*pid, p);
        let e = sums.entry(&p.name).or_insert((0, 0, *pid));
        e.0 += n;
        if (n, *pid) > (e.1, e.2) {
            (e.1, e.2) = (n, *pid);
        }
    }
    let (name, (n, _, pid)) = sums.into_iter().filter(|(_, v)| v.0 > 0).max_by(|a, b| (a.1 .0, b.0).cmp(&(b.1 .0, a.0)))?;
    // Helpers of a browser carry names such as "Isolated Web Co"; the file they run from says whose they are.
    let file = std::fs::read_link(proc.join(pid.to_string()).join("exe")).ok().map(|f| file_name(&f).trim_end_matches(" (deleted)").to_string());
    Some((file.filter(|f| !f.is_empty() && !f.starts_with("python")).unwrap_or_else(|| name.to_string()), n))
}

fn clock(sys: &Path) -> Option<(u32, u32)> {
    let cores = dir(sys.join("devices/system/cpu"));
    let khz = |f: &str| cores.iter().filter_map(|c| number::<u32>(c.join("cpufreq").join(f))).collect::<Vec<_>>();
    let (now, most) = (khz("scaling_cur_freq"), khz("cpuinfo_max_freq"));
    (!now.is_empty()).then(|| (now.iter().map(|v| *v as u64).sum::<u64>() / now.len() as u64 / 1000) as u32).zip(most.into_iter().max().map(|v| v / 1000))
}

type Heat = (Option<f32>, Option<f32>, Option<(String, f32)>, Vec<u32>);

fn heat(sys: &Path) -> Heat {
    let (mut package, mut crit, mut hottest, mut fans) = (None, None, None::<(String, f32)>, Vec::new());
    for h in dir(sys.join("class/hwmon")) {
        // Asking a sleeping device for its heat would wake it; a card of NVIDIA is never asked.
        let asleep = text(h.join("device/power/runtime_status")).as_deref() == Some("suspended");
        if asleep || text(h.join("device/vendor")).as_deref() == Some("0x10de") {
            continue;
        }
        let name = text(h.join("name")).unwrap_or_default();
        let part = match name.as_str() {
            "coretemp" | "k10temp" | "zenpower" => "Processor",
            "nvme" => "NVMe drive",
            "drivetemp" => "Drive",
            "acpitz" => "Mainboard",
            n if n.starts_with("iwl") || n.starts_with("mt7") || n.starts_with("ath") => "Wireless card",
            n if n.starts_with("BAT") => "Battery",
            _ => "Inside the case",
        };
        for f in dir(&h) {
            let file = file_name(&f);
            if file.starts_with("temp") && file.ends_with("_input") {
                let Some(c) = number::<f32>(&f).map(|m| m / 1000.0).filter(|c| (1.0..150.0).contains(c)) else { continue };
                if part == "Processor" && package.is_none() {
                    package = Some(c);
                    crit = number::<f32>(h.join(file.replace("_input", "_crit"))).map(|m| m / 1000.0);
                }
                if hottest.as_ref().is_none_or(|(_, most)| c > *most) {
                    hottest = Some((part.to_string(), c));
                }
            } else if file.starts_with("fan") && file.ends_with("_input") {
                fans.extend(number::<u32>(&f));
            }
        }
    }
    (package, crit, hottest, fans)
}

fn battery(sys: &Path) -> Option<Battery> {
    let b = find_battery_dir(sys)?;
    let micro = |f: &str| number::<f32>(b.join(f)).map(|v| v / 1e6);
    let volts = micro("voltage_now");
    // Some batteries count energy, others charge.
    let wh = |f: &str| micro(&format!("energy_{f}")).or_else(|| Some(micro(&format!("charge_{f}"))? * volts?));
    let (now_wh, full_wh, design_wh) = (wh("now")?, wh("full")?, wh("full_design")?);
    let watts = micro("power_now").or_else(|| Some(micro("current_now")? * volts?)).map(f32::abs).filter(|w| *w > 0.05);
    let left = match text(b.join("status")).as_deref() {
        Some("Discharging") => Some(now_wh),
        Some("Charging") => Some((full_wh - now_wh).max(0.0)),
        _ => None,
    };
    Some(Battery { now_wh, full_wh, design_wh, watts, cycles: number(b.join("cycle_count")).filter(|c| *c > 0), minutes: left.zip(watts).map(|(l, w)| (l / w * 60.0).round() as u32) })
}

/// Keeps the last sample, so that each reading covers the time since the one before.
pub struct Meter {
    proc: PathBuf,
    sys: PathBuf,
    last: (Instant, Sample),
}

impl Meter {
    pub fn new(proc: &Path, sys: &Path) -> Self {
        Self { proc: proc.to_path_buf(), sys: sys.to_path_buf(), last: (Instant::now(), Sample::take(proc, sys)) }
    }

    pub fn read(&mut self) -> Machine {
        std::thread::sleep(SHORTEST.saturating_sub(self.last.0.elapsed()));
        let now = (Instant::now(), Sample::take(&self.proc, &self.sys));
        let m = Machine::between(&self.proc, &self.sys, &self.last.1, &now.1, now.0.duration_since(self.last.0).as_secs_f32());
        self.last = now;
        m
    }

    pub fn proc_root(&self) -> &Path {
        &self.proc
    }

    pub fn sys_root(&self) -> &Path {
        &self.sys
    }
}
