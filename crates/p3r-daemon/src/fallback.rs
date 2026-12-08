//! Minimal recovery text menu (`spec §10`) when pack is missing/corrupt or daemon crash-loops.
use p3r_actions::runner::strip_daemon_env;
use std::io::{self, BufRead, Write};
use std::process::Command;

pub const EXIT_RETRY: i32 = 10;
pub const EXIT_QUIT_SESSION: i32 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackChoice {
    Retry,
    Terminal,
    QuitSession,
}

pub fn parse_choice(s: &str) -> Option<FallbackChoice> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "r" | "retry" => Some(FallbackChoice::Retry),
        "2" | "t" | "term" | "terminal" => Some(FallbackChoice::Terminal),
        "3" | "q" | "quit" | "exit" => Some(FallbackChoice::QuitSession),
        _ => None,
    }
}

pub fn format_menu(reason: &str) -> String {
    let clean = reason.trim();
    let msg = if clean.is_empty() {
        "p3r-daemon could not start"
    } else {
        clean
    };
    format!(
        "\
============================================================
  P3R Desktop Recovery Menu
============================================================
Reason: {msg}

  [1] Retry P3R Menu
  [2] Open Terminal
  [3] Exit Wayland Session
============================================================
"
    )
}

pub fn find_terminal_program() -> Option<String> {
    if let Ok(t) = std::env::var("TERMINAL") {
        let trimmed = t.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    for cand in ["kitty", "foot", "alacritty", "wezterm", "xterm"] {
        if Command::new("which")
            .arg(cand)
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return Some(cand.to_string());
        }
    }
    None
}

fn spawn_terminal() -> Result<(), String> {
    let Some(term) = find_terminal_program() else {
        return Err("no terminal found ($TERMINAL, kitty, foot, alacritty, wezterm, xterm)".into());
    };
    let mut parts = term.split_whitespace();
    let prog = parts.next().ok_or_else(|| "empty $TERMINAL".to_string())?;
    let mut cmd = Command::new(prog);
    cmd.args(parts);
    strip_daemon_env(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("{prog}: {e}"))?;
    let _ = child.wait();
    Ok(())
}

pub fn run_fallback_with<R: BufRead>(reason: &str, reader: &mut R) -> i32 {
    let menu = format_menu(reason);
    print!("{menu}");
    let _ = io::stdout().flush();
    loop {
        print!("Select [1/2/3]: ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => return 0,
            Ok(_) => match parse_choice(&line) {
                Some(FallbackChoice::Retry) => return EXIT_RETRY,
                Some(FallbackChoice::Terminal) => {
                    if let Err(e) = spawn_terminal() {
                        eprintln!("p3r-daemon fallback: {e}");
                    }
                }
                Some(FallbackChoice::QuitSession) => return EXIT_QUIT_SESSION,
                None => println!("Invalid choice. Enter 1, 2, or 3."),
            },
            Err(_) => return 0,
        }
    }
}

pub fn run_fallback(reason: &str, no_tty: bool) -> i32 {
    if no_tty {
        print!("{}", format_menu(reason));
        let _ = io::stdout().flush();
        return 0;
    }
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    run_fallback_with(reason, &mut reader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_choices_formats_reason_and_handles_no_tty() {
        assert_eq!(parse_choice("1"), Some(FallbackChoice::Retry));
        assert_eq!(parse_choice(" r "), Some(FallbackChoice::Retry));
        assert_eq!(parse_choice("retry"), Some(FallbackChoice::Retry));
        assert_eq!(parse_choice("2"), Some(FallbackChoice::Terminal));
        assert_eq!(parse_choice("TERM"), Some(FallbackChoice::Terminal));
        assert_eq!(parse_choice("3"), Some(FallbackChoice::QuitSession));
        assert_eq!(parse_choice("quit"), Some(FallbackChoice::QuitSession));
        assert_eq!(parse_choice("nope"), None);

        let menu = format_menu("missing pack-dev");
        assert!(menu.contains("missing pack-dev"));
        assert!(menu.contains("[1]"));
        assert!(menu.contains("[2]"));
        assert!(menu.contains("[3]"));

        assert_eq!(run_fallback("missing pack-dev", true), 0);
    }

    #[test]
    fn reader_returns_distinct_exit_codes_for_retry_quit_and_eof() {
        let mut retry_in = std::io::Cursor::new(b"1\n");
        assert_eq!(run_fallback_with("err", &mut retry_in), EXIT_RETRY);

        let mut quit_in = std::io::Cursor::new(b"3\n");
        assert_eq!(run_fallback_with("err", &mut quit_in), EXIT_QUIT_SESSION);

        let mut eof_in = std::io::Cursor::new(b"");
        assert_eq!(run_fallback_with("err", &mut eof_in), 0);
    }
}
