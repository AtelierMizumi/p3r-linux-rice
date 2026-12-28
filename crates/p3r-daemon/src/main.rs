use p3r_daemon::app::{run, Config};
use p3r_daemon::ipc::{send, socket_path, Command, DeepLinkTarget, IpcError};
use std::path::PathBuf;

fn usage() -> ! {
    eprintln!("usage: p3r-daemon run [--pack DIR] [--stats-file PATH] [--keymap PATH] | show [TARGET] | hide | toggle [TARGET] | quit | capture PNG | gpu | bright +N%|-N% | fallback [--reason MSG] [--no-tty]");
    eprintln!("       targets: root, skill, item, equip, persona, status, quest, commu, calendar, system, config, audio, display, network, power, input, shortcuts");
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
            let mut cfg = Config {
                pack: default_pack(),
                stats_file: None,
                apps_dirs: std::env::var_os("P3R_APPS_DIR").map(|v| std::env::split_paths(&v).collect()),
                recents_file: std::env::var_os("P3R_RECENTS").map(Into::into),
                keymap: None,
            };
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match (a.as_str(), it.next()) {
                    ("--pack", Some(v)) => cfg.pack = v.into(),
                    ("--stats-file", Some(v)) => cfg.stats_file = Some(v.into()),
                    ("--keymap", Some(v)) => cfg.keymap = Some(v.into()),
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
        Some(w @ ("show" | "toggle")) if args.len() <= 2 => {
            let c = match (w, args.get(1)) {
                ("show", None) => Command::Show,
                (_, None) => Command::Toggle,
                ("show", Some(t)) => match DeepLinkTarget::parse(t) {
                    Some(target) => Command::ShowTarget(target),
                    None => usage(),
                },
                (_, Some(t)) => match DeepLinkTarget::parse(t) {
                    Some(target) => Command::ToggleTarget(target),
                    None => usage(),
                },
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
        Some(w @ ("hide" | "quit")) if args.len() == 1 => {
            let c = if w == "hide" { Command::Hide } else { Command::Quit };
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
        // Prints the overall brightness as soon as it is known; a monitor takes it a moment later.
        Some("bright") if args.len() == 2 => {
            let Some(step) = args[1].strip_suffix('%').filter(|s| s.starts_with(['+', '-'])).and_then(|s| s.parse::<i16>().ok()) else { usage() };
            let runner = p3r_actions::runner::OsRunner;
            let screens = p3r_actions::displays::Displays::from_env(&runner);
            let wanted = screens.want_overall(|now| (i16::from(now) + step.clamp(-100, 100)).clamp(1, 100) as u8);
            match wanted {
                Ok(Some(pct)) => {
                    println!("{pct}");
                    match screens.send_lights() {
                        Ok(()) => 0,
                        Err(e) => {
                            eprintln!("p3r-daemon: {e}");
                            0
                        }
                    }
                }
                Ok(None) => {
                    eprintln!("p3r-daemon: no screen here can be dimmed");
                    1
                }
                Err(e) => {
                    eprintln!("p3r-daemon: {e}");
                    1
                }
            }
        }
        Some("capture") if args.len() == 2 => match p3r_daemon::capture::capture_png(std::path::Path::new(&args[1])) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("p3r-daemon: {e}");
                1
            }
        },
        Some("fallback") => {
            let mut reason = String::new();
            let mut no_tty = false;
            let mut it = args[1..].iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--reason" => match it.next() {
                        Some(v) => reason = v.clone(),
                        None => usage(),
                    },
                    "--no-tty" => no_tty = true,
                    _ => usage(),
                }
            }
            p3r_daemon::fallback::run_fallback(&reason, no_tty)
        }
        _ => usage(),
    };
    std::process::exit(code);
}
