//! Test harness: a virtual keyboard on the compositor and a daemon process, both inside a nested niri.
#![allow(dead_code)]
use std::io::Write;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use wayland_client::{
    globals::{registry_queue_init, GlobalList, GlobalListContents},
    protocol::{wl_registry, wl_seat},
    Connection, Dispatch, EventQueue, QueueHandle,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1, zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1};

struct St;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for St {
    fn event(_: &mut St, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<St>) {}
}
impl Dispatch<wl_seat::WlSeat, ()> for St {
    fn event(_: &mut St, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<St>) {}
}
impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for St {
    fn event(_: &mut St, _: &ZwpVirtualKeyboardManagerV1, _: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<St>) {}
}
impl Dispatch<ZwpVirtualKeyboardV1, ()> for St {
    fn event(_: &mut St, _: &ZwpVirtualKeyboardV1, _: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<St>) {}
}

/// evdev key codes used by the tests.
pub mod key {
    pub const ESC: u32 = 1;
    pub const G: u32 = 34;
    pub const F1: u32 = 59;
    pub const SUPER: u32 = 125;
    pub const DELETE: u32 = 111;
    pub const BACKSPACE: u32 = 14;
    pub const ENTER: u32 = 28;
    pub const TAB: u32 = 15;
    pub const A: u32 = 30;
    pub const B: u32 = 48;
    pub const E: u32 = 18;
    pub const UP: u32 = 103;
    pub const LEFT: u32 = 105;
    pub const RIGHT: u32 = 106;
    pub const DOWN: u32 = 108;
}

/// True only inside the throw-away nested niri that `scripts/in-nested-niri.sh` starts: its ready file names the
/// socket this process talks to. A test that injects keys or maps an overlay must never reach the host session.
pub fn is_nested(ready_file_content: Option<&str>, display: Option<&str>) -> bool {
    matches!((ready_file_content.map(str::trim), display), (Some(a), Some(b)) if !a.is_empty() && a == b)
}

pub fn require_nested() {
    let ready = std::env::var("P3R_NESTED_READY").ok().and_then(|p| std::fs::read_to_string(p).ok());
    let display = std::env::var("WAYLAND_DISPLAY").ok();
    assert!(is_nested(ready.as_deref(), display.as_deref()), "refusing to inject keys or map an overlay outside scripts/in-nested-niri.sh (WAYLAND_DISPLAY is not the nested compositor)");
}

pub struct VirtualKeyboard {
    _conn: Connection,
    queue: EventQueue<St>,
    kbd: ZwpVirtualKeyboardV1,
    t0: Instant,
}

impl VirtualKeyboard {
    pub fn connect() -> VirtualKeyboard {
        require_nested();
        let conn = Connection::connect_to_env().expect("compositor");
        let (globals, mut queue): (GlobalList, EventQueue<St>) = registry_queue_init(&conn).unwrap();
        let qh = queue.handle();
        let mgr: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).expect("zwp_virtual_keyboard_manager_v1");
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).expect("wl_seat");
        let kbd = mgr.create_virtual_keyboard(&seat, &qh, ());
        let ctx = xkbcommon::xkb::Context::new(xkbcommon::xkb::CONTEXT_NO_FLAGS);
        let map = xkbcommon::xkb::Keymap::new_from_names(&ctx, "", "", "us", "", None, xkbcommon::xkb::COMPILE_NO_FLAGS).expect("keymap");
        let text = map.get_as_string(xkbcommon::xkb::KEYMAP_FORMAT_TEXT_V1);
        let fd = rustix::fs::memfd_create("p3r-test-keymap", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        let mut file = std::fs::File::from(fd);
        file.write_all(text.as_bytes()).unwrap();
        file.write_all(&[0]).unwrap();
        kbd.keymap(1, file.as_fd(), text.len() as u32 + 1);
        kbd.modifiers(0, 0, 0, 0);
        queue.roundtrip(&mut St).unwrap();
        VirtualKeyboard { _conn: conn, queue, kbd, t0: Instant::now() }
    }

    /// Presses and holds `code` until `release(code)` is called.
    pub fn press(&mut self, code: u32) {
        let t = self.t0.elapsed().as_millis() as u32;
        self.kbd.key(t, code, 1);
        self.queue.roundtrip(&mut St).unwrap();
    }

    /// Releases a previously pressed key `code`.
    pub fn release(&mut self, code: u32) {
        let t = self.t0.elapsed().as_millis() as u32;
        self.kbd.key(t, code, 0);
        self.queue.roundtrip(&mut St).unwrap();
    }

    /// Taps `code` while Super is down.
    pub fn with_super(&mut self, code: u32) {
        self.press(key::SUPER);
        self.kbd.modifiers(1 << 6, 0, 0, 0);
        self.tap(code);
        self.kbd.modifiers(0, 0, 0, 0);
        self.release(key::SUPER);
        std::thread::sleep(Duration::from_millis(60));
    }

    /// Presses and releases `code`, giving the compositor a moment to deliver it.
    pub fn tap(&mut self, code: u32) {
        let t = self.t0.elapsed().as_millis() as u32;
        self.kbd.key(t, code, 1);
        self.kbd.key(t + 5, code, 0);
        self.queue.roundtrip(&mut St).unwrap();
        if std::env::var_os("KEYS_NO_WAIT").is_none() {
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

pub struct Daemon {
    pub child: Child,
    pub runtime: tempfile::TempDir,
    pub stats: PathBuf,
    bin: PathBuf,
}

impl Daemon {
    /// Starts `p3r-daemon run` with a private command socket, the given application directory and recents file.
    pub fn start(apps_dir: &Path, recents: &Path) -> Daemon {
        Self::start_with_env(apps_dir, recents, &[])
    }

    /// Starts `p3r-daemon run` with additional environment overrides (for stubbed CLIs on `PATH`, etc.).
    pub fn start_with_env(apps_dir: &Path, recents: &Path, extra_env: &[(&str, &str)]) -> Daemon {
        require_nested();
        let runtime = tempfile::tempdir().unwrap();
        let display = std::env::var("WAYLAND_DISPLAY").expect("WAYLAND_DISPLAY");
        let real = PathBuf::from(format!("/run/user/{}", rustix::process::getuid().as_raw())).join(&display);
        std::os::unix::fs::symlink(real, runtime.path().join(&display)).unwrap();
        let stats = runtime.path().join("stats.json");
        let Some(bin_str) = option_env!("CARGO_BIN_EXE_p3r-daemon") else {
            panic!("Daemon::start is for integration tests");
        };
        let bin = PathBuf::from(bin_str);
        let mut cmd = Command::new(&bin);
        cmd.args(["run", "--stats-file"])
            .arg(&stats)
            .env("XDG_RUNTIME_DIR", runtime.path())
            // The owner's kept screens and settings are not for a test to read or write.
            .env("XDG_CONFIG_HOME", runtime.path().join("config"))
            .env("P3R_NO_AUDIO", "1")
            .env("P3R_APPS_DIR", apps_dir)
            .env("P3R_RECENTS", recents);
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        let child = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("start the daemon");
        let d = Daemon { child, runtime, stats, bin };
        d.wait_for("socket", Duration::from_secs(10), |d| d.runtime.path().join("p3r-daemon.sock").exists());
        d
    }

    pub fn ctl(&self, word: &str) {
        let ok = Command::new(&self.bin).arg(word).env("XDG_RUNTIME_DIR", self.runtime.path()).status().unwrap().success();
        assert!(ok, "p3r-daemon {word}");
    }

    pub fn stat(&self, key: &str) -> Option<serde_json::Value> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&self.stats).ok()?).ok()?;
        v.get(key).cloned()
    }

    pub fn wait_for(&self, what: &str, within: Duration, cond: impl Fn(&Daemon) -> bool) {
        let end = Instant::now() + within;
        while Instant::now() < end {
            if cond(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("timed out waiting for {what}; stats: {:?}", std::fs::read_to_string(&self.stats));
    }

    pub fn wait_stat(&self, key: &str, want: serde_json::Value) {
        self.wait_for(&format!("{key} == {want}"), Duration::from_secs(10), |d| d.stat(key).as_ref() == Some(&want));
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = Command::new(&self.bin).arg("quit").env("XDG_RUNTIME_DIR", self.runtime.path()).status();
        std::thread::sleep(Duration::from_millis(100));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
