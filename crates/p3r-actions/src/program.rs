//! What one program uses, with everything it has started. Only the kernel's own files are read, and never the command
//! line: it may hold an address or a password.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

const TICKS_PER_SECOND: f32 = 100.0;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProgramUse {
    /// The program with what it has started.
    pub processes: usize,
    pub memory_mib: u64,
    pub memory_total_mib: u64,
    pub swap_mib: u64,
    pub swap_total_mib: u64,
    /// Of the whole machine. `None` until there are two samples.
    pub cpu_pct: Option<f32>,
    /// Open files of the program itself, and how many it may have.
    pub files: Option<(u64, u64)>,
    pub age_s: u64,
    pub machine_s: u64,
}

/// A value and how much of its real end that is.
#[derive(Debug, Clone, PartialEq)]
pub struct Meter {
    pub value: String,
    pub fill: f32,
}

fn mib(n: u64) -> String {
    if n >= 1024 { format!("{:.1} GB", n as f32 / 1024.0) } else { format!("{n} MB") }
}

/// Short, for a number that is looked at and not worked with.
pub fn span(s: u64) -> String {
    match s {
        0..=59 => format!("{s} s"),
        60..=3599 => format!("{} min", s / 60),
        3600..=86_399 => format!("{}h {:02}m", s / 3600, s / 60 % 60),
        _ => format!("{}d {}h", s / 86_400, s / 3600 % 24),
    }
}

impl ProgramUse {
    /// On the way from these readings to `to`, 0 to 1, for numbers that run.
    pub fn towards(&self, to: &Self, t: f32) -> Self {
        let n = |a: u64, b: u64| (a as f64 + (b as f64 - a as f64) * f64::from(t)).round() as u64;
        Self {
            memory_mib: n(self.memory_mib, to.memory_mib),
            swap_mib: n(self.swap_mib, to.swap_mib),
            cpu_pct: to.cpu_pct.map(|b| self.cpu_pct.unwrap_or(0.0) * (1.0 - t) + b * t),
            files: to.files.map(|(b, most)| (n(self.files.map_or(0, |f| f.0), b), most)),
            age_s: n(self.age_s, to.age_s),
            ..to.clone()
        }
    }

    /// Memory, processor, swap, open files and age.
    pub fn meters(&self) -> [Meter; 5] {
        let of = |a: u64, b: u64| if b == 0 { 0.0 } else { (a as f32 / b as f32).min(1.0) };
        let m = |value, fill| Meter { value, fill };
        [
            m(mib(self.memory_mib), of(self.memory_mib, self.memory_total_mib)),
            self.cpu_pct.map_or(m("...".into(), 0.0), |p| m(if p < 9.95 { format!("{p:.1}%") } else { format!("{p:.0}%") }, (p / 100.0).min(1.0))),
            if self.swap_total_mib == 0 { m("none".into(), 0.0) } else { m(mib(self.swap_mib), of(self.swap_mib, self.swap_total_mib)) },
            self.files.map_or(m("n/a".into(), 0.0), |(n, most)| m(n.to_string(), of(n, most))),
            m(span(self.age_s), of(self.age_s, self.machine_s)),
        ]
    }
}

fn field(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse().ok())
}

struct Stat {
    parent: u32,
    ticks: u64,
    started: u64,
}

fn stat(dir: &Path) -> Option<Stat> {
    let text = std::fs::read_to_string(dir.join("stat")).ok()?;
    // The name stands in brackets and may hold spaces and brackets itself.
    let f: Vec<&str> = text.get(text.rfind(')')? + 1..)?.split_whitespace().collect();
    Some(Stat { parent: f.get(1)?.parse().ok()?, ticks: f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?, started: f.get(19)?.parse().ok()? })
}

/// Reads one program again and again.
pub struct ProgramMeter {
    proc: PathBuf,
    pid: u32,
    last: Option<(Instant, HashMap<u32, u64>)>,
}

impl ProgramMeter {
    pub fn new(proc: &Path, pid: u32) -> Self {
        Self { proc: proc.into(), pid, last: None }
    }

    /// `None` when the program is gone, or when the window belongs to the bridge for X11 and not to its program.
    pub fn read(&mut self) -> Option<ProgramUse> {
        let text = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default();
        let own = self.proc.join(self.pid.to_string());
        let name = text(own.join("comm"));
        if name.is_empty() || ["xwayland", "Xwayland"].iter().any(|n| name.starts_with(n)) {
            return None;
        }
        let all: HashMap<u32, Stat> = std::fs::read_dir(&self.proc).ok()?.flatten().filter_map(|e| Some((e.file_name().to_str()?.parse().ok()?, stat(&e.path())?))).collect();
        let started = all.get(&self.pid)?.started;
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        all.iter().for_each(|(pid, s)| children.entry(s.parent).or_default().push(*pid));
        let mut family = vec![self.pid];
        let mut i = 0;
        while let Some(pid) = family.get(i).copied() {
            let more: Vec<u32> = children.get(&pid).into_iter().flatten().filter(|c| !family.contains(c)).copied().collect();
            family.extend(more);
            i += 1;
        }
        let (mut memory, mut swap) = (0, 0);
        for pid in &family {
            // Shared pages are counted once among all who share them. Another owner's process does not say.
            let roll = text(self.proc.join(pid.to_string()).join("smaps_rollup"));
            memory += field(&roll, "Pss:").unwrap_or(0);
            swap += field(&roll, "SwapPss:").unwrap_or(0);
        }
        let cores = text(self.proc.join("stat")).lines().filter(|l| l.starts_with("cpu") && !l.starts_with("cpu ")).count().max(1);
        let now = (Instant::now(), family.iter().map(|p| (*p, all[p].ticks)).collect::<HashMap<_, _>>());
        let cpu_pct = self.last.as_ref().and_then(|(then, before)| {
            let secs = now.0.duration_since(*then).as_secs_f32();
            // Work done by a process that has come since counts from its beginning.
            let ticks: u64 = now.1.iter().map(|(p, t)| t.saturating_sub(before.get(p).copied().unwrap_or(0))).sum();
            (secs > 0.05).then(|| (ticks as f32 / TICKS_PER_SECOND / secs / cores as f32 * 100.0).min(100.0))
        });
        self.last = Some(now);
        let mem = text(self.proc.join("meminfo"));
        let files = std::fs::read_dir(own.join("fd")).ok().map(|d| d.count() as u64);
        let most = text(own.join("limits")).lines().find_map(|l| l.strip_prefix("Max open files")?.split_whitespace().next()?.parse::<u64>().ok());
        let machine_s = text(self.proc.join("uptime")).split('.').next().and_then(|s| s.parse().ok()).unwrap_or(0);
        Some(ProgramUse {
            processes: family.len(),
            memory_mib: memory / 1024,
            memory_total_mib: field(&mem, "MemTotal:").unwrap_or(0) / 1024,
            swap_mib: swap / 1024,
            swap_total_mib: field(&mem, "SwapTotal:").unwrap_or(0) / 1024,
            cpu_pct,
            files: files.zip(most),
            age_s: u64::saturating_sub(machine_s, started / TICKS_PER_SECOND as u64),
            machine_s,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn process(root: &Path, pid: u32, name: &str, parent: u32, ticks: u64, pss_kb: u64) {
        let d = root.join(pid.to_string());
        fs::create_dir_all(d.join("fd")).unwrap();
        fs::write(d.join("comm"), format!("{name}\n")).unwrap();
        fs::write(d.join("stat"), format!("{pid} ({name} (x) y) S {parent} 0 0 0 0 0 0 0 0 0 {ticks} 0 0 0 20 0 1 0 50000 0 0")).unwrap();
        fs::write(d.join("smaps_rollup"), format!("0-1 ---p\nRss: 9999999 kB\nPss: {pss_kb} kB\nSwapPss: 2048 kB\n")).unwrap();
        fs::write(d.join("limits"), "Limit  Soft Limit  Hard Limit  Units\nMax open files            1024                 524288               files\n").unwrap();
    }

    fn machine() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let p = t.path();
        fs::write(p.join("stat"), "cpu  1 1 1 1\ncpu0 1 1 1 1\ncpu1 1 1 1 1\n").unwrap();
        fs::write(p.join("meminfo"), "MemTotal: 16777216 kB\nSwapTotal: 8388608 kB\n").unwrap();
        fs::write(p.join("uptime"), "1000.50 3.0\n").unwrap();
        process(p, 10, "browser", 1, 100, 1_048_576);
        process(p, 11, "tab", 10, 0, 524_288);
        process(p, 12, "helper of tab", 11, 0, 524_288);
        process(p, 20, "other", 1, 0, 4_000_000);
        fs::write(p.join("10/fd/0"), "").unwrap();
        fs::write(p.join("10/fd/1"), "").unwrap();
        t
    }

    #[test]
    fn a_program_is_counted_with_all_it_has_started_and_nobody_else() {
        let t = machine();
        let mut m = ProgramMeter::new(t.path(), 10);
        let u = m.read().unwrap();
        assert_eq!((u.processes, u.memory_mib, u.swap_mib, u.files), (3, 2048, 6, Some((2, 1024))));
        assert_eq!((u.age_s, u.machine_s, u.cpu_pct), (500, 1000, None), "the processor takes two samples");
        assert_eq!(u.meters().map(|m| m.value), ["2.0 GB", "...", "6 MB", "2", "8 min"].map(String::from));
        assert!((u.meters()[0].fill - 0.125).abs() < 1e-4 && u.meters()[4].fill == 0.5);
        process(t.path(), 11, "tab", 10, 10, 0);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let pct = m.read().unwrap().cpu_pct.unwrap();
        // A tenth of a second of work in at least a tenth of a second, on one of two cores.
        assert!(pct > 1.0 && pct <= 50.0, "{pct}");
    }

    #[test]
    fn what_is_gone_or_hidden_behind_the_x11_bridge_is_not_known() {
        let t = machine();
        process(t.path(), 30, "xwayland-satell", 1, 0, 1);
        assert_eq!(ProgramMeter::new(t.path(), 30).read(), None);
        assert_eq!(ProgramMeter::new(t.path(), 99).read(), None);
    }

    #[test]
    fn a_machine_without_swap_says_none() {
        let u = ProgramUse { swap_total_mib: 0, ..Default::default() };
        assert_eq!(u.meters()[2], Meter { value: "none".into(), fill: 0.0 });
    }
}
