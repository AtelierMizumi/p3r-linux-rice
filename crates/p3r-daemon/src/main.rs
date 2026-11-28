use p3r_daemon::app::{run, Config};
use p3r_daemon::ipc::{send, socket_path, Command, IpcError};
use std::path::PathBuf;

fn usage() -> ! {
    eprintln!("usage: p3r-daemon run [--pack DIR] [--stats-file PATH] | show | hide | toggle | quit | capture PNG | gpu");
    std::process::exit(2)
}

fn default_pack() -> PathBuf {
    if let Some(p) = std::env::var_os("P3R_PACK") {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(".local/share/p3r-desktop/pack-dev")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("run") => {
            let mut cfg = Config { pack: default_pack(), stats_file: None, apps_dirs: std::env::var_os("P3R_APPS_DIR").map(|v| std::env::split_paths(&v).collect()), recents_file: std::env::var_os("P3R_RECENTS").map(Into::into) };
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match (a.as_str(), it.next()) {
                    ("--pack", Some(v)) => cfg.pack = v.into(),
                    ("--stats-file", Some(v)) => cfg.stats_file = Some(v.into()),
                    _ => usage(),
                }
            }
            match run(cfg) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("p3r-daemon: {e}");
                    1
                }
            }
        }
        Some(w @ ("show" | "hide" | "toggle" | "quit")) => {
            let c = match w {
                "show" => Command::Show,
                "hide" => Command::Hide,
                "toggle" => Command::Toggle,
                _ => Command::Quit,
            };
            match socket_path().and_then(|p| send(&p, c)) {
                Ok(()) => 0,
                Err(IpcError::NoDaemon) => {
                    eprintln!("p3r-daemon: no daemon is running (start it with `p3r-daemon run`)");
                    1
                }
                Err(e) => {
                    eprintln!("p3r-daemon: {e}");
                    1
                }
            }
        }
        Some("gpu") if args.len() == 1 => match p3r_daemon::gpucheck::report() {
            Ok(text) => {
                print!("{text}");
                0
            }
            Err(e) => {
                eprintln!("p3r-daemon: {e}");
                1
            }
        },
        Some("capture") if args.len() == 2 => match p3r_daemon::capture::capture_png(std::path::Path::new(&args[1])) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("p3r-daemon: {e}");
                1
            }
        },
        _ => usage(),
    };
    std::process::exit(code);
}
