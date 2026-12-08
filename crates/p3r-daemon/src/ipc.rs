//! One-line text commands over a unix socket. Only one daemon owns the socket.
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static STAGE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Named overlay screen/group targeted by `show <target>` or `toggle <target>` IPC commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeepLinkTarget {
    Root,
    Skill,
    Item,
    Equip,
    Persona,
    Status,
    Quest,
    Commu,
    Calendar,
    System,
    Config,
    Audio,
    Display,
    Network,
    Power,
    Input,
    Shortcuts,
}

impl DeepLinkTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            DeepLinkTarget::Root => "root",
            DeepLinkTarget::Skill => "skill",
            DeepLinkTarget::Item => "item",
            DeepLinkTarget::Equip => "equip",
            DeepLinkTarget::Persona => "persona",
            DeepLinkTarget::Status => "status",
            DeepLinkTarget::Quest => "quest",
            DeepLinkTarget::Commu => "commu",
            DeepLinkTarget::Calendar => "calendar",
            DeepLinkTarget::System => "system",
            DeepLinkTarget::Config => "config",
            DeepLinkTarget::Audio => "audio",
            DeepLinkTarget::Display => "display",
            DeepLinkTarget::Network => "network",
            DeepLinkTarget::Power => "power",
            DeepLinkTarget::Input => "input",
            DeepLinkTarget::Shortcuts => "shortcuts",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "root" => Some(DeepLinkTarget::Root),
            "skill" => Some(DeepLinkTarget::Skill),
            "item" => Some(DeepLinkTarget::Item),
            "equip" => Some(DeepLinkTarget::Equip),
            "persona" => Some(DeepLinkTarget::Persona),
            "status" | "stats" => Some(DeepLinkTarget::Status),
            "quest" => Some(DeepLinkTarget::Quest),
            "commu" | "social" | "social-link" => Some(DeepLinkTarget::Commu),
            "calendar" => Some(DeepLinkTarget::Calendar),
            "system" => Some(DeepLinkTarget::System),
            "config" => Some(DeepLinkTarget::Config),
            "audio" => Some(DeepLinkTarget::Audio),
            "display" => Some(DeepLinkTarget::Display),
            "network" => Some(DeepLinkTarget::Network),
            "power" => Some(DeepLinkTarget::Power),
            "input" => Some(DeepLinkTarget::Input),
            "shortcuts" => Some(DeepLinkTarget::Shortcuts),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Show,
    ShowTarget(DeepLinkTarget),
    Hide,
    Toggle,
    ToggleTarget(DeepLinkTarget),
    Quit,
}

impl Command {
    fn format_line(self) -> String {
        match self {
            Command::Show => "show\n".to_string(),
            Command::ShowTarget(t) => format!("show {}\n", t.as_str()),
            Command::Hide => "hide\n".to_string(),
            Command::Toggle => "toggle\n".to_string(),
            Command::ToggleTarget(t) => format!("toggle {}\n", t.as_str()),
            Command::Quit => "quit\n".to_string(),
        }
    }

    pub fn parse(s: &str) -> Option<Command> {
        let mut parts = s.split_whitespace();
        let verb = parts.next()?;
        let target = parts.next();
        if parts.next().is_some() {
            return None;
        }
        match (verb, target) {
            ("show", None) => Some(Command::Show),
            ("show", Some(t)) => DeepLinkTarget::parse(t).map(Command::ShowTarget),
            ("hide", None) => Some(Command::Hide),
            ("toggle", None) => Some(Command::Toggle),
            ("toggle", Some(t)) => DeepLinkTarget::parse(t).map(Command::ToggleTarget),
            ("quit", None) => Some(Command::Quit),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("another p3r-daemon is already running")]
    AlreadyRunning,
    #[error("no p3r-daemon is running")]
    NoDaemon,
    #[error("unknown command {0:?}")]
    BadCommand(String),
    #[error("XDG_RUNTIME_DIR is not set")]
    NoRuntimeDir,
    #[error("socket: {0}")]
    Io(#[from] std::io::Error),
}

pub fn socket_path() -> Result<PathBuf, IpcError> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or(IpcError::NoRuntimeDir)?;
    Ok(PathBuf::from(dir).join("p3r-daemon.sock"))
}

pub struct Listener {
    inner: UnixListener,
    path: PathBuf,
}

impl Listener {
    /// Binds `path` safely via a `0o700` staging directory (`0o600` before rename) so no permission window exists.
    /// A socket file with no listener behind it (a crashed daemon) is replaced.
    pub fn bind(path: &Path) -> Result<Listener, IpcError> {
        if path.exists() {
            match UnixStream::connect(path) {
                Ok(_) => return Err(IpcError::AlreadyRunning),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound) => {
                    let _ = std::fs::remove_file(path);
                }
                Err(e) => return Err(e.into()),
            }
        }
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let stage_dir = create_private_stage_dir(parent)?;
        let staged = stage_dir.join("s.sock");
        let res = (|| -> Result<UnixListener, IpcError> {
            let inner = UnixListener::bind(&staged)?;
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o600))?;
            std::fs::rename(&staged, path)?;
            inner.set_nonblocking(true)?;
            Ok(inner)
        })();
        let _ = std::fs::remove_dir_all(&stage_dir);
        Ok(Listener { inner: res?, path: path.to_path_buf() })
    }

    /// The next waiting command, `Ok(None)` when nobody is connecting.
    pub fn accept_command(&self) -> Result<Option<Command>, IpcError> {
        let (mut s, _) = match self.inner.accept() {
            Ok(x) => x,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        s.set_nonblocking(false)?;
        s.set_read_timeout(Some(Duration::from_millis(200)))?;
        let mut buf = [0u8; 64];
        let mut n = 0;
        while n < buf.len() {
            match s.read(&mut buf[n..]) {
                Ok(0) => break,
                Ok(k) => {
                    n += k;
                    if buf[..n].contains(&b'\n') {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let text = String::from_utf8_lossy(&buf[..n]);
        let word = text.lines().next().unwrap_or("").trim().to_string();
        Command::parse(&word).map(Some).ok_or(IpcError::BadCommand(word))
    }
}

impl AsRawFd for Listener {
    fn as_raw_fd(&self) -> RawFd {
        self.inner.as_raw_fd()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn create_private_stage_dir(parent: &Path) -> Result<PathBuf, std::io::Error> {
    let pid = std::process::id();
    for _ in 0..32 {
        let seq = STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".p3r-sock-stage.{pid}.{seq}"));
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700);
        match builder.create(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "exhausted private socket staging names",
    ))
}

pub fn send(path: &Path, c: Command) -> Result<(), IpcError> {
    let mut s = match UnixStream::connect(path) {
        Ok(s) => s,
        Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound) => return Err(IpcError::NoDaemon),
        Err(e) => return Err(e.into()),
    };
    s.write_all(c.format_line().as_bytes())?;
    Ok(())
}
