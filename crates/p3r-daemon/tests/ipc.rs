use p3r_daemon::ipc::{send, Command, IpcError, Listener};
use std::time::{Duration, Instant};

fn wait_command(l: &Listener) -> Option<Command> {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if let Some(c) = l.accept_command().unwrap() {
            return Some(c);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

#[test]
fn toggle_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("d.sock");
    let l = Listener::bind(&path).unwrap();
    send(&path, Command::Toggle).unwrap();
    assert_eq!(wait_command(&l), Some(Command::Toggle));
}

#[test]
fn stale_socket_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("d.sock");
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap()); // file stays, nobody listens
    assert!(path.exists());
    let l = Listener::bind(&path).unwrap();
    send(&path, Command::Show).unwrap();
    assert_eq!(wait_command(&l), Some(Command::Show));
}

#[test]
fn second_bind_while_live_fails_with_already_running() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("d.sock");
    let _l = Listener::bind(&path).unwrap();
    assert!(matches!(Listener::bind(&path), Err(IpcError::AlreadyRunning)));
}

#[test]
fn unknown_command_text_is_rejected_without_panic() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("d.sock");
    let l = Listener::bind(&path).unwrap();
    let mut s = std::os::unix::net::UnixStream::connect(&path).unwrap();
    s.write_all(b"explode\n").unwrap();
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        match l.accept_command() {
            Err(IpcError::BadCommand(t)) => {
                assert_eq!(t, "explode");
                break;
            }
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            other => panic!("{other:?}"),
        }
    }
    // The listener keeps working afterwards.
    send(&path, Command::Hide).unwrap();
    assert_eq!(wait_command(&l), Some(Command::Hide));
}

#[test]
fn send_without_daemon_reports_no_daemon() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(send(&dir.path().join("none.sock"), Command::Quit), Err(IpcError::NoDaemon)));
}

#[test]
fn socket_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("d.sock");
    let _l = Listener::bind(&path).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}
