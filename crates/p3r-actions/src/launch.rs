//! Starting an application: detached in its own session, errors that matter shown to the user.
use crate::desktop::App;
use crate::exec::{expand_exec, ExecError};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a launch waits to see whether the program dies at once.
const WATCH: Duration = Duration::from_millis(300);
/// Environment of the daemon itself that must not reach the programs it starts.
const PRIVATE_ENV: [&str; 3] = ["P3R_APPS_DIR", "P3R_RECENTS", "P3R_PACK"];

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error(transparent)]
    Exec(#[from] ExecError),
    #[error("cannot start {program}: {source}")]
    Spawn { program: String, source: std::io::Error },
    #[error("exited at once with {}: {stderr}", code.map_or("a signal".to_string(), |c| format!("status {c}")))]
    Exited { code: Option<i32>, stderr: String },
    #[error("this application needs a terminal and $TERMINAL is not set")]
    NoTerminal,
    #[error("its working directory {0} does not exist")]
    BadPath(PathBuf),
    #[error("cannot write the launch log {path}: {source}")]
    Log { path: PathBuf, source: std::io::Error },
}

/// The last bytes of the log as one short line: cut on a character boundary, control characters and line breaks
/// turned into single spaces, at most `MAX` characters from the end.
fn tail_line(mut f: std::fs::File) -> String {
    const MAX: usize = 160;
    let len = f.seek(SeekFrom::End(0)).unwrap_or(0);
    // 599, not 600: with the cut at an odd place the lossy decoding below is what is exercised, not luck.
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(599)));
    let mut bytes = Vec::new();
    let _ = f.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes);
    // A cut inside a character shows as U+FFFD at the very start: drop it.
    let text = text.trim_start_matches('\u{fffd}');
    let one: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let words: Vec<&str> = one.split_whitespace().collect();
    let joined = words.join(" ");
    let n = joined.chars().count();
    if n > MAX {
        format!("…{}", joined.chars().skip(n - MAX).collect::<String>())
    } else {
        joined
    }
}

/// `$XDG_STATE_HOME/p3r-desktop/launch` (or `~/.local/state/...`).
pub fn default_log_dir() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state"))).unwrap_or_default();
    base.join("p3r-desktop/launch")
}

pub fn launch(app: &App) -> Result<(), LaunchError> {
    launch_in(app, &default_log_dir())
}

fn safe_name(id: &str) -> String {
    id.chars().map(|c| if c == '/' || c == '\0' { '_' } else { c }).collect()
}

/// Runs `app`; its stderr goes to `<log_dir>/<id>.log`, truncated at each launch (visible, deletable, never held in
/// memory). The daemon's own Vulkan driver restriction is removed from the child's environment when the daemon set
/// it (`P3R_DRIVER_RESTRICTED` names what it set); driver files the user chose are kept.
pub fn launch_in(app: &App, log_dir: &Path) -> Result<(), LaunchError> {
    let mut argv = expand_exec(&app.exec, app)?;
    if app.terminal {
        let term = std::env::var("TERMINAL").ok().filter(|t| !t.is_empty()).ok_or(LaunchError::NoTerminal)?;
        let mut v = vec![term, "-e".to_string()];
        v.extend(argv);
        argv = v;
    }
    if let Some(p) = &app.path {
        if !p.is_dir() {
            return Err(LaunchError::BadPath(p.clone()));
        }
    }
    let program = argv[0].clone();
    std::fs::create_dir_all(log_dir).map_err(|e| LaunchError::Log { path: log_dir.to_path_buf(), source: e })?;
    let log_path = log_dir.join(format!("{}.log", safe_name(&app.id)));
    let err_file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&log_path).map_err(|e| LaunchError::Log { path: log_path.clone(), source: e })?;
    let err_for_child = err_file.try_clone().map_err(|e| LaunchError::Log { path: log_path.clone(), source: e })?;
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::from(err_for_child));
    if let Some(p) = &app.path {
        cmd.current_dir(p);
    }
    for k in PRIVATE_ENV {
        cmd.env_remove(k);
    }
    if let (Ok(marker), Ok(vk)) = (std::env::var("P3R_DRIVER_RESTRICTED"), std::env::var("VK_DRIVER_FILES")) {
        if marker == vk {
            cmd.env_remove("VK_DRIVER_FILES").env_remove("P3R_DRIVER_RESTRICTED");
        }
    }
    // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
    unsafe {
        cmd.pre_exec(|| rustix::process::setsid().map(|_| ()).map_err(std::io::Error::from));
    }
    let mut child = cmd.spawn().map_err(|e| LaunchError::Spawn { program, source: e })?;
    let end = Instant::now() + WATCH;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => return Err(LaunchError::Exited { code: status.code(), stderr: tail_line(err_file) }),
            Ok(Some(_)) => return Ok(()),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) | Err(_) => break,
        }
    }
    // Still running: let a thread reap it so it never lingers as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
