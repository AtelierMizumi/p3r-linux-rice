//! A look at one thing of the Item page: what it is made of, and the beginning of it. It may take long (a sleeping disk, a
//! large picture), so it is never done where the menu is drawn, and nothing of it is ever written down.
use crate::camp::{clip_bytes, waits_for_a_mount, ClipboardEntry};
use std::io::Read;
use std::path::Path;
use std::time::SystemTime;

/// Larger pictures are not read: the menu would hold all of it in memory for a small preview.
const MOST: u64 = 40 << 20;
/// Enough for the lines that fit.
const TEXT: usize = 8 << 10;
const LINES: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Look {
    pub size: Option<u64>,
    /// "3 hours ago".
    pub changed: String,
    /// The first lines, for text.
    pub lines: Vec<String>,
    /// Width and height in pixels, for a picture.
    pub pixels: Option<(u32, u32)>,
    /// Why there is nothing to see.
    pub note: &'static str,
    pub gone: bool,
}

/// The ending a picture should have, by its first bytes.
pub fn picture_kind(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if b.starts_with(b"GIF8") {
        Some("gif")
    } else if b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// The first lines if this is text. The last letter may be cut in two.
fn text_lines(b: &[u8]) -> Option<Vec<String>> {
    let b = &b[..b.len().min(TEXT)];
    let good = match std::str::from_utf8(b) {
        Ok(s) => s,
        Err(e) if b.len() - e.valid_up_to() < 4 && e.error_len().is_none() => std::str::from_utf8(&b[..e.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    if good.trim().is_empty() || good.chars().any(|c| c.is_control() && !"\n\r\t\u{c}\u{1b}".contains(c)) {
        return None;
    }
    let clean = |l: &str| l.replace('\t', "    ").chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim_end().to_string();
    Some(good.trim_start_matches(['\n', '\r', '\u{feff}']).lines().take(LINES).map(clean).collect())
}

fn sort(head: &[u8]) -> Look {
    match (picture_kind(head), text_lines(head)) {
        (Some("png" | "jpg"), _) => Look::default(),
        (Some(_), _) => Look { note: "No preview for this kind of picture", ..Default::default() },
        (None, Some(lines)) => Look { lines, ..Default::default() },
        (None, None) => Look { note: if head.is_empty() { "It is empty" } else { "No preview for this kind of file" }, ..Default::default() },
    }
}

/// What there is to tell about a file, and all of it where it is a picture to be shown.
pub fn peek_file(path: &str) -> (Look, Option<Vec<u8>>) {
    let gone = (Look { gone: true, note: "It is not there any more", ..Default::default() }, None);
    let p = Path::new(path);
    if waits_for_a_mount(p, &std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default()) {
        return gone;
    }
    // A pipe would never end, and a folder cannot be read.
    let Some(meta) = std::fs::metadata(p).ok() else { return gone };
    let changed = meta.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|d| ago(d.as_secs())).unwrap_or_default();
    if !meta.is_file() {
        return (Look { changed, note: "A folder", ..Default::default() }, None);
    }
    let Ok(file) = std::fs::File::open(p) else {
        return (Look { size: Some(meta.len()), changed, note: "It may not be read", ..Default::default() }, None);
    };
    let mut head = Vec::new();
    let mut file = file.take(TEXT as u64);
    if file.read_to_end(&mut head).is_err() {
        return gone;
    }
    let mut look = Look { size: Some(meta.len()), changed, ..sort(&head) };
    if !matches!(picture_kind(&head), Some("png" | "jpg")) {
        return (look, None);
    }
    if meta.len() > MOST {
        look.note = "Too large for a preview";
        return (look, None);
    }
    file.set_limit(MOST);
    let ok = file.read_to_end(&mut head).is_ok();
    (look, ok.then_some(head))
}

pub fn peek_clip(entry: &ClipboardEntry) -> (Look, Option<Vec<u8>>) {
    let Ok(bytes) = clip_bytes(entry) else {
        return (Look { gone: true, note: "It is not in the history any more", ..Default::default() }, None);
    };
    let look = Look { size: Some(bytes.len() as u64), ..sort(&bytes) };
    let shown = matches!(picture_kind(&bytes), Some("png" | "jpg")) && bytes.len() as u64 <= MOST;
    (look, shown.then_some(bytes))
}

pub fn ago(secs: u64) -> String {
    let (n, unit) = match secs {
        0..=59 => return "Just now".into(),
        60..=3599 => (secs / 60, "minute"),
        3600..=86_399 => (secs / 3600, "hour"),
        86_400..=2_591_999 => (secs / 86_400, "day"),
        2_592_000..=31_535_999 => (secs / 2_592_000, "month"),
        _ => (secs / 31_536_000, "year"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

pub fn size_words(bytes: u64) -> String {
    let mut v = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if v < 1000.0 || unit == "GB" {
            return if unit == "B" || v >= 100.0 { format!("{v:.0} {unit}") } else { format!("{v:.1} {unit}") };
        }
        v /= 1000.0;
    }
    unreachable!("GB is the last")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_shows_its_first_lines_and_a_picture_comes_whole() {
        let dir = tempfile::tempdir().unwrap();
        let put = |n: &str, b: &[u8]| {
            let p = dir.path().join(n);
            std::fs::write(&p, b).unwrap();
            p.to_str().unwrap().to_string()
        };
        let long = "họp nhóm\n".repeat(2000);
        let (look, whole) = peek_file(&put("a.txt", long.as_bytes()));
        assert_eq!((look.lines.len(), look.lines[0].as_str(), look.size, whole), (LINES, "họp nhóm", Some(long.len() as u64), None));
        assert_eq!(look.changed, "Just now");
        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[7; 30_000]].concat();
        let (look, whole) = peek_file(&put("b.txt", &png));
        assert_eq!((look.lines.len(), whole.map(|w| w.len())), (0, Some(png.len())), "by what is in it, not by its name");
        for (name, b, note) in [("c", vec![0u8; 50], "No preview for this kind of file"), ("d", vec![], "It is empty")] {
            assert_eq!(peek_file(&put(name, &b)).0.note, note);
        }
        assert!(peek_file("/nowhere/at all").0.gone);
        assert_eq!(peek_file(dir.path().to_str().unwrap()).0.note, "A folder");
    }

    #[test]
    fn a_clip_without_a_number_is_its_own_text() {
        let (look, whole) = peek_clip(&ClipboardEntry { id: String::new(), preview: "a\tb\u{1b}[0m".into() });
        assert_eq!((look.lines, look.size, whole), (vec!["a    b[0m".to_string()], Some(7), None));
    }

    #[test]
    fn sizes_and_times_are_in_plain_words() {
        let sizes = [0, 999, 1000, 15_340, 999_999, 2_500_000, 7_100_000_000].map(size_words);
        assert_eq!(sizes, ["0 B", "999 B", "1.0 KB", "15.3 KB", "1000 KB", "2.5 MB", "7.1 GB"]);
        assert_eq!([5, 60, 7300, 86_400, 400 * 86_400].map(ago), ["Just now", "1 minute ago", "2 hours ago", "1 day ago", "1 year ago"]);
    }
}
