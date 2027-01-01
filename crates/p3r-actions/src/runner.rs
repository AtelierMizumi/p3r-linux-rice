//! Process execution abstraction and environment sanitization for OS actions.
use std::process::{Command, Stdio};

/// Daemon-private environment variables that must not leak into spawned commands or launched apps.
const PRIVATE_ENV: [&str; 3] = ["P3R_APPS_DIR", "P3R_RECENTS", "P3R_PACK"];

/// Maximum number of characters preserved from command stderr for UI error banners.
const MAX_STDERR_CHARS: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmdOutput {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("cannot start {program}: {message}")]
    Spawn { program: String, message: String },
    #[error("{program} failed ({}){}", format_exit_code(*code), format_stderr_suffix(stderr))]
    Failed {
        program: String,
        code: Option<i32>,
        stderr: String,
    },
    #[error("{0}")]
    Parse(String),
    #[error("{0}")]
    Io(String),
    #[error("{0}")]
    Unavailable(String),
}

fn format_exit_code(code: Option<i32>) -> String {
    match code {
        Some(c) => format!("exit {c}"),
        None => "signal".to_string(),
    }
}

fn format_stderr_suffix(stderr: &str) -> String {
    if stderr.is_empty() {
        String::new()
    } else {
        format!(": {stderr}")
    }
}

/// Collapses control characters and whitespace into a single trimmed line, UTF-8 safely capped.
fn single_line_stderr(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let normalized: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let joined = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > MAX_STDERR_CHARS {
        let mut out: String = joined.chars().take(MAX_STDERR_CHARS).collect();
        out.push('…');
        out
    } else {
        joined
    }
}

/// Removes daemon-private environment variables and daemon-imposed Vulkan restrictions from `cmd`.
/// User-chosen `VK_DRIVER_FILES` values (where `P3R_DRIVER_RESTRICTED != VK_DRIVER_FILES`) are kept.
pub fn strip_daemon_env(cmd: &mut Command) {
    for key in PRIVATE_ENV {
        cmd.env_remove(key);
    }
    if let (Some(marker), Some(vk)) = (
        std::env::var_os("P3R_DRIVER_RESTRICTED"),
        std::env::var_os("VK_DRIVER_FILES"),
    ) {
        if marker == vk {
            cmd.env_remove("VK_DRIVER_FILES")
                .env_remove("P3R_DRIVER_RESTRICTED");
        }
    }
}

/// Runs an OS command directly without invoking a shell.
pub trait CmdRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError>;

    /// Like `run`, for a program that may never answer: it is ended after `secs`.
    fn run_within(&self, _secs: u32, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        self.run(program, args)
    }

    /// Like `run_within`, for a program that is told something secret: `input` goes to its standard input, where no
    /// other program can read it. What it printed is never part of the error, since it may repeat the secret.
    fn run_typing(&self, secs: u32, _input: &str, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        self.run_within(secs, program, args)
    }
}

/// Real OS process runner using `std::process::Command`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsRunner;

impl CmdRunner for OsRunner {
    fn run_typing(&self, secs: u32, input: &str, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        use std::io::Write;
        let failed = |message: String| ActionError::Spawn { program: program.to_string(), message };
        let mut cmd = Command::new("timeout");
        cmd.args(["-k", "1", &secs.to_string(), program]).args(args);
        cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        strip_daemon_env(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| failed(e.to_string()))?;
        // The pipe closes at the end of the statement: the program sees that nothing more comes.
        let written = child.stdin.take().map_or(Ok(()), |mut pipe| pipe.write_all(input.as_bytes()));
        let status = child.wait().map_err(|e| failed(e.to_string()))?;
        match status.code() {
            Some(0) => written.map(|()| CmdOutput { status: Some(0), stdout: String::new(), stderr: String::new() }).map_err(|e| failed(e.to_string())),
            Some(124 | 137) => Err(ActionError::Unavailable(format!("{program} gave no answer"))),
            code => Err(ActionError::Failed { program: program.to_string(), code, stderr: String::new() }),
        }
    }

    fn run_within(&self, secs: u32, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        let secs = secs.to_string();
        self.run("timeout", &[&["-k", "1", &secs, program], args].concat()).map_err(|e| match e {
            // `timeout` ends with 124 when it had to step in.
            ActionError::Failed { code: Some(124 | 137), .. } => ActionError::Unavailable(format!("{program} gave no answer")),
            ActionError::Failed { code, stderr, .. } => ActionError::Failed { program: program.to_string(), code, stderr },
            other => other,
        })
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        let mut cmd = Command::new(program);
        cmd.args(args).stdin(Stdio::null());
        strip_daemon_env(&mut cmd);

        let output = cmd.output().map_err(|e| ActionError::Spawn {
            program: program.to_string(),
            message: e.to_string(),
        })?;

        let code = output.status.code();
        if !output.status.success() {
            return Err(ActionError::Failed {
                program: program.to_string(),
                code,
                // bluetoothctl tells its failures on the normal output.
                stderr: single_line_stderr(if output.stderr.is_empty() { &output.stdout } else { &output.stderr }),
            });
        }

        Ok(CmdOutput {
            status: code,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}
