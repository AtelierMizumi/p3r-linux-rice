//! `Exec` key expansion per the Desktop Entry Specification: quoting, field codes, no shell.
use crate::desktop::App;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExecError {
    #[error("unbalanced quote in Exec")]
    UnbalancedQuote,
    #[error("unknown field code %{0} in Exec")]
    BadFieldCode(char),
    #[error("Exec has no command")]
    Empty,
}

/// Splits `exec` into arguments (double quotes group; inside them `\"`, `` \` ``, `\$` and `\\` are escapes) and
/// expands field codes. File and URL codes (`%f %F %u %U`) and the deprecated ones expand to nothing because the
/// launcher passes no files; an argument that is only such a code disappears. `%i` becomes `--icon NAME`, `%c`
/// the name, `%k` the desktop file path, `%%` a percent sign.
pub fn expand_exec(exec: &str, app: &App) -> Result<Vec<String>, ExecError> {
    // Pass 1: split, remembering which arguments were quoted (their field codes stay inside one argument).
    let mut args: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                has = true;
                loop {
                    match chars.next() {
                        None => return Err(ExecError::UnbalancedQuote),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(e @ ('"' | '`' | '$' | '\\')) => cur.push(e),
                            Some(o) => {
                                cur.push('\\');
                                cur.push(o);
                            }
                            None => return Err(ExecError::UnbalancedQuote),
                        },
                        Some(o) => cur.push(o),
                    }
                }
            }
            c if c.is_whitespace() => {
                if has {
                    args.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            o => {
                has = true;
                cur.push(o);
            }
        }
    }
    if has {
        args.push(cur);
    }
    // Pass 2: field codes.
    let mut out: Vec<String> = Vec::new();
    for a in args {
        if a == "%i" {
            if let Some(i) = &app.icon {
                out.push("--icon".into());
                out.push(i.clone());
            }
            continue;
        }
        let mut s = String::new();
        let mut it = a.chars();
        let mut only_dropped = a.contains('%');
        while let Some(c) = it.next() {
            if c != '%' {
                only_dropped = false;
                s.push(c);
                continue;
            }
            match it.next() {
                Some('%') => {
                    only_dropped = false;
                    s.push('%');
                }
                Some('c') => {
                    only_dropped = false;
                    s.push_str(&app.name);
                }
                Some('k') => {
                    only_dropped = false;
                    s.push_str(&app.desktop_file.to_string_lossy());
                }
                Some('i') => {
                    only_dropped = false;
                    if let Some(i) = &app.icon {
                        s.push_str("--icon ");
                        s.push_str(i);
                    }
                }
                Some('f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm') => {}
                Some(o) => return Err(ExecError::BadFieldCode(o)),
                None => return Err(ExecError::BadFieldCode('%')),
            }
        }
        if only_dropped && s.is_empty() {
            continue;
        }
        out.push(s);
    }
    if out.is_empty() {
        return Err(ExecError::Empty);
    }
    Ok(out)
}
