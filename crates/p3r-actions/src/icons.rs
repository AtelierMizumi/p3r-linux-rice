//! Finds the picture of an application (freedesktop.org Icon Theme Specification, the parts applications rely on).
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const EXTENSIONS: [&str; 2] = ["svg", "png"];

/// `$XDG_DATA_HOME/icons`, `~/.icons`, then `icons` in each of `$XDG_DATA_DIRS`; earlier ones win.
pub fn icon_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = crate::desktop::xdg_app_dirs().iter().filter_map(|d| d.parent()).map(|d| d.join("icons")).collect();
    if let Some(h) = std::env::var_os("HOME") {
        roots.insert(1.min(roots.len()), PathBuf::from(h).join(".icons"));
    }
    roots
}

fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == format!("[{section}]");
        } else if inside {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string()).filter(|v| !v.is_empty());
                }
            }
        }
    }
    None
}

/// The theme the person chose for KDE, else for GTK.
pub fn chosen_theme(config: &Path) -> Option<String> {
    let read = |p: &str| std::fs::read_to_string(config.join(p)).unwrap_or_default();
    ini_value(&read("kdeglobals"), "Icons", "Theme")
        .or_else(|| ini_value(&read("gtk-4.0/settings.ini"), "Settings", "gtk-icon-theme-name"))
        .or_else(|| ini_value(&read("gtk-3.0/settings.ini"), "Settings", "gtk-icon-theme-name"))
}

/// The theme, what it inherits, then the usual fallbacks; `hicolor` last, where applications put their own.
fn lineage(theme: Option<&str>, roots: &[PathBuf]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut todo: Vec<String> = theme.iter().map(|t| t.to_string()).chain(["breeze".into(), "Adwaita".into()]).rev().collect();
    while let Some(t) = todo.pop() {
        if t == "hicolor" || t.contains('/') || t.starts_with('.') || out.contains(&t) || out.len() > 16 {
            continue;
        }
        let index = roots.iter().find_map(|r| std::fs::read_to_string(r.join(&t).join("index.theme")).ok()).unwrap_or_default();
        let parents = ini_value(&index, "Icon Theme", "Inherits").unwrap_or_default();
        todo.extend(parents.split(',').rev().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()));
        out.push(t);
    }
    out.push("hicolor".into());
    out
}

/// Nominal size of a theme directory such as `48x48/apps`, `apps/48` or `scalable/apps`, in pixels.
fn size_of(dir: &str) -> Option<u32> {
    if dir.contains("scalable") {
        return Some(512);
    }
    let part = dir.split('/').find(|p| p.starts_with(|c: char| c.is_ascii_digit()))?;
    let (size, scale) = part.split_once('@').map_or((part, 1), |(s, k)| (s, k.trim_end_matches('x').parse().unwrap_or(1)));
    Some(size.split('x').next()?.parse::<u32>().ok()? * scale)
}

/// Files for `names` (the `Icon=` values) to be shown `px` pixels wide. Names that nothing provides are left out.
pub fn find_all(names: &HashSet<String>, px: u32, theme: Option<&str>, roots: &[PathBuf]) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    let mut open: HashSet<&str> = HashSet::new();
    for n in names {
        let p = Path::new(n);
        if p.is_absolute() {
            if p.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e == *x)) && p.is_file() {
                out.insert(n.clone(), p.to_path_buf());
            }
        } else if !n.contains('/') {
            open.insert(n);
        }
    }
    for theme in lineage(theme, roots) {
        // Lower is better: vector pictures, then the smallest that is large enough, then the largest.
        let mut best: HashMap<&str, (u32, PathBuf)> = HashMap::new();
        for root in roots.iter().map(|r| r.join(&theme)) {
            let dirs = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
            for dir in dirs(&root).iter().flat_map(|d| dirs(d)) {
                let Some(size) = dir.strip_prefix(&root).ok().and_then(|d| d.to_str()).and_then(size_of) else { continue };
                for file in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()) {
                    let (Some(stem), Some(ext)) = (file.file_stem().and_then(|s| s.to_str()), file.extension().and_then(|s| s.to_str())) else { continue };
                    let Some(name) = open.get(stem).copied() else { continue };
                    if !EXTENSIONS.contains(&ext) {
                        continue;
                    }
                    let far = if size >= px { size - px } else { 10_000 + px - size };
                    let rank = if ext == "svg" { far / 4 } else { far + 1 };
                    if best.get(name).is_none_or(|(r, _)| rank < *r) {
                        best.insert(name, (rank, file));
                    }
                }
            }
        }
        for (name, (_, file)) in best {
            open.remove(name);
            out.insert(name.to_string(), file);
        }
    }
    // Old applications put a single picture here.
    for name in open {
        let found = roots.iter().filter_map(|r| r.parent()).flat_map(|d| EXTENSIONS.map(|e| d.join(format!("pixmaps/{name}.{e}")))).find(|p| p.is_file());
        if let Some(p) = found {
            out.insert(name.to_string(), p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(p: PathBuf) -> PathBuf {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"x").unwrap();
        p
    }

    fn one(name: &str, theme: Option<&str>, root: &Path) -> Option<PathBuf> {
        find_all(&HashSet::from([name.to_string()]), 44, theme, &[root.join("icons")]).remove(name)
    }

    #[test]
    fn the_chosen_theme_wins_then_what_it_inherits_then_hicolor() {
        let d = tempfile::tempdir().unwrap();
        let i = d.path().join("icons");
        let own = touch(i.join("Mine/apps/48/firefox.svg"));
        std::fs::write(i.join("Mine/index.theme"), "[Icon Theme]\nInherits=Parent,hicolor\n").unwrap();
        let parent = touch(i.join("Parent/apps/48/gimp.svg"));
        touch(i.join("hicolor/48x48/apps/firefox.png"));
        let hi = touch(i.join("hicolor/48x48/apps/only.png"));
        assert_eq!(one("firefox", Some("Mine"), d.path()), Some(own));
        assert_eq!(one("gimp", Some("Mine"), d.path()), Some(parent));
        assert_eq!(one("only", Some("Mine"), d.path()), Some(hi));
        assert_eq!(one("nothing", Some("Mine"), d.path()), None);
    }

    #[test]
    fn the_smallest_that_is_large_enough_is_taken() {
        let d = tempfile::tempdir().unwrap();
        let i = d.path().join("icons/hicolor");
        touch(i.join("16x16/apps/a.png"));
        let right = touch(i.join("48x48/apps/a.png"));
        touch(i.join("256x256/apps/a.png"));
        assert_eq!(one("a", None, d.path()), Some(right));
        touch(i.join("16x16/apps/b.png"));
        let large = touch(i.join("32x32/apps/b.png"));
        assert_eq!(one("b", None, d.path()), Some(large), "too small, but the largest there is");
    }

    #[test]
    fn full_paths_and_pixmaps_work_and_other_paths_do_not() {
        let d = tempfile::tempdir().unwrap();
        let own = touch(d.path().join("opt/app.png"));
        assert_eq!(one(own.to_str().unwrap(), None, d.path()), Some(own));
        let pix = touch(d.path().join("pixmaps/old.png"));
        assert_eq!(one("old", None, d.path()), Some(pix));
        assert_eq!(one("../opt/app", None, d.path()), None);
    }

    #[test]
    fn the_theme_comes_from_kde_then_gtk() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(chosen_theme(d.path()), None);
        std::fs::create_dir(d.path().join("gtk-3.0")).unwrap();
        std::fs::write(d.path().join("gtk-3.0/settings.ini"), "[Settings]\ngtk-icon-theme-name=Colloid\n").unwrap();
        assert_eq!(chosen_theme(d.path()).as_deref(), Some("Colloid"));
        std::fs::write(d.path().join("kdeglobals"), "[General]\nTheme=no\n[Icons]\nTheme=breeze-dark\n").unwrap();
        assert_eq!(chosen_theme(d.path()).as_deref(), Some("breeze-dark"));
    }
}
