#![allow(dead_code)]

use niri_ipc::socket::Socket;
use niri_ipc::{Action, Request, Response, WorkspaceReferenceArg};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputSnapshot {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_focused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSnapshot {
    pub id: u64,
    pub idx: u8,
    pub name: Option<String>,
    pub output: Option<String>,
    pub is_active: bool,
    pub is_focused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub id: u64,
    pub workspace_id: Option<u64>,
    pub is_focused: bool,
    pub window_size: (i32, i32),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NiriSnapshot {
    pub outputs: Vec<OutputSnapshot>,
    pub workspaces: Vec<WorkspaceSnapshot>,
    pub windows: Vec<WindowSnapshot>,
}

pub fn select_primary_output<'a>(
    outputs: &'a [OutputSnapshot],
    preference: &[String],
) -> Option<&'a str> {
    for preferred in preference {
        if let Some(found) = outputs.iter().find(|o| &o.name == preferred) {
            return Some(found.name.as_str());
        }
    }
    outputs.first().map(|o| o.name.as_str())
}

pub fn select_focused_output(outputs: &[OutputSnapshot]) -> Option<&str> {
    outputs
        .iter()
        .find(|o| o.is_focused)
        .or_else(|| outputs.first())
        .map(|o| o.name.as_str())
}

pub fn is_output_fullscreen_occluded(snapshot: &NiriSnapshot, output_name: &str) -> bool {
    let Some(output) = snapshot.outputs.iter().find(|o| o.name == output_name) else {
        return false;
    };
    if output.width == 0 || output.height == 0 {
        return false;
    }

    let active_ws_ids: Vec<u64> = snapshot
        .workspaces
        .iter()
        .filter(|ws| ws.is_active && ws.output.as_deref() == Some(output_name))
        .map(|ws| ws.id)
        .collect();

    if active_ws_ids.is_empty() {
        return false;
    }

    let out_w = output.width as i32;
    let out_h = output.height as i32;
    snapshot.windows.iter().any(|win| {
        win.workspace_id
            .is_some_and(|wid| active_ws_ids.contains(&wid))
            && win.window_size.0 >= out_w
            && win.window_size.1 >= out_h
    })
}

pub fn query_niri_snapshot() -> Result<NiriSnapshot, String> {
    let mut socket = Socket::connect().map_err(|e| format!("niri IPC connect failed: {e}"))?;

    let focused_name = match send_ok(&mut socket, Request::FocusedOutput)? {
        Response::FocusedOutput(opt) => opt.map(|o| o.name),
        other => return Err(format!("unexpected FocusedOutput reply: {other:?}")),
    };

    let outputs = match send_ok(&mut socket, Request::Outputs)? {
        Response::Outputs(map) => {
            let mut list: Vec<OutputSnapshot> = map
                .into_values()
                .map(|o| {
                    let (width, height) = o
                        .logical
                        .map(|l| (l.width, l.height))
                        .unwrap_or((0, 0));
                    let is_focused = focused_name.as_deref() == Some(o.name.as_str());
                    OutputSnapshot {
                        name: o.name,
                        width,
                        height,
                        is_focused,
                    }
                })
                .collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            list
        }
        other => return Err(format!("unexpected Outputs reply: {other:?}")),
    };

    let workspaces = match send_ok(&mut socket, Request::Workspaces)? {
        Response::Workspaces(list) => list
            .into_iter()
            .map(|w| WorkspaceSnapshot {
                id: w.id,
                idx: w.idx,
                name: w.name,
                output: w.output,
                is_active: w.is_active,
                is_focused: w.is_focused,
            })
            .collect(),
        other => return Err(format!("unexpected Workspaces reply: {other:?}")),
    };

    let windows = match send_ok(&mut socket, Request::Windows)? {
        Response::Windows(list) => list
            .into_iter()
            .map(|w| WindowSnapshot {
                id: w.id,
                workspace_id: w.workspace_id,
                is_focused: w.is_focused,
                window_size: w.layout.window_size,
            })
            .collect(),
        other => return Err(format!("unexpected Windows reply: {other:?}")),
    };

    Ok(NiriSnapshot {
        outputs,
        workspaces,
        windows,
    })
}

pub fn focus_workspace(idx: u8) -> Result<(), String> {
    let mut socket = Socket::connect().map_err(|e| format!("niri IPC connect failed: {e}"))?;
    let reply = send_ok(
        &mut socket,
        Request::Action(Action::FocusWorkspace {
            reference: WorkspaceReferenceArg::Index(idx),
        }),
    )?;
    match reply {
        Response::Handled => Ok(()),
        other => Err(format!("unexpected FocusWorkspace reply: {other:?}")),
    }
}

pub fn spawn_command(command: Vec<String>) -> Result<(), String> {
    let mut socket = Socket::connect().map_err(|e| format!("niri IPC connect failed: {e}"))?;
    let reply = send_ok(&mut socket, Request::Action(Action::Spawn { command }))?;
    match reply {
        Response::Handled => Ok(()),
        other => Err(format!("unexpected Spawn reply: {other:?}")),
    }
}

pub fn reload_niri_config() -> Result<(), String> {
    let mut socket = Socket::connect().map_err(|e| format!("niri IPC connect failed: {e}"))?;
    let reply = send_ok(&mut socket, Request::Action(Action::LoadConfigFile { path: None }))?;
    match reply {
        Response::Handled => Ok(()),
        other => Err(format!("unexpected LoadConfigFile reply: {other:?}")),
    }
}

pub fn quit_niri() -> Result<(), String> {
    let mut socket = Socket::connect().map_err(|e| format!("niri IPC connect failed: {e}"))?;
    let reply = send_ok(
        &mut socket,
        Request::Action(Action::Quit {
            skip_confirmation: true,
        }),
    )?;
    match reply {
        Response::Handled => Ok(()),
        other => Err(format!("unexpected Quit reply: {other:?}")),
    }
}

fn send_ok(socket: &mut Socket, req: Request) -> Result<Response, String> {
    match socket
        .send(req)
        .map_err(|e| format!("niri IPC I/O error: {e}"))?
    {
        Ok(resp) => Ok(resp),
        Err(msg) => Err(format!("niri IPC error: {msg}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_primary_and_focused_outputs_from_preference() {
        let dual = vec![
            OutputSnapshot {
                name: "eDP-1".to_string(),
                width: 1920,
                height: 1080,
                is_focused: true,
            },
            OutputSnapshot {
                name: "HDMI-A-1".to_string(),
                width: 2560,
                height: 1440,
                is_focused: false,
            },
        ];
        let pref = vec!["HDMI-A-1".to_string(), "eDP-1".to_string()];
        assert_eq!(select_primary_output(&dual, &pref), Some("HDMI-A-1"));
        assert_eq!(select_focused_output(&dual), Some("eDP-1"));

        let laptop_only = vec![OutputSnapshot {
            name: "eDP-1".to_string(),
            width: 1920,
            height: 1080,
            is_focused: true,
        }];
        assert_eq!(select_primary_output(&laptop_only, &pref), Some("eDP-1"));

        let unknown_only = vec![OutputSnapshot {
            name: "DP-3".to_string(),
            width: 1920,
            height: 1200,
            is_focused: false,
        }];
        assert_eq!(select_primary_output(&unknown_only, &pref), Some("DP-3"));
        assert_eq!(select_focused_output(&unknown_only), Some("DP-3"));
    }

    #[test]
    fn detects_fullscreen_occlusion_on_active_workspace_only() {
        let snapshot = NiriSnapshot {
            outputs: vec![
                OutputSnapshot {
                    name: "HDMI-A-1".to_string(),
                    width: 1920,
                    height: 1080,
                    is_focused: true,
                },
                OutputSnapshot {
                    name: "eDP-1".to_string(),
                    width: 1920,
                    height: 1080,
                    is_focused: false,
                },
            ],
            workspaces: vec![
                WorkspaceSnapshot {
                    id: 10,
                    idx: 1,
                    name: None,
                    output: Some("HDMI-A-1".to_string()),
                    is_active: true,
                    is_focused: true,
                },
                WorkspaceSnapshot {
                    id: 11,
                    idx: 2,
                    name: None,
                    output: Some("HDMI-A-1".to_string()),
                    is_active: false,
                    is_focused: false,
                },
                WorkspaceSnapshot {
                    id: 20,
                    idx: 1,
                    name: None,
                    output: Some("eDP-1".to_string()),
                    is_active: true,
                    is_focused: false,
                },
            ],
            windows: vec![
                WindowSnapshot {
                    id: 1,
                    workspace_id: Some(11),
                    is_focused: false,
                    window_size: (1920, 1080),
                },
                WindowSnapshot {
                    id: 2,
                    workspace_id: Some(20),
                    is_focused: false,
                    window_size: (1920, 1080),
                },
                WindowSnapshot {
                    id: 3,
                    workspace_id: Some(10),
                    is_focused: true,
                    window_size: (1280, 720),
                },
            ],
        };

        assert!(!is_output_fullscreen_occluded(&snapshot, "HDMI-A-1"));
        assert!(is_output_fullscreen_occluded(&snapshot, "eDP-1"));
    }
}
