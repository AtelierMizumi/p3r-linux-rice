use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

/// The only test in this file: it changes PATH for the whole process.
#[test]
fn network_settings_need_nothing_of_plasma() {
    let dir = std::env::temp_dir().join(format!("p3r-net-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let seen = dir.join("seen");
    for name in ["p3r-niri-session", "kcmshell6"] {
        let file = dir.join(name);
        std::fs::write(&file, format!("#!/bin/sh\necho \"{name} $*\" > {0}.part\nmv {0}.part {0}\n", seen.display())).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    unsafe { std::env::set_var("PATH", path) };

    p3r_actions::camp::open_network_settings().unwrap();
    let start = Instant::now();
    while !seen.exists() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let line = std::fs::read_to_string(&seen).unwrap_or_default();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(line.trim(), "p3r-niri-session --terminal nmtui");
}
