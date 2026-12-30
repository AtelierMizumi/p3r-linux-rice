//! The session keys that the Shortcuts page can change. What was changed stands in `settings.json`; niri reads it from
//! `keys.kdl` beside it, which is written from there and never read back. niri lets a later file win for the same key, and
//! this one comes last, after the owner's own.
use serde_json::{Map, Value};
use std::path::Path;

const SESSION: &str = include_str!("../../../session/p3r-niri.kdl");

/// Name in the settings, what it does, and the key `session/p3r-niri.kdl` gives it.
const CHANGEABLE: [(&str, &str, &str); 28] = [
    ("menu", "Camp menu", "Mod+Space"),
    ("search", "Search apps, windows, pages", "Mod+D"),
    ("sound", "Sound, Bluetooth, brightness", "Mod+S"),
    ("network", "Wi-Fi, WARP, VPN", "Mod+W"),
    ("clipboard", "Clipboard", "Mod+Shift+V"),
    ("settings", "Settings", "Mod+Alt+S"),
    ("messages", "Messages", "Mod+N"),
    ("quiet", "Quiet: only count messages", "Mod+Shift+N"),
    ("keys", "This page", "Mod+Slash"),
    ("terminal", "Terminal", "Mod+Return"),
    ("files", "Files", "Mod+E"),
    ("screens", "Screens", "Mod+P"),
    ("typing", "Typing: next language", "Mod+BackSpace"),
    ("vietnamese", "Typing: Vietnamese", "Mod+Alt+Space"),
    ("japanese", "Typing: Japanese", "Mod+Shift+Space"),
    ("floors", "Floors of Tartarus", "Mod+Tab"),
    ("overview", "All windows", "Mod+O"),
    ("close", "Close the window", "Mod+Q"),
    ("maximize", "Maximize the window", "Mod+F"),
    ("fullscreen", "Full screen", "Mod+Shift+F"),
    ("float", "Float the window", "Mod+V"),
    ("center", "Center the window", "Mod+C"),
    ("width", "Next window width", "Mod+R"),
    ("narrower", "Narrower window", "Mod+Minus"),
    ("wider", "Wider window", "Mod+Equal"),
    ("picture", "Picture of the screen", "Mod+Shift+S"),
    ("record", "Record the screen: start, stop", "Mod+Shift+R"),
    ("lock", "Lock", "Mod+Escape"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionKey {
    pub id: &'static str,
    pub what: &'static str,
    /// As niri writes it: `Mod+Shift+S`.
    pub key: String,
    pub usual: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Bind {
    key: String,
    /// What stands between the key and the braces.
    how: String,
    does: String,
}

/// The same key however it is written: `Super+shift+s` and `Shift+Mod+S`.
fn same(key: &str) -> String {
    let mut parts: Vec<String> = key.split('+').map(|p| match p.trim().to_ascii_lowercase().as_str() {
        "super" | "win" => "mod".into(),
        "control" => "ctrl".into(),
        p => p.into(),
    }).collect();
    let last = parts.pop().unwrap_or_default();
    parts.sort();
    parts.push(last);
    parts.join("+")
}

/// Every key in the `binds` blocks of a niri file. Only as much of the language as such a block needs.
fn binds(kdl: &str) -> Vec<Bind> {
    let b = kdl.as_bytes();
    let (mut depth, mut inside, mut dropped) = (0usize, false, false);
    let (mut head, mut body, mut out) = (String::new(), String::new(), Vec::new());
    let mut i = 0;
    while i < b.len() {
        let from = i;
        let raw = if b[i] == b'r' { b[i + 1..].iter().take_while(|c| **c == b'#').count() } else { 0 };
        if b[i..].starts_with(b"//") {
            i += b[i..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - i);
            continue;
        } else if b[i..].starts_with(b"/*") {
            i = kdl[i..].find("*/").map_or(b.len(), |n| i + n + 2);
            continue;
        } else if b[i..].starts_with(b"/-") {
            dropped = true;
            i += 2;
            continue;
        } else if b[i] == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
        } else if b[i] == b'r' && b.get(i + 1 + raw) == Some(&b'"') {
            let end = format!("\"{}", "#".repeat(raw));
            i = kdl[i + 2 + raw..].find(&end).map_or(b.len(), |n| i + 2 + raw + n + end.len());
        } else {
            i += kdl[i..].chars().next().map_or(1, char::len_utf8);
        }
        let piece = kdl.get(from..i.min(b.len())).unwrap_or_default();
        i = i.min(b.len());
        match (piece, depth) {
            ("{", 0) => {
                inside = head.trim() == "binds" && !dropped;
                head.clear();
                dropped = false;
                depth = 1;
            }
            ("}", 1) => {
                head.clear();
                (inside, dropped, depth) = (false, false, 0);
            }
            ("{", 1) => depth = 2,
            ("}", 2) => {
                let line = std::mem::take(&mut head);
                let does = std::mem::take(&mut body);
                let (key, how) = line.trim().split_once(char::is_whitespace).unwrap_or((line.trim(), ""));
                if inside && !dropped {
                    out.push(Bind { key: key.trim_matches('"').into(), how: how.trim().into(), does: does.trim().into() });
                }
                (dropped, depth) = (false, 1);
            }
            ("\n" | ";", 0 | 1) => {
                // A block may begin on the next line, but a statement without one ends here.
                if !(depth == 0 && head.trim() == "binds") {
                    head.clear();
                    dropped = false;
                }
            }
            (_, 0 | 1) => head.push_str(piece),
            _ => {
                depth = depth + usize::from(piece == "{") - usize::from(piece == "}");
                body.push_str(piece);
            }
        }
    }
    out
}

/// What the session binds with the owner's own file laid over it.
fn bound(settings: &Path) -> Vec<Bind> {
    let own = std::fs::read_to_string(settings.with_file_name("niri.kdl")).unwrap_or_default();
    let mut all = binds(SESSION);
    for b in binds(&own) {
        all.retain(|a| same(&a.key) != same(&b.key));
        all.push(b);
    }
    all
}

fn changes(settings: &Path) -> Map<String, Value> {
    let all = std::fs::read(settings).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    all.and_then(|v| v["keys"].as_object().cloned()).unwrap_or_default()
}

pub fn load_keys(settings: &Path) -> Vec<SessionKey> {
    let changed = changes(settings);
    CHANGEABLE.iter().map(|&(id, what, usual)| {
        let key = changed.get(id).and_then(Value::as_str).filter(|k| is_a_key(k)).unwrap_or(usual);
        SessionKey { id, what, key: key.into(), usual }
    }).collect()
}

const NAMES: [&str; 28] = ["Space", "Return", "Tab", "Escape", "BackSpace", "Delete", "Insert", "Home", "End", "Page_Up", "Page_Down", "Left", "Right", "Up", "Down",
        "Print", "Pause", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Apostrophe", "Grave", "Comma", "Period", "Slash"];

/// Whether niri would take it. The settings can be edited by hand, and one wrong key makes niri refuse the whole file.
fn is_a_key(key: &str) -> bool {
    let mut parts: Vec<_> = key.split('+').collect();
    let last = parts.pop().unwrap_or_default();
    let plain = last.len() == 1 && last.bytes().all(|b| b.is_ascii_alphanumeric());
    let f = last.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n));
    let known = parts.iter().all(|m| ["Mod", "Ctrl", "Alt", "Shift"].contains(m)) && (1..parts.len()).all(|i| !parts[..i].contains(&parts[i]));
    known && (plain || f || NAMES.contains(&last))
}

/// "Super" is what stands on the key, "Mod" is niri's name for it.
pub fn shown(key: &str) -> String {
    key.replace("Mod", "Super").replace("Return", "Enter").replace("BackSpace", "Backspace").replace("Page_", "Page ")
}

/// Gives the key to `id` and says what came of it. Another one that had it takes the key this one leaves, so that nothing
/// is ever without one.
pub fn set_key(settings: &Path, id: &str, key: &str) -> Result<String, String> {
    let mut keys = load_keys(settings);
    let at = keys.iter().position(|k| k.id == id).ok_or_else(|| format!("no key is called {id}"))?;
    if !is_a_key(key) {
        return Err(format!("{} cannot be used here", shown(key)));
    }
    // Without Super, or Ctrl and Alt together, the key would be taken away from every program.
    let has = |m: &str| key.split('+').any(|p| p == m);
    let last = key.rsplit('+').next().unwrap_or_default();
    let of_its_own = last == "Print" || last == "Pause" || (last.len() > 1 && last.starts_with('F'));
    if !has("Mod") && !(has("Ctrl") && has("Alt")) && !of_its_own {
        return Err(format!("{} is needed by programs: hold Super too", shown(key)));
    }
    if same(&keys[at].key) == same(key) {
        return Ok(format!("{} stays on {}", keys[at].what, shown(key)));
    }
    let free = |b: &Bind| CHANGEABLE.iter().any(|c| same(c.2) == same(&b.key));
    if bound(settings).iter().any(|b| same(&b.key) == same(key) && !free(b)) {
        return Err(format!("{} already does something else", shown(key)));
    }
    let left = std::mem::replace(&mut keys[at].key, key.to_string());
    let mut said = format!("{} is now on {}", keys[at].what, shown(key));
    if let Some(other) = keys.iter_mut().find(|k| k.id != id && same(&k.key) == same(key)) {
        said = format!("{said}, {} on {}", other.what, shown(&left));
        other.key = left;
    }
    let changed: Map<_, _> = keys.iter().filter(|k| same(&k.key) != same(k.usual)).map(|k| (k.id.to_string(), Value::from(k.key.clone()))).collect();
    crate::settings::save_key(settings, "keys", Value::Object(changed))?;
    write_for_niri(settings)?;
    Ok(said)
}

pub fn reset_key(settings: &Path, id: &str) -> Result<String, String> {
    let usual = CHANGEABLE.iter().find(|c| c.0 == id).ok_or_else(|| format!("no key is called {id}"))?.2;
    set_key(settings, id, usual)
}

fn to_kdl(keys: &[SessionKey], bound: &[Bind]) -> String {
    let mut lines = String::new();
    let moved = || keys.iter().filter(|k| same(&k.key) != same(k.usual));
    for k in moved() {
        if let Some(b) = bound.iter().find(|b| same(&b.key) == same(k.usual)) {
            let how = if b.how.is_empty() { String::new() } else { format!(" {}", b.how) };
            lines.push_str(&format!("    {}{how} {{\n        {}\n    }}\n", k.key, b.does));
        }
    }
    // niri cannot take a key back, only give it something else to do.
    for k in moved().filter(|k| !keys.iter().any(|o| same(&o.key) == same(k.usual))) {
        lines.push_str(&format!("    {} hotkey-overlay-title=null {{ spawn \"true\"; }}\n", k.usual));
    }
    let head = "// Written by the Shortcuts page of the menu; changes made here are lost. It is read after niri.kdl.\n";
    if lines.is_empty() { head.into() } else { format!("{head}binds {{\n{lines}}}\n") }
}

/// Also called when the menu starts: an update may have changed what a key does. niri notices the new file by itself.
pub fn write_for_niri(settings: &Path) -> Result<(), String> {
    let path = settings.with_file_name("keys.kdl");
    let new = to_kdl(&load_keys(settings), &bound(settings));
    let old = std::fs::read_to_string(&path).ok();
    if old.as_ref() == Some(&new) || (old.is_none() && !new.contains("binds")) {
        return Ok(());
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, new).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(own: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("niri.kdl"), own).unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"menu_sound": 35}"#).unwrap();
        (dir, path)
    }
    fn key_of(path: &Path, id: &str) -> String {
        load_keys(path).into_iter().find(|k| k.id == id).unwrap().key
    }
    fn written(path: &Path) -> Vec<Bind> {
        binds(&std::fs::read_to_string(path.with_file_name("keys.kdl")).unwrap())
    }

    #[test]
    fn every_changeable_key_is_one_the_session_binds_once() {
        let all = binds(SESSION);
        for (id, _, key) in CHANGEABLE {
            assert_eq!(all.iter().filter(|b| same(&b.key) == same(key)).count(), 1, "{id}");
            assert!(is_a_key(key), "{key}");
        }
        assert!(all.len() > 80, "the wheel, the numbers and the media keys too: {}", all.len());
        let at = |f: &str| SESSION.find(&format!("include optional=true \"~/.config/p3r-desktop/{f}\"")).unwrap();
        assert!(at("niri.kdl") < at("keys.kdl"), "what was chosen in the menu has the last word");
    }

    #[test]
    fn a_key_moves_with_what_it_does_and_the_old_one_does_nothing() {
        let (_dir, path) = home("");
        assert_eq!(set_key(&path, "search", "Mod+G").unwrap(), "Search apps, windows, pages is now on Super+G");
        assert_eq!(key_of(&path, "search"), "Mod+G");
        let w = written(&path);
        assert_eq!((w.len(), w[0].key.as_str(), w[1].key.as_str(), w[1].does.as_str()), (2, "Mod+G", "Mod+D", "spawn \"true\";"));
        assert!(w[0].does.contains("\"--toggle\" \"skill\"") && w[0].how.contains("hotkey-overlay-title="), "{:?}", w[0]);
        assert_eq!(crate::settings::load_menu_sound(&path), 35, "the other settings stay");
        assert_eq!(reset_key(&path, "search").unwrap(), "Search apps, windows, pages is now on Super+D");
        assert_eq!((written(&path).len(), key_of(&path, "search").as_str()), (0, "Mod+D"));
    }

    #[test]
    fn a_key_in_use_changes_places_so_that_nothing_is_left_without_one() {
        let (_dir, path) = home("");
        assert_eq!(set_key(&path, "messages", "Mod+D").unwrap(), "Messages is now on Super+D, Search apps, windows, pages on Super+N");
        assert_eq!((key_of(&path, "messages").as_str(), key_of(&path, "search").as_str()), ("Mod+D", "Mod+N"));
        let w = written(&path);
        assert!(w.len() == 2 && w.iter().all(|b| !b.does.contains("true")), "{w:?}");
        reset_key(&path, "search").unwrap();
        assert_eq!(load_keys(&path).iter().filter(|k| k.key != k.usual).count(), 0, "both are back");
    }

    #[test]
    fn a_key_that_would_hurt_is_refused_and_nothing_changes() {
        let (_dir, path) = home("binds {\n    Mod+G { spawn \"mine\"; }\n}\n");
        for (key, why) in [("G", "hold Super"), ("Ctrl+C", "hold Super"), ("Shift+F", "hold Super"), ("Mod+1", "something else"), ("Shift+Mod+1", "something else"), ("Hyper+A", "cannot be used"), ("Mod+G", "something else"), ("Mod+", "cannot be used"), ("Mod+Nope", "cannot be used")] {
            let said = set_key(&path, "search", key).unwrap_err();
            assert!(said.contains(why), "{key}: {said}");
        }
        assert!(!path.with_file_name("keys.kdl").exists());
        for key in ["F9", "Ctrl+Alt+T", "Mod+Shift+Period", "Pause"] {
            set_key(&path, "search", key).unwrap();
        }
    }

    #[test]
    fn the_owners_own_program_goes_along_with_its_key() {
        let (_dir, path) = home("// Mod+E { no; }\nworkspace \"a\" { open-on-output \"x\"; }\nbinds {\n    /- Mod+E { spawn \"off\"; }\n    Mod+E hotkey-overlay-title=\"Files } \" {\n        spawn \"dolphin\" r#\"--new\"}\"#;\n    }\n}\n");
        set_key(&path, "files", "Mod+Shift+E").unwrap_err(); // quits the session
        set_key(&path, "files", "Mod+Y").unwrap();
        let w = written(&path);
        assert_eq!((w[0].key.as_str(), w[0].how.as_str(), w[0].does.as_str()), ("Mod+Y", "hotkey-overlay-title=\"Files } \"", "spawn \"dolphin\" r#\"--new\"}\"#;"));
        assert_eq!(w[1].key, "Mod+E");
    }

    #[test]
    fn what_a_key_does_stands_on_a_line_of_its_own() {
        // niri refuses `{ spawn "dolphin" }`: the statement has no end.
        let (_dir, path) = home("binds {\n    Mod+E {\n        spawn \"dolphin\"\n    }\n}\n");
        set_key(&path, "files", "Mod+Y").unwrap();
        let kdl = std::fs::read_to_string(path.with_file_name("keys.kdl")).unwrap();
        assert!(kdl.contains("    Mod+Y {\n        spawn \"dolphin\"\n    }\n"), "{kdl}");
    }

    /// Writes files for `niri validate`: `KEYS_FOR_NIRI=DIR` with the owner's niri.kdl in it.
    #[test]
    fn files_for_niri_to_check() {
        let Some(dir) = std::env::var_os("KEYS_FOR_NIRI") else { return };
        let path = Path::new(&dir).join("settings.json");
        for (id, key) in [("files", "Mod+Y"), ("search", "Mod+N"), ("lock", "Ctrl+Alt+Shift+F24"), ("close", "Print")] {
            let _ = set_key(&path, id, key).map_err(|e| eprintln!("{e}"));
        }
        let lines: String = NAMES.iter().map(|n| n.to_string()).chain((1..=24).map(|n| format!("F{n}"))).chain(('A'..='Z').chain('0'..='9').map(String::from))
            .map(|n| format!("    Mod+Ctrl+Alt+Shift+{n} {{ spawn \"true\"; }}\n")).collect();
        std::fs::write(Path::new(&dir).join("names.kdl"), format!("binds {{\n{lines}}}\n")).unwrap();
    }

    #[test]
    fn an_odd_key_in_the_file_is_as_if_it_were_not_there() {
        let (_dir, path) = home("");
        std::fs::write(&path, r#"{"keys": {"search": "Mod+} quit {", "files": 7, "menu": "Mod+Mod+A", "lock": "Mod+B"}}"#).unwrap();
        assert_eq!(load_keys(&path).iter().filter(|k| k.key != k.usual).map(|k| k.id).collect::<Vec<_>>(), ["lock"]);
        write_for_niri(&path).unwrap();
        assert_eq!(written(&path).len(), 2);
    }
}
