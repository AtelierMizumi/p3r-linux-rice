//! Recently launched application ids, one `unix_seconds<TAB>id` line each, newest wins, capped.
use std::path::{Path, PathBuf};

const CAP: usize = 50;

#[derive(Debug, Clone)]
pub struct Recents {
    path: PathBuf,
    /// (time, id), distinct ids, unordered.
    items: Vec<(u64, String)>,
}

impl Recents {
    /// Reads `path`; a missing file is empty and malformed lines are skipped.
    pub fn load(path: &Path) -> Recents {
        let mut r = Recents { path: path.to_path_buf(), items: vec![] };
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                if let Some((t, id)) = line.split_once('\t') {
                    if let (Ok(t), false) = (t.trim().parse::<u64>(), id.trim().is_empty()) {
                        r.record(id.trim(), t);
                    }
                }
            }
        }
        r
    }

    pub fn record(&mut self, id: &str, now: u64) {
        match self.items.iter_mut().find(|(_, i)| i == id) {
            Some(e) => e.0 = e.0.max(now),
            None => self.items.push((now, id.to_string())),
        }
        self.items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        self.items.truncate(CAP);
    }

    /// Up to `n` ids, most recent first.
    pub fn top(&self, n: usize) -> Vec<String> {
        self.items.iter().take(n).map(|(_, i)| i.clone()).collect()
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(p) = self.path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let text: String = self.items.iter().map(|(t, i)| format!("{t}\t{i}\n")).collect();
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, &self.path)
    }
}
