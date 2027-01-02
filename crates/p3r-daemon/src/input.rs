//! Key mapping combining `DefaultInput.ini` bindings with an owner-editable PC alias layer.
//!
//! In P3R `DefaultInput.ini`, `LeftMouseButton` is bound to `PM_RR` (alongside `SpaceBar`) and
//! `RightMouseButton` is bound to `PM_RD` (alongside `L`), reflecting the Japanese Circle=Confirm /
//! Cross=Cancel layout:
//! - `PM_LU` (`W`) -> `Up`, `PM_LD` (`S`) -> `Down`, `PM_LL` (`A`) -> `Left`, `PM_LR` (`D`) -> `Right`
//! - `PM_RR` (`SpaceBar`) -> `Confirm`, `PM_RD` (`L`) -> `Cancel`
//! - `PM_L1` (`Z`) -> `Left`, `PM_R1` (`M`) -> `Right`
//!
//! Built-in PC aliases (`Up`, `Down`, `Left`, `Right`, `Return`, `KP_Enter`, `Escape`, `Backspace`)
//! and optional overrides from `${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/keybindings.json`
//! (or `$P3R_KEYBINDINGS` / `--keymap PATH`) sit alongside those bindings. On `Screen::Skill`,
//! printable keys produce `Intent::Text(...)` so typing into the Search filter never collides with
//! `DefaultInput.ini` bindings (`W/A/S/D/SpaceBar/L/Z/M/E/R`).

use crate::policy::Screen;
use p3r_data::{DefaultInputTable, GameAction, Pack, PackError, UiDataError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Cancel,
    Backspace,
    /// Del: forgets the selected network.
    Delete,
    /// Printable text typed by the user (the Skill search field).
    Text(String),
    NextTab,
    PrevTab,
    QuickSearch,
    JumpSlot(usize),
    ClearFilter,
    DeleteWord,
    PageUp,
    PageDown,
    First,
    Last,
    Refresh,
    /// Space or M on Equip: mute, so that Enter only ever chooses.
    Mute,
    /// I: what there is to tell about the chosen row.
    Info,
    /// F1 or ?: the page with every key.
    Help,
}

/// Top-level keybinding preset (`DesktopErgonomic` by default per ADR 0004, or `P3rGame` for strict `DefaultInput.ini`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavigationProfile {
    #[default]
    #[serde(alias = "ergonomic", alias = "desktop")]
    DesktopErgonomic,
    #[serde(alias = "game", alias = "p3r")]
    P3rGame,
}

/// A key press as the compositor reports it: the keysym and the text xkb makes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    pub keysym: u32,
    pub text: Option<String>,
}

/// Live modifier state from `wl_keyboard::Event::Modifiers`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyMods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Super, the key niri calls `Mod`.
    pub logo: bool,
}

/// The keys held together as niri writes them, `Mod+Shift+S`. `None` for a modifier alone: more is to come. `Err` for a
/// key without a name here.
pub fn combo(k: &KeyPress, m: KeyMods) -> Option<Result<String, ()>> {
    // Shift, Ctrl, Alt, Super, locks and level switches.
    if matches!(k.keysym, 0xffe1..=0xffee | 0xfe01..=0xfe13 | 0xff7e | 0xff7f) {
        return None;
    }
    // niri goes by the key, not by what Shift makes of it (the American layout, as the session sets it).
    const SHIFTED: &str = "!1@2#3$4%5^6&7*8(9)0_-+={[}]|\\:;\"'~`<,>.?/";
    let shifted: Vec<char> = SHIFTED.chars().collect();
    let name = match k.keysym {
        XK_ISO_LEFT_TAB | XK_TAB => "Tab".into(),
        XK_RETURN => "Return".into(),
        XK_ESCAPE => "Escape".into(),
        XK_BACKSPACE => "BackSpace".into(),
        XK_DELETE => "Delete".into(),
        XK_HOME => "Home".into(),
        XK_END => "End".into(),
        XK_LEFT => "Left".into(),
        XK_RIGHT => "Right".into(),
        XK_UP => "Up".into(),
        XK_DOWN => "Down".into(),
        XK_PAGE_UP => "Page_Up".into(),
        XK_PAGE_DOWN => "Page_Down".into(),
        0xff63 => "Insert".into(),
        // Alt turns Print into SysRq.
        0xff61 | 0xff15 => "Print".into(),
        0xff13 => "Pause".into(),
        f @ 0xffbe..=0xffd5 => format!("F{}", f - 0xffbd),
        c @ 0x20..=0x7e => {
            let c = c as u8 as char;
            let c = shifted.chunks_exact(2).find(|p| p[0] == c).map_or(c, |p| p[1]);
            match c {
                ' ' => "Space".into(),
                '-' => "Minus".into(),
                '=' => "Equal".into(),
                '[' => "BracketLeft".into(),
                ']' => "BracketRight".into(),
                '\\' => "Backslash".into(),
                ';' => "Semicolon".into(),
                '\'' => "Apostrophe".into(),
                '`' => "Grave".into(),
                ',' => "Comma".into(),
                '.' => "Period".into(),
                '/' => "Slash".into(),
                c => c.to_ascii_uppercase().to_string(),
            }
        }
        _ => return Some(Err(())),
    };
    let held = [(m.logo, "Mod+"), (m.ctrl, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")];
    Some(Ok(held.iter().filter(|h| h.0).map(|h| h.1).collect::<String>() + &name))
}

const XK_BACKSPACE: u32 = 0xff08;
const XK_TAB: u32 = 0xff09;
const XK_RETURN: u32 = 0xff0d;
const XK_ESCAPE: u32 = 0xff1b;
const XK_HOME: u32 = 0xff50;
const XK_LEFT: u32 = 0xff51;
const XK_UP: u32 = 0xff52;
const XK_RIGHT: u32 = 0xff53;
const XK_DOWN: u32 = 0xff54;
const XK_PAGE_UP: u32 = 0xff55;
const XK_PAGE_DOWN: u32 = 0xff56;
const XK_END: u32 = 0xff57;
const XK_KP_ENTER: u32 = 0xff8d;
const XK_F1: u32 = 0xffbe;
const XK_F5: u32 = 0xffc2;
const XK_ISO_LEFT_TAB: u32 = 0xfe20;
const XK_DELETE: u32 = 0xffff;

/// Navigation keys only (no text).
pub fn map_key(keysym: u32) -> Option<Intent> {
    match keysym {
        XK_UP => Some(Intent::Up),
        XK_DOWN => Some(Intent::Down),
        XK_LEFT => Some(Intent::Left),
        XK_RIGHT => Some(Intent::Right),
        XK_PAGE_UP => Some(Intent::PageUp),
        XK_PAGE_DOWN => Some(Intent::PageDown),
        XK_HOME => Some(Intent::First),
        XK_END => Some(Intent::Last),
        XK_RETURN | XK_KP_ENTER => Some(Intent::Confirm),
        XK_ESCAPE => Some(Intent::Cancel),
        XK_BACKSPACE => Some(Intent::Backspace),
        XK_DELETE => Some(Intent::Delete),
        _ => None,
    }
}

/// Navigation first; otherwise printable text. Control characters (Tab, Return) are never text.
pub fn intent_from(k: &KeyPress) -> Option<Intent> {
    map_key(k.keysym).or_else(|| printable_text(k).map(Intent::Text))
}

fn printable_text(k: &KeyPress) -> Option<String> {
    k.text
        .as_ref()
        .filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()))
        .cloned()
}

fn is_one_letter(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_alphabetic) && chars.next().is_none()
}

/// Optional owner keybinding overrides loaded from `keybindings.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AliasOverrides {
    pub profile: Option<NavigationProfile>,
    pub up: Option<Vec<String>>,
    pub down: Option<Vec<String>>,
    pub left: Option<Vec<String>>,
    pub right: Option<Vec<String>>,
    pub confirm: Option<Vec<String>>,
    pub cancel: Option<Vec<String>>,
    pub backspace: Option<Vec<String>>,
}

#[derive(Debug, thiserror::Error)]
pub enum KeyMapError {
    #[error("DefaultInput.ini: {0}")]
    Ini(#[from] UiDataError),
    #[error("pack asset P3R/Config/DefaultInput.ini: {0}")]
    Pack(#[from] PackError),
    #[error("keybindings JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("keybindings file {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("unknown key name in keybindings override: {0:?}")]
    InvalidKey(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AliasBinding {
    keysym: u32,
    intent: Intent,
    non_printable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IniBinding {
    keysym: u32,
    mods: KeyMods,
    intent: Intent,
}

/// Context-aware key mapper built from `DefaultInput.ini`, active `NavigationProfile`, and optional PC alias overrides.
#[derive(Debug, Clone)]
pub struct KeyMap {
    profile: NavigationProfile,
    aliases: Vec<AliasBinding>,
    ini_bindings: Vec<IniBinding>,
}

impl KeyMap {
    pub fn profile(&self) -> NavigationProfile {
        self.profile
    }

    /// Builds a `KeyMap` from raw `DefaultInput.ini` bytes and optional JSON override bytes.
    pub fn from_pack_and_config(
        ini_bytes: &[u8],
        override_json: Option<&[u8]>,
    ) -> Result<Self, KeyMapError> {
        let table = DefaultInputTable::parse(ini_bytes)?;
        let overrides: AliasOverrides = match override_json {
            Some(bytes) => serde_json::from_slice(bytes)?,
            None => AliasOverrides::default(),
        };
        let profile = overrides.profile.unwrap_or_default();

        let mut aliases = default_pc_aliases();
        add_override_group(&mut aliases, overrides.up.as_deref(), Intent::Up)?;
        add_override_group(&mut aliases, overrides.down.as_deref(), Intent::Down)?;
        add_override_group(&mut aliases, overrides.left.as_deref(), Intent::Left)?;
        add_override_group(&mut aliases, overrides.right.as_deref(), Intent::Right)?;
        add_override_group(&mut aliases, overrides.confirm.as_deref(), Intent::Confirm)?;
        add_override_group(&mut aliases, overrides.cancel.as_deref(), Intent::Cancel)?;
        add_override_group(&mut aliases, overrides.backspace.as_deref(), Intent::Backspace)?;

        let mut ini_bindings = Vec::new();
        for mapping in &table.mappings {
            let Some(intent) = GameAction::from_p3r_action(&mapping.action_name).and_then(game_action_to_intent) else {
                continue;
            };
            let Some(keysym) = key_name_to_keysym(&mapping.key) else {
                // Skip non-keyboard UE keys (Gamepad_*, *MouseButton, MouseScroll*).
                continue;
            };
            ini_bindings.push(IniBinding {
                keysym,
                mods: KeyMods {
                    shift: mapping.shift,
                    ctrl: mapping.ctrl,
                    alt: mapping.alt,
                    logo: false,
                },
                intent,
            });
        }

        Ok(Self {
            profile,
            aliases,
            ini_bindings,
        })
    }

    /// Loads `P3R/Config/DefaultInput.ini` from `pack` and optional overrides from `override_path`,
    /// `$P3R_KEYBINDINGS`, or `${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/keybindings.json`.
    pub fn from_pack_and_env(pack: &Pack, override_path: Option<&Path>) -> Result<Self, KeyMapError> {
        let ini_bytes = pack.read("P3R/Config/DefaultInput.ini")?;
        let env_path = std::env::var_os("P3R_KEYBINDINGS")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let xdg_path = default_keybindings_path();
        let override_bytes =
            load_override_bytes(override_path, env_path.as_deref(), xdg_path.as_deref())?;
        Self::from_pack_and_config(&ini_bytes, override_bytes.as_deref())
    }

    /// Resolves a key press in the active `Screen` context.
    pub fn intent_for(&self, screen: Screen, press: &KeyPress, mods: KeyMods) -> Option<Intent> {
        let keysym = normalize_keysym(press.keysym);
        let no_ctrl_alt = !mods.ctrl && !mods.alt;

        if screen == Screen::Skill {
            if no_ctrl_alt {
                if let Some(binding) = self
                    .aliases
                    .iter()
                    .find(|b| b.non_printable && b.keysym == keysym)
                {
                    return Some(binding.intent.clone());
                }
                if self.profile == NavigationProfile::DesktopErgonomic {
                    if let Some(tab) = tab_intent(keysym, mods.shift) {
                        return Some(tab);
                    }
                }
                if let Some(text) = printable_text(press) {
                    return Some(Intent::Text(text));
                }
                return None;
            }
            if self.profile == NavigationProfile::DesktopErgonomic && mods.ctrl && !mods.alt {
                return match keysym {
                    c if c == b'j' as u32 || c == b'n' as u32 => Some(Intent::Down),
                    c if c == b'k' as u32 || c == b'p' as u32 => Some(Intent::Up),
                    c if c == b'u' as u32 => Some(Intent::ClearFilter),
                    c if c == b'w' as u32 => Some(Intent::DeleteWord),
                    _ => None,
                };
            }
            return None;
        }

        if no_ctrl_alt {
            if let Some(binding) = self.aliases.iter().find(|b| b.keysym == keysym) {
                return Some(binding.intent.clone());
            }
            if self.profile == NavigationProfile::DesktopErgonomic {
                if screen == Screen::Root {
                    if let Some(text) = printable_text(press).filter(|t| is_one_letter(t)) {
                        return Some(Intent::Text(text));
                    }
                }
                if matches!(screen, Screen::Camp(p3r_ui::CampScreenKind::Equip) | Screen::Config) && (keysym == b' ' as u32 || keysym == b'm' as u32) {
                    return Some(Intent::Mute);
                }
                use p3r_ui::CampScreenKind::{Commu, Equip, Item, Persona, Quest};
                if matches!(screen, Screen::Camp(Persona | Commu | Item)) && keysym == b' ' as u32 {
                    return Some(Intent::Mute);
                }
                if matches!(screen, Screen::Camp(Persona | Commu | Item | Equip | Quest)) && keysym == b'i' as u32 {
                    return Some(Intent::Info);
                }
                if keysym == b'?' as u32 {
                    return Some(Intent::Help);
                }
                if let Some(intent) = ergonomic_non_skill_intent(keysym, mods.shift) {
                    return Some(intent);
                }
            }
        }

        self.ini_bindings
            .iter()
            .find(|b| b.keysym == keysym && b.mods == mods)
            .map(|b| b.intent.clone())
    }
}

fn tab_intent(keysym: u32, shift: bool) -> Option<Intent> {
    match keysym {
        XK_ISO_LEFT_TAB => Some(Intent::PrevTab),
        XK_TAB => Some(if shift { Intent::PrevTab } else { Intent::NextTab }),
        _ => None,
    }
}

fn ergonomic_non_skill_intent(keysym: u32, shift: bool) -> Option<Intent> {
    if let Some(tab) = tab_intent(keysym, shift) {
        return Some(tab);
    }
    if shift {
        return (keysym == b'g' as u32).then_some(Intent::Last);
    }
    match keysym {
        c if c == b'j' as u32 => Some(Intent::Down),
        c if c == b'k' as u32 => Some(Intent::Up),
        c if c == b'h' as u32 => Some(Intent::Left),
        c if c == b'l' as u32 => Some(Intent::Right),
        c if c == b'q' as u32 => Some(Intent::Cancel),
        c if c == b'r' as u32 => Some(Intent::Refresh),
        c if c == b'/' as u32 => Some(Intent::QuickSearch),
        c if c == b'g' as u32 => Some(Intent::First),
        c if (b'1' as u32..=b'9' as u32).contains(&c) => Some(Intent::JumpSlot((c - b'1' as u32) as usize)),
        _ => None,
    }
}

fn default_pc_aliases() -> Vec<AliasBinding> {
    [
        (XK_UP, Intent::Up),
        (XK_DOWN, Intent::Down),
        (XK_LEFT, Intent::Left),
        (XK_RIGHT, Intent::Right),
        (XK_PAGE_UP, Intent::PageUp),
        (XK_PAGE_DOWN, Intent::PageDown),
        (XK_HOME, Intent::First),
        (XK_END, Intent::Last),
        (XK_RETURN, Intent::Confirm),
        (XK_KP_ENTER, Intent::Confirm),
        (XK_ESCAPE, Intent::Cancel),
        (XK_F5, Intent::Refresh),
        (XK_F1, Intent::Help),
        (XK_BACKSPACE, Intent::Backspace),
        (XK_DELETE, Intent::Delete),
    ]
    .into_iter()
    .map(|(keysym, intent)| AliasBinding {
        keysym,
        intent,
        non_printable: !is_printable_keysym(keysym),
    })
    .collect()
}

fn add_override_group(
    out: &mut Vec<AliasBinding>,
    keys: Option<&[String]>,
    intent: Intent,
) -> Result<(), KeyMapError> {
    let Some(keys) = keys else { return Ok(()) };
    for raw in keys {
        let keysym = key_name_to_keysym(raw.trim())
            .ok_or_else(|| KeyMapError::InvalidKey(raw.clone()))?;
        out.retain(|b| b.keysym != keysym);
        out.push(AliasBinding {
            keysym,
            intent: intent.clone(),
            non_printable: !is_printable_keysym(keysym),
        });
    }
    Ok(())
}

fn game_action_to_intent(action: GameAction) -> Option<Intent> {
    match action {
        GameAction::Up => Some(Intent::Up),
        GameAction::Down => Some(Intent::Down),
        GameAction::Left | GameAction::CategoryPrev => Some(Intent::Left),
        GameAction::Right | GameAction::CategoryNext => Some(Intent::Right),
        GameAction::Confirm => Some(Intent::Confirm),
        GameAction::Cancel => Some(Intent::Cancel),
        GameAction::Options | GameAction::Touch | GameAction::PageUp | GameAction::PageDown => None,
    }
}

fn default_keybindings_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("p3r-desktop/keybindings.json"))
}

fn load_override_bytes(
    explicit_path: Option<&Path>,
    env_path: Option<&Path>,
    xdg_path: Option<&Path>,
) -> Result<Option<Vec<u8>>, KeyMapError> {
    if let Some(p) = explicit_path.or(env_path) {
        return std::fs::read(p)
            .map(Some)
            .map_err(|source| KeyMapError::Io {
                path: p.to_path_buf(),
                source,
            });
    }
    if let Some(candidate) = xdg_path {
        match std::fs::read(candidate) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(source) => {
                return Err(KeyMapError::Io {
                    path: candidate.to_path_buf(),
                    source,
                });
            }
        }
    }
    Ok(None)
}

fn normalize_keysym(keysym: u32) -> u32 {
    if (b'A' as u32..=b'Z' as u32).contains(&keysym) {
        (keysym as u8).to_ascii_lowercase() as u32
    } else {
        keysym
    }
}

fn is_printable_keysym(keysym: u32) -> bool {
    (0x20..=0x7e).contains(&keysym) || (0xa0..=0xff).contains(&keysym)
}

fn key_name_to_keysym(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "up" | "xk_up" => Some(XK_UP),
        "down" | "xk_down" => Some(XK_DOWN),
        "left" | "xk_left" => Some(XK_LEFT),
        "right" | "xk_right" => Some(XK_RIGHT),
        "return" | "enter" | "xk_return" => Some(XK_RETURN),
        "kp_enter" | "numpadenter" | "xk_kp_enter" => Some(XK_KP_ENTER),
        "escape" | "esc" | "xk_escape" => Some(XK_ESCAPE),
        "backspace" | "xk_backspace" => Some(XK_BACKSPACE),
        "tab" | "xk_tab" => Some(XK_TAB),
        "home" | "xk_home" => Some(XK_HOME),
        "end" | "xk_end" => Some(XK_END),
        "delete" | "del" | "xk_delete" => Some(XK_DELETE),
        "pageup" | "page_up" | "prior" => Some(XK_PAGE_UP),
        "pagedown" | "page_down" | "next" => Some(XK_PAGE_DOWN),
        "spacebar" | "space" => Some(b' ' as u32),
        "comma" => Some(b',' as u32),
        "period" => Some(b'.' as u32),
        "semicolon" => Some(b';' as u32),
        "slash" => Some(b'/' as u32),
        "backslash" => Some(b'\\' as u32),
        "leftbracket" => Some(b'[' as u32),
        "rightbracket" => Some(b']' as u32),
        "hyphen" | "minus" => Some(b'-' as u32),
        "equals" | "equal" => Some(b'=' as u32),
        "zero" => Some(b'0' as u32),
        "one" => Some(b'1' as u32),
        "two" => Some(b'2' as u32),
        "three" => Some(b'3' as u32),
        "four" => Some(b'4' as u32),
        "five" => Some(b'5' as u32),
        "six" => Some(b'6' as u32),
        "seven" => Some(b'7' as u32),
        "eight" => Some(b'8' as u32),
        "nine" => Some(b'9' as u32),
        _ => {
            let fn_name = lower.strip_prefix("xk_").unwrap_or(lower.as_str());
            if let Some(n_str) = fn_name.strip_prefix('f') {
                if let Ok(n) = n_str.parse::<u32>() {
                    if (1..=12).contains(&n) {
                        return Some(XK_F1 + (n - 1));
                    }
                }
            }
            let mut chars = name.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                if c.is_ascii_graphic() {
                    return Some(c.to_ascii_lowercase() as u32);
                }
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_INI: &str = concat!(
        "[/Script/Engine.InputSettings]\n",
        "+ActionMappings=(ActionName=\"PM_LU\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=W)\n",
        "+ActionMappings=(ActionName=\"PM_LD\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=S)\n",
        "+ActionMappings=(ActionName=\"PM_LL\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=A)\n",
        "+ActionMappings=(ActionName=\"PM_LR\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=D)\n",
        "+ActionMappings=(ActionName=\"PM_RR\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=SpaceBar)\n",
        "+ActionMappings=(ActionName=\"PM_RD\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=L)\n",
        "+ActionMappings=(ActionName=\"PM_RL\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=K)\n",
        "+ActionMappings=(ActionName=\"PM_RU\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=O)\n",
        "+ActionMappings=(ActionName=\"PM_L1\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=Z)\n",
        "+ActionMappings=(ActionName=\"PM_R1\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=M)\n",
        "+ActionMappings=(ActionName=\"PM_OPTION\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=E)\n",
        "+ActionMappings=(ActionName=\"PM_TOUCH\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=R)\n",
    );

    fn kp(keysym: u32, text: Option<&str>) -> KeyPress {
        KeyPress {
            keysym,
            text: text.map(str::to_string),
        }
    }

    #[test]
    fn whatever_key_is_chosen_lights_up_on_the_board() {
        let m = KeyMods { logo: true, shift: true, ..Default::default() };
        for sym in (0x20..=0x7e).chain(0xffbe..=0xffc9).chain([XK_TAB, XK_RETURN, XK_ESCAPE, XK_BACKSPACE, XK_DELETE, XK_HOME, XK_END, XK_LEFT, XK_RIGHT, XK_UP, XK_DOWN, XK_PAGE_UP, XK_PAGE_DOWN, 0xff63, 0xff61, 0xff13]) {
            let keys = combo(&KeyPress { keysym: sym, text: None }, m).unwrap().unwrap();
            assert!(p3r_ui::keys::on_the_board(&p3r_actions::keys::shown(&keys)), "{keys}");
        }
    }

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

    #[test]
    fn p3r_game_profile_maps_wasd_space_l_zm_strictly_from_default_input() {
        let km = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(br#"{"profile":"p3r_game"}"#))
            .expect("valid p3r_game profile");
        assert_eq!(km.profile(), NavigationProfile::P3rGame);
        let nomod = KeyMods::default();
        for screen in [Screen::Root, Screen::System, Screen::Config, Screen::Shortcuts] {
            assert_eq!(km.intent_for(screen, &kp(b'w' as u32, Some("w")), nomod), Some(Intent::Up));
            assert_eq!(km.intent_for(screen, &kp(b's' as u32, Some("s")), nomod), Some(Intent::Down));
            assert_eq!(km.intent_for(screen, &kp(b'a' as u32, Some("a")), nomod), Some(Intent::Left));
            assert_eq!(km.intent_for(screen, &kp(b'd' as u32, Some("d")), nomod), Some(Intent::Right));
            assert_eq!(km.intent_for(screen, &kp(b' ' as u32, Some(" ")), nomod), Some(Intent::Confirm));
            assert_eq!(km.intent_for(screen, &kp(b'l' as u32, Some("l")), nomod), Some(Intent::Cancel));
            assert_eq!(km.intent_for(screen, &kp(b'z' as u32, Some("z")), nomod), Some(Intent::Left));
            assert_eq!(km.intent_for(screen, &kp(b'm' as u32, Some("m")), nomod), Some(Intent::Right));
            // PC aliases also work on non-text screens.
            assert_eq!(km.intent_for(screen, &kp(XK_UP, None), nomod), Some(Intent::Up));
            assert_eq!(km.intent_for(screen, &kp(XK_RETURN, Some("\r")), nomod), Some(Intent::Confirm));
            assert_eq!(km.intent_for(screen, &kp(XK_ESCAPE, None), nomod), Some(Intent::Cancel));
            // Ergonomic-only shortcuts remain disabled in P3rGame.
            assert_eq!(km.intent_for(screen, &kp(b'j' as u32, Some("j")), nomod), None);
            assert_eq!(km.intent_for(screen, &kp(b'/' as u32, Some("/")), nomod), None);
            assert_eq!(km.intent_for(screen, &kp(b'r' as u32, Some("r")), nomod), None);
        }
        // Shift modifier mismatch does not trigger unshifted DefaultInput.ini binding.
        let shifted = KeyMods { shift: true, ctrl: false, alt: false, logo: false };
        assert_eq!(km.intent_for(Screen::Root, &kp(b'W' as u32, Some("W")), shifted), None);
        let ctrl = KeyMods { shift: false, ctrl: true, alt: false, logo: false };
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'w' as u32, Some("w")), ctrl), None);
    }

    #[test]
    fn desktop_ergonomic_default_supports_vim_digits_slash_tabs_and_skill_ctrl_editing() {
        let km = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), None).expect("valid keymap");
        assert_eq!(km.profile(), NavigationProfile::DesktopErgonomic);
        let nomod = KeyMods::default();
        let shifted = KeyMods { shift: true, ctrl: false, alt: false, logo: false };
        let ctrl = KeyMods { shift: false, ctrl: true, alt: false, logo: false };

        // On Root letters start a search instead (`letters_on_root_are_text_in_the_ergonomic_profile`).
        for screen in [Screen::System, Screen::Config, Screen::Shortcuts] {
            assert_eq!(km.intent_for(screen, &kp(b'j' as u32, Some("j")), nomod), Some(Intent::Down));
            assert_eq!(km.intent_for(screen, &kp(b'k' as u32, Some("k")), nomod), Some(Intent::Up));
            assert_eq!(km.intent_for(screen, &kp(b'h' as u32, Some("h")), nomod), Some(Intent::Left));
            assert_eq!(km.intent_for(screen, &kp(b'l' as u32, Some("l")), nomod), Some(Intent::Right));
            assert_eq!(km.intent_for(screen, &kp(b'q' as u32, Some("q")), nomod), Some(Intent::Cancel));
            assert_eq!(km.intent_for(screen, &kp(b'r' as u32, Some("r")), nomod), Some(Intent::Refresh));
            assert_eq!(km.intent_for(screen, &kp(b'g' as u32, Some("g")), nomod), Some(Intent::First));
            assert_eq!(km.intent_for(screen, &kp(b'G' as u32, Some("G")), shifted), Some(Intent::Last));
        }
        for screen in [Screen::Root, Screen::System, Screen::Config, Screen::Shortcuts] {
            assert_eq!(km.intent_for(screen, &kp(XK_F5, None), nomod), Some(Intent::Refresh));
            assert_eq!(km.intent_for(screen, &kp(b'/' as u32, Some("/")), nomod), Some(Intent::QuickSearch));
            assert_eq!(km.intent_for(screen, &kp(b'1' as u32, Some("1")), nomod), Some(Intent::JumpSlot(0)));
            assert_eq!(km.intent_for(screen, &kp(b'9' as u32, Some("9")), nomod), Some(Intent::JumpSlot(8)));
            assert_eq!(km.intent_for(screen, &kp(XK_TAB, None), nomod), Some(Intent::NextTab));
            assert_eq!(km.intent_for(screen, &kp(XK_TAB, None), shifted), Some(Intent::PrevTab));
            assert_eq!(km.intent_for(screen, &kp(0xfe20, None), nomod), Some(Intent::PrevTab));
            assert_eq!(km.intent_for(screen, &kp(XK_PAGE_UP, None), nomod), Some(Intent::PageUp));
            assert_eq!(km.intent_for(screen, &kp(XK_PAGE_DOWN, None), nomod), Some(Intent::PageDown));
            assert_eq!(km.intent_for(screen, &kp(XK_HOME, None), nomod), Some(Intent::First));
            assert_eq!(km.intent_for(screen, &kp(XK_END, None), nomod), Some(Intent::Last));
        }

        // On Skill, printable j/k/h/l/q/1-9/slash still type into the filter, while Ctrl/Tab navigate!
        for ch in ['j', 'k', 'h', 'l', 'q', '1', '9', '/', 'g', 's', 'w'] {
            let s = ch.to_string();
            assert_eq!(km.intent_for(Screen::Skill, &kp(ch as u32, Some(&s)), nomod), Some(Intent::Text(s)));
        }
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_TAB, None), nomod), Some(Intent::NextTab));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_TAB, None), shifted), Some(Intent::PrevTab));
        assert_eq!(km.intent_for(Screen::Skill, &kp(0xfe20, None), nomod), Some(Intent::PrevTab));
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'j' as u32, Some("j")), ctrl), Some(Intent::Down));
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'n' as u32, Some("n")), ctrl), Some(Intent::Down));
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'k' as u32, Some("k")), ctrl), Some(Intent::Up));
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'p' as u32, Some("p")), ctrl), Some(Intent::Up));
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'u' as u32, Some("u")), ctrl), Some(Intent::ClearFilter));
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'w' as u32, Some("w")), ctrl), Some(Intent::DeleteWord));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_PAGE_UP, None), nomod), Some(Intent::PageUp));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_PAGE_DOWN, None), nomod), Some(Intent::PageDown));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_HOME, None), nomod), Some(Intent::First));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_END, None), nomod), Some(Intent::Last));
    }

    #[test]
    fn space_mutes_on_equip_only_and_help_is_everywhere() {
        let km = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), None).expect("valid keymap");
        let nomod = KeyMods::default();
        let shifted = KeyMods { shift: true, ctrl: false, alt: false, logo: false };
        let equip = Screen::Camp(p3r_ui::CampScreenKind::Equip);
        let space = kp(b' ' as u32, Some(" "));
        assert_eq!(km.intent_for(equip, &space, nomod), Some(Intent::Mute));
        assert_eq!(km.intent_for(equip, &kp(b'i' as u32, Some("i")), nomod), Some(Intent::Info));
        assert_eq!(km.intent_for(Screen::Camp(p3r_ui::CampScreenKind::Quest), &kp(b'i' as u32, Some("i")), nomod), Some(Intent::Info));
        for kind in [p3r_ui::CampScreenKind::Persona, p3r_ui::CampScreenKind::Commu] {
            let list = Screen::Camp(kind);
            assert_eq!(km.intent_for(list, &space, nomod), Some(Intent::Mute), "it looks closer");
            assert_ne!(km.intent_for(list, &kp(b'm' as u32, Some("m")), nomod), Some(Intent::Mute));
        }
        assert_eq!(km.intent_for(equip, &kp(b'm' as u32, Some("m")), nomod), Some(Intent::Mute));
        assert_eq!(km.intent_for(Screen::Root, &space, nomod), Some(Intent::Confirm));
        assert_eq!(km.intent_for(Screen::Camp(p3r_ui::CampScreenKind::Quest), &space, nomod), Some(Intent::Confirm));
        for screen in [Screen::Root, equip, Screen::System, Screen::Skill] {
            assert_eq!(km.intent_for(screen, &kp(XK_F1, None), nomod), Some(Intent::Help));
        }
        assert_eq!(km.intent_for(equip, &kp(b'?' as u32, Some("?")), shifted), Some(Intent::Help));
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'?' as u32, Some("?")), shifted), Some(Intent::Text("?".into())));
        let own = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(br#"{"confirm":["SpaceBar"]}"#)).unwrap();
        assert_eq!(own.intent_for(equip, &space, nomod), Some(Intent::Confirm), "the owner's file wins");
    }

    #[test]
    fn letters_on_root_are_text_in_the_ergonomic_profile() {
        let km = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), None).expect("valid keymap");
        let nomod = KeyMods::default();
        let shifted = KeyMods { shift: true, ctrl: false, alt: false, logo: false };
        let ctrl = KeyMods { shift: false, ctrl: true, alt: false, logo: false };
        for ch in ['j', 'q', 'g', 's', 'w', 'l'] {
            let t = ch.to_string();
            assert_eq!(km.intent_for(Screen::Root, &kp(ch as u32, Some(&t)), nomod), Some(Intent::Text(t)));
        }
        assert_eq!(km.intent_for(Screen::Root, &kp(b'F' as u32, Some("F")), shifted), Some(Intent::Text("F".into())));
        assert_eq!(km.intent_for(Screen::Root, &kp(b'j' as u32, Some("j")), ctrl), None);
        assert_eq!(km.intent_for(Screen::Root, &kp(b'1' as u32, Some("1")), nomod), Some(Intent::JumpSlot(0)));
        assert_eq!(km.intent_for(Screen::Root, &kp(b'/' as u32, Some("/")), nomod), Some(Intent::QuickSearch));
        assert_eq!(km.intent_for(Screen::Root, &kp(b' ' as u32, Some(" ")), nomod), Some(Intent::Confirm));

        let own = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(br#"{"down":["j"]}"#)).unwrap();
        assert_eq!(own.intent_for(Screen::Root, &kp(b'j' as u32, Some("j")), nomod), Some(Intent::Down));
        let game = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(br#"{"profile":"p3r_game"}"#)).unwrap();
        assert_eq!(game.intent_for(Screen::Root, &kp(b's' as u32, Some("s")), nomod), Some(Intent::Down));
    }

    #[test]
    fn skill_screen_lets_wasd_type_into_filter_while_arrows_still_navigate() {
        let km = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), None).expect("valid keymap");
        let nomod = KeyMods::default();
        // Typing "steam", "ok", "world" must produce Text, never navigation!
        for ch in ['s', 't', 'e', 'a', 'm', 'o', 'k', 'w', 'o', 'r', 'l', 'd', ' ', 'z'] {
            let s = ch.to_string();
            assert_eq!(
                km.intent_for(Screen::Skill, &kp(ch as u32, Some(&s)), nomod),
                Some(Intent::Text(s)),
                "char {ch:?} on Skill must type text"
            );
        }
        // Navigation PC aliases still work everywhere, including Skill.
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_UP, None), nomod), Some(Intent::Up));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_DOWN, None), nomod), Some(Intent::Down));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_LEFT, None), nomod), Some(Intent::Left));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_RIGHT, None), nomod), Some(Intent::Right));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_RETURN, Some("\r")), nomod), Some(Intent::Confirm));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_ESCAPE, None), nomod), Some(Intent::Cancel));
        assert_eq!(km.intent_for(Screen::Skill, &kp(XK_BACKSPACE, Some("\u{8}")), nomod), Some(Intent::Backspace));
        // Unmapped Ctrl+z must NOT inject 'z' into the search filter.
        let ctrl = KeyMods { shift: false, ctrl: true, alt: false, logo: false };
        assert_eq!(km.intent_for(Screen::Skill, &kp(b'z' as u32, Some("z")), ctrl), None);
        // Shift + uppercase letter on Skill must inject uppercase text.
        let shifted = KeyMods { shift: true, ctrl: false, alt: false, logo: false };
        assert_eq!(
            km.intent_for(Screen::Skill, &kp(b'W' as u32, Some("W")), shifted),
            Some(Intent::Text("W".into()))
        );
    }

    #[test]
    fn owner_json_override_rebinds_without_code_change_and_rejects_malformed_json() {
        let override_json = br#"{"confirm": ["F1"], "cancel": ["q"]}"#;
        let km = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(override_json))
            .expect("valid override");
        let nomod = KeyMods::default();
        assert_eq!(km.intent_for(Screen::Root, &kp(0xffbe, None), nomod), Some(Intent::Confirm));
        assert_eq!(km.intent_for(Screen::Root, &kp(b'q' as u32, Some("q")), nomod), Some(Intent::Cancel));
        // Non-printable F1 also works on Skill, while printable 'q' still types into Filter.
        assert_eq!(km.intent_for(Screen::Skill, &kp(0xffbe, None), nomod), Some(Intent::Confirm));
        assert_eq!(
            km.intent_for(Screen::Skill, &kp(b'q' as u32, Some("q")), nomod),
            Some(Intent::Text("q".into()))
        );

        // Overrides can rebind built-in PC aliases (Escape <-> Return) and accept XK_F1..XK_F12.
        let swap_json = br#"{"confirm": ["Escape", "XK_F12"], "cancel": ["Return"]}"#;
        let swapped = KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(swap_json))
            .expect("valid swap override");
        for screen in [Screen::Root, Screen::Skill, Screen::System] {
            assert_eq!(swapped.intent_for(screen, &kp(XK_ESCAPE, None), nomod), Some(Intent::Confirm));
            assert_eq!(swapped.intent_for(screen, &kp(XK_RETURN, Some("\r")), nomod), Some(Intent::Cancel));
            assert_eq!(swapped.intent_for(screen, &kp(0xffc9, None), nomod), Some(Intent::Confirm));
            assert_eq!(swapped.intent_for(screen, &kp(XK_UP, None), nomod), Some(Intent::Up));
            assert_eq!(swapped.intent_for(screen, &kp(XK_DOWN, None), nomod), Some(Intent::Down));
        }

        let bad_json = br#"{"confirm": [123]}"#;
        assert!(matches!(
            KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(bad_json)),
            Err(KeyMapError::Json(_))
        ));
        let unknown_field = br#"{"confrm": ["F1"]}"#;
        assert!(matches!(
            KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(unknown_field)),
            Err(KeyMapError::Json(_))
        ));
        let unknown_key = br#"{"confirm": ["NoSuchKey99"]}"#;
        assert!(matches!(
            KeyMap::from_pack_and_config(SAMPLE_INI.as_bytes(), Some(unknown_key)),
            Err(KeyMapError::InvalidKey(_))
        ));
    }

    #[test]
    fn override_loader_precedence_and_missing_optional_file() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.json");
        let env_file = dir.path().join("env.json");
        let xdg = dir.path().join("xdg.json");
        std::fs::write(&env_file, br#"{"confirm": ["F1"]}"#).unwrap();
        std::fs::write(&xdg, br#"{"confirm": ["F2"]}"#).unwrap();

        // Missing optional XDG file falls back cleanly to None.
        assert_eq!(load_override_bytes(None, None, Some(&missing)).unwrap(), None);
        // Existing XDG file is loaded when neither --keymap nor P3R_KEYBINDINGS is set.
        assert_eq!(
            load_override_bytes(None, None, Some(&xdg)).unwrap().as_deref(),
            Some(br#"{"confirm": ["F2"]}"#.as_slice())
        );
        // Explicit P3R_KEYBINDINGS wins over XDG and errors visibly if missing.
        assert_eq!(
            load_override_bytes(None, Some(&env_file), Some(&xdg)).unwrap().as_deref(),
            Some(br#"{"confirm": ["F1"]}"#.as_slice())
        );
        assert!(matches!(
            load_override_bytes(None, Some(&missing), Some(&xdg)),
            Err(KeyMapError::Io { .. })
        ));
        // Explicit --keymap path must error if missing.
        assert!(matches!(
            load_override_bytes(Some(&missing), Some(&env_file), Some(&xdg)),
            Err(KeyMapError::Io { .. })
        ));
    }

    #[test]
    fn a_combination_is_named_after_its_key_and_not_after_what_shift_makes_of_it() {
        let press = |keysym: u32| KeyPress { keysym, text: None };
        let m = |logo, ctrl, alt, shift| KeyMods { shift, ctrl, alt, logo };
        for (sym, mods, want) in [
            (b'S' as u32, m(true, false, false, true), "Mod+Shift+S"), (b'@' as u32, m(true, false, false, true), "Mod+Shift+2"), (b'?' as u32, m(true, false, false, true), "Mod+Shift+Slash"),
            (b'\\' as u32, m(true, false, false, false), "Mod+Backslash"), (b'|' as u32, m(true, false, false, true), "Mod+Shift+Backslash"), (b'"' as u32, m(true, false, false, true), "Mod+Shift+Apostrophe"),
            (XK_ISO_LEFT_TAB, m(true, false, false, true), "Mod+Shift+Tab"), (0xffc6, m(false, false, false, false), "F9"), (b't' as u32, m(false, true, true, false), "Ctrl+Alt+T"), (b' ' as u32, m(true, false, true, false), "Mod+Alt+Space"),
        ] {
            assert_eq!(combo(&press(sym), mods), Some(Ok(want.to_string())));
        }
        assert_eq!(combo(&press(0xffeb), m(true, false, false, false)), None, "Super alone: more is to come");
        assert_eq!(combo(&press(0x1008ff13), m(false, false, false, false)), Some(Err(())), "a volume key");
    }
}
