//! One-line text commands over a unix socket. Only one daemon owns the socket.
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Show,
    Hide,
    Toggle,
    Quit,
}

impl Command {
    fn word(self) -> &'static str {
        match self {
            Command::Show => "show",
            Command::Hide => "hide",
            Command::Toggle => "toggle",
            Command::Quit => "quit",
        }
    }

    pub fn parse(s: &str) -> Option<Command> {
        [Command::Show, Command::Hide, Command::Toggle, Command::Quit].into_iter().find(|c| c.word() == s)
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
    /// Binds `path`. A socket file with no listener behind it (a crashed daemon) is replaced.
    pub fn bind(path: &Path) -> Result<Listener, IpcError> {
        if path.exists() {
            match UnixStream::connect(path) {
                Ok(_) => return Err(IpcError::AlreadyRunning),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound) => std::fs::remove_file(path)?,
                Err(e) => return Err(e.into()),
            }
        }
        let inner = UnixListener::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        inner.set_nonblocking(true)?;
        Ok(Listener { inner, path: path.to_path_buf() })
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

pub fn send(path: &Path, c: Command) -> Result<(), IpcError> {
    let mut s = match UnixStream::connect(path) {
        Ok(s) => s,
        Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound) => return Err(IpcError::NoDaemon),
        Err(e) => return Err(e.into()),
    };
    s.write_all(format!("{}\n", c.word()).as_bytes())?;
    Ok(())
}
