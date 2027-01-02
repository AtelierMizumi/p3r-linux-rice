//! p3r-daemon: resident layer-shell host for the Root scene.
pub mod ipc;
pub mod fallback;
pub mod input;
pub mod ime;
pub mod repeat;
pub mod audio;
pub mod snapshot;
pub mod soul;
pub mod party;
pub mod preview;
pub mod program_watch;
pub mod service_watch;
pub mod stats_watch;
pub mod surface;
pub mod policy;
pub mod search;
pub mod pointer;
pub mod screens;
pub mod icon_sheet;
pub mod item_page;
pub mod link_watch;
pub mod sheet;
pub mod app;
pub mod capture;
pub mod crisp;
pub mod gpucheck;
pub mod wallpaper;
pub mod wipe;
pub mod keeper;
pub mod listen;
pub mod mixer;
pub mod pages;

/// Held by tests that change the environment of the process and by tests that open the GPU: the Vulkan loader reads
/// `VK_DRIVER_FILES` at that moment.
#[cfg(test)]
pub(crate) static TEST_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());
