//! Desktop settings backends: audio, display, network, power profiles, and input.
use crate::displays::{overall, Displays, Night, Screen};
use crate::runner::{ActionError, CmdRunner};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioState {
    pub volume_pct: u8,
    pub muted: bool,
    pub sink_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisplayState {
    /// All screens together: that of the brightest.
    pub brightness_pct: Option<u8>,
    pub outputs: Vec<String>,
    pub screens: Vec<Screen>,
    pub night: Night,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkState {
    pub wifi_enabled: Option<bool>,
    pub active_connections: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerState {
    pub profile: Option<String>,
    pub choices: Vec<String>,
    pub battery_summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputState {
    pub ime_status: String,
    pub keyboard_layout: String,
}

pub fn read_audio(runner: &dyn CmdRunner) -> Result<AudioState, ActionError> {
    let vol_out = runner.run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])?;
    let (volume_pct, muted) = parse_wpctl_volume(&vol_out.stdout)?;

    let sink_name = match runner.run("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"]) {
        Ok(inspect_out) => {
            parse_wpctl_sink_name(&inspect_out.stdout).unwrap_or_else(|| "Default Audio Sink".into())
        }
        Err(_) => "Default Audio Sink".into(),
    };

    Ok(AudioState {
        volume_pct,
        muted,
        sink_name,
    })
}

fn parse_wpctl_volume(stdout: &str) -> Result<(u8, bool), ActionError> {
    let trimmed = stdout.trim();
    let rest = trimmed
        .strip_prefix("Volume:")
        .ok_or_else(|| ActionError::Parse(format!("unexpected wpctl volume output: {trimmed:?}")))?;
    let mut parts = rest.split_whitespace();
    let val_str = parts
        .next()
        .ok_or_else(|| ActionError::Parse("missing volume value from wpctl".into()))?;
    let val: f64 = val_str
        .parse()
        .map_err(|_| ActionError::Parse(format!("invalid wpctl volume value: {val_str:?}")))?;
    if val_str.starts_with('-') || !val.is_finite() || val < 0.0 {
        return Err(ActionError::Parse(format!(
            "invalid wpctl volume value: {val_str:?}"
        )));
    }
    let extra: Vec<&str> = parts.collect();
    let muted = match extra.as_slice() {
        [] => false,
        ["[MUTED]"] => true,
        _ => {
            return Err(ActionError::Parse(format!(
                "unexpected wpctl volume suffix: {trimmed:?}"
            )))
        }
    };
    let pct = (val * 100.0).round().clamp(0.0, u8::MAX as f64) as u8;
    Ok((pct, muted))
}

fn parse_wpctl_sink_name(stdout: &str) -> Option<String> {
    let mut description: Option<String> = None;
    let mut nick: Option<String> = None;

    for line in stdout.lines() {
        let cleaned = line.trim_start().trim_start_matches('*').trim();
        let Some((key, raw_val)) = cleaned.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = raw_val.trim().trim_matches('"').trim();
        if val.is_empty() {
            continue;
        }
        match key {
            "node.description" => {
                description = Some(val.to_string());
                break;
            }
            "node.nick" if nick.is_none() => {
                nick = Some(val.to_string());
            }
            _ => {}
        }
    }

    description.or(nick)
}

pub fn set_volume(pct: u8, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let clamped = pct.min(150);
    let arg = format!("{clamped}%");
    runner.run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &arg])?;
    Ok(())
}

pub fn toggle_mute(runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])?;
    Ok(())
}

pub fn read_display(runner: &dyn CmdRunner) -> Result<DisplayState, ActionError> {
    let laptop = read_brightness_pct(runner)?;
    let out = runner.run("niri", &["msg", "--json", "outputs"])?;
    let outputs = parse_niri_outputs(&out.stdout)?;
    let displays = Displays::from_env(runner);
    let screens = displays.screens_of(&out.stdout, laptop)?;
    let brightness_pct = overall(&screens).or(laptop);
    Ok(DisplayState { brightness_pct, outputs, screens, night: displays.night() })
}

pub(crate) fn read_brightness_pct(runner: &dyn CmdRunner) -> Result<Option<u8>, ActionError> {
    let cur_out = match runner.run("brightnessctl", &["get"]) {
        Ok(o) => o,
        Err(ActionError::Spawn { .. } | ActionError::Failed { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };
    let max_out = match runner.run("brightnessctl", &["max"]) {
        Ok(o) => o,
        Err(ActionError::Spawn { .. } | ActionError::Failed { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };

    let cur: u64 = cur_out
        .stdout
        .trim()
        .parse()
        .map_err(|_| ActionError::Parse(format!("invalid brightnessctl get: {:?}", cur_out.stdout.trim())))?;
    let max: u64 = max_out
        .stdout
        .trim()
        .parse()
        .map_err(|_| ActionError::Parse(format!("invalid brightnessctl max: {:?}", max_out.stdout.trim())))?;

    if max == 0 {
        return Err(ActionError::Parse("brightnessctl max returned 0".into()));
    }

    let cur_clamped = cur.min(max) as u128;
    let max_u128 = max as u128;
    let pct = ((cur_clamped * 100 + max_u128 / 2) / max_u128).min(100) as u8;
    Ok(Some(pct))
}

fn parse_niri_outputs(stdout: &str) -> Result<Vec<String>, ActionError> {
    let val: Value = serde_json::from_str(stdout)
        .map_err(|e| ActionError::Parse(format!("invalid niri outputs JSON: {e}")))?;
    let obj = val
        .as_object()
        .ok_or_else(|| ActionError::Parse("niri outputs JSON is not an object".into()))?;

    let sorted: BTreeMap<&str, &Value> = obj.iter().map(|(k, v)| (k.as_str(), v)).collect();
    let mut outputs = Vec::with_capacity(sorted.len());
    for (name, entry) in sorted {
        if let Some((w, h)) = extract_output_resolution(entry) {
            outputs.push(format!("{name} ({w}x{h})"));
        } else {
            outputs.push(name.to_string());
        }
    }
    Ok(outputs)
}

fn extract_output_resolution(entry: &Value) -> Option<(u64, u64)> {
    if let Some(idx) = entry.get("current_mode").and_then(Value::as_u64) {
        if let Some(mode) = entry
            .get("modes")
            .and_then(Value::as_array)
            .and_then(|m| m.get(idx as usize))
        {
            if let (Some(w), Some(h)) = (
                mode.get("width").and_then(Value::as_u64),
                mode.get("height").and_then(Value::as_u64),
            ) {
                return Some((w, h));
            }
        }
    }
    if let Some(mode) = entry.get("current_mode").and_then(Value::as_object) {
        if let (Some(w), Some(h)) = (
            mode.get("width").and_then(Value::as_u64),
            mode.get("height").and_then(Value::as_u64),
        ) {
            return Some((w, h));
        }
    }
    let logical = entry.get("logical")?.as_object()?;
    let w = logical.get("width")?.as_u64()?;
    let h = logical.get("height")?.as_u64()?;
    Some((w, h))
}

pub fn set_brightness(pct: u8, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let clamped = pct.clamp(1, 100);
    let arg = format!("{clamped}%");
    runner.run("brightnessctl", &["set", &arg])?;
    Ok(())
}

pub fn read_network(runner: &dyn CmdRunner) -> Result<NetworkState, ActionError> {
    let radio = runner.run("nmcli", &["radio", "wifi"])?;
    let wifi_enabled = match radio.stdout.trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    };

    let conns = runner.run(
        "nmcli",
        &["-t", "-f", "NAME,TYPE,DEVICE", "connection", "show", "--active"],
    )?;
    let active_connections = conns
        .stdout
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .map(format_nmcli_connection_line)
        .collect();

    Ok(NetworkState {
        wifi_enabled,
        active_connections,
    })
}

pub(crate) fn split_nmcli_terse_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(esc @ (':' | '\\')) => cur.push(esc),
                Some(other) => {
                    cur.push('\\');
                    cur.push(other);
                }
                None => cur.push('\\'),
            },
            ':' => {
                fields.push(std::mem::take(&mut cur));
            }
            other => cur.push(other),
        }
    }
    fields.push(cur);
    fields
}

fn format_nmcli_connection_line(line: &str) -> String {
    let fields = split_nmcli_terse_line(line);
    match fields.as_slice() {
        [name, conn_type, device] if !device.is_empty() && device != "--" => {
            format!("{name} ({conn_type}: {device})")
        }
        [name, conn_type, ..] if !conn_type.is_empty() => {
            format!("{name} ({conn_type})")
        }
        [name, ..] => name.clone(),
        [] => String::new(),
    }
}

pub fn set_wifi(on: bool, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let arg = if on { "on" } else { "off" };
    runner.run("nmcli", &["radio", "wifi", arg])?;
    Ok(())
}

/// The service of power-profiles-daemon, which tuned-ppd offers too. It may write the profile; the menu, which is not
/// root, may not.
const POWER_SERVICE: [&str; 3] = ["net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "net.hadess.PowerProfiles"];

/// The profile in use and those there are, or `None` without the service.
fn service_power(runner: &dyn CmdRunner) -> Option<(String, Vec<String>)> {
    let [name, path, interface] = POWER_SERVICE;
    let out = runner
        .run_within(3, "busctl", &["--system", "--json=short", "call", name, path, "org.freedesktop.DBus.Properties", "GetAll", "s", interface])
        .ok()?;
    let v: serde_json::Value = serde_json::from_str(&out.stdout).ok()?;
    let props = &v["data"][0];
    let choices: Vec<String> = props["Profiles"]["data"].as_array()?.iter().filter_map(|p| Some(p["Profile"]["data"].as_str()?.to_string())).collect();
    (!choices.is_empty()).then_some((props["ActiveProfile"]["data"].as_str()?.to_string(), choices))
}

pub fn read_power(sysfs_root: &Path, runner: &dyn CmdRunner) -> Result<PowerState, ActionError> {
    if let Some((profile, choices)) = service_power(runner) {
        return Ok(PowerState { profile: Some(profile), choices, battery_summary: read_battery_summary(sysfs_root)? });
    }
    let acpi_dir = sysfs_root.join("firmware/acpi");
    let profile = read_optional_trimmed(&acpi_dir.join("platform_profile"))?;
    let choices = match read_optional_trimmed(&acpi_dir.join("platform_profile_choices"))? {
        Some(text) => text.split_whitespace().map(str::to_string).collect(),
        None => Vec::new(),
    };
    let battery_summary = read_battery_summary(sysfs_root)?;

    Ok(PowerState {
        profile,
        choices,
        battery_summary,
    })
}

pub(crate) fn read_optional_trimmed(path: &Path) -> Result<Option<String>, ActionError> {
    match std::fs::read_to_string(path) {
        Ok(content) => {
            let trimmed = content.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ActionError::Io(format!("cannot read {}: {e}", path.display()))),
    }
}

pub(crate) fn find_battery_dir(sysfs_root: &Path) -> Option<PathBuf> {
    let supply_dir = sysfs_root.join("class/power_supply");
    let bat0 = supply_dir.join("BAT0");
    if bat0.is_dir() {
        return Some(bat0);
    }
    let entries = std::fs::read_dir(&supply_dir).ok()?;
    let mut candidates: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("BAT"))
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    candidates.sort();
    candidates.into_iter().next()
}

fn read_battery_summary(sysfs_root: &Path) -> Result<Option<String>, ActionError> {
    let Some(bat_dir) = find_battery_dir(sysfs_root) else {
        return Ok(None);
    };
    let cap = read_optional_trimmed(&bat_dir.join("capacity"))?;
    let status = read_optional_trimmed(&bat_dir.join("status"))?;
    Ok(match (cap, status) {
        (Some(c), Some(s)) => Some(format!("{c}% ({s})")),
        (Some(c), None) => Some(format!("{c}%")),
        (None, Some(s)) => Some(s),
        (None, None) => None,
    })
}

pub fn set_power_profile(sysfs_root: &Path, runner: &dyn CmdRunner, profile: &str) -> Result<(), ActionError> {
    if let Some((_, choices)) = service_power(runner) {
        if !choices.iter().any(|c| c == profile) {
            return Err(ActionError::Unavailable(format!("unsupported power profile {profile:?}; available: {}", choices.join(", "))));
        }
        let [name, path, interface] = POWER_SERVICE;
        return runner.run_within(5, "busctl", &["--system", "set-property", name, path, interface, "ActiveProfile", "s", profile]).map(|_| ());
    }
    let acpi_dir = sysfs_root.join("firmware/acpi");
    let choices_path = acpi_dir.join("platform_profile_choices");
    let choices_text = match std::fs::read_to_string(&choices_path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(ActionError::Unavailable(format!(
                "power profiles unavailable ({} not found)",
                choices_path.display()
            )));
        }
        Err(e) => {
            return Err(ActionError::Io(format!(
                "cannot read {}: {e}",
                choices_path.display()
            )));
        }
    };

    let choices: Vec<&str> = choices_text.split_whitespace().collect();
    if !choices.contains(&profile) {
        return Err(ActionError::Unavailable(format!(
            "unsupported power profile {profile:?}; available: {}",
            choices.join(", ")
        )));
    }

    let profile_path = acpi_dir.join("platform_profile");
    std::fs::write(&profile_path, profile).map_err(|e| {
        ActionError::Io(format!("cannot write {}: {e}", profile_path.display()))
    })
}

pub fn read_input(runner: &dyn CmdRunner) -> Result<InputState, ActionError> {
    let ime_status = match runner.run("fcitx5-remote", &[]) {
        Ok(out) => match out.stdout.trim() {
            "0" => "inactive".to_string(),
            "1" => "latin".to_string(),
            "2" => "active".to_string(),
            _ => "unknown".to_string(),
        },
        Err(_) => "not running".to_string(),
    };

    let kb_out = runner.run("niri", &["msg", "--json", "keyboard-layouts"])?;
    let keyboard_layout = parse_niri_keyboard_layout(&kb_out.stdout)?;

    Ok(InputState {
        ime_status,
        keyboard_layout,
    })
}

fn parse_niri_keyboard_layout(stdout: &str) -> Result<String, ActionError> {
    let val: Value = serde_json::from_str(stdout)
        .map_err(|e| ActionError::Parse(format!("invalid niri keyboard-layouts JSON: {e}")))?;
    let names = val
        .get("names")
        .and_then(Value::as_array)
        .ok_or_else(|| ActionError::Parse("niri keyboard-layouts missing names array".into()))?;
    let idx = val
        .get("current_idx")
        .and_then(Value::as_u64)
        .ok_or_else(|| ActionError::Parse("niri keyboard-layouts missing current_idx".into()))?;
    let active = names
        .get(idx as usize)
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ActionError::Parse(format!(
                "niri keyboard-layouts current_idx {idx} out of range (len {})",
                names.len()
            ))
        })?;
    Ok(active.to_string())
}

/// Compact top-left live desktop telemetry captured on Show / Config exit (zero idle polling).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBadgeSnapshot {
    pub clock_line: String,
    pub telemetry_line: String,
}

impl StatusBadgeSnapshot {
    /// Day of the month, from "WED 12/23  20:53".
    pub fn day(&self) -> Option<u8> {
        self.clock_line.split('/').nth(1)?.get(..2)?.parse().ok()
    }
}

fn format_compact_battery(sysfs_root: &Path) -> Option<String> {
    let bat_dir = find_battery_dir(sysfs_root)?;
    let cap = read_optional_trimmed(&bat_dir.join("capacity")).ok().flatten()?;
    let status = read_optional_trimmed(&bat_dir.join("status")).ok().flatten();
    match status.as_deref() {
        Some("Charging" | "Full" | "Not charging") => Some(format!("BAT {cap}% (AC)")),
        _ => Some(format!("BAT {cap}%")),
    }
}

/// Captures local date/time, battery, and audio volume in <= 2 quick probes without idle polling.
pub fn read_status_badge(sysfs_root: &Path, runner: &dyn CmdRunner) -> StatusBadgeSnapshot {
    let clock_line = runner
        .run("date", &["+%a %m/%d  %H:%M"])
        .ok()
        .map(|o| o.stdout.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "P3R DESKTOP".to_string());

    let mut parts = Vec::new();
    if let Some(bat) = format_compact_battery(sysfs_root) {
        parts.push(bat);
    }
    if let Ok(vol_out) = runner.run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
        if let Ok((pct, muted)) = parse_wpctl_volume(&vol_out.stdout) {
            if muted {
                parts.push("MUTE".to_string());
            } else {
                parts.push(format!("VOL {pct}%"));
            }
        }
    }
    let telemetry_line = if parts.is_empty() {
        "READY".to_string()
    } else {
        parts.join(" · ")
    };

    StatusBadgeSnapshot {
        clock_line,
        telemetry_line,
    }
}

/// Adaptive animation pacing budget for the overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MotionMode {
    /// Every refresh of the screen while visible, or every second one where drawing takes longer than a refresh.
    Full,
    /// The rate of the screen for 1.5 s after input, 30 fps until 3 s, then sleeps at 0 fps until input.
    #[default]
    Balanced,
    /// Only draws on state change or transition deadlines; rests at 0 fps otherwise.
    Reduced,
}

impl MotionMode {
    pub fn next(self) -> Self {
        match self {
            Self::Full => Self::Balanced,
            Self::Balanced => Self::Reduced,
            Self::Reduced => Self::Full,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "Full (rate of the screen)",
            Self::Balanced => "Balanced (rate of the screen, then 30, then 0 fps)",
            Self::Reduced => "Reduced (Event-driven 0 fps)",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Balanced => "balanced",
            Self::Reduced => "reduced",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "full" => Some(Self::Full),
            "balanced" => Some(Self::Balanced),
            "reduced" => Some(Self::Reduced),
            _ => None,
        }
    }
}

pub fn settings_path_from_env(xdg_config_home: Option<&str>, home: Option<&str>) -> PathBuf {
    let base = xdg_config_home
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            home.filter(|s| !s.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
                .unwrap_or_else(|| PathBuf::from("."))
        });
    base.join("p3r-desktop/settings.json")
}

pub fn default_settings_path() -> PathBuf {
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = std::env::var("HOME").ok();
    settings_path_from_env(xdg.as_deref(), home.as_deref())
}

pub fn load_motion_mode(path: &Path) -> MotionMode {
    if let Ok(env) = std::env::var("P3R_MOTION_MODE") {
        if let Some(m) = MotionMode::parse(&env) {
            return m;
        }
    }
    let Ok(bytes) = std::fs::read(path) else {
        return MotionMode::default();
    };
    serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|v| v.get("motion_mode").and_then(Value::as_str).and_then(MotionMode::parse))
        .unwrap_or_default()
}

pub fn save_motion_mode(path: &Path, mode: MotionMode) -> Result<(), String> {
    save_key(path, "motion_mode", Value::String(mode.as_str().to_string()))
}

/// How loud the menu's own sounds are, in percent, when nothing is chosen.
pub const MENU_SOUND_DEFAULT: u8 = 40;

pub fn load_menu_sound(path: &Path) -> u8 {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.get("menu_sound").and_then(Value::as_u64))
        .map_or(MENU_SOUND_DEFAULT, |p| p.min(100) as u8)
}

pub fn save_menu_sound(path: &Path, pct: u8) -> Result<(), String> {
    save_key(path, "menu_sound", Value::from(pct.min(100)))
}

/// What stands in the water behind the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuBackdrop {
    /// The screen as it was when the menu opened, windows and all.
    #[default]
    Screen,
    /// The wallpaper alone.
    Wallpaper,
}

/// `"menu_backdrop": "screen"` or `"wallpaper"`. Edited by hand; the menu reads it each time it opens.
pub fn load_menu_backdrop(path: &Path) -> MenuBackdrop {
    let value = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    match value.as_ref().and_then(|v| v.get("menu_backdrop")).and_then(Value::as_str) {
        Some("wallpaper") => MenuBackdrop::Wallpaper,
        _ => MenuBackdrop::Screen,
    }
}

/// Takes one setting out again.
pub(crate) fn drop_key(path: &Path, key: &str) -> Result<(), String> {
    save_key(path, key, Value::Null)
}

/// Writes one setting and keeps the others; `Null` takes it out.
pub(crate) fn save_key(path: &Path, key: &str, value: Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut obj = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    if value.is_null() {
        obj.remove(key);
    } else {
        obj.insert(key.to_string(), value);
    }
    let body = serde_json::to_vec_pretty(&Value::Object(obj)).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn the_live_screen_stands_behind_the_menu_unless_the_wallpaper_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(load_menu_backdrop(&path), MenuBackdrop::Screen, "no file");
        for (body, want) in [
            (r#"{"menu_backdrop":"wallpaper"}"#, MenuBackdrop::Wallpaper),
            (r#"{"menu_backdrop":"screen"}"#, MenuBackdrop::Screen),
            (r#"{"menu_backdrop":"moon"}"#, MenuBackdrop::Screen),
            ("{", MenuBackdrop::Screen),
        ] {
            std::fs::write(&path, body).unwrap();
            assert_eq!(load_menu_backdrop(&path), want, "{body}");
        }
    }

    #[test]
    fn the_menu_sound_is_kept_beside_the_other_settings() {
        let dir = std::env::temp_dir().join(format!("p3r-sound-{}", std::process::id()));
        let path = dir.join("settings.json");
        assert_eq!(load_menu_sound(&path), MENU_SOUND_DEFAULT);
        save_motion_mode(&path, MotionMode::Full).unwrap();
        save_menu_sound(&path, 15).unwrap();
        assert_eq!(load_menu_sound(&path), 15);
        assert!(std::fs::read_to_string(&path).unwrap().contains("full"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn motion_mode_round_trips_and_defaults_to_balanced() {
        assert_eq!(
            settings_path_from_env(Some(""), Some("/home/u")),
            PathBuf::from("/home/u/.config/p3r-desktop/settings.json")
        );
        assert_eq!(
            settings_path_from_env(Some("/custom/cfg"), Some("/home/u")),
            PathBuf::from("/custom/cfg/p3r-desktop/settings.json")
        );

        let dir = std::env::temp_dir().join(format!(
            "p3r-motion-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        if std::env::var_os("P3R_MOTION_MODE").is_none() {
            assert_eq!(load_motion_mode(&path), MotionMode::Balanced);
        }
        save_motion_mode(&path, MotionMode::Full).unwrap();
        if std::env::var_os("P3R_MOTION_MODE").is_none() {
            assert_eq!(load_motion_mode(&path), MotionMode::Full);
        }
        save_motion_mode(&path, MotionMode::Reduced).unwrap();
        if std::env::var_os("P3R_MOTION_MODE").is_none() {
            assert_eq!(load_motion_mode(&path), MotionMode::Reduced);
        }
        let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.get("motion_mode").and_then(Value::as_str), Some("reduced"));
        assert_eq!(MotionMode::Full.next(), MotionMode::Balanced);
        assert_eq!(MotionMode::Balanced.next(), MotionMode::Reduced);
        assert_eq!(MotionMode::Reduced.next(), MotionMode::Full);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod status_badge_tests {
    use super::*;
    use crate::runner::CmdOutput;

    struct StubRunner {
        date_out: Result<String, ActionError>,
        vol_out: Result<String, ActionError>,
    }

    impl CmdRunner for StubRunner {
        fn run(&self, program: &str, _args: &[&str]) -> Result<CmdOutput, ActionError> {
            let res = match program {
                "date" => &self.date_out,
                "wpctl" => &self.vol_out,
                other => {
                    return Err(ActionError::Spawn {
                        program: other.into(),
                        message: "unexpected call".into(),
                    })
                }
            };
            res.clone().map(|stdout| CmdOutput {
                status: Some(0),
                stdout,
                stderr: String::new(),
            })
        }
    }

    #[test]
    fn the_badge_knows_the_day() {
        let day = |s: &str| StatusBadgeSnapshot { clock_line: s.into(), telemetry_line: String::new() }.day();
        assert_eq!(day("T4 12/23  12:25"), Some(23));
        assert_eq!(day("MON 01/07  00:00"), Some(7));
        assert_eq!((day("P3R DESKTOP"), day("X 1/"), day("X 1/é")), (None, None, None));
    }

    #[test]
    fn read_status_badge_formats_clock_battery_and_volume() {
        let dir = std::env::temp_dir().join(format!("p3r-badge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bat = dir.join("class/power_supply/BAT0");
        std::fs::create_dir_all(&bat).unwrap();
        std::fs::write(bat.join("capacity"), "88\n").unwrap();
        std::fs::write(bat.join("status"), "Charging\n").unwrap();

        let runner = StubRunner {
            date_out: Ok("Thu 12/03  05:25\n".into()),
            vol_out: Ok("Volume: 0.50\n".into()),
        };
        let snap = read_status_badge(&dir, &runner);
        assert_eq!(snap.clock_line, "THU 12/03  05:25");
        assert_eq!(snap.telemetry_line, "BAT 88% (AC) · VOL 50%");

        let runner_mute = StubRunner {
            date_out: Ok("Thu 12/03  05:25\n".into()),
            vol_out: Ok("Volume: 0.42 [MUTED]\n".into()),
        };
        let snap_mute = read_status_badge(&dir, &runner_mute);
        assert_eq!(snap_mute.telemetry_line, "BAT 88% (AC) · MUTE");

        let _ = std::fs::remove_dir_all(&dir);
        let snap_empty = read_status_badge(
            &dir,
            &StubRunner {
                date_out: Err(ActionError::Unavailable("no date".into())),
                vol_out: Err(ActionError::Unavailable("no audio".into())),
            },
        );
        assert_eq!(snap_empty.clock_line, "P3R DESKTOP");
        assert_eq!(snap_empty.telemetry_line, "READY");
    }
}
