#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::OwnedVariant;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MprisState {
    pub player_name: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MprisCommand {
    PlayPause,
    Next,
    Previous,
}

pub fn format_track_line(state: &MprisState) -> String {
    let icon = if state.playing { "PLAY" } else { "PAUSE" };
    if state.title.is_empty() && state.artist.is_empty() {
        return format!("[{icon}] {}", short_player_name(&state.player_name));
    }
    if state.artist.is_empty() {
        return format!("[{icon}] {}", state.title);
    }
    format!("[{icon}] {} - {}", state.title, state.artist)
}

fn short_player_name(bus_name: &str) -> &str {
    bus_name
        .strip_prefix("org.mpris.MediaPlayer2.")
        .unwrap_or(bus_name)
}

pub fn query_active_mpris() -> Option<MprisState> {
    pollster::block_on(query_active_mpris_async())
}

async fn query_active_mpris_async() -> Option<MprisState> {
    let conn = zbus::Connection::session().await.ok()?;
    let dbus_msg = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .await
        .ok()?;
    let names: Vec<String> = dbus_msg.body().deserialize().ok()?;

    let mut fallback: Option<MprisState> = None;
    for bus in names
        .into_iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
    {
        let Ok(props_msg) = conn
            .call_method(
                Some(bus.as_str()),
                "/org/mpris/MediaPlayer2",
                Some("org.freedesktop.DBus.Properties"),
                "GetAll",
                &("org.mpris.MediaPlayer2.Player",),
            )
            .await
        else {
            continue;
        };
        let Ok(props) = props_msg
            .body()
            .deserialize::<HashMap<String, OwnedVariant>>()
        else {
            continue;
        };

        let status = props
            .get("PlaybackStatus")
            .and_then(|v| String::try_from(v.clone()).ok())
            .unwrap_or_default();
        let playing = status == "Playing";

        let mut title = String::new();
        let mut artist = String::new();
        if let Some(meta_val) = props.get("Metadata") {
            if let Ok(meta_map) = HashMap::<String, OwnedVariant>::try_from(meta_val.clone()) {
                if let Some(t) = meta_map.get("xesam:title") {
                    if let Ok(s) = String::try_from(t.clone()) {
                        title = s;
                    }
                }
                if let Some(a) = meta_map.get("xesam:artist") {
                    if let Ok(arr) = Vec::<String>::try_from(a.clone()) {
                        artist = arr
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(", ");
                    } else if let Ok(s) = String::try_from(a.clone()) {
                        artist = s;
                    }
                }
            }
        }

        let state = MprisState {
            player_name: bus,
            title,
            artist,
            playing,
        };
        if playing {
            return Some(state);
        }
        if fallback.is_none() {
            fallback = Some(state);
        }
    }
    fallback
}

pub fn send_mpris_command(cmd: MprisCommand) -> Result<(), String> {
    let target = query_active_mpris().ok_or_else(|| "no active MPRIS player".to_string())?;
    pollster::block_on(async move {
        let conn = zbus::Connection::session()
            .await
            .map_err(|e| format!("D-Bus session error: {e}"))?;
        let method = match cmd {
            MprisCommand::PlayPause => "PlayPause",
            MprisCommand::Next => "Next",
            MprisCommand::Previous => "Previous",
        };
        conn.call_method(
            Some(target.player_name.as_str()),
            "/org/mpris/MediaPlayer2",
            Some("org.mpris.MediaPlayer2.Player"),
            method,
            &(),
        )
        .await
        .map_err(|e| format!("MPRIS {method} failed: {e}"))?;
        Ok(())
    })
}

pub fn spawn_mpris_watcher() -> Arc<Mutex<Option<MprisState>>> {
    let shared = Arc::new(Mutex::new(None));
    let bg = Arc::clone(&shared);
    std::thread::spawn(move || loop {
        let next = query_active_mpris();
        if let Ok(mut guard) = bg.lock() {
            *guard = next;
        }
        std::thread::sleep(Duration::from_millis(1500));
    });
    shared
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_mpris_track_line_cleanly() {
        let playing = MprisState {
            player_name: "org.mpris.MediaPlayer2.mpv".to_string(),
            title: "It's Going Down Now".to_string(),
            artist: "Azumi Takahashi, Lotus Juice".to_string(),
            playing: true,
        };
        assert_eq!(
            format_track_line(&playing),
            "[PLAY] It's Going Down Now - Azumi Takahashi, Lotus Juice"
        );

        let paused_no_artist = MprisState {
            player_name: "org.mpris.MediaPlayer2.firefox.instance123".to_string(),
            title: "Full Moon Full Life".to_string(),
            artist: String::new(),
            playing: false,
        };
        assert_eq!(
            format_track_line(&paused_no_artist),
            "[PAUSE] Full Moon Full Life"
        );

        let idle_player = MprisState {
            player_name: "org.mpris.MediaPlayer2.spotify".to_string(),
            title: String::new(),
            artist: String::new(),
            playing: false,
        };
        assert_eq!(format_track_line(&idle_player), "[PAUSE] spotify");
    }
}
