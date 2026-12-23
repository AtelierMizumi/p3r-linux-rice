//! What search finds besides applications: open windows and the desktop's own pages. Pure.
use crate::ipc::DeepLinkTarget;
use p3r_actions::camp::NiriWindow;
use p3r_ui::AppRef;

const WINDOW: &str = "window:";
const PAGE: &str = "go:";

/// What a chosen search row stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchTarget {
    App(String),
    Window(u64),
    Go(DeepLinkTarget),
}

/// Desktop pages, named after the job rather than the game's entry so that typing the job finds them.
pub const PAGES: [(&str, DeepLinkTarget); 9] = [
    ("Clipboard", DeepLinkTarget::Item),
    ("Sound and Bluetooth", DeepLinkTarget::Equip),
    ("Wi-Fi", DeepLinkTarget::Commu),
    ("System status", DeepLinkTarget::Status),
    ("Tasks", DeepLinkTarget::Quest),
    ("Calendar", DeepLinkTarget::Calendar),
    ("Settings", DeepLinkTarget::Config),
    ("Power: lock, sleep, restart, shut down", DeepLinkTarget::System),
    ("Keyboard shortcuts", DeepLinkTarget::Shortcuts),
];

/// Reads a row id. Anything that is not a well-formed window or page id is an application id.
pub fn parse_id(id: &str) -> SearchTarget {
    if let Some(n) = id.strip_prefix(WINDOW).and_then(|n| n.parse().ok()) {
        return SearchTarget::Window(n);
    }
    if let Some(t) = id.strip_prefix(PAGE).and_then(DeepLinkTarget::parse) {
        return SearchTarget::Go(t);
    }
    SearchTarget::App(id.to_string())
}

/// Rows added to the application list while searching: windows first, then `PAGES`.
pub fn extras(windows: &[NiriWindow]) -> Vec<AppRef> {
    let windows = windows.iter().map(|w| {
        let title = if w.title.trim().is_empty() { &w.app_id } else { &w.title };
        AppRef { id: format!("{WINDOW}{}", w.id), name: format!("{title}  \u{b7}  window") }
    });
    let pages = PAGES.iter().map(|(name, target)| AppRef {
        id: format!("{PAGE}{}", target.as_str()),
        name: name.to_string(),
    });
    windows.chain(pages).collect()
}
