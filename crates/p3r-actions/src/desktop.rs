//! Desktop Entry files (freedesktop.org Desktop Entry Specification), the `[Desktop Entry]` group only.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// Desktop file id: the path below `applications/` with `/` turned into `-`.
    pub id: String,
    pub name: String,
    pub comment: Option<String>,
    pub icon: Option<String>,
    pub categories: Vec<String>,
    pub exec: String,
    pub try_exec: Option<String>,
    pub terminal: bool,
    /// `Path=`: the working directory the program starts in.
    pub path: Option<PathBuf>,
    pub desktop_file: PathBuf,
}

/// `$XDG_DATA_HOME` (default `~/.local/share`) then `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`), each
/// with `applications` appended. Earlier directories win.
pub fn xdg_app_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        Some(h) => dirs.push(PathBuf::from(h)),
        None => {
            if let Some(h) = std::env::var_os("HOME") {
                dirs.push(PathBuf::from(h).join(".local/share"));
            }
        }
    }
    match std::env::var_os("XDG_DATA_DIRS").filter(|v| !v.is_empty()) {
        Some(x) => dirs.extend(std::env::split_paths(&x)),
        None => {
            dirs.push("/usr/local/share".into());
            dirs.push("/usr/share".into());
        }
    }
    dirs.into_iter().map(|d| d.join("applications")).collect()
}

/// Spec escapes for string values: `\s \n \t \r \\`.
fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(';') => out.push(';'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// A `;`-separated list value; `\;` is a literal semicolon.
fn list(v: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in v.chars() {
        match (esc, c) {
            (true, ';') => {
                cur.push(';');
                esc = false;
            }
            (true, o) => {
                cur.push('\\');
                cur.push(o);
                esc = false;
            }
            (false, '\\') => esc = true,
            (false, ';') => {
                items.push(unescape(&cur));
                cur.clear();
            }
            (false, o) => cur.push(o),
        }
    }
    if !cur.is_empty() {
        items.push(unescape(&cur));
    }
    items.into_iter().filter(|s| !s.is_empty()).collect()
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

fn try_exec_exists(t: &str) -> bool {
    if t.contains('/') {
        return is_executable(Path::new(t));
    }
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| is_executable(&d.join(t))))
}

/// Why an entry that parsed was filtered, or the entry. `Hidden` and failures still shadow later directories.
enum Parsed {
    NotAnApp,
    Hidden,
    Show(Box<App>),
}

fn parse(text: &str, id: &str, file: &Path, desktops: &[&str], langs: &[String]) -> Parsed {
    let mut in_group = false;
    let mut kv: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') {
            in_group = l == "[Desktop Entry]";
            continue;
        }
        if in_group {
            if let Some((k, v)) = l.split_once('=') {
                kv.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
    let flag = |k: &str| get(k) == Some("true");
    // Hidden masks later directories whatever else the file holds (an override may be just `Hidden=true`).
    if flag("Hidden") {
        return Parsed::Hidden;
    }
    if get("Type") != Some("Application") {
        return Parsed::NotAnApp;
    }
    if flag("NoDisplay") {
        return Parsed::Hidden;
    }
    // XDG_CURRENT_DESKTOP lists several desktops: a name in OnlyShowIn matches any of them, a name in NotShowIn hides
    // the entry when any of them is listed.
    if let Some(only) = get("OnlyShowIn") {
        if !list(only).iter().any(|d| desktops.contains(&d.as_str())) {
            return Parsed::Hidden;
        }
    }
    if let Some(not) = get("NotShowIn") {
        if list(not).iter().any(|d| desktops.contains(&d.as_str())) {
            return Parsed::Hidden;
        }
    }
    if let Some(t) = get("TryExec") {
        if !try_exec_exists(&unescape(t)) {
            return Parsed::Hidden;
        }
    }
    let (Some(name), Some(exec)) = (get("Name"), get("Exec")) else { return Parsed::NotAnApp };
    let localized = langs.iter().find_map(|l| get(&format!("Name[{l}]")));
    Parsed::Show(Box::new(App {
        id: id.to_string(),
        name: unescape(localized.unwrap_or(name)),
        comment: get("Comment").map(unescape),
        icon: get("Icon").map(unescape),
        categories: get("Categories").map(list).unwrap_or_default(),
        exec: unescape(exec),
        try_exec: get("TryExec").map(unescape),
        terminal: flag("Terminal"),
        path: get("Path").map(|p| PathBuf::from(unescape(p))),
        desktop_file: file.to_path_buf(),
    }))
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(root, &p, out);
        } else if p.extension().is_some_and(|x| x == "desktop") {
            out.push(p);
        }
    }
}

/// Applications visible on `desktops` (the names in `XDG_CURRENT_DESKTOP`), sorted by name. `langs` lists locale
/// names to try for `Name[...]`, most specific first.
pub fn scan(dirs: &[PathBuf], desktops: &[&str], langs: &[String]) -> Vec<App> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut apps = Vec::new();
    for dir in dirs {
        let mut files = Vec::new();
        walk(dir, dir, &mut files);
        for f in files {
            let rel = f.strip_prefix(dir).unwrap_or(&f).to_string_lossy().replace('/', "-");
            if seen.contains(&rel) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            match parse(&text, &rel, &f, desktops, langs) {
                Parsed::NotAnApp => {}
                Parsed::Hidden => {
                    seen.insert(rel);
                }
                Parsed::Show(a) => {
                    seen.insert(rel);
                    apps.push(*a);
                }
            }
        }
    }
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    apps
}
