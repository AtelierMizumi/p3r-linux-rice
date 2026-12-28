//! Non-blocking PipeWire UI audio cue playback and test doubles.

use crate::app::AppError;
use p3r_actions::runner::strip_daemon_env;
use p3r_data::{validate_wav_header, Pack, PackError, UiCue};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};

const MAX_CONCURRENT_CUES: usize = 8;
/// The cursor sound is long and a held arrow repeats it fast: past this many the oldest tick is cut, so every step
/// still sounds and the other cues keep their slots.
const MAX_CURSOR_CUES: usize = 5;

/// Brings the files of the game, up to 6 dB apart, to one loudness (-17.2 LUFS over their loudest 0.4 s).
fn evened(cue: UiCue) -> f32 {
    match cue {
        UiCue::Cursor => 1.48,
        UiCue::Confirm => 1.22,
        UiCue::Cancel => 0.89,
        UiCue::CampOpen => 0.73,
        UiCue::CampClose => 0.97,
        UiCue::Page => 0.90,
        UiCue::Error => 0.72,
        UiCue::ConfigSwitch => 1.30,
    }
}

/// The volume of `cue` for `pw-play`, evened. `P3R_SFX_VOLUME` counts when it names a level from 0 to 1, else the setting
/// "Menu sounds": its square, because the ear hears loudness that way. 50 percent is a level of 0.1.
fn cue_volume(cue: UiCue, wanted: Option<&str>, percent: u8) -> f32 {
    let own = 0.4 * (percent.min(100) as f32 / 100.0).powi(2);
    let level = wanted.and_then(|v| v.parse::<f32>().ok()).filter(|x| (0.0..=1.0).contains(x)).unwrap_or(own);
    (level * evened(cue)).min(1.0)
}

/// Plays high-level UI audio cues without blocking the Wayland/Vulkan loop.
pub trait CuePlayer {
    fn play(&self, cue: UiCue);

    /// The setting "Menu sounds", in percent. 0 is silence.
    fn set_percent(&self, _percent: u8) {}
}

/// Silent no-op player used when `P3R_NO_AUDIO=1` or audio is disabled.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullPlayer;

impl CuePlayer for NullPlayer {
    fn play(&self, _cue: UiCue) {}
}

/// Recording test player that captures every cue without spawning audio processes.
#[derive(Debug, Default)]
pub struct FakePlayer {
    played: Mutex<Vec<UiCue>>,
}

impl FakePlayer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn played(&self) -> Vec<UiCue> {
        self.played.lock().unwrap().clone()
    }
}

impl CuePlayer for FakePlayer {
    fn play(&self, cue: UiCue) {
        self.played.lock().unwrap().push(cue);
    }
}

/// PipeWire CLI (`pw-play`) cue player backed by validated WAV files in a `0o700` runtime directory.
pub struct PwPlayPlayer {
    program: String,
    files: [PathBuf; 8],
    wanted: Option<String>,
    percent: AtomicU8,
    disabled: AtomicBool,
    missing_logged: AtomicBool,
    active: Arc<AtomicUsize>,
    reaper_tx: mpsc::Sender<(Child, bool)>,
}

enum AudioInitError {
    MissingCue(String),
    Other(AppError),
}

impl PwPlayPlayer {
    /// Validates all 8 UI cue WAVs from `pack` and extracts them into a `0o700` dir inside `runtime_dir`.
    pub fn from_pack(pack: &Pack, runtime_dir: &Path) -> Result<Self, AppError> {
        Self::from_pack_inner(pack, runtime_dir).map_err(|e| match e {
            AudioInitError::MissingCue(id) => AppError::Pack(format!("{id}: entry '{id}' not found")),
            AudioInitError::Other(err) => err,
        })
    }

    fn from_pack_inner(pack: &Pack, runtime_dir: &Path) -> Result<Self, AudioInitError> {
        let cue_dir = runtime_dir.join("p3r-desktop-cues");
        let mut dir_builder = std::fs::DirBuilder::new();
        dir_builder.recursive(true).mode(0o700);
        dir_builder.create(&cue_dir).map_err(|e| {
            AudioInitError::Other(AppError::Pack(format!("cue cache {}: {e}", cue_dir.display())))
        })?;
        std::fs::set_permissions(&cue_dir, std::fs::Permissions::from_mode(0o700)).map_err(
            |e| {
                AudioInitError::Other(AppError::Pack(format!(
                    "cue cache permissions {}: {e}",
                    cue_dir.display()
                )))
            },
        )?;

        let mut files: Vec<PathBuf> = Vec::with_capacity(UiCue::ALL.len());
        for cue in UiCue::ALL {
            let id = cue.pack_id();
            let bytes = pack.read(id).map_err(|e| match e {
                PackError::NotFound(_) => AudioInitError::MissingCue(id.to_string()),
                other => AudioInitError::Other(AppError::Pack(format!("{id}: {other}"))),
            })?;
            validate_wav_header(&bytes)
                .map_err(|e| AudioInitError::Other(AppError::Pack(format!("{id}: {e}"))))?;
            let fname = Path::new(id).file_name().ok_or_else(|| {
                AudioInitError::Other(AppError::Pack(format!("invalid cue pack id {id:?}")))
            })?;
            let path = cue_dir.join(fname);
            std::fs::write(&path, &bytes).map_err(|e| {
                AudioInitError::Other(AppError::Pack(format!("write cue {}: {e}", path.display())))
            })?;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(
                |e| {
                    AudioInitError::Other(AppError::Pack(format!(
                        "cue permissions {}: {e}",
                        path.display()
                    )))
                },
            )?;
            files.push(path);
        }
        let files: [PathBuf; 8] = files
            .try_into()
            .map_err(|_| AudioInitError::Other(AppError::Pack("unexpected UI cue count".into())))?;

        let active = Arc::new(AtomicUsize::new(0));
        let active_reaper = Arc::clone(&active);
        let (reaper_tx, reaper_rx) = mpsc::channel::<(Child, bool)>();
        std::thread::Builder::new()
            .name("p3r-audio-reaper".into())
            .spawn(move || {
                let mut children: Vec<(Child, bool)> = Vec::new();
                loop {
                    if children.is_empty() {
                        match reaper_rx.recv() {
                            Ok(c) => children.push(c),
                            Err(_) => break,
                        }
                    } else {
                        match reaper_rx.recv_timeout(std::time::Duration::from_millis(50)) {
                            Ok(c) => children.push(c),
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    }
                    while let Ok(c) = reaper_rx.try_recv() {
                        children.push(c);
                    }
                    let extra = children.iter().filter(|(_, cursor)| *cursor).count().saturating_sub(MAX_CURSOR_CUES);
                    for (c, _) in children.iter_mut().filter(|(_, cursor)| *cursor).take(extra) {
                        // Reaped below, or on a later turn of the loop.
                        let _ = c.kill();
                    }
                    children.retain_mut(|(c, _)| match c.try_wait() {
                        Ok(Some(_)) | Err(_) => {
                            active_reaper.fetch_sub(1, Ordering::Relaxed);
                            false
                        }
                        Ok(None) => true,
                    });
                }
                for (mut c, _) in children {
                    let _ = c.wait();
                    active_reaper.fetch_sub(1, Ordering::Relaxed);
                }
            })
            .map_err(|e| AudioInitError::Other(AppError::Pack(format!("audio reaper thread: {e}"))))?;

        Ok(Self {
            program: "pw-play".to_string(),
            files,
            wanted: std::env::var("P3R_SFX_VOLUME").ok(),
            percent: AtomicU8::new(p3r_actions::settings::MENU_SOUND_DEFAULT),
            disabled: AtomicBool::new(false),
            missing_logged: AtomicBool::new(false),
            active,
            reaper_tx,
        })
    }

    /// Overrides the `pw-play` binary path (intended for tests).
    pub fn with_program(mut self, program: impl Into<String>) -> Self {
        self.program = program.into();
        self
    }

    fn cue_path(&self, cue: UiCue) -> &Path {
        &self.files[cue.index()]
    }
}

impl CuePlayer for PwPlayPlayer {
    fn set_percent(&self, percent: u8) {
        self.percent.store(percent, Ordering::Relaxed);
    }

    fn play(&self, cue: UiCue) {
        if self.disabled.load(Ordering::Relaxed) {
            return;
        }
        let volume = cue_volume(cue, self.wanted.as_deref(), self.percent.load(Ordering::Relaxed));
        if volume <= 0.0 {
            return;
        }
        let is_cursor = cue == UiCue::Cursor;
        // The reaper keeps the cursor ticks within their share, so one is never refused.
        if !is_cursor && self.active.load(Ordering::Relaxed) >= MAX_CONCURRENT_CUES {
            return;
        }

        let mut cmd = Command::new(&self.program);
        cmd.arg(self.cue_path(cue))
            .args(["--volume", &format!("{volume:.4}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        strip_daemon_env(&mut cmd);

        match cmd.spawn() {
            Ok(child) => {
                self.active.fetch_add(1, Ordering::Relaxed);
                if let Err(mpsc::SendError((mut orphaned, _))) = self.reaper_tx.send((child, is_cursor)) {
                    self.active.fetch_sub(1, Ordering::Relaxed);
                    let _ = orphaned.try_wait();
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                self.disabled.store(true, Ordering::Relaxed);
                if !self.missing_logged.swap(true, Ordering::Relaxed) {
                    eprintln!("p3r-daemon: audio disabled ({} not found)", self.program);
                }
            }
            Err(e) => {
                if !self.missing_logged.swap(true, Ordering::Relaxed) {
                    eprintln!("p3r-daemon: audio playback failed ({}): {e}", self.program);
                }
            }
        }
    }
}

/// Builds the daemon audio player, honoring `P3R_NO_AUDIO=1`.
pub fn build_audio_player(pack: &Pack, runtime_dir: &Path) -> Result<Box<dyn CuePlayer>, AppError> {
    build_audio_player_with(pack, runtime_dir, std::env::var("P3R_NO_AUDIO").as_deref() == Ok("1"))
}

fn build_audio_player_with(
    pack: &Pack,
    runtime_dir: &Path,
    no_audio: bool,
) -> Result<Box<dyn CuePlayer>, AppError> {
    if no_audio {
        return Ok(Box::new(NullPlayer));
    }
    match PwPlayPlayer::from_pack_inner(pack, runtime_dir) {
        Ok(player) => Ok(Box::new(player)),
        Err(AudioInitError::MissingCue(id)) => {
            eprintln!("p3r-daemon: audio cue {id} not in pack; UI audio disabled");
            Ok(Box::new(NullPlayer))
        }
        Err(AudioInitError::Other(err)) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Intent;
    use crate::policy::{Action, Controller};
    use p3r_actions::desktop::App;
    use p3r_actions::settings::{
        AudioState, DisplayState, InputState, NetworkState, PowerState, SettingsSnapshot,
    };
    use p3r_data::{Class, Entry, Manifest, SCHEMA};
    use p3r_ui::{categories_from, ConfigGroup, RootEntry, SkillState};
    use std::time::{Duration, Instant};

    fn minimal_wav(tag: u8) -> Vec<u8> {
        let mut buf = vec![0u8; 44];
        buf[0..4].copy_from_slice(b"RIFF");
        buf[4..8].copy_from_slice(&36u32.to_le_bytes());
        buf[8..12].copy_from_slice(b"WAVE");
        buf[12..16].copy_from_slice(b"fmt ");
        buf[16..20].copy_from_slice(&16u32.to_le_bytes());
        buf[36..40].copy_from_slice(b"data");
        buf[40] = tag;
        buf
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn build_cue_pack_with(dir: &Path, corrupt_first: bool) -> Pack {
        let mut entries = Vec::new();
        for (idx, cue) in UiCue::ALL.iter().enumerate() {
            let rel = cue.pack_id();
            let dst = dir.join(rel);
            std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
            let bytes = if corrupt_first && idx == 0 {
                b"not-a-wav".to_vec()
            } else {
                minimal_wav(idx as u8)
            };
            let sha256 = sha256_hex(&bytes);
            std::fs::write(&dst, bytes).unwrap();
            entries.push(Entry {
                id: rel.to_string(),
                class: Class::Asset,
                source: format!("/@p3r/{rel}"),
                sha256,
                extracted_with: "test".into(),
            });
        }
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        let manifest = Manifest {
            schema: SCHEMA,
            entries,
        };
        std::fs::write(
            dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
        Pack::open(dir).unwrap()
    }

    fn test_apps() -> Vec<App> {
        vec![
            App {
                id: "alpha.desktop".into(),
                name: "Alpha".into(),
                comment: None,
                icon: None,
                categories: vec![],
                exec: "/bin/true".into(),
                try_exec: None,
                terminal: false,
                path: None,
                desktop_file: "/x/alpha.desktop".into(),
            },
            App {
                id: "beta.desktop".into(),
                name: "Beta".into(),
                comment: None,
                icon: None,
                categories: vec![],
                exec: "/bin/true".into(),
                try_exec: None,
                terminal: false,
                path: None,
                desktop_file: "/x/beta.desktop".into(),
            },
        ]
    }

    fn ok_snapshot() -> SettingsSnapshot {
        SettingsSnapshot {
            audio: Ok(AudioState {
                volume_pct: 50,
                muted: false,
                sink_name: "Stub".into(),
            }),
            display: Ok(DisplayState {
                brightness_pct: Some(80),
                outputs: vec!["eDP-1".into()],
                ..Default::default()
            }),
            network: Ok(NetworkState {
                wifi_enabled: Some(true),
                active_connections: vec![],
            }),
            power: Ok(PowerState {
                profile: Some("balanced".into()),
                choices: vec!["low-power".into(), "balanced".into()],
                battery_summary: None,
            }),
            input: Ok(InputState {
                ime_status: "latin".into(),
                keyboard_layout: "us".into(),
            }),
        }
    }

    #[test]
    fn fake_player_records_played_cues_and_null_player_is_noop() {
        let fake = FakePlayer::new();
        fake.play(UiCue::CampOpen);
        fake.play(UiCue::Cursor);
        assert_eq!(fake.played(), vec![UiCue::CampOpen, UiCue::Cursor]);
        NullPlayer.play(UiCue::Error);
    }

    #[test]
    fn controller_emits_expected_cues_across_root_skill_system_config_and_errors() {
        let t = Instant::now();
        let mut ctl = Controller::default();
        let fake = FakePlayer::new();
        let drain = |c: &mut Controller| {
            for cue in c.take_cues() {
                fake.play(cue);
            }
        };

        // Show -> CampOpen
        ctl.shown();
        drain(&mut ctl);

        // Root navigation -> Cursor; Confirm on Skill -> Confirm
        assert_eq!(ctl.key_at(Some(Intent::Down), t), Action::None);
        assert_eq!(ctl.key_at(Some(Intent::Up), t), Action::None);
        assert_eq!(ctl.selection, RootEntry::Skill);
        assert_eq!(ctl.key_at(Some(Intent::Confirm), t), Action::OpenSkill);
        drain(&mut ctl);

        // Skill: Page, Cursor, Launch(Confirm), Error banner, Cancel back to Root
        let st = SkillState::new(categories_from(&test_apps(), &[]), 8);
        ctl.open_skill(st, t);
        assert_eq!(ctl.key_at(Some(Intent::Right), t), Action::None); // All apps -> Page
        assert_eq!(ctl.key_at(Some(Intent::Down), t), Action::None); // Alpha -> Beta -> Cursor
        assert!(matches!(
            ctl.key_at(Some(Intent::Confirm), t),
            Action::Launch(_)
        )); // Confirm
        let _ = ctl.finish_launch(Err("launch failed".into()), t); // Error
        assert_eq!(ctl.key_at(Some(Intent::Cancel), t), Action::None); // Back to Root -> Cancel
        drain(&mut ctl);

        // Root -> System -> Config -> ConfigSwitch -> Error -> Cancel -> CampClose
        assert_eq!(ctl.key_at(Some(Intent::Up), t), Action::None); // wrap to System -> Cursor
        assert_eq!(ctl.key_at(Some(Intent::Confirm), t), Action::OpenSystem); // Confirm
        ctl.open_system(t);
        assert_eq!(ctl.key_at(Some(Intent::Down), t), Action::None); // CONFIG -> Cursor
        assert_eq!(
            ctl.key_at(Some(Intent::Confirm), t),
            Action::OpenConfig(None)
        ); // Confirm
        ctl.open_config(Some(ConfigGroup::Audio), ok_snapshot(), t);
        assert_eq!(ctl.key_at(Some(Intent::Confirm), t), Action::None); // enter Audio detail -> Confirm
        assert!(matches!(
            ctl.key_at(Some(Intent::Right), t),
            Action::RunConfig(_)
        )); // volume +5 -> ConfigSwitch
        let _ = ctl.finish_action(Err("wpctl failed".into()), false, t); // Error
        assert_eq!(ctl.key_at(Some(Intent::Cancel), t), Action::None); // exit detail -> Cancel
        assert_eq!(ctl.key_at(Some(Intent::Cancel), t), Action::None); // back to System -> Cancel
        assert_eq!(ctl.key_at(Some(Intent::Cancel), t), Action::None); // back to Root -> Cancel
        assert_eq!(ctl.key_at(Some(Intent::Cancel), t), Action::Hide); // Hide
        ctl.hidden(); // CampClose
        drain(&mut ctl);

        assert_eq!(
            fake.played(),
            vec![
                UiCue::CampOpen,
                UiCue::Cursor,
                UiCue::Cursor,
                UiCue::Confirm,
                UiCue::Page,
                UiCue::Cursor,
                UiCue::Confirm,
                UiCue::Error,
                UiCue::Cancel,
                UiCue::Cursor,
                UiCue::Confirm,
                UiCue::Cursor,
                UiCue::Confirm,
                UiCue::Confirm,
                UiCue::ConfigSwitch,
                UiCue::Error,
                UiCue::Cancel,
                UiCue::Cancel,
                UiCue::Cancel,
                UiCue::CampClose,
            ]
        );
        assert!(ctl.take_cues().is_empty(), "take_cues drains queue");
    }

    struct EnvGuard {
        saved: Vec<(&'static str, Option<std::ffi::OsString>)>,
    }

    impl EnvGuard {
        fn set(pairs: &[(&'static str, &str)]) -> Self {
            let saved = pairs
                .iter()
                .map(|(k, v)| {
                    let prev = std::env::var_os(k);
                    unsafe {
                        std::env::set_var(k, v);
                    }
                    (*k, prev)
                })
                .collect();
            Self { saved }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            for (k, prev) in self.saved.drain(..).rev() {
                unsafe {
                    match prev {
                        Some(v) => std::env::set_var(k, v),
                        None => std::env::remove_var(k),
                    }
                }
            }
        }
    }

    #[test]
    fn pw_play_player_is_non_blocking_strips_env_and_handles_missing_binary() {
        let dir = tempfile::tempdir().unwrap();
        let pack_dir = dir.path().join("pack");
        let runtime_dir = dir.path().join("runtime");
        std::fs::create_dir_all(&pack_dir).unwrap();
        std::fs::create_dir_all(&runtime_dir).unwrap();
        let pack = build_cue_pack_with(&pack_dir, false);

        let stub = dir.path().join("stub-pw-play");
        let log = dir.path().join("invoked.txt");
        let script = format!(
            "#!/usr/bin/env bash\nprintf '%s|%s|%s|%s|%s\\n' \"$1\" \"${{P3R_PACK:-}}\" \"${{P3R_APPS_DIR:-}}\" \"${{VK_DRIVER_FILES:-}}\" \"${{P3R_DRIVER_RESTRICTED:-}}\" > \"{}\"\nsleep 0.3\n",
            log.display()
        );
        std::fs::write(&stub, script).unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();

        // Set daemon env vars with RAII guard so they never leak to parallel tests.
        let _alone = crate::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let _env = EnvGuard::set(&[
            ("P3R_PACK", "/tmp/secret-pack"),
            ("P3R_APPS_DIR", "/tmp/secret-apps"),
            ("VK_DRIVER_FILES", "/tmp/intel_icd.json"),
            ("P3R_DRIVER_RESTRICTED", "/tmp/intel_icd.json"),
        ]);

        let player = PwPlayPlayer::from_pack(&pack, &runtime_dir)
            .expect("from_pack")
            .with_program(stub.to_string_lossy().into_owned());

        let cue_cache = runtime_dir.join("p3r-desktop-cues");
        let mode = std::fs::metadata(&cue_cache).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "cue cache dir must be 0o700");

        let t0 = Instant::now();
        player.play(UiCue::Cursor);
        let elapsed = t0.elapsed();
        assert!(
            elapsed < Duration::from_millis(25),
            "play() blocked UI thread for {elapsed:?}"
        );

        let deadline = Instant::now() + Duration::from_millis(250);
        while !log.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        let recorded = std::fs::read_to_string(&log).expect("stub pw-play ran");
        let parts: Vec<&str> = recorded.trim_end_matches('\n').split('|').collect();
        assert_eq!(parts.len(), 5, "{recorded:?}");
        assert!(
            parts[0].ends_with("0000_Sys_Cursor.wav"),
            "expected Cursor WAV path, got {:?}",
            parts[0]
        );
        assert_eq!(parts[1], "", "P3R_PACK must be stripped");
        assert_eq!(parts[2], "", "P3R_APPS_DIR must be stripped");
        assert_eq!(parts[3], "", "VK_DRIVER_FILES must be stripped");
        assert_eq!(parts[4], "", "P3R_DRIVER_RESTRICTED must be stripped");

        // Missing binary must degrade silently without panicking or blocking.
        let missing = PwPlayPlayer::from_pack(&pack, &runtime_dir)
            .expect("from_pack")
            .with_program("/nonexistent/p3r-missing-pw-play");
        missing.play(UiCue::Error);
        missing.play(UiCue::Confirm);
    }

    /// Loudest 0.4 s of each file of the game in LUFS (`ffmpeg -af ebur128`), in the order of `UiCue::ALL`.
    const LOUDNESS: [f32; 8] = [-20.6, -18.9, -16.2, -14.5, -16.9, -16.3, -14.4, -19.5];

    #[test]
    fn every_cue_sounds_equally_loud_and_quiet() {
        let played: Vec<f32> = UiCue::ALL.iter().zip(LOUDNESS).map(|(c, l)| l + 20.0 * cue_volume(*c, None, 50).log10()).collect();
        let (low, high) = played.iter().fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(high - low < 0.5, "{played:?}");
        // -23 and then -28 LUFS were too loud for the owner.
        let now = played.iter().sum::<f32>() / 8.0;
        assert!((now + 37.2).abs() < 0.3, "{now}");
    }

    #[test]
    fn the_setting_runs_from_silence_up() {
        let at = |p| cue_volume(UiCue::Confirm, None, p);
        assert_eq!(at(0), 0.0);
        assert!(at(10) < at(40) && at(40) < at(50) && at(50) < at(100) && at(100) <= 1.0);
        assert_eq!(at(100), at(200));
    }

    #[test]
    fn the_owner_can_change_the_level_of_all_cues() {
        for cue in UiCue::ALL {
            assert!((cue_volume(cue, Some("0.05"), 50) * 2.0 - cue_volume(cue, None, 50)).abs() < 1e-4);
            assert!(cue_volume(cue, Some("1"), 50) <= 1.0, "never over full");
            for bad in ["", "loud", "-1", "2", "NaN"] {
                assert_eq!(cue_volume(cue, Some(bad), 50), cue_volume(cue, None, 50), "{bad:?}");
            }
        }
    }

    #[test]
    fn a_held_arrow_key_ticks_every_step_by_cutting_the_oldest_tick() {
        let dir = tempfile::tempdir().unwrap();
        let pack_dir = dir.path().join("pack");
        std::fs::create_dir_all(&pack_dir).unwrap();
        let pack = build_cue_pack_with(&pack_dir, false);
        let log = dir.path().join("started.txt");
        let stub = dir.path().join("slow-pw-play");
        std::fs::write(&stub, format!("#!/usr/bin/env bash\necho \"$1 $$\" >> \"{}\"\nexec sleep 2\n", log.display())).unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        let player = PwPlayPlayer::from_pack(&pack, dir.path())
            .expect("from_pack")
            .with_program(stub.to_string_lossy().into_owned());

        // niri repeats a held key 30 times a second; each sound here lasts 2 s.
        for _ in 0..20 {
            player.play(UiCue::Cursor);
            std::thread::sleep(Duration::from_millis(33));
        }
        player.play(UiCue::Confirm);
        std::thread::sleep(Duration::from_millis(300));

        let started = std::fs::read_to_string(&log).unwrap();
        assert_eq!(started.matches("Cursor").count(), 20, "a step went silent: {started}");
        assert!(started.contains("0001_ok_1"), "Confirm was dropped: {started}");
        let ticking = started
            .lines()
            .filter(|l| l.contains("Cursor"))
            .filter(|l| Path::new(&format!("/proc/{}", l.rsplit(' ').next().unwrap())).exists())
            .count();
        assert_eq!(ticking, MAX_CURSOR_CUES, "ticks left playing");
    }

    #[test]
    fn pw_play_player_rejects_corrupt_wav_and_no_audio_returns_null_player() {
        let dir = tempfile::tempdir().unwrap();
        let pack_dir = dir.path().join("bad-pack");
        let runtime_dir = dir.path().join("runtime");
        std::fs::create_dir_all(&pack_dir).unwrap();
        std::fs::create_dir_all(&runtime_dir).unwrap();
        let bad_pack = build_cue_pack_with(&pack_dir, true);

        assert!(
            PwPlayPlayer::from_pack(&bad_pack, &runtime_dir).is_err(),
            "corrupt WAV in pack must fail header validation"
        );

        let player = build_audio_player_with(&bad_pack, &runtime_dir, true)
            .expect("no_audio skips pack WAV extraction");
        player.play(UiCue::Cursor);
    }

    #[test]
    fn missing_cues_pack_falls_back_to_null_while_corrupt_wav_errors() {
        let dir = tempfile::tempdir().unwrap();
        let empty_pack_dir = dir.path().join("empty-pack");
        let bad_pack_dir = dir.path().join("bad-pack");
        let runtime_dir = dir.path().join("runtime");
        std::fs::create_dir_all(&empty_pack_dir).unwrap();
        std::fs::create_dir_all(&bad_pack_dir).unwrap();
        std::fs::create_dir_all(&runtime_dir).unwrap();

        let empty_manifest = Manifest {
            schema: SCHEMA,
            entries: Vec::new(),
        };
        std::fs::write(
            empty_pack_dir.join("manifest.json"),
            serde_json::to_string_pretty(&empty_manifest).unwrap(),
        )
        .unwrap();
        let empty_pack = Pack::open(&empty_pack_dir).unwrap();

        assert!(
            PwPlayPlayer::from_pack(&empty_pack, &runtime_dir).is_err(),
            "PwPlayPlayer::from_pack must stay strict when cues are missing"
        );
        let fallback = build_audio_player_with(&empty_pack, &runtime_dir, false)
            .expect("missing cues pack must fall back to NullPlayer");
        fallback.play(UiCue::Cursor);

        let bad_pack = build_cue_pack_with(&bad_pack_dir, true);
        assert!(
            build_audio_player_with(&bad_pack, &runtime_dir, false).is_err(),
            "corrupt WAV in pack must still surface an error"
        );
    }
}
