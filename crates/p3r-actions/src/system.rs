//! System power and session actions executed without privilege escalation.
use crate::runner::{ActionError, CmdRunner};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Lock,
    Sleep,
    Restart,
    LogOut,
    ShutDown,
}

/// Executes a system power or session action through `runner`. Never invokes `sudo`.
pub fn run_power_action(action: PowerAction, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    let (program, args): (&str, &[&str]) = match action {
        PowerAction::Lock => ("loginctl", &["lock-session"]),
        PowerAction::Sleep => ("systemctl", &["suspend"]),
        PowerAction::Restart => ("systemctl", &["reboot"]),
        PowerAction::ShutDown => ("systemctl", &["poweroff"]),
        PowerAction::LogOut => ("niri", &["msg", "action", "quit", "--skip-confirmation"]),
    };
    runner.run(program, args)?;
    Ok(())
}
