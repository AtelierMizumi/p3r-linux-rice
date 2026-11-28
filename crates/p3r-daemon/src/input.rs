//! Key mapping. The key set is a temporary smoke-test set (`input.m3_temporary_keys` in data/unknown.json);
//! the game's own bindings (DefaultInput.ini) arrive in M6.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Cancel,
    Backspace,
    /// Printable text typed by the user (the Skill search field).
    Text(String),
}

/// A key press as the compositor reports it: the keysym and the text xkb makes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    pub keysym: u32,
    pub text: Option<String>,
}

const XK_BACKSPACE: u32 = 0xff08;
const XK_RETURN: u32 = 0xff0d;
const XK_ESCAPE: u32 = 0xff1b;
const XK_LEFT: u32 = 0xff51;
const XK_UP: u32 = 0xff52;
const XK_RIGHT: u32 = 0xff53;
const XK_DOWN: u32 = 0xff54;
const XK_KP_ENTER: u32 = 0xff8d;

/// Navigation keys only (no text).
pub fn map_key(keysym: u32) -> Option<Intent> {
    match keysym {
        XK_UP => Some(Intent::Up),
        XK_DOWN => Some(Intent::Down),
        XK_LEFT => Some(Intent::Left),
        XK_RIGHT => Some(Intent::Right),
        XK_RETURN | XK_KP_ENTER => Some(Intent::Confirm),
        XK_ESCAPE => Some(Intent::Cancel),
        XK_BACKSPACE => Some(Intent::Backspace),
        _ => None,
    }
}

/// Navigation first; otherwise printable text. Control characters (Tab, Return) are never text.
pub fn intent_from(k: &KeyPress) -> Option<Intent> {
    map_key(k.keysym).or_else(|| k.text.as_ref().filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control())).map(|t| Intent::Text(t.clone())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_navigation_keys_and_nothing_else() {
        assert_eq!(map_key(0xff52), Some(Intent::Up));
        assert_eq!(map_key(0xff54), Some(Intent::Down));
        assert_eq!(map_key(0xff51), Some(Intent::Left));
        assert_eq!(map_key(0xff53), Some(Intent::Right));
        assert_eq!(map_key(0xff1b), Some(Intent::Cancel));
        assert_eq!(map_key(0xff0d), Some(Intent::Confirm));
        for other in [0x61, 0xff09, 0] {
            assert_eq!(map_key(other), None, "{other:#x}");
        }
    }
}
