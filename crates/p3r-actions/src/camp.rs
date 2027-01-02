//! OS data readers & actions for all 7 M10 Camp screens (ITEM, EQUIP, PERSONA, STATUS, QUEST, COMMU, CALENDAR).
//! Purely event-driven: invoked only on screen open, explicit user command, or manual Refresh (`r`/`F5`).
//! Never invokes a shell (`sh -c`) and never touches NVIDIA device nodes or PCI runtime-resuming sysfs files.

use crate::runner::{strip_daemon_env, ActionError, CmdRunner};
use crate::vitals::{Machine, Meter};
use crate::settings::{
    find_battery_dir, read_audio, read_display, read_optional_trimmed, read_power,
    split_nmcli_terse_line, AudioState, DisplayState, PowerState,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ============================================================================
// 1. ITEM — Clipboard History & Recent Files
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardEntry {
    pub id: String,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFile {
    pub name: String,
    pub path: String,
    pub folder: String,
    /// In bytes, where it was looked at.
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ItemSnapshot {
    pub clipboard: Vec<ClipboardEntry>,
    pub recent_files: Vec<RecentFile>,
    /// Newest first: Downloads, Pictures, Screenshots, Documents.
    pub folders: [Vec<RecentFile>; 4],
}

fn collapse_single_line(s: &str, max_chars: usize) -> String {
    let joined = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > max_chars {
        let mut out: String = joined.chars().take(max_chars).collect();
        out.push('…');
        out
    } else {
        joined
    }
}

pub fn parse_cliphist_list(stdout: &str) -> Vec<ClipboardEntry> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let Some((id, raw)) = line.split_once('\t') else {
            continue;
        };
        let preview = collapse_single_line(raw, 120);
        if preview.is_empty() {
            continue;
        }
        out.push(ClipboardEntry {
            id: id.trim().to_string(),
            preview,
        });
        if out.len() >= 40 {
            break;
        }
    }
    out
}

fn percent_decode_utf8(raw: &str) -> String {
    let mut bytes = Vec::with_capacity(raw.len());
    let raw_bytes = raw.as_bytes();
    let mut i = 0;
    while i < raw_bytes.len() {
        if raw_bytes[i] == b'%' && i + 2 < raw_bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&raw_bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    bytes.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        bytes.push(raw_bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn extract_xml_attr<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
    let pattern = format!("{attr}=\"");
    let start = tag.find(&pattern)? + pattern.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

pub fn parse_recently_used_xbel(xml: &str) -> Vec<RecentFile> {
    let mut items: Vec<(String, RecentFile)> = Vec::new();
    let mut seen = HashSet::new();
    for chunk in xml.split("<bookmark ").skip(1) {
        let tag_end = chunk.find('>').unwrap_or(chunk.len());
        let tag = &chunk[..tag_end];
        let Some(href) = extract_xml_attr(tag, "href") else {
            continue;
        };
        let Some(raw_path) = href.strip_prefix("file://") else {
            continue;
        };
        let decoded = percent_decode_utf8(raw_path);
        if decoded.is_empty() || !seen.insert(decoded.clone()) {
            continue;
        }
        let modified = extract_xml_attr(tag, "modified")
            .or_else(|| extract_xml_attr(tag, "visited"))
            .unwrap_or("")
            .to_string();
        let p = Path::new(&decoded);
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&decoded)
            .to_string();
        let folder = p
            .parent()
            .and_then(|d| d.file_name().or_else(|| d.as_os_str().into()))
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        items.push((
            modified,
            RecentFile {
                name,
                path: decoded,
                folder,
                size: None,
            },
        ));
    }
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().take(40).map(|(_, f)| f).collect()
}

pub fn default_xbel_path() -> Option<PathBuf> {
    if let Ok(data) = std::env::var("XDG_DATA_HOME") {
        if !data.is_empty() {
            return Some(PathBuf::from(data).join("recently-used.xbel"));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".local/share/recently-used.xbel"))
}

pub fn default_recent_fallback_dirs() -> Vec<PathBuf> {
    let Ok(home) = std::env::var("HOME") else {
        return Vec::new();
    };
    if home.is_empty() {
        return Vec::new();
    }
    let h = PathBuf::from(home);
    vec![h.join("Downloads"), h.join("Documents")]
}

/// Downloads, Pictures, Screenshots and Documents as `user-dirs.dirs` names them.
pub fn item_folders(home: &Path, user_dirs: &str) -> [PathBuf; 4] {
    let dir = |key: &str, usual: &str| {
        user_dirs
            .lines()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=').map(|v| v.trim_matches('"')))
            .map(|v| v.strip_prefix("$HOME/").map_or_else(|| PathBuf::from(v), |rest| home.join(rest)))
            .filter(|p| p.is_absolute() && p != home)
            .unwrap_or_else(|| home.join(usual))
    };
    let pictures = dir("XDG_PICTURES_DIR", "Pictures");
    [dir("XDG_DOWNLOAD_DIR", "Downloads"), pictures.clone(), pictures.join("Screenshots"), dir("XDG_DOCUMENTS_DIR", "Documents")]
}

pub fn default_item_folders() -> [PathBuf; 4] {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    item_folders(&home, &std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default())
}

/// The newest 40 files directly in `dirs`; hidden files are left out.
fn newest_files(dirs: &[PathBuf]) -> Vec<RecentFile> {
    let mut collected: Vec<(SystemTime, RecentFile)> = Vec::new();
    for dir in dirs {
        let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(meta) = entry.metadata().ok().filter(|m| m.is_file() && !name.starts_with('.')) else {
                continue;
            };
            collected.push((meta.modified().unwrap_or(UNIX_EPOCH), RecentFile { name, path: entry.path().to_string_lossy().into_owned(), folder: folder.clone(), size: Some(meta.len()) }));
        }
    }
    collected.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    collected.into_iter().take(40).map(|(_, f)| f).collect()
}

/// True when only the autofs trap covers `path`, by `/proc/self/mountinfo`: a look at the path would then make systemd
/// mount the drive, and wait for the device timeout when the drive is unplugged.
pub(crate) fn waits_for_a_mount(path: &Path, mountinfo: &str) -> bool {
    mountinfo
        .lines()
        .filter_map(|l| {
            let (mount, fs) = l.split_once(" - ")?;
            let point = mount.split(' ').nth(4)?.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
            path.starts_with(&point).then(|| (Path::new(&point).components().count(), fs.starts_with("autofs ")))
        })
        // The deepest mount point holds the path; of several mounts on it, `max_by_key` keeps the last, which is on top.
        .max_by_key(|(depth, _)| *depth)
        .is_some_and(|(_, autofs)| autofs)
}

/// The files that are there. Files on a drive that is not mounted are left out without a look at them.
pub fn reachable_files(files: Vec<RecentFile>, mountinfo: &str, mut exists: impl FnMut(&Path) -> bool) -> Vec<RecentFile> {
    files.into_iter().filter(|f| !waits_for_a_mount(Path::new(&f.path), mountinfo) && exists(Path::new(&f.path))).collect()
}

pub fn read_items(
    runner: &dyn CmdRunner,
    xbel_path: Option<&Path>,
    fallback_dirs: &[PathBuf],
    folders: &[PathBuf; 4],
) -> ItemSnapshot {
    let mut clipboard = match runner.run("cliphist", &["list"]) {
        Ok(out) => parse_cliphist_list(&out.stdout),
        Err(_) => Vec::new(),
    };
    if clipboard.is_empty() {
        if let Ok(out) = runner.run("wl-paste", &["--no-newline"]) {
            let preview = collapse_single_line(&out.stdout, 120);
            if !preview.is_empty() {
                clipboard.push(ClipboardEntry {
                    id: String::new(),
                    preview,
                });
            }
        }
    }

    let mut recent_files = Vec::new();
    if let Some(xp) = xbel_path {
        if let Ok(xml) = std::fs::read_to_string(xp) {
            let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
            recent_files = reachable_files(parse_recently_used_xbel(&xml), &mountinfo, Path::exists);
            for f in &mut recent_files {
                f.size = std::fs::metadata(&f.path).ok().filter(|m| m.is_file()).map(|m| m.len());
            }
        }
    }
    if recent_files.is_empty() {
        recent_files = newest_files(fallback_dirs);
    }

    ItemSnapshot {
        clipboard,
        recent_files,
        folders: [0, 1, 2, 3].map(|i| newest_files(&folders[i..=i])),
    }
}

/// What an entry holds, whole.
pub fn clip_bytes(entry: &ClipboardEntry) -> Result<Vec<u8>, ActionError> {
    if entry.id.is_empty() {
        return Ok(entry.preview.as_bytes().to_vec());
    }
    let mut dec = Command::new("cliphist");
    dec.args(["decode", &entry.id]).stdin(Stdio::null());
    strip_daemon_env(&mut dec);
    let out = dec.output().map_err(|e| ActionError::Spawn {
        program: "cliphist".into(),
        message: e.to_string(),
    })?;
    if !out.status.success() {
        return Err(ActionError::Failed {
            program: "cliphist".into(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    Ok(out.stdout)
}

pub fn copy_clipboard_entry(entry: &ClipboardEntry) -> Result<(), ActionError> {
    copy_bytes(&clip_bytes(entry)?, None)
}

/// `kind` is the MIME type; without one `wl-copy` looks for itself.
fn copy_bytes(bytes: &[u8], kind: Option<&str>) -> Result<(), ActionError> {
    let mut copy = Command::new("wl-copy");
    if let Some(k) = kind {
        copy.args(["--type", k]);
    }
    copy.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    strip_daemon_env(&mut copy);
    let mut child = copy.spawn().map_err(|e| ActionError::Spawn {
        program: "wl-copy".into(),
        message: e.to_string(),
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(bytes)
            .map_err(|e| ActionError::Io(format!("wl-copy stdin: {e}")))?;
    }
    let status = child
        .wait()
        .map_err(|e| ActionError::Io(format!("wl-copy wait: {e}")))?;
    if !status.success() {
        return Err(ActionError::Failed {
            program: "wl-copy".into(),
            code: status.code(),
            stderr: String::new(),
        });
    }
    Ok(())
}

/// The address of a file as file managers and the clipboard want it.
pub fn file_uri(path: &str) -> String {
    let mut out = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The list may be older than the folder; programs say nothing useful about a file that has gone.
fn still_there(path: &str) -> Result<(), ActionError> {
    if Path::new(path).exists() {
        return Ok(());
    }
    Err(ActionError::Io("The file is not there any more.".into()))
}

/// Puts the file itself on the clipboard, to be pasted in a file manager or a chat.
pub fn copy_file(path: &str) -> Result<(), ActionError> {
    still_there(path)?;
    copy_bytes(format!("{}\r\n", file_uri(path)).as_bytes(), Some("text/uri-list"))
}

pub fn copy_path(path: &str) -> Result<(), ActionError> {
    copy_bytes(path.as_bytes(), Some("text/plain;charset=utf-8"))
}

/// Opens the folder with the file chosen in it, or only the folder where the file manager cannot do that.
pub fn show_in_folder(path: &str) -> Result<(), ActionError> {
    const ASK: &str = r#"gdbus call --session --timeout 5 --dest org.freedesktop.FileManager1 --object-path /org/freedesktop/FileManager1 --method org.freedesktop.FileManager1.ShowItems "['$1']" "" || exec xdg-open "$2""#;
    still_there(path)?;
    let folder = Path::new(path).parent().unwrap_or(Path::new("/")).to_string_lossy();
    // Nothing in the address can end the quotes: `file_uri` leaves only letters, digits and `/-_.~%`.
    start_with("sh", &["-c", ASK, "sh", &file_uri(path), &folder])
}

/// The one web address a text consists of.
pub fn link_in(text: &str) -> Option<&str> {
    let t = text.trim();
    let rest = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://"))?;
    (!rest.is_empty() && !t.chars().any(|c| c.is_whitespace() || c.is_control())).then_some(t)
}

/// The list knows only the beginning of a long address, so the entry is read again.
pub fn open_clip_link(entry: &ClipboardEntry) -> Result<(), ActionError> {
    let bytes = clip_bytes(entry)?;
    let link = std::str::from_utf8(&bytes).ok().and_then(link_in).ok_or_else(|| ActionError::Parse("This is not a link any more.".into()))?;
    start("xdg-open", link)
}

/// Writes a copied picture into `folder` under a name that is free.
pub fn save_clip_picture(entry: &ClipboardEntry, folder: &Path) -> Result<PathBuf, ActionError> {
    let bytes = clip_bytes(entry)?;
    let ext = crate::peek::picture_kind(&bytes).ok_or_else(|| ActionError::Parse("This is not a picture.".into()))?;
    save_new(&bytes, folder, ext)
}

fn save_new(bytes: &[u8], folder: &Path, ext: &str) -> Result<PathBuf, ActionError> {
    let io = |e: std::io::Error| ActionError::Io(format!("{}: {e}", folder.display()));
    std::fs::create_dir_all(folder).map_err(io)?;
    for n in 1..10_000 {
        let path = folder.join(format!("clipboard-{n}.{ext}"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                f.write_all(bytes).map_err(io)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(io(e)),
        }
    }
    Err(ActionError::Io("No free name for the picture.".into()))
}

pub fn open_recent_file(path: &str, _runner: &dyn CmdRunner) -> Result<(), ActionError> {
    still_there(path)?;
    start("xdg-open", path)
}

/// NetworkManager's own editor, in the session's terminal, for all that Social Link leaves out: hidden networks,
/// those with an account, DNS, WireGuard.
pub fn open_network_settings() -> Result<(), ActionError> {
    start_with("p3r-niri-session", &["--terminal", "nmtui"])
}

fn start(program: &str, arg: &str) -> Result<(), ActionError> {
    start_with(program, &[arg])
}

fn start_with(program: &str, args: &[&str]) -> Result<(), ActionError> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    strip_daemon_env(&mut cmd);
    cmd.spawn().map_err(|e| ActionError::Spawn {
        program: program.into(),
        message: e.to_string(),
    })?;
    Ok(())
}

// ============================================================================
// 2. EQUIP — Audio Sinks, Displays & Bluetooth
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSink {
    pub id: u32,
    pub name: String,
    pub volume_pct: Option<u8>,
    pub muted: bool,
    pub is_default: bool,
    pub more: SoundMore,
}

/// What PulseAudio tells of a sound device besides. Empty where only `wpctl` answers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoundMore {
    /// How it is connected, in words.
    pub via: &'static str,
    pub channels: u8,
    pub hertz: u32,
    /// "Playing" and the like.
    pub state: &'static str,
    /// Worn on the head.
    pub worn: bool,
}

impl SoundMore {
    pub fn channel_words(&self) -> String {
        match self.channels {
            0 => String::new(),
            1 => "Mono".into(),
            2 => "Stereo".into(),
            6 => "5.1".into(),
            8 => "7.1".into(),
            n => format!("{n} channels"),
        }
    }

    pub fn rate_words(&self) -> String {
        if self.hertz == 0 {
            return String::new();
        }
        format!("{} kHz", self.hertz as f32 / 1000.0)
    }
}

fn sound_more(s: &Value) -> SoundMore {
    let prop = |k: &str| s["properties"][k].as_str().unwrap_or("");
    let port = s["active_port"].as_str().unwrap_or("").to_lowercase();
    let source = s["properties"]["media.class"].as_str() == Some("Audio/Source");
    let spec: Vec<&str> = s["sample_specification"].as_str().unwrap_or("").split(' ').collect();
    let number = |unit: &str| spec.iter().find_map(|p| p.strip_suffix(unit)?.parse::<u32>().ok()).unwrap_or(0);
    SoundMore {
        via: match prop("device.bus") {
            _ if port.contains("hdmi") || prop("device.profile.name").contains("hdmi") => "HDMI",
            "pci" => "Built in",
            "usb" => "USB",
            "bluetooth" => "Bluetooth",
            "" => "Software",
            _ => "Other",
        },
        channels: number("ch").min(255) as u8,
        hertz: number("Hz"),
        state: match s["state"].as_str() {
            Some("RUNNING") if source => "Listening",
            Some("RUNNING") => "Playing",
            Some("IDLE") => "Quiet",
            Some("SUSPENDED") => "Asleep",
            _ => "",
        },
        worn: ["headset", "headphone", "hands-free"].contains(&prop("device.form_factor")) || port.contains("headphone") || port.contains("headset"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub mac: String,
    pub name: String,
    pub connected: bool,
    /// Only paired devices are the owner's; the others are just near.
    pub paired: bool,
    pub battery: Option<u8>,
    /// What BlueZ takes it for, `audio-headset`; empty when it does not say.
    pub sort: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipSnapshot {
    pub audio: Result<AudioState, String>,
    pub sinks: Vec<AudioSink>,
    /// Microphones and other inputs, in the same words.
    pub mics: Vec<AudioSink>,
    pub display: Result<DisplayState, String>,
    pub bluetooth: Vec<BluetoothDevice>,
}

pub fn parse_wpctl_sinks(stdout: &str) -> Vec<AudioSink> {
    let mut sinks = Vec::new();
    let mut in_sinks = false;
    for line in stdout.lines() {
        let cleaned = line.trim_start_matches([' ', '│', '├', '└', '─', '\t']);
        if cleaned.starts_with("Sinks:") {
            in_sinks = true;
            continue;
        }
        if in_sinks
            && (cleaned.starts_with("Sources:")
                || cleaned.starts_with("Filters:")
                || cleaned.starts_with("Streams:")
                || line.trim().is_empty())
        {
            in_sinks = false;
            continue;
        }
        if !in_sinks {
            continue;
        }
        let (is_default, rest) = if let Some(after_star) = cleaned.strip_prefix('*') {
            (true, after_star.trim_start())
        } else {
            (false, cleaned)
        };
        let Some((id_str, after_dot)) = rest.split_once('.') else {
            continue;
        };
        let Ok(id) = id_str.trim().parse::<u32>() else {
            continue;
        };
        let (name_raw, meta) = match after_dot.rfind("[vol:") {
            Some(idx) => (&after_dot[..idx], Some(&after_dot[idx..])),
            None => (after_dot, None),
        };
        let name = name_raw.trim().to_string();
        let mut volume_pct = None;
        let mut muted = false;
        if let Some(m) = meta {
            muted = m.contains("MUTED");
            if let Some(after_vol) = m.strip_prefix("[vol:") {
                if let Some(num_str) = after_vol
                    .trim_end_matches(']')
                    .split_whitespace()
                    .next()
                {
                    if let Ok(v) = num_str.parse::<f64>() {
                        if v.is_finite() && v >= 0.0 {
                            volume_pct = Some((v * 100.0).round().clamp(0.0, 200.0) as u8);
                        }
                    }
                }
            }
        }
        if !name.is_empty() {
            sinks.push(AudioSink {
                id,
                name,
                volume_pct,
                muted,
                is_default,
                more: SoundMore::default(),
            });
        }
    }
    sinks
}

/// Every output PulseAudio clients can use. `wpctl status` lists equalizers under "Filters", without a volume.
pub fn parse_pactl_sinks(json: &str, default: &str) -> Vec<AudioSink> {
    let all: Vec<Value> = serde_json::from_str(json).unwrap_or_default();
    all.iter()
        // Each output is also an input that records what it plays; nobody speaks into that.
        .filter(|s| s["properties"]["device.class"].as_str() != Some("monitor"))
        .filter_map(|s| {
            let id = s["properties"]["object.id"].as_str()?.parse().ok()?;
            let name = s["description"].as_str().or_else(|| s["name"].as_str())?;
            let loudest = s["volume"].as_object().into_iter().flat_map(|v| v.values());
            Some(AudioSink {
                id,
                name: friendly_sink_name(name),
                volume_pct: loudest.filter_map(|c| c["value_percent"].as_str()?.trim_end_matches('%').parse::<u32>().ok()).max().map(|v| v.min(200) as u8),
                muted: s["mute"].as_bool().unwrap_or(false),
                is_default: s["name"].as_str() == Some(default),
                more: sound_more(s),
            })
        })
        .collect()
}

/// Built-in outputs carry the name of their chip; say what they are instead.
fn friendly_sink_name(name: &str) -> String {
    if let Some((_, rest)) = name.split_once("(HDMI") {
        let screen = rest.split_once('[').and_then(|(_, s)| s.split_once(']')).map(|(s, _)| format!(" ({s})"));
        return format!("HDMI{}", screen.unwrap_or_default());
    }
    if name.contains("HD Audio") || name.contains("High Definition Audio") {
        if name.ends_with("Speaker") {
            return "Laptop speakers".into();
        }
        if name.ends_with("Headphones") {
            return "Headphone jack".into();
        }
        if name.ends_with("Digital Microphone") {
            return "Laptop microphone".into();
        }
        if name.ends_with("Stereo Microphone") {
            return "Headset jack microphone".into();
        }
    }
    name.to_string()
}

/// `kind` is "sink" or "source".
fn read_pactl(kind: &str, runner: &dyn CmdRunner) -> Vec<AudioSink> {
    // In a locale with decimal commas pactl writes numbers that are not JSON.
    let pactl = |args: &[&str]| runner.run("env", &[&["LC_ALL=C", "pactl"], args].concat()).map(|o| o.stdout);
    let default = pactl(&[&format!("get-default-{kind}")]).unwrap_or_default();
    pactl(&["--format=json", "list", &format!("{kind}s")]).map(|j| parse_pactl_sinks(&j, default.trim())).unwrap_or_default()
}

fn read_sinks(runner: &dyn CmdRunner) -> Vec<AudioSink> {
    let sinks = read_pactl("sink", runner);
    if !sinks.is_empty() {
        return sinks;
    }
    runner.run("wpctl", &["status"]).map(|o| parse_wpctl_sinks(&o.stdout)).unwrap_or_default()
}

/// The connected devices, then the owner's other ones, then those that only happen to be near. BlueZ lists all of them
/// together, a neighbour's computer too. Devices without a name are left out.
pub fn parse_bluetooth_devices(all_out: &str, paired_out: &str, connected_out: &str) -> Vec<BluetoothDevice> {
    let parse_lines = |s: &str| -> Vec<(String, String)> {
        s.lines()
            .filter_map(|line| {
                let rest = line.trim().strip_prefix("Device ")?;
                let (mac, name) = rest.split_once(' ')?;
                Some((mac.trim().to_string(), name.trim().to_string()))
            })
            .collect()
    };
    let macs = |s: &str| -> HashSet<String> { parse_lines(s).into_iter().map(|(m, _)| m).collect() };
    let (paired, connected) = (macs(paired_out), macs(connected_out));
    let mut out: Vec<BluetoothDevice> = parse_lines(all_out)
        .into_iter()
        .map(|(mac, name)| BluetoothDevice {
            connected: connected.contains(&mac),
            paired: paired.contains(&mac),
            battery: None,
            sort: String::new(),
            mac,
            name,
        })
        .filter(|d| d.paired || d.connected || d.name.replace('-', ":") != d.mac)
        .collect();
    out.sort_by_key(|d| (!d.connected, !d.paired));
    out
}

/// Seconds a question to BlueZ may take: without its service `bluetoothctl` waits forever.
const BT_ASK: u32 = 2;

pub fn read_bluetooth(runner: &dyn CmdRunner) -> Vec<BluetoothDevice> {
    let ask = |args: &[&str]| runner.run_within(BT_ASK, "bluetoothctl", args).map(|o| o.stdout);
    let Ok(all) = ask(&["devices"]) else {
        return Vec::new();
    };
    let paired = ask(&["devices", "Paired"]).unwrap_or_default();
    let connected = ask(&["devices", "Connected"]).unwrap_or_default();
    let mut out = parse_bluetooth_devices(&all, &paired, &connected);
    for d in out.iter_mut().filter(|d| d.connected || d.paired) {
        let Ok(info) = ask(&["info", &d.mac]) else { continue };
        d.battery = parse_battery(&info).filter(|_| d.connected);
        d.sort = info.lines().find_map(|l| l.trim().strip_prefix("Icon:")).map(|i| i.trim().to_string()).unwrap_or_default();
    }
    out
}

fn parse_battery(info: &str) -> Option<u8> {
    let line = info.lines().find_map(|l| l.trim().strip_prefix("Battery Percentage:"))?;
    line.split(['(', ')']).nth(1)?.parse().ok()
}

/// The sound of Equip alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    pub audio: Result<AudioState, String>,
    pub sinks: Vec<AudioSink>,
    pub mics: Vec<AudioSink>,
}

pub fn read_sound(runner: &dyn CmdRunner) -> Sound {
    let mut audio = read_audio(runner).map_err(|e| e.to_string());
    let sinks = read_sinks(runner);
    if let (Ok(a), Some(k)) = (audio.as_mut(), sinks.iter().find(|k| k.is_default)) {
        a.sink_name = k.name.clone();
    }
    Sound { audio, sinks, mics: read_pactl("source", runner) }
}

pub fn read_equip(runner: &dyn CmdRunner) -> EquipSnapshot {
    let Sound { audio, sinks, mics } = read_sound(runner);
    let display = read_display(runner).map_err(|e| e.to_string());
    let bluetooth = read_bluetooth(runner);
    EquipSnapshot {
        audio,
        sinks,
        mics,
        display,
        bluetooth,
    }
}

/// Sends the sound to this output. Who chooses one wants to hear it, so it is unmuted too.
pub fn set_default_sink(id: u32, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let id_s = id.to_string();
    runner.run("wpctl", &["set-default", &id_s])?;
    runner.run("wpctl", &["set-mute", &id_s, "0"])?;
    Ok(())
}

/// Listens to this microphone from now on. One that is muted stays muted: nobody should be heard by surprise.
pub fn set_default_mic(id: u32, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run("wpctl", &["set-default", &id.to_string()])?;
    Ok(())
}

pub fn set_sink_volume(id: u32, pct: u8, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run("wpctl", &["set-volume", &id.to_string(), &format!("{}%", pct.min(150))])?;
    Ok(())
}

pub fn toggle_sink_mute(id: u32, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run("wpctl", &["set-mute", &id.to_string(), "toggle"])?;
    Ok(())
}

/// BlueZ's error names in words for the owner.
fn bluetooth_error(e: ActionError) -> ActionError {
    let text = e.to_string();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    ActionError::Unavailable(
        if has(&["page-timeout", "no answer", "le-connection-abort", "ConnectionAttemptFailed", "Host is down"]) {
            "No answer. Is the device on and near?"
        } else if has(&["profile-unavailable", "NotAvailable"]) {
            "The device is there but offers nothing to connect to."
        } else if has(&["NotReady"]) {
            "Bluetooth is switched off."
        } else if has(&["Authentication", "AuthenticationRejected"]) {
            "The device refused. Put it in pairing mode and try again."
        } else if has(&["not available"]) {
            "The device is gone. Look for new devices again."
        } else {
            return e;
        }
        .to_string(),
    )
}

pub fn set_bluetooth_connected(
    mac: &str,
    connect: bool,
    runner: &dyn CmdRunner,
) -> Result<(), ActionError> {
    let verb = if connect { "connect" } else { "disconnect" };
    runner.run_within(25, "bluetoothctl", &[verb, mac]).map_err(bluetooth_error)?;
    Ok(())
}

/// Listens for devices in pairing mode; the next `read_bluetooth` lists them.
pub fn search_bluetooth(runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run_within(12, "bluetoothctl", &["--timeout", "8", "scan", "on"]).map_err(bluetooth_error)?;
    Ok(())
}

/// Pairs, remembers and connects a new device. One that wants a code typed cannot be paired here and says so.
pub fn pair_bluetooth(mac: &str, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run_within(30, "bluetoothctl", &["--agent", "NoInputNoOutput", "pair", mac]).map_err(bluetooth_error)?;
    runner.run_within(5, "bluetoothctl", &["trust", mac]).map_err(bluetooth_error)?;
    set_bluetooth_connected(mac, true, runner)
}

// ============================================================================
// 3. PERSONA — Live Niri Windows & Workspaces
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NiriWindow {
    pub id: u64,
    pub title: String,
    pub app_id: String,
    pub workspace_id: Option<u64>,
    pub is_focused: bool,
    /// Column and place in it, from 1; `None` for a floating window.
    pub place: Option<(u16, u16)>,
    /// Width and height in logical pixels.
    pub size: (u32, u32),
    /// Of the program, or of the bridge that brings windows of X11.
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NiriWorkspace {
    pub id: u64,
    pub idx: u8,
    pub name: Option<String>,
    pub output: Option<String>,
    pub is_active: bool,
    pub is_focused: bool,
    pub window_count: usize,
    /// The window in front there.
    pub front: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PersonaSnapshot {
    pub windows: Vec<NiriWindow>,
    pub workspaces: Vec<NiriWorkspace>,
}

impl PersonaSnapshot {
    /// The window that stands for a workspace: the one in front there, or any while niri has not said which.
    pub fn front_window(&self, workspace: &NiriWorkspace) -> Option<&NiriWindow> {
        let mut here = self.windows.iter().filter(|w| w.workspace_id == Some(workspace.id));
        here.clone().find(|w| Some(w.id) == workspace.front).or_else(|| here.next())
    }
}

pub fn parse_niri_windows(json: &str) -> Result<Vec<NiriWindow>, ActionError> {
    let val: Value = serde_json::from_str(json)
        .map_err(|e| ActionError::Parse(format!("niri windows JSON: {e}")))?;
    let arr = val
        .as_array()
        .ok_or_else(|| ActionError::Parse("niri windows is not an array".into()))?;
    let mut windows = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(id) = item.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Untitled")
            .to_string();
        let app_id = item
            .get("app_id")
            .and_then(Value::as_str)
            .unwrap_or("app")
            .to_string();
        let workspace_id = item.get("workspace_id").and_then(Value::as_u64);
        let is_focused = item
            .get("is_focused")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let pair = |key: &str| {
            let v = item.get("layout")?.get(key)?;
            Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?))
        };
        let place = pair("pos_in_scrolling_layout").map(|(c, r)| (c as u16, r as u16));
        let size = pair("tile_size").map_or((0, 0), |(w, h)| (w.max(0.0) as u32, h.max(0.0) as u32));
        windows.push(NiriWindow {
            id,
            title,
            app_id,
            workspace_id,
            is_focused,
            place,
            size,
            pid: item.get("pid").and_then(Value::as_u64).and_then(|p| u32::try_from(p).ok()),
        });
    }
    windows.sort_by(|a, b| b.is_focused.cmp(&a.is_focused).then_with(|| a.id.cmp(&b.id)));
    Ok(windows)
}

pub fn parse_niri_workspaces(
    json: &str,
    windows: &[NiriWindow],
) -> Result<Vec<NiriWorkspace>, ActionError> {
    let val: Value = serde_json::from_str(json)
        .map_err(|e| ActionError::Parse(format!("niri workspaces JSON: {e}")))?;
    let arr = val
        .as_array()
        .ok_or_else(|| ActionError::Parse("niri workspaces is not an array".into()))?;
    let mut wss = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(id) = item.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let idx = item
            .get("idx")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .min(u8::MAX as u64) as u8;
        let name = item.get("name").and_then(Value::as_str).map(str::to_string);
        let output = item.get("output").and_then(Value::as_str).map(str::to_string);
        let is_active = item.get("is_active").and_then(Value::as_bool).unwrap_or(false);
        let is_focused = item
            .get("is_focused")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let window_count = windows
            .iter()
            .filter(|w| w.workspace_id == Some(id))
            .count();
        wss.push(NiriWorkspace {
            id,
            idx,
            name,
            output,
            is_active,
            is_focused,
            window_count,
            front: item.get("active_window_id").and_then(Value::as_u64),
        });
    }
    wss.sort_by_key(|w| (w.output.clone(), w.idx));
    Ok(wss)
}

pub fn read_persona(runner: &dyn CmdRunner) -> Result<PersonaSnapshot, ActionError> {
    let windows = read_niri_windows(runner)?;
    let ws_out = runner.run("niri", &["msg", "--json", "workspaces"])?;
    let workspaces = parse_niri_workspaces(&ws_out.stdout, &windows)?;
    Ok(PersonaSnapshot {
        windows,
        workspaces,
    })
}

pub fn read_niri_windows(runner: &dyn CmdRunner) -> Result<Vec<NiriWindow>, ActionError> {
    parse_niri_windows(&runner.run("niri", &["msg", "--json", "windows"])?.stdout)
}

/// niri reports success even for an id it does not know, so a window that closed meanwhile is looked up first.
pub fn focus_niri_window(id: u64, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    if !read_niri_windows(runner)?.iter().any(|w| w.id == id) {
        return Err(ActionError::Unavailable("That window is already closed".into()));
    }
    let id_s = id.to_string();
    runner.run("niri", &["msg", "action", "focus-window", "--id", &id_s])?;
    Ok(())
}

/// Something done to one window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAct {
    /// To this workspace, and the keyboard with it.
    Bring(u8),
    /// To this workspace, while the keyboard stays.
    SendTo(u8),
    FullScreen,
    Float,
    Centre,
    Picture,
    Close,
}

impl WindowAct {
    /// What it does is to be seen on the desktop, so the menu makes room.
    pub fn leaves_menu(self) -> bool {
        matches!(self, Self::Bring(_) | Self::FullScreen | Self::Float | Self::Centre)
    }
}

pub fn act_on_window(id: u64, act: WindowAct, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    if !read_niri_windows(runner)?.iter().any(|w| w.id == id) {
        return Err(ActionError::Unavailable("That window is already closed".into()));
    }
    let id = id.to_string();
    let run = |args: &[&str]| runner.run("niri", &[&["msg", "action"], args].concat()).map(|_| ());
    match act {
        WindowAct::Bring(to) | WindowAct::SendTo(to) => run(&["move-window-to-workspace", "--window-id", &id, "--focus", "false", &to.to_string()])?,
        WindowAct::FullScreen => run(&["fullscreen-window", "--id", &id])?,
        WindowAct::Float => run(&["toggle-window-floating", "--id", &id])?,
        WindowAct::Centre => run(&["center-window", "--id", &id])?,
        WindowAct::Picture => run(&["screenshot-window", "--id", &id])?,
        WindowAct::Close => return close_window(id.parse().unwrap_or_default(), Duration::from_millis(1500), runner),
    }
    if act.leaves_menu() { run(&["focus-window", "--id", &id]) } else { Ok(()) }
}

/// Asks a window to close and waits for it. Many programs ask something first, and the menu would hide that.
pub fn close_window(id: u64, patience: Duration, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let listed = || read_niri_windows(runner).map(|l| l.iter().any(|w| w.id == id));
    if !listed()? {
        return Err(ActionError::Unavailable("That window is already closed".into()));
    }
    runner.run("niri", &["msg", "action", "close-window", "--id", &id.to_string()])?;
    let until = Instant::now() + patience;
    while listed()? {
        if Instant::now() >= until {
            return Err(ActionError::Unavailable("It is still open and may be asking something. Go there to answer".into()));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

pub fn focus_niri_workspace(idx: u8, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let idx_s = idx.to_string();
    runner.run("niri", &["msg", "action", "focus-workspace", &idx_s])?;
    Ok(())
}

// ============================================================================
// 4. STATUS — System Vitals (Strictly Safe /proc + /sys without NVIDIA)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct DiskUsage {
    pub mount: String,
    pub used_gib: f32,
    pub total_gib: f32,
    pub pct: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusSnapshot {
    pub cpu_model: String,
    pub load_avg: [f32; 3],
    pub cpu_pct: u8,
    pub mem_used_mib: u64,
    pub mem_total_mib: u64,
    pub mem_pct: u8,
    pub disks: Vec<DiskUsage>,
    pub battery_pct: Option<u8>,
    pub battery_status: String,
    pub temp_c: Option<f32>,
    pub uptime: String,
    pub kernel: String,
    pub os_name: String,
    pub power: Result<PowerState, String>,
    pub swap_used_mib: u64,
    pub swap_total_mib: u64,
    /// Bytes received and sent by real network devices since the machine started.
    pub net_bytes: Option<(u64, u64)>,
    /// Clock of the Intel GPU now and at most, in MHz.
    pub gpu_mhz: Option<(u32, u32)>,
    /// What changes from second to second.
    pub machine: Machine,
}

impl StatusSnapshot {
    /// Reads again what changes from second to second. Starts no program.
    pub fn read_again(&mut self, meter: &mut Meter) {
        self.machine = meter.read();
        let fresh = Vitals::read(meter.proc_root(), meter.sys_root());
        let pct = self.machine.cpu_pct.unwrap_or(fresh.load.1);
        (self.load_avg, self.cpu_pct) = (fresh.load.0, pct);
        (self.mem_used_mib, self.mem_total_mib, self.mem_pct) = fresh.memory;
        (self.swap_used_mib, self.swap_total_mib) = fresh.swap;
        (self.battery_pct, self.battery_status) = fresh.battery;
        (self.temp_c, self.uptime, self.net_bytes, self.gpu_mhz) = (fresh.temp_c, fresh.uptime, fresh.net_bytes, fresh.gpu_mhz);
    }
}

/// The quick part of the snapshot.
struct Vitals {
    memory: (u64, u64, u8),
    swap: (u64, u64),
    cpu_model: String,
    load: ([f32; 3], u8),
    uptime: String,
    battery: (Option<u8>, String),
    temp_c: Option<f32>,
    net_bytes: Option<(u64, u64)>,
    gpu_mhz: Option<(u32, u32)>,
}

impl Vitals {
    fn read(proc_root: &Path, sys_root: &Path) -> Self {
        let proc = |f: &str| std::fs::read_to_string(proc_root.join(f)).unwrap_or_default();
        let mem = proc("meminfo");
        let (cpu_model, cores) = parse_cpuinfo(&proc("cpuinfo"));
        let battery = find_battery_dir(sys_root).map_or((None, "AC Power".into()), |bat| {
            let read = |f: &str| read_optional_trimmed(&bat.join(f)).ok().flatten();
            (read("capacity").and_then(|v| v.parse().ok()), read("status").unwrap_or_else(|| "Unknown".into()))
        });
        Self {
            memory: parse_meminfo(&mem),
            swap: parse_swap(&mem),
            cpu_model,
            load: parse_loadavg(&proc("loadavg"), cores),
            uptime: parse_uptime(&proc("uptime")),
            battery,
            temp_c: read_max_thermal_c(sys_root),
            net_bytes: read_net_bytes(sys_root),
            gpu_mhz: read_gpu_mhz(sys_root),
        }
    }
}

/// Used and total swap in MiB.
pub fn parse_swap(meminfo: &str) -> (u64, u64) {
    let kb = |key: &str| meminfo.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
    let total = kb("SwapTotal:");
    (total.saturating_sub(kb("SwapFree:")) / 1024, total / 1024)
}

/// Only devices with hardware behind them: bridges and containers would count the same bytes again.
fn read_net_bytes(sys_root: &Path) -> Option<(u64, u64)> {
    let count = |dev: &Path, f: &str| std::fs::read_to_string(dev.join("statistics").join(f)).ok()?.trim().parse::<u64>().ok();
    let devices = std::fs::read_dir(sys_root.join("class/net")).ok()?.flatten().map(|e| e.path()).filter(|d| d.join("device").exists());
    devices.filter_map(|d| Some((count(&d, "rx_bytes")?, count(&d, "tx_bytes")?))).reduce(|a, b| (a.0 + b.0, a.1 + b.1))
}

/// These files exist for Intel cards only, so the NVIDIA card is never asked anything.
fn read_gpu_mhz(sys_root: &Path) -> Option<(u32, u32)> {
    let read = |card: &Path, f: &str| std::fs::read_to_string(card.join(f)).ok()?.trim().parse::<u32>().ok();
    std::fs::read_dir(sys_root.join("class/drm")).ok()?.flatten().map(|e| e.path()).find_map(|c| Some((read(&c, "gt_act_freq_mhz")?, read(&c, "gt_max_freq_mhz")?)))
}

pub fn parse_meminfo(s: &str) -> (u64, u64, u8) {
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let total_mib = total_kb / 1024;
    let used_mib = used_kb / 1024;
    let pct = if total_kb > 0 {
        ((used_kb * 100) / total_kb).min(100) as u8
    } else {
        0
    };
    (used_mib, total_mib, pct)
}

pub fn parse_loadavg(s: &str, cpu_cores: usize) -> ([f32; 3], u8) {
    let mut parts = s.split_whitespace();
    let l1 = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let l5 = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let l15 = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let cores = cpu_cores.max(1) as f32;
    let pct = ((l1 / cores) * 100.0).round().clamp(0.0, 100.0) as u8;
    ([l1, l5, l15], pct)
}

pub fn parse_uptime(s: &str) -> String {
    let secs = s
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        .max(0.0) as u64;
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours:02}h {mins:02}m")
    } else if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else {
        format!("{mins}m")
    }
}

pub fn parse_os_release(s: &str) -> String {
    for line in s.lines() {
        if let Some(val) = line.strip_prefix("PRETTY_NAME=") {
            return val.trim().trim_matches('"').to_string();
        }
    }
    "Linux".to_string()
}

pub fn parse_df_bytes(stdout: &str) -> Vec<DiskUsage> {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let mount = parts[0].to_string();
        if !seen.insert(mount.clone()) {
            continue;
        }
        let Ok(used) = parts[1].parse::<u64>() else {
            continue;
        };
        let Ok(total) = parts[2].parse::<u64>() else {
            continue;
        };
        let pct = if total > 0 {
            ((used as u128 * 100) / total as u128).min(100) as u8
        } else {
            0
        };
        out.push(DiskUsage {
            mount,
            used_gib: (used as f64 / GIB) as f32,
            total_gib: (total as f64 / GIB) as f32,
            pct,
        });
    }
    out
}

fn parse_cpuinfo(s: &str) -> (String, usize) {
    let mut model = String::new();
    let mut cores = 0usize;
    for line in s.lines() {
        if line.starts_with("processor") {
            cores += 1;
        } else if model.is_empty() && line.starts_with("model name") {
            if let Some((_, val)) = line.split_once(':') {
                model = collapse_single_line(val.trim(), 48);
            }
        }
    }
    if model.is_empty() {
        model = "CPU".to_string();
    }
    (model, cores.max(1))
}

fn read_max_thermal_c(sys_root: &Path) -> Option<f32> {
    let thermal_dir = sys_root.join("class/thermal");
    let entries = std::fs::read_dir(thermal_dir).ok()?;
    let mut max_mc: Option<i64> = None;
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("thermal_zone") {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(entry.path().join("temp")) {
            if let Ok(mc) = raw.trim().parse::<i64>() {
                if (1_000..150_000).contains(&mc) {
                    max_mc = Some(max_mc.map_or(mc, |prev| prev.max(mc)));
                }
            }
        }
    }
    max_mc.map(|mc| mc as f32 / 1000.0)
}

pub fn read_status(
    proc_root: &Path,
    sys_root: &Path,
    os_release_path: &Path,
    runner: &dyn CmdRunner,
) -> StatusSnapshot {
    // The programs below take longer than the meter needs between its two samples.
    let mut meter = Meter::new(proc_root, sys_root);
    let kernel = std::fs::read_to_string(proc_root.join("osrelease"))
        .or_else(|_| std::fs::read_to_string(proc_root.join("sys/kernel/osrelease")))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let os_name = std::fs::read_to_string(os_release_path)
        .map(|s| parse_os_release(&s))
        .unwrap_or_else(|_| "Arch Linux".into());
    let disks = runner
        .run("df", &["-B1", "--output=target,used,size", "/", "/home"])
        .map(|o| parse_df_bytes(&o.stdout))
        .unwrap_or_default();
    let power = read_power(sys_root, runner).map_err(|e| e.to_string());
    let machine = meter.read();
    let v = Vitals::read(proc_root, sys_root);

    StatusSnapshot {
        cpu_model: v.cpu_model,
        load_avg: v.load.0,
        cpu_pct: machine.cpu_pct.unwrap_or(v.load.1),
        mem_used_mib: v.memory.0,
        mem_total_mib: v.memory.1,
        mem_pct: v.memory.2,
        disks,
        battery_pct: v.battery.0,
        battery_status: v.battery.1,
        temp_c: v.temp_c,
        uptime: v.uptime,
        kernel,
        os_name,
        power,
        swap_used_mib: v.swap.0,
        swap_total_mib: v.swap.1,
        net_bytes: v.net_bytes,
        gpu_mhz: v.gpu_mhz,
        machine,
    }
}

// ============================================================================
// 5. QUEST — Personal Tasks, Systemd User Units & Pacman Status
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestTask {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserService {
    pub unit: String,
    pub state: String,
    pub sub_state: String,
    pub description: String,
}

/// A package with its version before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upgrade {
    pub name: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestSnapshot {
    pub tasks: Vec<QuestTask>,
    pub services: Vec<UserService>,
    pub package_count: Option<usize>,
    pub last_upgrade: Option<String>,
    /// What that upgrade brought.
    pub upgraded: Vec<Upgrade>,
}

fn default_quest_tasks() -> Vec<QuestTask> {
    vec![
        QuestTask {
            id: "igpu-check".into(),
            title: "Verify Intel iGPU active & NVIDIA idle".into(),
            detail: "Daily health check · 0 NVIDIA FDs".into(),
            done: false,
        },
        QuestTask {
            id: "sync-notes".into(),
            title: "Review study notes & backup configs".into(),
            detail: "Keep ~/Documents/Study Docs synced".into(),
            done: false,
        },
        QuestTask {
            id: "system-update".into(),
            title: "Check Arch Linux package updates".into(),
            detail: "Inspect packages & mirror health".into(),
            done: false,
        },
        QuestTask {
            id: "clean-desk".into(),
            title: "Clear Downloads & clipboard history".into(),
            detail: "Desktop workspace hygiene".into(),
            done: false,
        },
    ]
}

pub fn default_quests_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
                .unwrap_or_else(|| PathBuf::from("."))
        });
    base.join("p3r-desktop/quests.json")
}

pub fn load_quest_tasks(path: &Path) -> Vec<QuestTask> {
    let Ok(bytes) = std::fs::read(path) else {
        return default_quest_tasks();
    };
    let Ok(Value::Array(arr)) = serde_json::from_slice::<Value>(&bytes) else {
        return default_quest_tasks();
    };
    let was_empty = arr.is_empty();
    let parsed: Vec<QuestTask> = arr
        .into_iter()
        .enumerate()
        .filter_map(|(i, v)| {
            let obj = v.as_object()?;
            let title = obj.get("title").and_then(Value::as_str)?.trim().to_string();
            if title.is_empty() {
                return None;
            }
            let id = obj
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("task-{i}"));
            let detail = obj
                .get("detail")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let done = obj.get("done").and_then(Value::as_bool).unwrap_or(false);
            Some(QuestTask {
                id,
                title,
                detail,
                done,
            })
        })
        .collect();
    // An empty list is one that its owner emptied; one without a single readable task is broken.
    if parsed.is_empty() && !was_empty {
        default_quest_tasks()
    } else {
        parsed
    }
}

/// Puts the shared task list first. The examples are only for a desktop that has neither list; an emptied one
/// is a list too.
pub fn add_shared_tasks(quests: &mut QuestSnapshot, own_list: bool, has_shared: bool, shared: Vec<QuestTask>) {
    if has_shared && !own_list {
        quests.tasks.clear();
    }
    quests.tasks.splice(0..0, shared);
}

pub fn save_quest_tasks(path: &Path, tasks: &[QuestTask]) -> Result<(), ActionError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ActionError::Io(format!("{}: {e}", parent.display())))?;
    }
    let arr: Vec<Value> = tasks
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "title": t.title,
                "detail": t.detail,
                "done": t.done,
            })
        })
        .collect();
    let body = serde_json::to_vec_pretty(&Value::Array(arr))
        .map_err(|e| ActionError::Parse(e.to_string()))?;
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, body).map_err(|e| ActionError::Io(format!("{}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        ActionError::Io(format!("{}: {e}", path.display()))
    })
}

pub fn toggle_quest_task(path: &Path, id: &str) -> Result<(), ActionError> {
    let mut tasks = load_quest_tasks(path);
    if let Some(task) = tasks.iter_mut().find(|t| t.id == id) {
        task.done = !task.done;
    }
    save_quest_tasks(path, &tasks)
}

/// Takes a task off the list for good.
pub fn remove_quest_task(path: &Path, id: &str) -> Result<(), ActionError> {
    let mut tasks = load_quest_tasks(path);
    tasks.retain(|t| t.id != id);
    save_quest_tasks(path, &tasks)
}

pub fn parse_systemd_user_units(stdout: &str) -> Vec<UserService> {
    let mut units = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim().trim_start_matches(['●', '*', ' ']);
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        units.push(UserService {
            unit: parts[0].to_string(),
            state: parts[2].to_string(),
            sub_state: parts[3].to_string(),
            description: parts[4..].join(" "),
        });
    }
    units.sort_by(|a, b| {
        let rank = |u: &UserService| match u.state.as_str() {
            "failed" => 0,
            "active" => 1,
            _ => 2,
        };
        rank(a).cmp(&rank(b)).then_with(|| a.unit.cmp(&b.unit))
    });
    units.truncate(40);
    units
}

pub fn parse_pacman_last_upgrade(log: &str) -> Option<String> {
    for line in log.lines().rev() {
        if line.contains("starting full system upgrade") {
            let inside = line.strip_prefix('[')?.split(']').next()?;
            let clean = inside.replace('T', " ");
            return Some(clean.chars().take(16).collect());
        }
    }
    None
}

/// The packages that the last full upgrade made newer. What was installed after it is no part of it.
pub fn parse_pacman_upgraded(log: &str) -> Vec<Upgrade> {
    let Some(at) = log.rfind("starting full system upgrade") else { return Vec::new() };
    log[at..]
        .lines()
        .take_while(|l| !l.contains("[ALPM] transaction completed"))
        .filter_map(|l| {
            let (name, versions) = l.split_once("[ALPM] upgraded ")?.1.split_once(" (")?;
            let (from, to) = versions.strip_suffix(')')?.split_once(" -> ")?;
            Some(Upgrade { name: name.into(), from: from.into(), to: to.into() })
        })
        .collect()
}

pub fn read_quests(
    tasks_path: &Path,
    pacman_log: &Path,
    runner: &dyn CmdRunner,
) -> QuestSnapshot {
    let tasks = load_quest_tasks(tasks_path);
    let services = runner
        .run(
            "systemctl",
            &[
                "--user",
                "list-units",
                "--type=service",
                "--all",
                "--no-pager",
                "--no-legend",
            ],
        )
        .map(|o| parse_systemd_user_units(&o.stdout))
        .unwrap_or_default();
    let package_count = runner
        .run("pacman", &["-Qq"])
        .ok()
        .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count());
    let log = std::fs::read(pacman_log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let (last_upgrade, upgraded) = (parse_pacman_last_upgrade(&log), parse_pacman_upgraded(&log));
    QuestSnapshot {
        tasks,
        services,
        package_count,
        last_upgrade,
        upgraded,
    }
}


// ============================================================================
// 6. COMMU (Social Link) — Network, Saved Connections & Wi-Fi Scan
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WifiAp {
    pub in_use: bool,
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    /// The UUID of the profile that is kept for this network.
    pub saved: Option<String>,
    /// 0 when it is not known.
    pub freq_mhz: u32,
}

impl WifiAp {
    pub fn band(&self) -> Option<&'static str> {
        match self.freq_mhz {
            2400..=2500 => Some("2.4 GHz"),
            4900..=5924 => Some("5 GHz"),
            5925..=7125 => Some("6 GHz"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedConnection {
    pub name: String,
    pub conn_type: String,
    pub device: String,
    pub active: bool,
    pub uuid: String,
}

/// What it takes to join a network that is not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiLock {
    Open,
    Password,
    /// A company login or an old kind of key.
    Other,
}

pub fn wifi_lock(security: &str) -> WifiLock {
    if security.contains("802.1X") || security.contains("WEP") {
        WifiLock::Other
    } else if security.contains("WPA") {
        WifiLock::Password
    } else {
        WifiLock::Open
    }
}

/// A password. It never shows in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// How to join a network: `saved` is its profile, `password` a new one that was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiJoin {
    pub ssid: String,
    pub security: String,
    pub saved: Option<String>,
    pub password: Option<Secret>,
}

/// Whether a reading looks for networks again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    No,
    /// When the last search is half a minute old. Takes some seconds then.
    Auto,
    Yes,
}

pub const WRONG_PASSWORD: &str = "The password is not right.";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommuSnapshot {
    pub wifi_enabled: Option<bool>,
    pub connections: Vec<SavedConnection>,
    pub wifi_aps: Vec<WifiAp>,
    pub bluetooth: Vec<BluetoothDevice>,
    /// Of this machine in the Wi-Fi network in use.
    pub address: Option<String>,
    /// The network wants a sign-in on a web page first.
    pub portal: bool,
    /// `None` on a machine without Cloudflare WARP.
    pub warp: Option<Warp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarpState {
    On,
    Connecting,
    Off,
    /// The program is there, its service does not answer.
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warp {
    pub state: WarpState,
    /// Why it is off, in words for the page; empty when there is nothing to say.
    pub reason: String,
}

/// The tunnel of WARP as NetworkManager sees it. Only WARP's own service can switch it.
const WARP_TUNNEL: &str = "CloudflareWARP";

/// One answer of `warp-cli -j status`. The shell reads the same in `Hud.js`, `warpState`.
pub fn parse_warp(json: &str) -> Option<Warp> {
    let v: Value = serde_json::from_str(json).ok()?;
    let state = match v["status"].as_str()? {
        "Connected" => WarpState::On,
        "Connecting" => WarpState::Connecting,
        _ => WarpState::Off,
    };
    let key = v["reason"].as_str().or_else(|| v["reason"].as_object()?.keys().next().map(String::as_str)).unwrap_or("");
    let reason = match key {
        _ if state != WarpState::Off => "",
        "InternalTunnelError" => "The tunnel broke",
        "SettingsChanged" => "Its settings changed",
        "Manual" => "Turned off by hand",
        "NoNetwork" => "There is no network",
        _ => "",
    };
    Some(Warp { state, reason: reason.into() })
}

pub fn read_warp(runner: &dyn CmdRunner) -> Option<Warp> {
    match runner.run_within(3, "warp-cli", &["-j", "status"]) {
        Ok(o) => parse_warp(&o.stdout),
        // 127 is what `timeout` says when there is no such program.
        Err(ActionError::Spawn { .. } | ActionError::Failed { code: Some(127), .. }) => None,
        Err(_) => Some(Warp { state: WarpState::Stopped, reason: String::new() }),
    }
}

/// Switches WARP and looks every `pause` whether it has done so. Its terms are for the owner to accept, never for this menu.
pub fn set_warp(on: bool, pause: std::time::Duration, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run_within(10, "warp-cli", &[if on { "connect" } else { "disconnect" }]).map_err(|e| {
        let terms = matches!(&e, ActionError::Failed { stderr, .. } if stderr.to_lowercase().contains("terms of service"));
        ActionError::Unavailable(if terms { "Open the WARP app once and accept its terms." } else { "The WARP service does not answer." }.into())
    })?;
    for _ in 0..30 {
        let wanted = if on { WarpState::On } else { WarpState::Off };
        if read_warp(runner).is_some_and(|w| w.state == wanted) {
            return Ok(());
        }
        std::thread::sleep(pause);
    }
    Err(ActionError::Unavailable(format!("{} connected after 15 seconds.", if on { "Not" } else { "Still" })))
}

pub fn parse_nmcli_wifi_list(stdout: &str) -> Vec<WifiAp> {
    let mut best_by_ssid: BTreeMap<String, WifiAp> = BTreeMap::new();
    for line in stdout.lines() {
        let fields = split_nmcli_terse_line(line.trim_end());
        if fields.len() < 3 {
            continue;
        }
        let in_use = fields[0].trim() == "*";
        let ssid = fields[1].trim().to_string();
        if ssid.is_empty() {
            continue;
        }
        let signal = fields[2].trim().parse::<u8>().unwrap_or(0).min(100);
        let security = fields
            .get(3)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && *s != "--")
            .unwrap_or("OPEN")
            .to_string();
        let entry = WifiAp {
            in_use,
            ssid: ssid.clone(),
            signal,
            security,
            saved: None,
            freq_mhz: fields.get(4).and_then(|f| f.split_whitespace().next()?.parse().ok()).unwrap_or(0),
        };
        match best_by_ssid.get(&ssid) {
            Some(prev) if prev.in_use || (!entry.in_use && prev.signal >= entry.signal) => {}
            _ => {
                best_by_ssid.insert(ssid, entry);
            }
        }
    }
    let mut aps: Vec<WifiAp> = best_by_ssid.into_values().collect();
    aps.sort_by(|a, b| {
        b.in_use
            .cmp(&a.in_use)
            .then_with(|| b.signal.cmp(&a.signal))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    aps
}

/// The SSID of each saved Wi-Fi profile, with the profile. One in use comes first where several are for one network.
fn saved_ssids(connections: &[SavedConnection], runner: &dyn CmdRunner) -> Vec<(String, String)> {
    let wifi: Vec<&str> = connections.iter().filter(|c| c.conn_type == "802-11-wireless").map(|c| c.uuid.as_str()).collect();
    if wifi.is_empty() {
        return Vec::new();
    }
    let mut args = vec!["-g", "connection.uuid,802-11-wireless.ssid", "connection", "show"];
    args.extend(wifi.iter().flat_map(|u| ["uuid", *u]));
    let Ok(out) = runner.run("nmcli", &args) else { return Vec::new() };
    let mut lines = out.stdout.lines();
    let mut found = Vec::new();
    while let Some(line) = lines.next() {
        if wifi.contains(&line) {
            if let Some(ssid) = lines.next().and_then(|l| split_nmcli_terse_line(l).into_iter().next()) {
                found.push((ssid, line.to_string()));
            }
        }
    }
    found
}

pub fn read_commu(runner: &dyn CmdRunner, rescan: bool) -> CommuSnapshot {
    read_links(runner, if rescan { Scan::Yes } else { Scan::No })
}

pub fn read_links(runner: &dyn CmdRunner, scan: Scan) -> CommuSnapshot {
    let wifi_enabled = runner
        .run("nmcli", &["radio", "wifi"])
        .ok()
        .and_then(|o| match o.stdout.trim() {
            "enabled" => Some(true),
            "disabled" => Some(false),
            _ => None,
        });

    let mut active_devices: BTreeMap<String, String> = BTreeMap::new();
    if let Ok(act) = runner.run(
        "nmcli",
        &["-t", "-f", "UUID,TYPE,DEVICE", "connection", "show", "--active"],
    ) {
        for line in act.stdout.lines() {
            let f = split_nmcli_terse_line(line.trim_end());
            if let Some(uuid) = f.first() {
                let dev = f.get(2).cloned().unwrap_or_default();
                active_devices.insert(uuid.clone(), dev);
            }
        }
    }

    let mut connections = Vec::new();
    if let Ok(all) = runner.run("nmcli", &["-t", "-f", "NAME,UUID,TYPE", "connection", "show"]) {
        for line in all.stdout.lines() {
            let f = split_nmcli_terse_line(line.trim_end());
            let Some(name) = f.first().filter(|n| !n.is_empty()) else {
                continue;
            };
            let uuid = f.get(1).cloned().unwrap_or_default();
            let conn_type = f.get(2).cloned().unwrap_or_default();
            // Plumbing of containers and of the machine itself, nothing to connect with.
            if matches!(conn_type.as_str(), "bridge" | "loopback" | "veth") || (conn_type == "tun" && name == WARP_TUNNEL) {
                continue;
            }
            let device = active_devices.get(&uuid).cloned().unwrap_or_default();
            let active = active_devices.contains_key(&uuid);
            connections.push(SavedConnection {
                name: name.clone(),
                conn_type,
                device,
                active,
                uuid,
            });
        }
    }
    connections.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.cmp(&b.name)));

    let rescan_arg = match scan {
        Scan::No => "no",
        Scan::Auto => "auto",
        Scan::Yes => "yes",
    };
    let mut wifi_aps = runner
        .run(
            "nmcli",
            &[
                "-t",
                "-f",
                "IN-USE,SSID,SIGNAL,SECURITY,FREQ",
                "device",
                "wifi",
                "list",
                "--rescan",
                rescan_arg,
            ],
        )
        .map(|o| parse_nmcli_wifi_list(&o.stdout))
        .unwrap_or_default();

    let saved = saved_ssids(&connections, runner);
    for ap in &mut wifi_aps {
        ap.saved = saved.iter().find(|(ssid, _)| *ssid == ap.ssid).map(|(_, uuid)| uuid.clone());
    }
    let address = connections
        .iter()
        .find(|c| c.active && c.conn_type == "802-11-wireless" && !c.device.is_empty())
        .and_then(|c| runner.run("nmcli", &["-g", "IP4.ADDRESS", "device", "show", &c.device]).ok())
        .and_then(|o| o.stdout.trim().split('/').next().map(str::to_string))
        .filter(|a| !a.is_empty());
    // Only this answer is of use: "limited" also comes when a firewall or a VPN keeps the check from its server.
    let portal = runner.run("nmcli", &["networking", "connectivity"]).is_ok_and(|o| o.stdout.trim() == "portal");

    CommuSnapshot {
        address,
        portal,
        warp: read_warp(runner),
        wifi_enabled,
        connections,
        wifi_aps,
        bluetooth: read_bluetooth(runner).into_iter().filter(|d| d.paired || d.connected).collect(),
    }
}

/// Waits for NetworkManager at most this long, in seconds.
const LINK_WAIT: &str = "30";

/// `nmcli` for something that takes its time. Its reasons are read here, so they must not be translated.
fn nmcli_waiting(args: &[&str], runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner
        .run_within(40, "env", &[&["LC_ALL=C", "nmcli", "-w", LINK_WAIT], args].concat())
        .map(|_| ())
        .map_err(|e| ActionError::Unavailable(link_error(&e).into()))
}

/// Why a connection failed, in words for the page. The text of `nmcli` itself is never shown.
fn link_error(e: &ActionError) -> &'static str {
    let ActionError::Failed { stderr, code, .. } = e else { return "No answer. Try again." };
    let says = |words: &[&str]| words.iter().any(|w| stderr.contains(w));
    if says(&["Secrets were required", "secrets", "psk"]) {
        WRONG_PASSWORD
    } else if says(&["could not be found", "No network with SSID", "No suitable device"]) {
        "Out of reach."
    } else if *code == Some(3) || says(&["Timeout expired"]) {
        "No answer in 30 seconds."
    } else if says(&["IP configuration"]) {
        "It gave this machine no address."
    } else if says(&["Not authorized", "Insufficient privileges", "not authorized"]) {
        "You are not allowed to change this."
    } else {
        "It did not work."
    }
}

/// By UUID: two profiles may have the same name.
pub fn set_connection_active(
    uuid: &str,
    up: bool,
    runner: &dyn CmdRunner,
) -> Result<(), ActionError> {
    nmcli_waiting(&["connection", if up { "up" } else { "down" }, "uuid", uuid], runner)
}

/// Deletes the profile, and the password with it.
pub fn forget_connection(uuid: &str, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner
        .run_within(10, "env", &["LC_ALL=C", "nmcli", "connection", "delete", "uuid", uuid])
        .map(|_| ())
        .map_err(|e| ActionError::Unavailable(link_error(&e).into()))
}

/// Joins a network. A password goes to `nmcli` through its standard input: the command line of a program can be read by
/// every other one.
pub fn join_wifi(join: &WifiJoin, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let Some(password) = &join.password else {
        return match &join.saved {
            Some(uuid) => nmcli_waiting(&["connection", "up", "uuid", uuid], runner),
            None => nmcli_waiting(&["device", "wifi", "connect", &join.ssid], runner),
        };
    };
    // `nmcli` cuts such spaces off, and a line break would be a command to it.
    if password.0.trim() != password.0 || password.0.chars().any(char::is_control) {
        return Err(ActionError::Unavailable("Spaces at its ends do not work here.".into()));
    }
    let nmcli = |args: &[&str]| runner.run_within(10, "env", &[&["LC_ALL=C", "nmcli"], args].concat());
    let uuid = match &join.saved {
        Some(uuid) => uuid.clone(),
        // Not joined by itself until it has worked once.
        None => {
            let key = if join.security.contains("WPA1") || join.security.contains("WPA2") { "wpa-psk" } else { "sae" };
            let added = nmcli(&["connection", "add", "type", "wifi", "con-name", &join.ssid, "ssid", &join.ssid, "autoconnect", "no", "wifi-sec.key-mgmt", key])
                .map_err(|e| ActionError::Unavailable(link_error(&e).into()))?;
            added
                .stdout
                .rsplit(['(', ')'])
                .find(|w| w.len() == 36 && w.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
                .map(str::to_string)
                .ok_or_else(|| ActionError::Unavailable("It did not work.".into()))?
        }
    };
    // Its exit code says nothing about whether the password was kept; going up does. Typed at a terminal, its commands go
    // to a history file in the home directory: here there is no such place, whatever a later version does.
    let _ = runner.run_typing(10, &format!("set wifi-sec.psk {}\nsave persistent\nquit\n", password.0), "env", &["HOME=/nonexistent", "nmcli", "connection", "edit", "uuid", &uuid]);
    let joined = nmcli_waiting(&["connection", "up", "uuid", &uuid], runner);
    if join.saved.is_none() {
        // A failure here leaves a network that works now and is not joined by itself later: no reason to say it failed.
        let _ = match joined {
            Ok(()) => nmcli(&["connection", "modify", "uuid", &uuid, "connection.autoconnect", "yes"]),
            Err(_) => nmcli(&["connection", "delete", "uuid", &uuid]),
        };
    }
    joined
}

// ============================================================================
// 7. CALENDAR — Pure Date Math, Synodic Moon Phase & Agenda Notes
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    pub fn ymd_string(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonPhaseInfo {
    pub name: &'static str,
    pub age_days: f32,
    pub illumination_pct: u8,
    pub days_to_full_moon: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalendarNote {
    /// `YYYY-MM-DD`; empty for a task without a day.
    pub date: String,
    pub title: String,
    pub category: String,
    /// `HH:MM`, or empty when it lasts all day.
    pub time: String,
    /// Place and description.
    pub detail: String,
    /// Can be ticked off; the name to do it by.
    pub task: Option<String>,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarSnapshot {
    pub today: CalendarDate,
    pub notes: Vec<CalendarNote>,
    /// `MM/DD HH:MM` of the last answer from Google Calendar.
    pub synced: Option<String>,
}

impl CalendarSnapshot {
    /// What stands on `day`, by time. Today also has the tasks without a day and those that are overdue.
    pub fn on(&self, day: CalendarDate) -> Vec<&CalendarNote> {
        let (key, today) = (day.ymd_string(), self.today.ymd_string());
        let mut v: Vec<_> = self.notes.iter().filter(|n| n.date == key || (key == today && n.task.is_some() && !n.done && n.date < today) || (key == today && n.date.is_empty())).collect();
        v.sort_by_key(|n| (n.task.is_some() && n.time.is_empty(), n.time.clone()));
        v
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 30,
    }
}

/// Howard Hinnant's civil-to-days since 1970-01-01.
fn days_from_civil(d: CalendarDate) -> i64 {
    let y = d.year as i64 - if d.month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = d.month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d.day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of `days_from_civil` returning Gregorian date from days since 1970-01-01.
fn civil_from_days(z: i64) -> CalendarDate {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = (mp + if mp < 10 { 3 } else { -9 }) as u8;
    let year = (y + if month <= 2 { 1 } else { 0 }) as i32;
    CalendarDate { year, month, day }
}

/// Returns Monday = 0 .. Sunday = 6 (1970-01-01 was Thursday = 3).
pub fn weekday_mon0(date: CalendarDate) -> u8 {
    ((days_from_civil(date) + 3).rem_euclid(7)) as u8
}

pub fn shift_month(year: i32, month: u8, delta: i32) -> (i32, u8) {
    let total = year * 12 + (month.clamp(1, 12) as i32 - 1) + delta;
    let next_y = total.div_euclid(12);
    let next_m = (total.rem_euclid(12) + 1) as u8;
    (next_y, next_m)
}

pub fn shift_days(date: CalendarDate, delta: i32) -> CalendarDate {
    civil_from_days(days_from_civil(date) + delta as i64)
}

/// Computes approximate lunar age, illumination %, and Dark Hour Full Moon countdown.
pub fn moon_phase_for(date: CalendarDate) -> MoonPhaseInfo {
    const SYNODIC: f64 = 29.53058867;
    // Noon of `date` relative to reference New Moon epoch 2000-01-06 18:14 UTC (`days_from_civil = 10962 + 0.7597`).
    let day_noon = days_from_civil(date) as f64 + 0.5;
    let ref_new_moon = 10962.0 + 0.759722;
    let age = (day_noon - ref_new_moon).rem_euclid(SYNODIC);
    let half = SYNODIC * 0.5;
    let illum = ((1.0 - (2.0 * std::f64::consts::PI * age / SYNODIC).cos()) * 50.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    // Half a day on either side of the full moon is the day of it, before as well as after.
    let to_full = ((half - age + 0.5).rem_euclid(SYNODIC) - 0.5).round().clamp(0.0, 29.0) as u8;
    let name = if age < 1.5 || age >= SYNODIC - 1.5 {
        "New Moon"
    } else if to_full == 0 {
        "FULL MOON"
    } else if age < half {
        if age < half * 0.5 - 1.0 {
            "Waxing Crescent"
        } else if age < half * 0.5 + 1.0 {
            "First Quarter"
        } else {
            "Waxing Gibbous"
        }
    } else if age < SYNODIC - half * 0.5 - 1.0 {
        "Waning Gibbous"
    } else if age < SYNODIC - half * 0.5 + 1.0 {
        "Last Quarter"
    } else {
        "Waning Crescent"
    };
    MoonPhaseInfo {
        name,
        age_days: age as f32,
        illumination_pct: illum,
        days_to_full_moon: to_full,
    }
}

pub fn default_calendar_notes_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
                .unwrap_or_else(|| PathBuf::from("."))
        });
    base.join("p3r-desktop/calendar.json")
}

fn parse_ymd(s: &str) -> Option<CalendarDate> {
    let mut parts = s.trim().split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    Some(CalendarDate { year, month, day })
}

pub fn read_calendar(notes_path: &Path, runner: &dyn CmdRunner) -> CalendarSnapshot {
    let today = runner
        .run("date", &["+%Y-%m-%d"])
        .ok()
        .and_then(|o| parse_ymd(&o.stdout))
        .unwrap_or_else(|| {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            civil_from_days(secs.div_euclid(86_400))
        });

    let notes = std::fs::read(notes_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_array().cloned())
        .map(|arr| {
            arr.into_iter()
                .filter_map(|v| {
                    let obj = v.as_object()?;
                    let date = obj.get("date").and_then(Value::as_str)?.to_string();
                    let title = obj.get("title").and_then(Value::as_str)?.to_string();
                    let category = obj
                        .get("category")
                        .and_then(Value::as_str)
                        .unwrap_or("Note")
                        .to_string();
                    Some(CalendarNote { date, title, category, ..Default::default() })
                })
                .collect()
        })
        .unwrap_or_default();

    CalendarSnapshot { today, notes, synced: None }
}

/// The events and tasks of the Mizu rice: the cache of Google Calendar, its own calendar card and its task list. Shared,
/// so that both rices show the same days and a tick in one counts in the other.
pub struct SharedDays {
    pub dir: PathBuf,
}

impl SharedDays {
    pub fn from_env() -> Self {
        let set = |k: &str| std::env::var(k).ok().filter(|s| !s.is_empty()).map(PathBuf::from);
        let base = set("XDG_CACHE_HOME").or_else(|| set("HOME").map(|h| h.join(".cache"))).unwrap_or_else(|| PathBuf::from("."));
        Self { dir: base.join("mizu/state") }
    }

    fn json(&self, name: &str) -> Option<Value> {
        serde_json::from_slice(&std::fs::read(self.dir.join(name)).ok()?).ok()
    }

    /// Adds everything to `cal`.
    pub fn fill(&self, cal: &mut CalendarSnapshot) {
        let google = self.json("gcal-events.json");
        cal.synced = google.as_ref().and_then(|g| g["updatedAt"].as_str()).and_then(|t| Some(format!("{}/{} {}", t.get(5..7)?, t.get(8..10)?, t.get(11..16)?)));
        for (from, source) in [(google, "Google Calendar"), (self.json("calendarcard.json"), "Calendar")] {
            let events = from.as_ref().and_then(|v| v["events"].as_array()).into_iter().flatten();
            cal.notes.extend(events.filter_map(|e| {
                let text = |k: &str| e[k].as_str().unwrap_or("").trim().to_string();
                let own_task = source == "Calendar" && e["kind"] == "deadline";
                parse_ymd(&text("date"))?;
                (!text("title").is_empty()).then(|| CalendarNote {
                    date: text("date"),
                    title: text("title"),
                    category: source.into(),
                    time: text("time"),
                    detail: text("note"),
                    task: own_task.then(|| format!("card:{}", text("id"))),
                    done: e["done"] == true,
                })
            }));
        }
        cal.notes.extend(self.tasks().into_iter().map(|t| CalendarNote { title: t.title, category: "Task".into(), task: Some(t.id), done: t.done, ..Default::default() }));
    }

    /// The task list, which has no days.
    pub fn tasks(&self) -> Vec<QuestTask> {
        let todo = self.json("todo.json");
        let items = todo.as_ref().and_then(|v| v["items"].as_array()).into_iter().flatten().enumerate();
        items.filter_map(|(i, t)| {
            let title = t["title"].as_str()?.to_string();
            Some(QuestTask { id: format!("todo:{i}:{title}"), title, detail: "From your task list".into(), done: t["done"] == true })
        }).collect()
    }

    /// Whether `id` is one of the tasks here.
    pub fn owns(id: &str) -> bool {
        id.starts_with("todo:") || id.starts_with("card:")
    }

    /// Whether there is a shared task list, be it empty.
    pub fn has_task_list(&self) -> bool {
        self.json("todo.json").is_some_and(|v| v["items"].is_array())
    }

    /// Ticks a task off, or back on. Everything else in the file stays.
    pub fn toggle(&self, id: &str) -> Result<(), ActionError> {
        self.change(id, |tasks, i| tasks[i]["done"] = Value::Bool(tasks[i]["done"] != true))
    }

    /// Takes a task off the list for good. Everything else in the file stays.
    pub fn remove(&self, id: &str) -> Result<(), ActionError> {
        self.change(id, |tasks, i| {
            tasks.remove(i);
        })
    }

    fn change(&self, id: &str, edit: impl FnOnce(&mut Vec<Value>, usize)) -> Result<(), ActionError> {
        let gone = || ActionError::Parse("this task is no longer there".into());
        let (name, list) = if id.starts_with("todo:") { ("todo.json", "items") } else { ("calendarcard.json", "events") };
        let mut v = self.json(name).ok_or_else(gone)?;
        let items = v[list].as_array_mut().ok_or_else(gone)?;
        let hit = items.iter().enumerate().position(|(i, t)| match id.strip_prefix("card:") {
            Some(card) => t["id"] == card,
            None => id == format!("todo:{i}:{}", t["title"].as_str().unwrap_or("")),
        });
        edit(items, hit.ok_or_else(gone)?);
        let (path, tmp) = (self.dir.join(name), self.dir.join(format!("{name}.p3r.{}", std::process::id())));
        std::fs::write(&tmp, v.to_string() + "\n").and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            ActionError::Io(format!("{}: {e}", path.display()))
        })
    }

    /// Google has not answered for a quarter of an hour.
    pub fn is_old(&self) -> bool {
        let age = std::fs::metadata(self.dir.join("gcal-events.json")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        age.is_none_or(|a| a > std::time::Duration::from_secs(900))
    }
}

/// Fetches Google Calendar; slow. Without links in `~/.config/mizu/gcal.json` it does nothing.
pub fn sync_calendar(script: &Path, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    runner.run_within(60, "python3", &["-I", &script.to_string_lossy()]).map(|_| ())
}

#[cfg(test)]
mod item_tests {
    use super::*;

    #[test]
    fn a_file_that_has_gone_is_named_before_any_program_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        let path = file.to_string_lossy().into_owned();
        assert!(still_there(&path).unwrap_err().to_string().contains("not there any more"));
        std::fs::write(&file, "x").unwrap();
        assert!(still_there(&path).is_ok());
    }

    #[test]
    fn an_address_is_opened_only_when_it_is_all_there_is() {
        assert_eq!(link_in(" https://a.b/c?d=e \n"), Some("https://a.b/c?d=e"));
        for no in ["https://", "see https://a.b", "https://a.b and more", "file:///etc/passwd", "javascript:x", "-h"] {
            assert_eq!(link_in(no), None, "{no}");
        }
    }

    #[test]
    fn no_file_name_can_end_the_quotes_around_its_address() {
        assert_eq!(file_uri("/a b/it's \"$(x)\" é.txt"), "file:///a%20b/it%27s%20%22%24%28x%29%22%20%C3%A9.txt");
    }

    #[test]
    fn a_saved_picture_never_replaces_another() {
        let dir = tempfile::tempdir().unwrap();
        let names: Vec<_> = (0..3).map(|i| save_new(&[i], dir.path(), "png").unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["clipboard-1.png", "clipboard-2.png", "clipboard-3.png"]);
        assert_eq!(std::fs::read(dir.path().join("clipboard-1.png")).unwrap(), [0]);
        let text = ClipboardEntry { id: String::new(), preview: "no picture".into() };
        assert!(save_clip_picture(&text, dir.path()).is_err());
    }

    #[test]
    fn pactl_tells_how_a_device_is_connected_and_what_it_does() {
        let json = r#"[
 {"name":"a","description":"DAC","state":"RUNNING","sample_specification":"s32le 2ch 44100Hz","active_port":"analog-output","properties":{"object.id":"1","device.bus":"usb"}},
 {"name":"b","description":"TV","state":"SUSPENDED","sample_specification":"s32le 6ch 48000Hz","active_port":"hdmi-output-0","properties":{"object.id":"2","device.bus":"pci"}},
 {"name":"c","description":"Buds","state":"IDLE","sample_specification":"s16le 1ch 16000Hz","active_port":"headset-output","properties":{"object.id":"3","device.bus":"bluetooth","device.form_factor":"headset"}},
 {"name":"d","description":"EQ","properties":{"object.id":"4"}}]"#;
        let got: Vec<_> = parse_pactl_sinks(json, "a").into_iter().map(|k| (k.more.via, k.more.channel_words(), k.more.rate_words(), k.more.state, k.more.worn)).collect();
        let w = |a: &'static str, b: &str, c: &str, d: &'static str, e| (a, b.to_string(), c.to_string(), d, e);
        assert_eq!(got, [w("USB", "Stereo", "44.1 kHz", "Playing", false), w("HDMI", "5.1", "48 kHz", "Asleep", false), w("Bluetooth", "Mono", "16 kHz", "Quiet", true), w("Software", "", "", "", false)]);
    }
}
