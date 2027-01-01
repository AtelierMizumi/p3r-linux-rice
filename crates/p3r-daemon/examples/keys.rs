//! Dev tool: sends key presses to the compositor through a virtual keyboard (nested preview and measurements).
//! Usage: keys enter right down a b esc ...   (set KEYS_NO_WAIT=1 to skip the pause after each key)
#[path = "../tests/common/mod.rs"]
mod common;
use common::{key, VirtualKeyboard};

fn code(name: &str) -> Option<u32> {
    Some(match name {
        "enter" => key::ENTER,
        "esc" => key::ESC,
        "up" => key::UP,
        "down" => key::DOWN,
        "left" => key::LEFT,
        "right" => key::RIGHT,
        "backspace" => key::BACKSPACE,
        "tab" => 15,   // KEY_TAB
        "space" => 57, // KEY_SPACE
        "f1" => 59,    // KEY_F1
        "f2" => 60,    // KEY_F2
        "f10" => 68,   // KEY_F10
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase() => {
            // evdev codes of a..z on a US keyboard.
            const ROW: [u32; 26] = [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44];
            ROW[(s.as_bytes()[0] - b'a') as usize]
        }
        _ => return None,
    })
}

fn main() {
    let mut kb = VirtualKeyboard::connect();
    for a in std::env::args().skip(1) {
        match code(&a) {
            Some(c) => kb.tap(c),
            None => {
                eprintln!("keys: unknown key {a:?}");
                std::process::exit(2);
            }
        }
    }
}
