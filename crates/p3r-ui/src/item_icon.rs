//! Which picture of the game's items stands for a thing of the desktop. The game has none for a loudspeaker or a document,
//! so the kind is always said in words as well.
use p3r_actions::camp::{link_in, AudioSink, BluetoothDevice, ClipboardEntry};

/// The picture by its number in `SPR_UI_ItemIcon_00`, and the word for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub icon: usize,
    pub word: &'static str,
}

/// The plate without a picture, and the moon to go on it.
pub const PLATE: usize = 43;
pub const MOON: usize = 147;
pub const SOUND: usize = 66;
pub const LIGHT: usize = 58;
pub const SCREEN: usize = 11;
pub const RATE: usize = 65;
pub const SIZE: usize = 61;
pub const SCALE: usize = 72;
pub const SEARCH: usize = 27;
pub const POWER: usize = 56;
pub const OURS: usize = 42;
pub const LINKED: usize = 78;

/// All that the menu uses: only these are cut out of the atlas.
pub const USED: [usize; 27] = [4, 6, 7, 9, 11, 12, 13, 14, 16, 17, 18, 27, 41, 42, 43, 53, 56, 58, 61, 63, 65, 66, 72, 73, 78, 80, 147];

const fn kind(icon: usize, word: &'static str) -> Kind {
    Kind { icon, word }
}

const TEXT: Kind = kind(9, "Text");
const PICTURE: Kind = kind(12, "Picture");
const CODE: Kind = kind(73, "Code");

pub fn of_file(name: &str) -> Kind {
    let Some((stem, ext)) = name.rsplit_once('.').filter(|(s, e)| !s.is_empty() && !e.is_empty()) else { return kind(13, "File") };
    let _ = stem;
    match ext.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "avif" | "heic" | "bmp" | "tif" | "tiff" | "ico" | "psd" | "xcf" | "kra" => PICTURE,
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "epub" | "ps" => kind(4, "Document"),
        "ppt" | "pptx" | "odp" => kind(4, "Slides"),
        "xls" | "xlsx" | "ods" | "csv" | "tsv" => kind(4, "Table"),
        "txt" | "md" | "log" | "tex" | "srt" | "ass" => TEXT,
        "zip" | "rar" | "7z" | "gz" | "xz" | "zst" | "bz2" | "tar" | "tgz" | "jar" => kind(6, "Archive"),
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" | "mid" => kind(SOUND, "Sound"),
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => kind(SCREEN, "Video"),
        "iso" | "img" | "qcow2" | "vdi" => kind(17, "Disk image"),
        "appimage" | "deb" | "rpm" | "exe" | "msi" | "apk" | "flatpakref" | "desktop" => kind(53, "Program"),
        "pem" | "key" | "crt" | "asc" | "gpg" | "kdbx" | "pub" => kind(7, "Key"),
        "ttf" | "otf" | "woff" | "woff2" => kind(80, "Font"),
        "torrent" | "url" | "ics" | "vcf" => kind(78, "Link"),
        "rs" | "py" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "xml" | "sh" | "fish" | "c" | "h" | "cpp" | "java" | "kt" | "dart"
        | "go" | "sql" | "qml" | "ipynb" | "ini" | "conf" | "kdl" | "patch" | "diff" => CODE,
        _ => kind(13, "File"),
    }
}

/// What `cliphist` writes for a picture: `[[ binary data 12 KiB png 300x200 ]]`.
fn binary(preview: &str) -> Option<&str> {
    preview.trim().strip_prefix("[[ binary data ")?.strip_suffix(" ]]")
}

fn is_colour(t: &str) -> bool {
    t.strip_prefix('#').is_some_and(|h| [3, 4, 6, 8].contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn of_clip(c: &ClipboardEntry) -> Kind {
    let t = c.preview.trim();
    if let Some(b) = binary(t) {
        return if ["png", "jpg", "jpeg", "gif", "webp", "bmp"].iter().any(|k| b.split(' ').any(|w| w == *k)) { PICTURE } else { kind(13, "Data") };
    }
    let first = t.split_whitespace().next().unwrap_or("");
    // Only what is surely one: a sentence that begins with "make" is still a sentence.
    let command = ["git", "sudo", "cargo", "npm", "pnpm", "docker", "cd", "curl", "ssh", "pacman", "paru", "systemctl", "python3", "SELECT"].contains(&first) && t.contains(' ');
    let code = ["();", "{\n", "};", "=> ", "</", " && ", " | ", "fn ", "import "].iter().any(|k| t.contains(k));
    match () {
        _ if link_in(t).is_some() => kind(78, "Link"),
        _ if is_colour(t) => kind(63, "Colour"),
        _ if (t.starts_with('/') || t.starts_with("~/") || t.starts_with("file://")) && !t.contains('\n') => kind(16, "Path"),
        _ if command || code => CODE,
        _ => TEXT,
    }
}

/// The line of the list for an entry; a picture says its kind and size and not "binary data".
pub fn clip_line(c: &ClipboardEntry) -> String {
    match binary(&c.preview) {
        Some(b) if of_clip(c) == PICTURE => {
            let size = b.split(' ').find(|w| w.split_once('x').is_some_and(|(a, b)| a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok()));
            size.map_or("Picture".into(), |s| format!("Picture, {s}"))
        }
        Some(b) => format!("Data, {b}"),
        None => c.preview.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

pub fn of_sound(k: &AudioSink, microphone: bool) -> Kind {
    match () {
        _ if microphone => kind(18, "Microphone"),
        _ if k.more.worn => kind(41, "Headphones"),
        _ if k.more.via == "HDMI" => kind(SCREEN, "Screen"),
        _ if k.more.via == "Software" => kind(14, "Effect"),
        _ => kind(SOUND, "Output"),
    }
}

pub fn of_bluetooth(d: &BluetoothDevice) -> Kind {
    match d.sort.as_str() {
        "audio-headset" | "audio-headphones" => kind(41, "Headphones"),
        s if s.starts_with("audio") => kind(SOUND, "Speaker"),
        "input-keyboard" => kind(73, "Keyboard"),
        "input-mouse" | "input-tablet" => kind(14, "Mouse"),
        "input-gaming" => kind(80, "Gamepad"),
        "phone" => kind(13, "Phone"),
        "computer" => kind(SCREEN, "Computer"),
        "camera-photo" | "camera-video" => kind(12, "Camera"),
        "printer" => kind(9, "Printer"),
        _ => kind(78, "Device"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(t: &str) -> ClipboardEntry {
        ClipboardEntry { id: "1".into(), preview: t.into() }
    }

    #[test]
    fn a_clip_is_known_by_what_it_is() {
        for (t, word) in [
            ("https://a.b/c", "Link"), ("see https://a.b/c", "Text"), ("#2df0ff", "Colour"), ("#1 in the list", "Text"), ("/home/u/a b.txt", "Path"),
            ("git switch main", "Code"), ("git", "Text"), ("Tối nay họp nhóm", "Text"), ("[[ binary data 12 KiB png 300x200 ]]", "Picture"), ("[[ binary data 2 KiB ]]", "Data"), ("", "Text"),
        ] {
            assert_eq!(of_clip(&clip(t)).word, word, "{t}");
        }
        assert_eq!(clip_line(&clip("[[ binary data 12 KiB png 300x200 ]]")), "Picture, 300x200");
        assert_eq!(clip_line(&clip("a\n  b")), "a b");
    }

    #[test]
    fn a_file_is_known_by_its_ending() {
        for (n, word) in [("a.PNG", "Picture"), ("b.tar.gz", "Archive"), (".bashrc", "File"), ("Makefile", "File"), ("x.", "File"), ("họp.pdf", "Document"), ("m.rs", "Code"), ("q.zzz", "File")] {
            assert_eq!(of_file(n).word, word, "{n}");
        }
    }

    #[test]
    fn every_picture_that_can_be_asked_for_is_cut_out() {
        let names = "a.png a.pdf a.txt a.zip a.mp3 a.mp4 a.iso a.deb a.key a.ttf a.url a.rs a".split(' ').map(of_file);
        let clips = ["https://a", "#fff", "/a", "git a", "b", "[[ binary data 1 B ]]"].map(|t| of_clip(&clip(t)));
        let sorts = ["audio-headset", "audio-card", "input-keyboard", "input-mouse", "input-gaming", "phone", "computer", "camera-photo", "printer", ""];
        let sorts = sorts.map(|s| of_bluetooth(&BluetoothDevice { mac: String::new(), name: String::new(), connected: false, paired: true, battery: None, sort: s.into() }));
        let used: Vec<usize> = names.chain(clips).chain(sorts).map(|k| k.icon).chain([PLATE, MOON, SOUND, LIGHT, SCREEN, RATE, SIZE, SCALE, SEARCH, POWER, OURS, LINKED, 18, 41, 14]).collect();
        assert!(used.iter().all(|i| USED.contains(i)), "{used:?}");
        assert!(USED.iter().all(|i| used.contains(i)), "nothing is cut out for nothing");
    }
}
