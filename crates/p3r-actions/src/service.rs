//! One service of the user's systemd: what it uses, and what can be done with it. Its log is never read: it may hold
//! names, paths and addresses.
use crate::runner::{ActionError, CmdRunner};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServiceAct {
    Start,
    Stop,
    Restart,
}

impl ServiceAct {
    fn verb(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServiceFacts {
    pub active: bool,
    pub failed: bool,
    /// `running`, `exited`, `dead` and so on.
    pub state: String,
    /// How long it has been active.
    pub since_s: Option<u64>,
    pub pid: Option<u32>,
    pub memory: Option<u64>,
    pub cpu_s: Option<u64>,
    pub tasks: Option<u64>,
    /// How often systemd has started it again by itself.
    pub restarts: u64,
    /// `enabled`, `static`, `generated` and so on; empty when there is no file.
    pub starts: String,
    /// Why it ended: `success`, `exit-code`, `oom-kill` and so on.
    pub result: String,
}

/// The session ends, or the menu does, when one of these is restarted.
pub fn carries_session(unit: &str) -> bool {
    let name = unit.trim_end_matches(".service");
    matches!(name, "niri" | "dbus" | "dbus-broker" | "p3r" | "gnome-shell" | "sway" | "hyprland") || ["p3r-", "plasma-kwin", "wayland-wm@"].iter().any(|p| name.starts_with(p))
}

/// What `systemctl show` printed; `now` is the time in seconds since 1970.
pub fn parse_service(text: &str, now: u64) -> Option<ServiceFacts> {
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::trim);
    // systemd writes the largest number, or words, for what it does not know.
    let number = |key: &str| get(key)?.parse::<u64>().ok().filter(|n| *n != u64::MAX);
    let word = |key: &str| get(key).unwrap_or_default().to_string();
    let active = get("ActiveState")?;
    Some(ServiceFacts {
        active: matches!(active, "active" | "reloading" | "activating"),
        failed: active == "failed",
        state: word("SubState"),
        since_s: get("ActiveEnterTimestamp").filter(|_| active == "active").and_then(|t| t.strip_prefix('@')?.parse::<u64>().ok()).map(|t| now.saturating_sub(t)),
        pid: number("MainPID").filter(|n| *n > 0).and_then(|n| n.try_into().ok()),
        memory: number("MemoryCurrent"),
        cpu_s: number("CPUUsageNSec").map(|n| n / 1_000_000_000),
        tasks: number("TasksCurrent"),
        restarts: number("NRestarts").unwrap_or(0),
        starts: word("UnitFileState"),
        result: word("Result"),
    })
}

pub fn read_service(unit: &str, runner: &dyn CmdRunner) -> Option<ServiceFacts> {
    let keys = "ActiveState,SubState,UnitFileState,MainPID,MemoryCurrent,CPUUsageNSec,NRestarts,TasksCurrent,ActiveEnterTimestamp,Result";
    let out = runner.run_within(3, "systemctl", &["--user", "show", "--timestamp=unix", "-p", keys, "--", unit]).ok()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    parse_service(&out.stdout, now)
}

pub fn act_on_service(unit: &str, act: ServiceAct, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    if carries_session(unit) && act != ServiceAct::Start {
        return Err(ActionError::Parse("your session runs on this service".into()));
    }
    runner.run_within(30, "systemctl", &["--user", act.verb(), "--", unit]).map(|_| ())
}
