use p3r_actions::desktop::App;
use p3r_actions::launch::{launch_in, LaunchError};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LOGS: std::sync::LazyLock<tempfile::TempDir> = std::sync::LazyLock::new(|| tempfile::tempdir().unwrap());

/// Launch with the log directory inside a temp dir (never the real state directory).
fn launch(a: &App) -> Result<(), LaunchError> {
    launch_in(a, LOGS.path())
}

/// These tests change process environment: one at a time.
static ENV: Mutex<()> = Mutex::new(());

fn stub(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p.display().to_string()
}

fn app(exec: &str) -> App {
    App { id: "t.desktop".into(), name: "T".into(), comment: None, icon: None, categories: vec![], exec: exec.into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() }
}

fn wait_for(p: &Path) -> String {
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        if let Ok(s) = std::fs::read_to_string(p) {
            if !s.is_empty() {
                return s;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{} never written", p.display());
}

#[test]
fn launch_runs_stub_and_strips_only_the_drivers_it_set() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("env.txt");
    let s = stub(d.path(), "app.sh", &format!("echo \"VK=${{VK_DRIVER_FILES:-unset}} MARK=${{P3R_DRIVER_RESTRICTED:-unset}}\" > {}", out.display()));

    // The daemon set the restriction itself: the child must not inherit it.
    std::env::set_var("VK_DRIVER_FILES", "/intel.json");
    std::env::set_var("P3R_DRIVER_RESTRICTED", "/intel.json");
    launch(&app(&s)).unwrap();
    assert_eq!(wait_for(&out).trim(), "VK=unset MARK=unset");

    // The user chose the driver files: the child keeps them.
    std::fs::remove_file(&out).unwrap();
    std::env::set_var("VK_DRIVER_FILES", "/mine.json");
    std::env::remove_var("P3R_DRIVER_RESTRICTED");
    launch(&app(&s)).unwrap();
    assert_eq!(wait_for(&out).trim(), "VK=/mine.json MARK=unset");
    std::env::remove_var("VK_DRIVER_FILES");
}

#[test]
fn launch_missing_binary_is_an_error() {
    let _g = ENV.lock().unwrap();
    let e = launch(&app("/definitely/not/here --x")).unwrap_err();
    assert!(matches!(e, LaunchError::Spawn { .. }), "{e}");
    assert!(e.to_string().contains("/definitely/not/here"), "{e}");
}

#[test]
fn launch_fast_failure_reports_stderr() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    let s = stub(d.path(), "bad.sh", "echo boom >&2; exit 3");
    match launch(&app(&s)).unwrap_err() {
        LaunchError::Exited { code, stderr } => {
            assert_eq!(code, Some(3));
            assert!(stderr.contains("boom"), "{stderr}");
        }
        other => panic!("{other}"),
    }
}

#[test]
fn launch_long_running_app_returns_at_once_and_is_detached() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    let pidfile = d.path().join("pid");
    let s = stub(d.path(), "slow.sh", &format!("echo $$ > {}; sleep 2", pidfile.display()));
    let t = Instant::now();
    launch(&app(&s)).unwrap();
    assert!(t.elapsed() < Duration::from_millis(900), "launch must not wait for the app");
    let pid: i32 = wait_for(&pidfile).trim().parse().unwrap();
    // Own session: its session id is its own pid, not ours.
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let after = &stat[stat.rfind(')').unwrap() + 2..];
    let fields: Vec<&str> = after.split(' ').collect();
    assert_eq!(fields[3].parse::<i32>().unwrap(), pid, "setsid: session id equals pid");
}

#[test]
fn terminal_app_without_terminal_is_an_error() {
    let _g = ENV.lock().unwrap();
    std::env::remove_var("TERMINAL");
    let mut a = app("/bin/true");
    a.terminal = true;
    assert!(matches!(launch(&a), Err(LaunchError::NoTerminal)));
}

#[test]
fn path_is_the_working_directory_and_a_missing_one_is_an_error() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("cwd.txt");
    let s = stub(d.path(), "pwd.sh", &format!("pwd > {}", out.display()));
    let work = tempfile::tempdir().unwrap();
    let mut a = app(&s);
    a.path = Some(work.path().to_path_buf());
    launch(&a).unwrap();
    assert_eq!(std::fs::canonicalize(wait_for(&out).trim()).unwrap(), std::fs::canonicalize(work.path()).unwrap());
    a.path = Some("/definitely/not/a/dir".into());
    let e = launch(&a).unwrap_err();
    assert!(matches!(e, LaunchError::BadPath(_)), "{e}");
    assert!(e.to_string().contains("/definitely/not/a/dir"), "{e}");
}

#[test]
fn a_cut_in_the_middle_of_a_multibyte_character_still_reports_stderr() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    // 300 x 'ế' = 900 bytes: the 400-byte tail starts inside a character.
    let s = stub(d.path(), "vi.sh", "i=0; while [ $i -lt 300 ]; do printf 'ế' >&2; i=$((i+1)); done; exit 3");
    match launch(&app(&s)).unwrap_err() {
        LaunchError::Exited { stderr, .. } => assert!(stderr.contains('ế'), "tail was {stderr:?}"),
        other => panic!("{other}"),
    }
}

#[test]
fn the_error_text_is_one_short_line() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    let s = stub(d.path(), "multi.sh", "printf 'first line\n\tsecond\r\nthird' >&2; exit 4");
    let msg = launch(&app(&s)).unwrap_err().to_string();
    assert!(!msg.contains('\n') && !msg.contains('\t') && !msg.contains('\r'), "{msg:?}");
    assert!(msg.contains("first line second third"), "{msg:?}");
}

#[test]
fn stderr_goes_to_a_named_log_file_that_is_truncated_each_launch() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let s = stub(d.path(), "log.sh", "echo \"run $1\" >&2; sleep 0.5");
    let mut a = app(&format!("{s} one"));
    a.id = "my app.desktop".into();
    launch_in(&a, logs.path()).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let p = logs.path().join("my app.desktop.log");
    assert!(std::fs::read_to_string(&p).unwrap().contains("run one"));
    a.exec = format!("{s} two");
    launch_in(&a, logs.path()).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("run two") && !text.contains("run one"), "{text:?}");
}

#[test]
fn the_daemons_own_settings_do_not_leak_into_the_child() {
    let _g = ENV.lock().unwrap();
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("env.txt");
    let s = stub(d.path(), "env.sh", &format!("echo \"${{P3R_APPS_DIR:-unset}} ${{P3R_RECENTS:-unset}} ${{P3R_PACK:-unset}}\" > {}", out.display()));
    std::env::set_var("P3R_APPS_DIR", "/a");
    std::env::set_var("P3R_RECENTS", "/r");
    std::env::set_var("P3R_PACK", "/p");
    launch(&app(&s)).unwrap();
    assert_eq!(wait_for(&out).trim(), "unset unset unset");
    for k in ["P3R_APPS_DIR", "P3R_RECENTS", "P3R_PACK"] {
        std::env::remove_var(k);
    }
}
