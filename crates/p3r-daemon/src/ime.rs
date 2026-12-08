//! Double-buffered Wayland `zwp_text_input_v3` IME state and UTF-8 surrounding deletion.
use crate::policy::Screen;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ImePending {
    pub preedit: Option<String>,
    pub has_preedit: bool,
    pub committed: Option<String>,
    pub delete_before: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImeOutput {
    pub preedit: Option<String>,
    pub committed: Option<String>,
    pub delete_before: u32,
}

#[derive(Debug, Default, Clone)]
pub struct ImeState {
    pending: ImePending,
    active_preedit: Option<String>,
}

/// IME text input is active only while the overlay is mapped, keyboard-focused, and on `Screen::Skill`.
pub fn ime_should_be_active(visible: bool, focused: bool, screen: Screen) -> bool {
    visible && focused && screen == Screen::Skill
}

/// Removes up to `byte_count` UTF-8 bytes from the end of `text`, walking back to a valid char boundary.
pub fn delete_before_bytes(text: &str, byte_count: u32) -> String {
    let target = text.len().saturating_sub(byte_count as usize);
    let mut idx = target;
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    text[..idx].to_string()
}

impl ImeState {
    pub fn preedit_string(&mut self, text: Option<String>) {
        self.pending.preedit = text.filter(|s| !s.is_empty());
        self.pending.has_preedit = true;
    }

    pub fn commit_string(&mut self, text: Option<String>) {
        self.pending.committed = text.filter(|s| !s.is_empty());
    }

    pub fn delete_surrounding_text(&mut self, before: u32, _after: u32) {
        self.pending.delete_before = before;
    }

    /// Commits double-buffered pending events on `zwp_text_input_v3.done`.
    /// Returns `None` when nothing changed (e.g. bare compositor `done` ACK after `enable()`/`commit()`).
    pub fn done(&mut self) -> Option<ImeOutput> {
        let p = std::mem::take(&mut self.pending);
        let has_mutation = p.committed.is_some() || p.delete_before > 0;
        if !p.has_preedit && !has_mutation {
            return None;
        }
        let next_preedit = p.preedit;
        let preedit_changed = next_preedit != self.active_preedit;
        self.active_preedit = next_preedit.clone();
        if !has_mutation && !preedit_changed {
            return None;
        }
        Some(ImeOutput {
            preedit: next_preedit,
            committed: p.committed,
            delete_before: p.delete_before,
        })
    }

    /// Clears pending and active preedit on `zwp_text_input_v3.leave` or focus loss.
    pub fn leave(&mut self) -> Option<ImeOutput> {
        self.pending = ImePending::default();
        if self.active_preedit.take().is_some() {
            Some(ImeOutput {
                preedit: None,
                committed: None,
                delete_before: 0,
            })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_preedit_and_commit_apply_atomically_only_on_done() {
        let mut ime = ImeState::default();
        ime.preedit_string(Some("あい".into()));
        ime.commit_string(Some("あ".into()));
        ime.delete_surrounding_text(2, 0);
        // Nothing emitted before `done`.
        assert_eq!(ime.active_preedit, None);

        let out = ime.done().expect("done emits buffered state");
        assert_eq!(
            out,
            ImeOutput {
                preedit: Some("あい".into()),
                committed: Some("あ".into()),
                delete_before: 2,
            }
        );

        // Second `done` with no new events is a no-op (pending cleared).
        assert_eq!(ime.done(), None);

        // Empty/None preedit clears active preedit on `done`.
        ime.preedit_string(None);
        let out2 = ime.done().expect("clearing preedit emits change");
        assert_eq!(
            out2,
            ImeOutput {
                preedit: None,
                committed: None,
                delete_before: 0,
            }
        );

        // Clearing an already-empty preedit produces no redundant output.
        ime.preedit_string(None);
        assert_eq!(ime.done(), None);
    }

    #[test]
    fn ime_enabled_only_when_visible_focused_and_on_skill_screen() {
        assert!(ime_should_be_active(true, true, Screen::Skill));
        assert!(!ime_should_be_active(false, true, Screen::Skill));
        assert!(!ime_should_be_active(true, false, Screen::Skill));
        for s in [
            Screen::Root,
            Screen::System,
            Screen::Config,
            Screen::Shortcuts,
            Screen::Camp(p3r_ui::CampScreenKind::Item),
            Screen::Camp(p3r_ui::CampScreenKind::Status),
        ] {
            assert!(!ime_should_be_active(true, true, s));
        }
    }

    #[test]
    fn delete_before_cursor_removes_utf8_bytes_safely() {
        assert_eq!(delete_before_bytes("abc", 1), "ab");
        // "ệ" is 3 UTF-8 bytes; deleting 1 byte mid-codepoint walks back cleanly without panicking.
        assert_eq!(delete_before_bytes("Việt", 2), "Vi");
        assert_eq!(delete_before_bytes("日本語", 3), "日本");
        assert_eq!(delete_before_bytes("a", 99), "");
    }

    #[test]
    fn leave_clears_pending_and_active_preedit() {
        let mut ime = ImeState::default();
        ime.preedit_string(Some("nihon".into()));
        assert!(ime.done().is_some());
        ime.commit_string(Some("stale".into()));
        let cleared = ime.leave().expect("leave emits preedit clear");
        assert_eq!(
            cleared,
            ImeOutput {
                preedit: None,
                committed: None,
                delete_before: 0,
            }
        );
        assert_eq!(ime.done(), None);
        assert_eq!(ime.leave(), None);
    }
}
