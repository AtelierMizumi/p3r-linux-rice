//! The resident process: connects the compositor, the command socket, the renderer and the UI scenes.
use p3r_render::camp_light::ShardOn;
use crate::audio::{build_audio_player, CuePlayer};
use crate::ime::ime_should_be_active;
use crate::input::{KeyMap, KeyMapError};
use crate::item_page::{ItemPage, PATIENCE};
use crate::link_watch::LinkWatch;
use crate::keeper::{Chore, Keeper};
use crate::mixer::Mixer;
use crate::pages::{News, Pages};
use crate::ipc::{socket_path, DeepLinkTarget, IpcError, Listener};
use crate::policy::{Action, Controller, Screen};
use crate::pointer::{
    hit_test_camp, hit_test_config, hit_test_root, hit_test_skill, hit_test_system,
    surface_to_canvas, PointerInput,
};
pub use crate::screens::{
    backdrop_item, backdrop_item_cached, build_camp_items, build_config_items, build_root_hud,
    build_root_items, build_root_scrim, build_root_vfx_layers, build_shortcuts_items, CampLight,
    build_skill_items, build_system_items, fit_viewport, icon_px, ICONS_ID_BASE, hero_style, load_sheet, identified_bindings,
    placeholder_crosshair, placeholder_params, project_evoker_canvas, project_raised_hand, push_m7_backdrop,
    push_m7_backdrop_and_hero, push_m7_hero, root_entry_hint, glass_face, stand_aside, snapshot_texture, text_specs, water_surface,
    to_output, CampStageAssets, RootVfxAssets, SystemClock, CANVAS,
};
use crate::search::extras;
use crate::snapshot::SnapshotImage;
use crate::soul::{program_of, Guests, Soul, Turn};
use crate::icon_sheet::Icons;
use crate::wallpaper::Wallpapers;
use crate::screens::{link_fronts, put_under_people};
use crate::party::{wanted, wanted_links, Party};
use crate::preview::Preview;
use crate::program_watch::ProgramWatch;
use crate::service_watch::ServiceWatch;
use p3r_actions::service::act_on_service;
use crate::stats_watch::StatsWatch;
use crate::surface::{Surface, SurfaceError, Wl};
use crate::wipe::{Wipe, WipeArt, WipeKind};
use p3r_actions::camp::act_on_window;
use p3r_actions::camp::{
    set_warp,
    forget_connection, join_wifi, copy_clipboard_entry, ItemSnapshot, default_calendar_notes_path, default_quests_path,
    default_item_folders, default_recent_fallback_dirs, default_xbel_path, focus_niri_window, focus_niri_workspace,
    copy_file, copy_path, open_clip_link, open_recent_file, save_clip_picture, show_in_folder, read_calendar, read_commu, read_links, read_equip, read_items, read_niri_windows,
    read_persona, read_quests,
    read_status, pair_bluetooth, search_bluetooth, set_bluetooth_connected, set_connection_active,
    open_network_settings, toggle_quest_task, remove_quest_task, add_shared_tasks, sync_calendar, SharedDays, PersonaSnapshot,
};
use p3r_actions::displays::{default_displays_path, Displays};
use p3r_actions::desktop::{scan, xdg_app_dirs, App};
use p3r_actions::recents::Recents;
use p3r_actions::runner::{CmdRunner, OsRunner};
use p3r_actions::desk::{Desk, Group, Id};
use p3r_actions::settings::{
    default_settings_path, load_menu_backdrop, load_menu_sound, MenuBackdrop, load_motion_mode, read_status_badge,
    read_display, set_power_profile, set_wifi, MotionMode,
};
use p3r_actions::system::run_power_action;
use p3r_data::{
    CampParamSkill, CampParamSystem, Pack, Plg, Spr, Texture, TriangularCursor, UiLayout,
};
use p3r_render::present::{PresentError, PresentTarget};
use p3r_render::text::FontSet;
use p3r_render::{BackdropPass, HeroPass, KeptUi, Policy, Renderer, UiItem};
use p3r_actions::keys::{reset_key, set_key, write_for_niri};
use crate::input::combo;
use p3r_ui::{key_group_at, key_row_at};
use crate::screens::key_rows;
use p3r_ui::{
    categories_from, CampCommand, CampScreenKind, CampSnapshot, CampState, ConfigCommand,
    ConfirmChoice, RootAnimClock, RootData, RootStatusText, SkillData, SkillState,
    SystemData, SystemParams,
};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CAMP: &str = "Xrd777/UI/Camp";
/// Two pictures kept for the wipes, taken in turn.
const KEPT_ID_BASE: u64 = 1 << 42;
const BACKDROP_ID_BASE: u64 = 1 << 41;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Surface(#[from] SurfaceError),
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error("render: {0}")]
    Render(String),
    #[error("asset pack: {0}")]
    Pack(String),
    #[error(transparent)]
    KeyMap(#[from] KeyMapError),
}

#[derive(Clone)]
pub struct Config {
    pub pack: PathBuf,
    pub stats_file: Option<PathBuf>,
    /// Directories holding `.desktop` files; `None` uses the XDG ones (`P3R_APPS_DIR` overrides, for tests).
    pub apps_dirs: Option<Vec<PathBuf>>,
    pub recents_file: Option<PathBuf>,
    /// Optional owner keybindings JSON path (`--keymap PATH`).
    pub keymap: Option<PathBuf>,
}

pub fn load_root(pack: &Pack) -> Result<RootData, AppError> {
    let read = |id: String| pack.read(&id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    Ok(RootData {
        plg: Plg::from_json(&read(format!("{CAMP}/Root/Plg/PLG_UI_Camp.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
        layout: UiLayout::from_json(&read(format!("{CAMP}/Layout/DT_UILayout_CampRoot.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
        cursors: TriangularCursor::from_json(&read(format!(
            "{CAMP}/Layout/DT_UITriangularCursor_CampRoot.json"
        ))?)
        .map_err(|e| AppError::Pack(e.to_string()))?,
    })
}

pub fn load_system(pack: &Pack, plg: Plg) -> Result<SystemData, AppError> {
    let read = |id: String| pack.read(&id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    Ok(SystemData {
        plg,
        layout: UiLayout::from_json(&read(format!("{CAMP}/Layout/DT_UILayout_CampSystem.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
        cursors: TriangularCursor::from_json(&read(format!(
            "{CAMP}/Layout/DT_UITriangularCursor_CampSystem.json"
        ))?)
        .map_err(|e| AppError::Pack(e.to_string()))?,
        param: CampParamSystem::from_json(&read(format!("{CAMP}/Param/DT_CampParamSystem.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
    })
}

/// Everything the Config page can change, as it is now.
fn read_desk(settings: &Path) -> Desk {
    Desk::load(settings, &Displays::from_env(&OsRunner).screens().unwrap_or_default(), &OsRunner)
}

/// How often the bars of Config, Sound move.
const HEAR: Duration = Duration::from_millis(33);

fn read_item_lists() -> ItemSnapshot {
    read_items(&OsRunner, default_xbel_path().as_deref(), &default_recent_fallback_dirs(), &default_item_folders())
}

/// A page with its lists. Item alone reads from places that can be slow: it opens without them if it must.
fn open_camp_page(kind: CampScreenKind, item_page: &mut ItemPage, pages: &mut Pages) -> CampState {
    if kind != CampScreenKind::Item {
        return CampState::new(kind, pages.open(kind));
    }
    let lists = item_page.open(PATIENCE);
    let loading = lists.is_none();
    let mut camp = CampState::new(kind, CampSnapshot::Item(lists.unwrap_or_default()));
    camp.set_loading(loading);
    camp
}

fn read_camp_snapshot(kind: CampScreenKind, rescan_wifi: bool) -> CampSnapshot {
    match kind {
        CampScreenKind::Item => {
            CampSnapshot::Item(read_item_lists())
        }
        CampScreenKind::Equip => CampSnapshot::Equip(read_equip(&OsRunner)),
        CampScreenKind::Persona => {
            let snap = read_persona(&OsRunner).unwrap_or_else(|_| PersonaSnapshot::default());
            CampSnapshot::Persona(snap)
        }
        CampScreenKind::Status => CampSnapshot::Status(read_status(
            Path::new("/proc"),
            Path::new("/sys"),
            Path::new("/etc/os-release"),
            &OsRunner,
        )),
        CampScreenKind::Quest => {
            let own = default_quests_path();
            let mut quests = read_quests(&own, Path::new("/var/log/pacman.log"), &OsRunner);
            let shared = SharedDays::from_env();
            add_shared_tasks(&mut quests, own.exists(), shared.has_task_list(), shared.tasks());
            CampSnapshot::Quest(quests)
        }
        CampScreenKind::Commu => CampSnapshot::Commu(read_commu(&OsRunner, rescan_wifi)),
        CampScreenKind::Calendar => {
            let mut days = read_calendar(&default_calendar_notes_path(), &OsRunner);
            SharedDays::from_env().fill(&mut days);
            CampSnapshot::Calendar(days)
        }
    }
}

/// The search screen: applications by category, plus open windows and desktop pages for the search itself.
/// Without an answer from niri the windows are simply missing.
fn build_skill_state(apps: &[App], recents: &Path, data: &SkillData) -> SkillState {
    let mut st = SkillState::new(categories_from(apps, &Recents::load(recents).top(10)), 8);
    st.start_on_filled_list();
    st.set_rotation_seconds(data.param.gun_next_frame as f32 / 60.0);
    st.set_notes(apps.iter().filter_map(|a| Some((a.id.clone(), a.comment.clone()?))).collect());
    st.set_extras(extras(&read_niri_windows(&OsRunner).unwrap_or_default()));
    st
}

/// What a slow command left: the screen it was started on, the result and a fresh reading for that screen.
struct Done {
    kind: Option<CampScreenKind>,
    result: Result<(), String>,
    snapshot: Option<CampSnapshot>,
}

/// Runs a command for which `is_slow` holds. Called on a thread of its own.
fn calendar_script() -> PathBuf {
    std::env::var_os("P3R_CALENDAR_SYNC").map_or_else(|| PathBuf::from("/usr/local/share/p3r-desktop/calendar-sync.py"), PathBuf::from)
}

/// Runs a slow command beside the drawing loop; its end comes through `tx`.
fn start_job(cmd: CampCommand, ctl: &mut Controller, job: &mut Option<CampCommand>, tx: &std::sync::mpsc::Sender<Done>) {
    if job.is_some() {
        return;
    }
    let kind = ctl.camp.as_ref().map(|c| c.kind());
    if let Some(camp) = ctl.camp.as_mut() {
        camp.set_busy(Some(cmd.clone()));
    }
    ctl.policy.mark_dirty();
    *job = Some(cmd.clone());
    let tx = tx.clone();
    std::thread::spawn(move || {
        let result = run_slow(&cmd);
        let rescan = matches!(cmd, CampCommand::Refresh { rescan_wifi: true });
        let _ = tx.send(Done { kind, result, snapshot: kind.map(|k| read_camp_snapshot(k, rescan)) });
    });
}

/// The calendar shows what it knows at once and asks Google meanwhile.
fn sync_if_old(ctl: &mut Controller, job: &mut Option<CampCommand>, tx: &std::sync::mpsc::Sender<Done>) {
    if ctl.screen == Screen::Camp(CampScreenKind::Calendar) && SharedDays::from_env().is_old() {
        start_job(CampCommand::SyncCalendar { asked: false }, ctl, job, tx);
    }
}

/// Runs a command after which the page stays open. Called on a thread of its own.
fn run_staying(cmd: &CampCommand) -> Result<(), String> {
    match cmd {
        CampCommand::SetPowerProfile(profile) => set_power_profile(Path::new("/sys"), &OsRunner, profile),
        CampCommand::ToggleQuestTask(id) if SharedDays::owns(id) => SharedDays::from_env().toggle(id),
        CampCommand::ToggleQuestTask(id) => toggle_quest_task(&default_quests_path(), id),
        CampCommand::RemoveQuestTask(id) if SharedDays::owns(id) => SharedDays::from_env().remove(id),
        CampCommand::RemoveQuestTask(id) => remove_quest_task(&default_quests_path(), id),
        CampCommand::Window { id, act } => act_on_window(*id, *act, &OsRunner),
        _ => Ok(()),
    }
    .map_err(|e| e.to_string())
}

fn run_slow(cmd: &CampCommand) -> Result<(), String> {
    match cmd {
        CampCommand::SetBluetooth { mac, connect } => set_bluetooth_connected(mac, *connect, &OsRunner),
        CampCommand::SearchBluetooth => search_bluetooth(&OsRunner),
        CampCommand::PairBluetooth(mac) => pair_bluetooth(mac, &OsRunner),
        CampCommand::Service { unit, act } => act_on_service(unit, *act, &OsRunner),
        CampCommand::SetWifi(on) => set_wifi(*on, &OsRunner),
        CampCommand::SetWarp(on) => set_warp(*on, Duration::from_millis(500), &OsRunner),
        CampCommand::SetConnectionActive { uuid, up, .. } => set_connection_active(uuid, *up, &OsRunner),
        CampCommand::ConnectWifi(join) => join_wifi(join, &OsRunner),
        CampCommand::Forget { uuid, .. } => forget_connection(uuid, &OsRunner),
        CampCommand::Window { id, act } => act_on_window(*id, *act, &OsRunner),
        CampCommand::SyncCalendar { asked } => match sync_calendar(&calendar_script(), &OsRunner) {
            Err(e) if *asked => {
                eprintln!("p3r-daemon: calendar: {e}");
                return Err("Google Calendar did not answer. The days shown are the last known ones.".into());
            }
            _ => Ok(()),
        },
        _ => Ok(()),
    }
    .map_err(|e| e.to_string())
}

/// Executes a M10 Camp command. Returns `(result, hide_on_ok, rescan_wifi)`.
fn execute_camp_command(
    cmd: &CampCommand,
) -> (Result<(), String>, bool, bool) {
    match cmd {
        CampCommand::CopyClipboard(entry) => {
            (copy_clipboard_entry(entry).map_err(|e| e.to_string()), true, false)
        }
        CampCommand::OpenFile(path) => {
            (open_recent_file(path, &OsRunner).map_err(|e| e.to_string()), true, false)
        }
        CampCommand::ShowInFolder(path) => (show_in_folder(path).map_err(|e| e.to_string()), true, false),
        CampCommand::CopyFile(path) => (copy_file(path).map_err(|e| e.to_string()), true, false),
        CampCommand::CopyPath(path) => (copy_path(path).map_err(|e| e.to_string()), true, false),
        CampCommand::OpenClipLink(entry) => (open_clip_link(entry).map_err(|e| e.to_string()), true, false),
        CampCommand::SaveClipPicture(entry) => (save_clip_picture(entry, &default_item_folders()[1]).and_then(|p| show_in_folder(&p.to_string_lossy())).map_err(|e| e.to_string()), true, false),
        CampCommand::OpenNetworkSettings => (open_network_settings().map_err(|e| e.to_string()), true, false),
        CampCommand::FocusWindow(id) => {
            (focus_niri_window(*id, &OsRunner).map_err(|e| e.to_string()), true, false)
        }
        CampCommand::Window { id, act } => (act_on_window(*id, *act, &OsRunner).map_err(|e| e.to_string()), act.leaves_menu(), false),
        CampCommand::FocusWorkspace(idx) => {
            (focus_niri_workspace(*idx, &OsRunner).map_err(|e| e.to_string()), true, false)
        }
        CampCommand::ToggleOverview => (
            OsRunner
                .run("niri", &["msg", "action", "toggle-overview"])
                .map(|_| ())
                .map_err(|e| e.to_string()),
            true,
            false,
        ),
        CampCommand::Refresh { .. } => (Ok(()), false, false),
        // `Mixer::take` has taken these.
        CampCommand::SetDefaultSink(_) | CampCommand::SetDefaultMic(_) | CampCommand::SetSinkVolume { .. } | CampCommand::ToggleSinkMute(_) | CampCommand::SetVolume(_) | CampCommand::ToggleMute => (Ok(()), false, false),
        // `Keeper::run` has taken these.
        CampCommand::SetBrightness(_) | CampCommand::SetScreenBrightness { .. } | CampCommand::SetNight(_) | CampCommand::TryScreen { .. } | CampCommand::KeepScreen | CampCommand::TakeBackScreen => (Ok(()), false, false),
        slow => (run_slow(slow), false, false),
    }
}

/// Reads the screens again, where they are shown.
fn refresh_displays(ctl: &mut Controller) {
    if let Some(camp) = ctl.camp.as_mut().filter(|c| c.kind() == CampScreenKind::Equip) {
        camp.set_display(read_display(&OsRunner).map_err(|e| e.to_string()));
        ctl.policy.mark_dirty();
    }
}

/// Runs a command about screens; false when it is about something else.
fn keeper_runs(keeper: &mut Keeper, cmd: &CampCommand, ctl: &mut Controller) -> bool {
    let Some(result) = keeper.run(cmd, &OsRunner, Instant::now()) else { return false };
    // Those the page shows at once; the keeper reads them back, unless it was never asked.
    if result.is_err() || !matches!(cmd, CampCommand::SetBrightness(_) | CampCommand::SetScreenBrightness { .. } | CampCommand::SetNight(_)) {
        refresh_displays(ctl);
    }
    let _ = ctl.finish_action(result, false, Instant::now());
    true
}

fn write_stats(
    path: &Option<PathBuf>,
    device: &str,
    frames: u64,
    ctl: &Controller,
    focus: bool,
    fallback: &str,
) {
    if let Some(p) = path {
        let screen = match ctl.screen {
            Screen::Root => "root",
            Screen::Skill => "skill",
            Screen::System => "system",
            Screen::Config => "config",
            Screen::Shortcuts => "shortcuts",
            Screen::Camp(kind) => kind.deep_link_name(),
        };
        let selected = ctl
            .skill
            .as_ref()
            .and_then(|s| s.selected().map(|i| s.visible()[i].id.clone()));
        let system_selected = ctl.system.as_ref().map(|s| s.selected_entry().label);
        let system_confirm = ctl.system.as_ref().and_then(|s| s.pending_confirm()).map(|c| {
            match c.choice {
                ConfirmChoice::Cancel => "Cancel",
                ConfirmChoice::Confirm => "Confirm",
            }
        });
        let config_group = ctl.config.as_ref().map(|c| c.selected_group().label());
        let config_detail = ctl.config.as_ref().is_some_and(|c| c.in_detail());
        let v = serde_json::json!({
            "device": device,
            "frames_presented": frames,
            "frame_work_ms": ctl.policy.frame_work().as_secs_f32() * 1000.0,
            "visible": ctl.is_visible(),
            "focus": focus,
            "fallback_chars": fallback,
            "banner": ctl.banner(Instant::now()),
            "screen": screen,
            "root_selection": ctl.selection.name(),
            "skill_category": ctl.skill.as_ref().map(|s| s.category_name().to_string()),
            "skill_filter": ctl.skill.as_ref().map(|s| s.filter().to_string()),
            "skill_preedit": ctl.skill.as_ref().and_then(|s| s.preedit().map(str::to_string)),
            "skill_selected": selected,
            "system_selected": system_selected,
            "system_confirm": system_confirm,
            "config_group": config_group,
            "config_detail": config_detail,
        });
        // Written whole and renamed so a reader never sees half a file.
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, v.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

fn langs() -> Vec<String> {
    let l = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let base = l.split('.').next().unwrap_or("").to_string();
    let short = base.split('_').next().unwrap_or("").to_string();
    [base, short]
        .into_iter()
        .filter(|s| !s.is_empty() && s != "C" && s != "POSIX")
        .collect()
}

fn recents_path(cfg: &Config) -> PathBuf {
    cfg.recents_file.clone().unwrap_or_else(|| {
        let base = std::env::var_os("XDG_STATE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_default();
        base.join("p3r-desktop/recents")
    })
}

fn load_apps(cfg: &Config) -> Vec<App> {
    let dirs = cfg.apps_dirs.clone().unwrap_or_else(xdg_app_dirs);
    // XDG_CURRENT_DESKTOP is a colon-separated list; OnlyShowIn and NotShowIn match against all of its names.
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let names: Vec<&str> = desktop.split(':').filter(|d| !d.is_empty()).collect();
    scan(&dirs, &names, &langs())
}

pub fn run(cfg: Config) -> Result<(), AppError> {
    let sock = socket_path()?;
    if sock.exists() && std::os::unix::net::UnixStream::connect(&sock).is_ok() {
        return Err(IpcError::AlreadyRunning.into());
    }
    let runtime_dir = sock.parent().ok_or(IpcError::NoRuntimeDir)?;
    let pack = Pack::open(&cfg.pack).map_err(|e| AppError::Pack(format!("{}: {e}", cfg.pack.display())))?;
    let keymap = KeyMap::from_pack_and_env(&pack, cfg.keymap.as_deref())?;
    let audio = build_audio_player(&pack, runtime_dir)?;
    let data = load_root(&pack)?;
    let system_data = load_system(&pack, data.plg.clone())?;
    let read = |id: &str| pack.read(id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    let spr = Spr::from_json(&read(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json"))?)
        .map_err(|e| AppError::Pack(e.to_string()))?;
    let sheet = load_sheet(&pack, &spr)?;
    let param = CampParamSkill::from_json(&read(&format!("{CAMP}/Param/DT_CampParamSkill.json"))?)
        .map_err(|e| AppError::Pack(e.to_string()))?;
    let mut skill_data = SkillData { crosshair: placeholder_crosshair(&param), param };
    let mut stage = CampStageAssets::load(&pack)?;
    let soul = match Soul::open(&cfg.pack.with_file_name("soul")).and_then(|s| stage.give_card(&s).map(|()| s)) {
        Ok(s) => Some(Arc::new(s)),
        Err(e) => {
            eprintln!("p3r-daemon: no Personas and no tarot card, run scripts/build-soul.py: {e}");
            None
        }
    };
    let mut guests = Guests::new(soul);
    let root_vfx = RootVfxAssets::load(&pack)?;
    let wipe_art = WipeArt::load(&data.plg, &spr, &root_vfx)?;
    let font_bytes: Result<Vec<Vec<u8>>, AppError> = ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"]
        .iter()
        .map(|n| read(&format!("Xrd777/Font/{n}.otf")))
        .collect();
    let mut fonts = FontSet::load(font_bytes?).map_err(|e| AppError::Render(e.to_string()))?;
    let mut sys_params = SystemParams::default();
    let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
    let rec_path = recents_path(&cfg);
    let settings_path = default_settings_path();

    let mut wl = Wl::connect()?;
    // SAFETY: the display pointer belongs to `wl`, which outlives the renderer (declared later, dropped first).
    let renderer = unsafe { Renderer::new_for_present(Policy::for_this_machine(), wl.display_ptr()) }
        .map_err(|e| AppError::Render(e.to_string()))?;
    let mut backdrop_pass = BackdropPass::new(&renderer, stage.backdrop_textures())
        .map_err(|e| AppError::Render(e.to_string()))?;
    // Baking takes a moment; the menu opens without sunlight if it is called up first.
    let (light_tx, light_rx) = std::sync::mpsc::channel();
    let light_pack = cfg.pack.clone();
    std::thread::spawn(move || {
        let made = Pack::open(&light_pack).map_err(|e| AppError::Pack(e.to_string())).and_then(|p| CampLight::load(&p));
        let _ = light_tx.send(made);
    });
    let mut camp_light: Option<CampLight> = None;
    let mut closing_drawn = Instant::now();
    // One slow command at a time, away from this loop: the menu has every key and must go on answering.
    let (job_tx, job_rx) = std::sync::mpsc::channel::<Done>();
    let mut job: Option<CampCommand> = None;
    let mut keeper = Keeper::start(default_displays_path());
    let mut mixer = Mixer::start();
    let mut pages = Pages::new(|kind| read_camp_snapshot(kind, false), run_staying);
    let mut item_page = ItemPage::start(read_item_lists);
    // What `ConfigState::age` is counted from.
    let mut config_moved = (0u32, Instant::now());
    // The same for the Shortcuts page.
    let mut keys_moved = (0u32, Instant::now());
    let mut listener_of_sound: Option<(Option<crate::listen::Listener>, Instant)> = None;
    let may_listen = std::env::var_os("P3R_NO_AUDIO").is_none_or(|v| v != "1");
    let classroom = match crate::soul::picture(&cfg.pack.with_file_name("hud"), "classroom.png") {
        Ok(t) => Some(Arc::new(Texture { srgb: false, ..t })),
        Err(e) => {
            eprintln!("p3r-daemon: Config, Screens shows plain white, run scripts/build-hud.py: {e}");
            None
        }
    };
    let mut stats_watch = StatsWatch::default();
    let mut program_watch = ProgramWatch::default();
    let mut service_watch = ServiceWatch::default();
    let mut party = Party::new(&cfg.pack);
    let mut preview = Preview::default();
    let mut equipped = (0u32, Instant::now());
    // What the ages of `StatsPage` are counted from: its last move and its last reading.
    let (mut detail_moved, mut detail_read, mut detail_opened) = ((0u32, Instant::now()), (0u32, Instant::now()), Instant::now());
    let (mut stats_moved, mut stats_read) = ((0u32, Instant::now()), (0u32, Instant::now()));
    let mut link_watch = LinkWatch::new(|scan| read_links(&OsRunner, scan));
    if Displays::from_env(&OsRunner).night().on {
        keeper.ask(Chore::Night);
    }
    let mut hero_pass = HeroPass::new(&renderer, &stage.hero)
        .map_err(|e| AppError::Render(e.to_string()))?;
    let device = renderer.device_info().name.clone();
    eprintln!(
        "p3r-daemon: device {device}; M7 MSAA/BackdropPass/HeroPass active"
    );

    let mut apps: Vec<App> = Vec::new();
    let mut ctl = Controller::default();
    ctl.policy.set_motion_mode(load_motion_mode(&settings_path));
    ctl.keys.set_rows(key_rows(&settings_path));
    if let Err(e) = write_for_niri(&settings_path) {
        eprintln!("p3r-daemon: keys: {e}");
    }
    audio.set_percent(load_menu_sound(&settings_path));
    let mut present: Option<PresentTarget> = None;
    let mut snapshot: Option<(u64, Arc<Texture>)> = None;
    let mut live = false; // the snapshot shows the screen, not the wallpaper
    let mut wallpapers = Wallpapers::from_env();
    let mut icons = Icons::default();
    let mut backdrop_gen = 0u64;
    let mut frames_total = 0u64;
    let mut atlas_id: Option<u64> = None;
    let mut last_focus = false;
    let mut overlay_shown_at = Instant::now();
    let mut screen_entered_at = overlay_shown_at;
    let mut last_drawn = overlay_shown_at;
    let mut last_screen = ctl.screen;
    let mut system_clock = SystemClock::default();
    let mut root_initial_enter = true;
    let mut root_last_selection = ctl.selection;
    let mut root_selected_at = overlay_shown_at;
    let mut badge_read: Option<std::sync::mpsc::Receiver<p3r_actions::settings::StatusBadgeSnapshot>> = None;
    let mut status_badge = RootStatusText {
        primary: "P3R DESKTOP".into(),
        secondary: "READY".into(),
    };
    // Characters no game font has, drawn from a system font: each is reported once (skill.fonts).
    let mut fallback_chars = String::new();
    // Bind only after assets, fonts, Wayland, and Vulkan are ready so clients waiting on the socket can show immediately.
    let listener = Listener::bind(&sock)?;
    write_stats(&cfg.stats_file, &device, 0, &ctl, false, &fallback_chars);

    // The items of the last frame: the picture a wipe starts from. Their textures stay valid until the next draw.
    let mut last_items: Vec<UiItem> = Vec::new();
    let mut wipe: Option<Wipe> = None;
    // Nothing of the wipe has been seen yet. The first picture of a page can take longer than half a wipe, so the clock
    // runs from the moment that picture is on the screen.
    let mut unseen = false;
    let mut kept: Option<KeptUi> = None;
    let mut kept_count = 0u64;
    // The menu is already closed for every key and command; only its picture is still going away.
    let mut closing: Option<Wipe> = None;
    macro_rules! unmap {
        () => {{
            closing = None;
            wipe = None;
            last_items.clear();
            kept = None;
            present = None;
            forget_backdrop(&renderer, &mut snapshot);
            wl.hide();
        }};
    }
    macro_rules! close_menu {
        ($wiped:expr) => {{
            let moves = ctl.policy.motion_mode() != MotionMode::Reduced;
            ctl.hidden();
            if $wiped && moves && present.is_some() && !last_items.is_empty() {
                wl.let_go();
                closing = Some(Wipe::new(WipeKind::Close, Instant::now()));
            } else {
                unmap!();
            }
        }};
    }

    loop {
        // Commands.
        let mut actions: Vec<Action> = Vec::new();
        loop {
            match listener.accept_command() {
                Ok(Some(c)) => actions.push(ctl.command(c)),
                Ok(None) => break,
                Err(IpcError::BadCommand(t)) => eprintln!("p3r-daemon: ignoring unknown command {t:?}"),
                Err(e) => return Err(e.into()),
            }
        }
        // Compositor events.
        if wl.take_new_output() {
            keeper.ask(Chore::Look);
        }
        if wl.take_closed() {
            // Releases the Vulkan surface before the wl_surface it sits on goes away.
            unmap!();
            ctl.surface_closed();
        }
        let now = Instant::now();
        let ime_events = wl.take_ime_events();
        let ime_committed = ime_events.iter().any(|ev| ev.committed.is_some());
        let had_ime_events = !ime_events.is_empty();
        for ev in ime_events {
            ctl.apply_ime(ev, now);
        }
        let leaving = closing.is_some() || should_skip_keys_for_pending_actions(&actions);
        if !leaving {
            for (k, mods) in wl.take_keys_with_mods() {
                if ctl.waits_for_keys() {
                    if let Some(keys) = combo(&k, mods) {
                        actions.push(ctl.take_combo(keys, now));
                    }
                    continue;
                }
                let intent = keymap.intent_for(ctl.key_screen(), &k, mods);
                if ime_committed && matches!(intent, Some(crate::input::Intent::Text(_))) {
                    continue;
                }
                actions.push(ctl.press(&keymap, &k, mods, now));
            }
            if ctl.is_visible() {
                for (k, mods) in wl.poll_repeats(now) {
                    if !ctl.takes_repeats() || ctl.waits_for_keys() {
                        continue;
                    }
                    let intent = keymap.intent_for(ctl.key_screen(), &k, mods);
                    if ime_committed && matches!(intent, Some(crate::input::Intent::Text(_))) {
                        continue;
                    }
                    actions.push(ctl.press(&keymap, &k, mods, now));
                }
                let ptr_events = wl.take_pointer_events();
                if !ptr_events.is_empty() {
                    let vp = fit_viewport(wl.physical_size().unwrap_or((1920, 1080)));
                    let scale = wl.scale();
                    for ev in ptr_events {
                        match ev {
                            PointerInput::Move { x, y } => {
                                if let Some(canvas) = surface_to_canvas(x, y, scale, vp) {
                                    match ctl.screen {
                                        Screen::Root => {
                                            let hit = hit_test_root(canvas, &data, &spr, ctl.selection);
                                            ctl.hover_root(hit, now);
                                        }
                                        Screen::Skill => {
                                            let hit = ctl.skill.as_ref().and_then(|s| hit_test_skill(canvas, s));
                                            ctl.hover_skill(hit, now);
                                        }
                                        Screen::System => {
                                            let hit = ctl
                                                .system
                                                .as_ref()
                                                .and_then(|s| hit_test_system(canvas, s, &system_data, &sys_params));
                                            ctl.hover_system(hit, now);
                                        }
                                        Screen::Config => {
                                            if let Some(act) = ctl.drag_config(canvas[0], now) {
                                                actions.push(act);
                                                continue;
                                            }
                                            let hit = ctl.config.as_ref().and_then(|c| hit_test_config(canvas, c));
                                            ctl.hover_config(hit, now);
                                        }
                                        Screen::Camp(_) => {
                                            let hit = ctl.camp.as_ref().and_then(|c| hit_test_camp(canvas, c));
                                            ctl.hover_camp(hit, now);
                                        }
                                        Screen::Shortcuts => ctl.hover_keys(key_row_at(&ctl.keys, canvas), now),
                                    }
                                }
                            }
                            PointerInput::LeftClick { x, y } => {
                                if let Some(canvas) = surface_to_canvas(x, y, scale, vp) {
                                    let act = match ctl.screen {
                                        Screen::Root => hit_test_root(canvas, &data, &spr, ctl.selection)
                                            .map_or(Action::None, |h| ctl.click_root(h, now)),
                                        Screen::Skill => ctl
                                            .skill
                                            .as_ref()
                                            .and_then(|s| hit_test_skill(canvas, s))
                                            .map_or(Action::None, |h| ctl.click_skill(h, now)),
                                        Screen::System => ctl
                                            .system
                                            .as_ref()
                                            .and_then(|s| hit_test_system(canvas, s, &system_data, &sys_params))
                                            .map_or(Action::None, |h| ctl.click_system(h, now)),
                                        Screen::Config => ctl
                                            .config
                                            .as_ref()
                                            .and_then(|c| hit_test_config(canvas, c))
                                            .map_or(Action::None, |h| ctl.click_config(h, now)),
                                        Screen::Camp(_) => ctl
                                            .camp
                                            .as_ref()
                                            .and_then(|c| hit_test_camp(canvas, c))
                                            .map_or(Action::None, |h| ctl.click_camp(h, now)),
                                        Screen::Shortcuts => match (key_group_at(canvas), key_row_at(&ctl.keys, canvas)) {
                                            (Some(g), _) => ctl.click_key_group(g, now),
                                            (_, Some(i)) => ctl.click_keys(i, now),
                                            _ => Action::None,
                                        },
                                    };
                                    if !matches!(act, Action::None) {
                                        actions.push(act);
                                        // What follows on Config still counts: the button may be let go already.
                                        if ctl.screen != Screen::Config {
                                            break;
                                        }
                                    }
                                }
                            }
                            PointerInput::Release => ctl.release_pointer(),
                            PointerInput::RightClick { .. } => {
                                let act = ctl.key_at(Some(crate::input::Intent::Cancel), now);
                                if !matches!(act, Action::None) {
                                    actions.push(act);
                                    break;
                                }
                            }
                            PointerInput::Scroll { steps } => {
                                ctl.scroll_active(steps, now);
                            }
                        }
                    }
                }
            }
        } else {
            let _ = wl.take_keys_with_mods();
            let _ = wl.take_pointer_events();
            let _ = wl.poll_repeats(now);
        }
        wl.hold_shortcuts(ctl.waits_for_keys());
        if wl.take_resized() || wl.take_scale_changed() {
            if let (Some(t), Some((w, h))) = (present.as_mut(), wl.physical_size()) {
                match t.resize(w, h) {
                    Ok(()) => ctl.policy.mark_dirty(),
                    Err(e) if is_surface_lost_error(&e) => {
                        unmap!();
                        ctl.surface_closed();
                    }
                    Err(e) => return Err(AppError::Render(e.to_string())),
                }
            }
        }

        // Any command or key may have changed menu state: publish it now, not at the next (possibly slow) present.
        let had_actions = !actions.is_empty();
        // The sound of this very key press tells how loud the menu now is.
        for a in &actions {
            if let Action::RunConfig(ConfigCommand::Set(Id::MenuSound, v)) = a {
                audio.set_percent((*v).clamp(0, 100) as u8);
            }
        }
        // A key's sound starts before its action runs: loading apps or reading settings takes a third of a second.
        drain_cues(&mut ctl, audio.as_ref());
        for action in actions {
            match action {
                Action::Quit => return Ok(()),
                Action::Show | Action::ShowTarget(_) => {
                    let target_opt = match action {
                        Action::ShowTarget(t) => Some(t),
                        _ => None,
                    };
                    if closing.is_some() {
                        unmap!();
                    }
                    match show(&mut wl, &renderer, &mut wallpapers, load_menu_backdrop(&settings_path)) {
                        Ok((snap, is_live, target)) => {
                            live = is_live;
                            forget_backdrop(&renderer, &mut snapshot);
                            backdrop_gen = backdrop_gen.wrapping_add(1);
                            snapshot = Some((BACKDROP_ID_BASE + backdrop_gen, snap));
                            icons.refresh(icon_px(fit_viewport(target.extent())), { let cfg = cfg.clone(); move || load_apps(&cfg) });
                            present = Some(target);
                            let now_show = Instant::now();
                            overlay_shown_at = now_show;
                            screen_entered_at = now_show;
                            last_screen = Screen::Root;
                            root_initial_enter = true;
                            root_last_selection = ctl.selection;
                            root_selected_at = now_show;
                            let badge = read_status_badge(Path::new("/sys"), &OsRunner);
                            sys_params.day = badge.day();
                            status_badge = RootStatusText {
                                primary: badge.clock_line,
                                secondary: badge.telemetry_line,
                            };
                            ctl.shown();
                            pages.look_ahead(now_show);
                            // Before a direct target loads its data.
                            drain_cues(&mut ctl, audio.as_ref());
                            if let Some(dl_target) = target_opt {
                                if dl_target != DeepLinkTarget::Root {
                                    ctl.mark_direct();
                                }
                                match ctl.action_for_target(dl_target) {
                                    Action::OpenSkill => {
                                        apps = load_apps(&cfg);
                                        ctl.open_skill(build_skill_state(&apps, &rec_path, &skill_data), now_show);
                                    }
                                    Action::OpenSystem => ctl.open_system(now_show),
                                    Action::OpenConfig(group) => {
                                        ctl.open_config(group, read_desk(&settings_path), now_show);
                                        ctl.enter_config(group);
                                    }
                                    Action::OpenShortcuts => ctl.open_shortcuts(),
                                    Action::OpenCamp(kind) => {
                                        let mut camp = open_camp_page(kind, &mut item_page, &mut pages);
                                        camp.set_busy(job.clone());
                                        ctl.open_camp(camp, now_show);
                                        sync_if_old(&mut ctl, &mut job, &job_tx);
                                    }
                                    _ => {}
                                }
                                last_screen = ctl.screen;
                                screen_entered_at = now_show;
                            }
                            kept = None;
                            wipe = (ctl.policy.motion_mode() != MotionMode::Reduced).then(|| Wipe::new(WipeKind::Open, Instant::now()));
                            unseen = wipe.is_some();
                        }
                        Err(e) => eprintln!("p3r-daemon: cannot show: {e}"),
                    }
                }
                Action::Hide => {
                    close_menu!(true);
                }
                Action::OpenSkill => {
                    apps = load_apps(&cfg);
                    ctl.open_skill(build_skill_state(&apps, &rec_path, &skill_data), Instant::now());
                }
                Action::Launch(id) => {
                    let result = match apps.iter().find(|a| a.id == id) {
                        Some(a) => p3r_actions::launch::launch(a)
                            .map_err(|e| format!("Could not start {}: {e}", a.name)),
                        None => Err(format!("{id} is no longer installed")),
                    };
                    if result.is_ok() {
                        let mut r = Recents::load(&rec_path);
                        r.record(
                            &id,
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0),
                        );
                        if let Err(e) = r.save() {
                            eprintln!("p3r-daemon: cannot save recents: {e}");
                        }
                    }
                    if ctl.finish_launch(result, Instant::now()) == Action::Hide {
                        close_menu!(true);
                    }
                }
                Action::OpenSystem => {
                    ctl.open_system(Instant::now());
                }
                Action::OpenConfig(group) => {
                    ctl.open_config(group, read_desk(&settings_path), Instant::now());
                    ctl.enter_config(group);
                }
                Action::OpenShortcuts => {
                    ctl.open_shortcuts();
                }
                Action::SetKey(id, keys) => {
                    let said = match keys {
                        Some(k) => set_key(&settings_path, id, &k),
                        None => reset_key(&settings_path, id),
                    };
                    ctl.keys.set_rows(key_rows(&settings_path));
                    ctl.told_key(said, Instant::now());
                }
                Action::OpenCamp(kind) => {
                    let mut camp = open_camp_page(kind, &mut item_page, &mut pages);
                    camp.set_busy(job.clone());
                    ctl.open_camp(camp, Instant::now());
                    sync_if_old(&mut ctl, &mut job, &job_tx);
                }
                // A search must not keep a connection waiting, so it does not count as the one slow command.
                Action::RunCamp(CampCommand::Refresh { rescan_wifi: true }) if ctl.screen == Screen::Camp(CampScreenKind::Commu) => {
                    link_watch.ask();
                    if let Some(camp) = ctl.camp.as_mut() {
                        camp.set_scanning(true);
                    }
                    ctl.policy.mark_dirty();
                }
                Action::RunCamp(cmd) if cmd.is_slow() => start_job(cmd, &mut ctl, &mut job, &job_tx),
                Action::RunCamp(cmd) if mixer.take(&cmd) => {
                    if let Some(camp) = ctl.camp.as_mut() {
                        camp.expect_sound(&cmd);
                    }
                    let _ = ctl.finish_action(Ok(()), false, Instant::now());
                }
                Action::RunCamp(CampCommand::Refresh { rescan_wifi: false }) => {
                    match ctl.camp.as_ref().map(|c| c.kind()) {
                        Some(CampScreenKind::Item) => drop(item_page.open(Duration::ZERO)),
                        Some(kind) => pages.ask(kind),
                        None => {}
                    }
                    let _ = ctl.finish_action(Ok(()), false, Instant::now());
                }
                Action::RunCamp(cmd) if ctl.camp.as_ref().is_some_and(|c| pages.take(c.kind(), &cmd)) => {
                    if let Some(camp) = ctl.camp.as_mut() {
                        camp.expect_change(&cmd);
                    }
                    let _ = ctl.finish_action(Ok(()), false, Instant::now());
                }
                Action::RunCamp(cmd) if keeper_runs(&mut keeper, &cmd, &mut ctl) => {}
                Action::RunCamp(cmd) => {
                    let kind = ctl.camp.as_ref().map(|c| c.kind());
                    let (res, hide_on_ok, rescan_wifi) =
                        execute_camp_command(&cmd);
                    if !hide_on_ok {
                        if let (Some(k), Some(camp_state)) = (kind, ctl.camp.as_mut()) {
                            camp_state.update_snapshot(read_camp_snapshot(k, rescan_wifi));
                        }
                    }
                    if ctl.finish_action(res, hide_on_ok, Instant::now()) == Action::Hide {
                        close_menu!(true);
                    }
                }
                Action::ToggleOverview => {
                    let res = OsRunner
                        .run("niri", &["msg", "action", "toggle-overview"])
                        .map(|_| ())
                        .map_err(|e| e.to_string());
                    if ctl.finish_action(res, true, Instant::now()) == Action::Hide {
                        close_menu!(false);
                    }
                }
                Action::ExecutePower(power) => {
                    let res = run_power_action(power, &OsRunner).map_err(|e| e.to_string());
                    if ctl.finish_action(res, true, Instant::now()) == Action::Hide {
                        close_menu!(false);
                    }
                }
                Action::RunConfig(ConfigCommand::Set(id, _)) => {
                    let Some(desk) = ctl.config.as_ref().map(|c| c.desk().clone()) else { continue };
                    let res = desk.keep(id, &settings_path, &OsRunner);
                    match (&res, id) {
                        // What was not kept is not shown either.
                        (Err(_), _) => {
                            audio.set_percent(load_menu_sound(&settings_path));
                            if let Some(c) = ctl.config.as_mut() {
                                c.set_desk(read_desk(&settings_path));
                            }
                        }
                        (_, Id::Motion) => ctl.policy.set_motion_mode(desk.motion()),
                        (_, Id::NightOn | Id::Warmth | Id::WarmFrom | Id::WarmUntil) => keeper.ask(Chore::Night),
                        _ if Group::Pointer.has(id) || Group::Keyboard.has(id) => keeper.ask(Chore::Input),
                        _ => {}
                    }
                    let _ = ctl.finish_action(res, false, Instant::now());
                }
                Action::None => {}
            }
        }
        drain_cues(&mut ctl, audio.as_ref());
        if ctl.take_ime_reset() {
            wl.reset_ime();
        }

        let focus = wl.has_keyboard_focus();
        let ime_active = ime_should_be_active(ctl.is_visible(), focus, ctl.screen);
        let ime_rect = ime_active.then(|| {
            let out = wl.physical_size().unwrap_or((1920, 1080));
            skill_cursor_rect(fit_viewport(out), wl.scale())
        });
        wl.sync_ime(ime_active, ime_rect);
        if had_actions || had_ime_events || focus != last_focus {
            last_focus = focus;
            write_stats(
                &cfg.stats_file,
                &device,
                frames_total,
                &ctl,
                wl.has_keyboard_focus(),
                &fallback_chars,
            );
        }

        // Draw only when the policy says so.
        let now = Instant::now();
        if ctl.screen != last_screen {
            if let (true, true, Some(t)) = (ctl.is_visible() && !last_items.is_empty(), ctl.policy.motion_mode() != MotionMode::Reduced, present.as_ref()) {
                let out = t.extent();
                kept_count += 1;
                // The picture may itself show the one kept before, which goes only afterwards.
                match renderer.keep_ui(KEPT_ID_BASE + kept_count % 2, out.0, out.1, &last_items) {
                    Ok(k) => {
                        kept = Some(k);
                        wipe = Some(Wipe::new(WipeKind::between(last_screen, ctl.screen), Instant::now()));
                        unseen = true;
                    }
                    Err(e) => eprintln!("p3r-daemon: screen changes without a wipe: {e}"),
                }
            }
            if ctl.screen == Screen::Root {
                if matches!(
                    last_screen,
                    Screen::Config
                        | Screen::System
                        | Screen::Camp(CampScreenKind::Equip | CampScreenKind::Status | CampScreenKind::Commu)
                ) {
                    // It asks NetworkManager, which the picture does not wait for.
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || tx.send(read_status_badge(Path::new("/sys"), &OsRunner)));
                    badge_read = Some(rx);
                }
                root_initial_enter = false;
                root_last_selection = ctl.selection;
                root_selected_at = now;
            }
            let entered = system_clock.entered(last_screen, ctl.screen, screen_entered_at, now);
            last_screen = ctl.screen;
            // Behind the drops that lead back, Makoto already hangs in place, as in the game.
            let there = if ctl.screen == Screen::Root { stage.steady_elapsed(Screen::Root) } else { 0.0 };
            screen_entered_at = entered.checked_sub(Duration::from_secs_f32(there)).unwrap_or(entered);
        }
        if ctl.screen == Screen::Root && ctl.selection != root_last_selection {
            root_last_selection = ctl.selection;
            root_selected_at = now;
        }
        ctl.expire(now);
        if let Some(read) = badge_read.as_ref().map(|rx| rx.try_recv()) {
            if read != Err(std::sync::mpsc::TryRecvError::Empty) {
                badge_read = None;
            }
            if let Ok(badge) = read {
                sys_params.day = badge.day();
                status_badge = RootStatusText { primary: badge.clock_line, secondary: badge.telemetry_line };
                ctl.policy.mark_dirty();
            }
        }
        while let Some(news) = pages.poll() {
            match news {
                News::Page(kind, snapshot) => {
                    // A volume or brightness on its way is newer than what was read.
                    let newer = kind == CampScreenKind::Equip && (mixer.is_waiting() || keeper.is_waiting());
                    if let Some(camp) = ctl.camp.as_mut().filter(|c| c.kind() == kind && !newer && *c.snapshot() != snapshot) {
                        camp.update_live(snapshot);
                        ctl.policy.mark_dirty();
                    }
                }
                News::Acted(Err(e)) => {
                    eprintln!("p3r-daemon: {e}");
                    if ctl.is_visible() {
                        let _ = ctl.finish_action(Err(e), false, now);
                        drain_cues(&mut ctl, audio.as_ref());
                    }
                }
                News::Acted(Ok(())) => {}
            }
        }
        while let Some((result, sound)) = mixer.poll() {
            if let Err(e) = &result {
                eprintln!("p3r-daemon: sound: {e}");
            }
            if let (true, Some(camp), Some(sound)) = (ctl.is_visible(), ctl.camp.as_mut(), sound) {
                camp.set_sound(sound);
                pages.keep(CampScreenKind::Equip, camp.snapshot(), now);
                ctl.policy.mark_dirty();
            }
            if result.is_err() && ctl.is_visible() {
                let _ = ctl.finish_action(result, false, now);
                drain_cues(&mut ctl, audio.as_ref());
            }
        }
        while let Some((result, display)) = keeper.poll() {
            if let Err(e) = &result {
                eprintln!("p3r-daemon: screens: {e}");
            }
            if let (true, true, Err(e)) = (ctl.is_visible(), ctl.config.is_some(), &result) {
                if let Some(c) = ctl.config.as_mut() {
                    c.set_desk(read_desk(&settings_path));
                }
                let _ = ctl.finish_action(Err(e.clone()), false, now);
                drain_cues(&mut ctl, audio.as_ref());
            } else if ctl.is_visible() && ctl.camp.is_some() {
                // While more is on its way, the page knows better than the screens.
                if let (Some(d), false, Some(camp)) = (display, keeper.is_waiting(), ctl.camp.as_mut()) {
                    camp.set_display(d);
                    pages.keep(camp.kind(), camp.snapshot(), now);
                    ctl.policy.mark_dirty();
                }
                if result.is_err() {
                    let _ = ctl.finish_action(result, false, now);
                    drain_cues(&mut ctl, audio.as_ref());
                }
            }
        }
        // The previews of Config: what is playing, and whether the screens are warm already.
        let hears = ctl.is_visible() && ctl.config.as_ref().is_some_and(|c| c.in_detail() && c.selected_group() == Group::Sound);
        if !hears {
            listener_of_sound = None;
        } else if listener_of_sound.is_none() {
            listener_of_sound = Some((may_listen.then(|| crate::listen::Listener::start().map_err(|e| eprintln!("p3r-daemon: {e}")).ok()).flatten(), now));
        }
        if let Some(c) = ctl.config.as_mut() {
            let mut live = c.live.clone();
            live.warmed = keeper.warmed();
            if let Some((Some(l), looked)) = listener_of_sound.as_mut().filter(|l| now >= l.1 + HEAR) {
                live.heard = l.heard();
                *looked = now;
            }
            if live != c.live {
                c.live = live;
                ctl.policy.mark_dirty();
            }
        }
        let trial = keeper.seconds_left(now);
        if trial == Some(0) || trial.is_some() && !ctl.is_visible() {
            if let Err(e) = keeper.take_back(&OsRunner) {
                eprintln!("p3r-daemon: screens: {e}");
            }
            refresh_displays(&mut ctl);
        }
        let trial = keeper.seconds_left(now);
        if let Some(camp) = ctl.camp.as_mut().filter(|c| c.trial() != trial) {
            camp.set_trial(trial);
            ctl.policy.mark_dirty();
        }
        if let Ok(done) = job_rx.try_recv() {
            let cmd = job.take();
            let mut told = false;
            if let Some(camp) = ctl.camp.as_mut() {
                camp.set_busy(None);
                told = cmd.is_some_and(|c| camp.finish(&c, &done.result));
                if let (true, Some(snap)) = (Some(camp.kind()) == done.kind, done.snapshot) {
                    camp.update_live(snap);
                    pages.keep(camp.kind(), camp.snapshot(), now);
                }
            }
            if ctl.is_visible() {
                if told && matches!(ctl.screen, Screen::Camp(_)) {
                    ctl.told_by_page(done.result.is_ok());
                } else {
                    let _ = ctl.finish_action(done.result, false, now);
                }
                drain_cues(&mut ctl, audio.as_ref());
            }
        }
        let on_links = ctl.is_visible() && ctl.screen == Screen::Camp(CampScreenKind::Commu);
        if let Some(links) = link_watch.tick(on_links, job.is_some(), now) {
            if let Some(camp) = ctl.camp.as_mut() {
                let before = camp.snapshot().clone();
                let searched = !link_watch.is_searching();
                camp.set_scanning(!searched);
                camp.update_live(CampSnapshot::Commu(links));
                pages.keep(CampScreenKind::Commu, camp.snapshot(), now);
                if *camp.snapshot() != before || searched {
                    ctl.policy.mark_dirty();
                }
            }
        }
        if let Some(lists) = item_page.poll() {
            if let Some(camp) = ctl.camp.as_mut().filter(|c| c.kind() == CampScreenKind::Item) {
                camp.update_snapshot(CampSnapshot::Item(lists));
                ctl.policy.mark_dirty();
            }
        }
        let on_stats = ctl.is_visible() && ctl.screen == Screen::Camp(CampScreenKind::Status);
        let shown = match ctl.camp.as_ref().map(|c| c.snapshot()) {
            Some(CampSnapshot::Status(s)) if on_stats => Some(s),
            _ => None,
        };
        if let Some(s) = stats_watch.tick(shown, now) {
            if let Some(camp) = ctl.camp.as_mut() {
                camp.update_snapshot(CampSnapshot::Status(s));
                ctl.policy.mark_dirty();
            }
        }
        if let Some(camp) = ctl.camp.as_mut().filter(|_| on_stats) {
            let chosen = camp.selected();
            let was_settled = party.is_settled(chosen);
            party.keep(&wanted(camp.stats(), chosen)).into_iter().for_each(|id| renderer.forget_ui_texture(id));
            let page = camp.stats_mut();
            if page.turns() == 0 {
                stats_moved = (0, screen_entered_at);
            } else if stats_moved.0 != page.turns() {
                stats_moved = (page.turns(), now);
                ctl.policy.animate_until(now + Duration::from_secs_f32(page.moved().seconds()));
            }
            if page.readings() == 0 {
                stats_read.0 = 0;
            } else if stats_read.0 != page.readings() {
                stats_read = (page.readings(), now);
                ctl.policy.animate_until(now + Duration::from_secs_f32(p3r_ui::stats::EASE));
            }
            // The grey stays on the glass until the portrait behind it is there.
            let wait = Duration::from_secs_f32(page.moved().waits_at().unwrap_or(0.0));
            if page.on_card() && page.moved().waits_at().is_some() && !party.is_settled(chosen) && now.saturating_duration_since(stats_moved.1) > wait {
                stats_moved.1 = now - wait;
            } else if !was_settled && page.on_card() {
                ctl.policy.animate_until(now + Duration::from_secs_f32(page.moved().seconds()));
            }
        } else if let Some(camp) = ctl.camp.as_ref().filter(|_| ctl.is_visible() && ctl.screen == Screen::Camp(CampScreenKind::Commu)) {
            let who = wanted_links(camp);
            let was_settled = who.first().is_none_or(|w| party.is_settled(*w));
            party.keep(&who).into_iter().for_each(|id| renderer.forget_ui_texture(id));
            if !was_settled && party.is_settled(who[0]) {
                ctl.policy.mark_dirty();
            }
        } else {
            party.keep(&[]).into_iter().for_each(|id| renderer.forget_ui_texture(id));
        }
        let large = ctl.camp.as_ref().filter(|c| ctl.is_visible() && c.detail().is_open()).and_then(|c| c.chosen_window()).map(|w| (w.id, w.pid));
        if let Some(reading) = program_watch.tick(large, now) {
            if let Some(camp) = ctl.camp.as_mut() {
                camp.detail_mut().read(reading);
                ctl.policy.mark_dirty();
            }
        }
        let unit = ctl.camp.as_ref().filter(|_| ctl.is_visible()).and_then(|c| c.shown_thing()).and_then(|t| match t {
            p3r_ui::thing::Thing::Service(unit) => Some(unit),
            _ => None,
        });
        if let (Some(facts), Some(camp)) = (service_watch.tick(unit.as_deref(), now), ctl.camp.as_mut()) {
            camp.detail_mut().heard(facts);
            ctl.policy.mark_dirty();
        }
        {
            let want = ctl.camp.as_ref().filter(|_| ctl.is_visible()).and_then(|c| c.shown_thing());
            // So many pixels as the screen has for it.
            let k = present.as_ref().map_or(1.0, |t| fit_viewport(t.extent())[2] / 1920.0);
            let told = ctl.camp.as_ref().is_some_and(|c| c.detail().look.is_some());
            let (old, news) = preview.tick(want, told, [(p3r_ui::FRAME[2] * k) as u32, (p3r_ui::FRAME[3] * k) as u32], now);
            old.into_iter().for_each(|id| renderer.forget_ui_texture(id));
            if let (Some(n), Some(c)) = (news, ctl.camp.as_mut()) {
                c.detail_mut().saw(n.look, n.size.map(|s| s.map(|v| v as f32 / k)));
                ctl.policy.mark_dirty();
            }
        }
        if let Some(n) = ctl.camp.as_ref().map(|c| c.equipped()).filter(|n| *n != equipped.0) {
            equipped = (n, now);
            if n > 0 {
                ctl.policy.animate_until(now + Duration::from_secs_f32(p3r_ui::FLASH_SECONDS));
            }
        }
        if let Some(camp) = ctl.camp.as_mut().filter(|c| matches!(c.kind(), CampScreenKind::Persona | CampScreenKind::Commu | CampScreenKind::Equip | CampScreenKind::Item | CampScreenKind::Quest)) {
            let arcana = camp.chosen_window().and_then(|w| guests.arcana_of(&w.app_id));
            let d = camp.detail_mut();
            d.arcana = arcana;
            if d.turns() == 0 {
                (detail_moved, detail_read) = ((0, now), (0, now));
            } else if detail_moved.0 != d.turns() {
                detail_moved = (d.turns(), now);
                if d.moved() == p3r_ui::detail::Move::Open {
                    detail_opened = now;
                }
                ctl.policy.animate_until(now + Duration::from_secs_f32(d.moved().seconds()));
            }
            if detail_read.0 != d.readings() {
                detail_read = (d.readings(), now);
                ctl.policy.animate_until(now + Duration::from_secs_f32(0.5));
            }
        }
        match light_rx.try_recv() {
            Ok(Ok(mut l)) => {
                backdrop_pass.set_water_light(&l.water).map_err(|e| AppError::Render(e.to_string()))?;
                l.water.rgba8 = Vec::new(); // on the GPU now
                camp_light = Some(l);
            }
            Ok(Err(e)) => eprintln!("p3r-daemon: no sunlight and shards in the menu, run scripts/install-assets.sh: {e}"),
            Err(_) => {}
        }
        if let Some(old) = icons.take() {
            renderer.forget_ui_texture(ICONS_ID_BASE + old);
            ctl.policy.mark_dirty();
        }
        let on_page = ctl.is_visible() && ctl.screen == Screen::Camp(CampScreenKind::Persona);
        if guests.turn(on_page, ctl.camp.as_ref().and_then(program_of), now) == Turn::Other {
            hero_pass.set_guest(guests.assets()).map_err(|e| AppError::Render(e.to_string()))?;
            guests.old_words().for_each(|id| renderer.forget_ui_texture(id));
            if let Some(t) = guests.moving_until() {
                ctl.policy.animate_until(t);
            }
            ctl.policy.mark_dirty();
        }
        if let (true, Some(w)) = (unseen, wipe.as_mut()) {
            w.start = now;
            if w.kind == WipeKind::Open {
                screen_entered_at = now;
            }
        }
        if let Some(w) = wipe {
            if now >= w.end() {
                wipe = None;
                ctl.policy.mark_dirty();
            } else {
                ctl.policy.animate_until(w.end());
            }
        }
        ctl.policy.set_refresh(wl.refresh_mhz());
        if ctl.policy.due(now) {
            if let (Some(t), Some((snap_id, snap_tex))) = (present.as_mut(), snapshot.as_ref()) {
                let mut attempt = 0;
                let mut scrolling = false;
                let bg_time = now.saturating_duration_since(overlay_shown_at).as_secs_f32();
                // The menu slept (Balanced): the scene goes on from where it stood instead of jumping ahead.
                let slept = now.saturating_duration_since(last_drawn);
                if last_drawn > screen_entered_at && slept > Duration::from_millis(400) {
                    screen_entered_at += slept;
                }
                let since_last = now.saturating_duration_since(last_drawn).as_secs_f32();
                last_drawn = now;
                let hero_elapsed = if ctl.policy.motion_mode() == MotionMode::Reduced {
                    stage.steady_elapsed(ctl.screen)
                } else {
                    now.saturating_duration_since(screen_entered_at).as_secs_f32()
                };
                let (clip, clip_t, mut hero_cam, hero_look, mask_id, mask_tex) =
                    stage.pose_for(ctl.screen, hero_elapsed);
                let (mut clip, mut clip_t) = (clip, clip_t);
                let result = loop {
                    let out = t.extent();
                    let vp = fit_viewport(out);
                    let mut items = Vec::new();
                    push_m7_backdrop(
                        &mut backdrop_pass,
                        Some(*snap_id),
                        snap_tex,
                        &white,
                        out,
                        bg_time,
                        water_surface(ctl.screen),
                        live,
                        &mut items,
                    )?;
                    let still = ctl.policy.motion_mode() == MotionMode::Reduced;
                    if keys_moved.0 != ctl.keys.turns() {
                        keys_moved = (ctl.keys.turns(), now);
                        ctl.policy.animate_until(now + Duration::from_millis(400));
                    }
                    ctl.keys.age = if still { p3r_ui::keys::AT_REST } else { now.duration_since(keys_moved.1).as_secs_f32() };
                    if let Some(c) = ctl.config.as_mut() {
                        if config_moved.0 != c.turns() {
                            config_moved = (c.turns(), now);
                        }
                        // The first frame after a rest is no long step.
                        c.slide(if still { p3r_ui::config::AT_REST } else { since_last.min(0.05) });
                        c.age = if still { p3r_ui::config::AT_REST } else { now.duration_since(config_moved.1).as_secs_f32() };
                    }
                    if let Some(c) = ctl.camp.as_mut().filter(|_| ctl.screen == Screen::Camp(CampScreenKind::Status)) {
                        let since = |t: Instant| if still { p3r_ui::stats::AT_REST } else { now.saturating_duration_since(t).as_secs_f32() };
                        let (age, read_age) = (since(stats_moved.1), since(stats_read.1));
                        (c.stats_mut().age, c.stats_mut().read_age) = (age, read_age);
                        hero_cam.face = glass_face(c);
                    }
                    if let Some(c) = ctl.camp.as_mut() {
                        let since = |t: Instant| if still { p3r_ui::detail::AT_REST } else { now.saturating_duration_since(t).as_secs_f32() };
                        let arcana = link_fronts(c);
                        c.equipped_age = if c.equipped() == 0 { p3r_ui::detail::AT_REST } else { since(equipped.1) };
                        let d = c.detail_mut();
                        (d.age, d.read_age) = (since(detail_moved.1), since(detail_read.1));
                        d.open_for = (d.is_open() && !still).then(|| since(detail_opened));
                        if ctl.screen == Screen::Camp(CampScreenKind::Commu) {
                            if let Some((c, t, card)) = stage.link_pose(d, arcana, since(detail_opened)) {
                                (clip, clip_t) = (c, t);
                                hero_cam.card = card.or(hero_cam.card);
                            }
                        }
                    }
                    let banner = ctl.banner(now);
                    let still = ctl.policy.motion_mode() == MotionMode::Reduced;
                    let glass = |on| camp_light.as_ref().map(|l| l.shard_items(ctl.screen, on, hero_elapsed, still, vp)).unwrap_or_default();
                    items.extend(glass(ShardOn::Water));
                    if let Some(l) = &camp_light {
                        hero_pass.set_glass(&l.sheet).map_err(|e| AppError::Render(e.to_string()))?;
                        hero_pass.set_window(Some(l.window(ctl.screen, hero_elapsed, still, vp, out)));
                    }
                    let specs = match ctl.screen {
                        Screen::Root => {
                            let root_clock = if ctl.policy.motion_mode() == MotionMode::Reduced {
                                RootAnimClock::steady()
                            } else {
                                RootAnimClock {
                                    is_initial_enter: root_initial_enter,
                                    elapsed_enter_sec: now
                                        .saturating_duration_since(screen_entered_at)
                                        .as_secs_f32(),
                                    elapsed_select_sec: now
                                        .saturating_duration_since(root_selected_at)
                                        .as_secs_f32(),
                                }
                            };
                            let (pre_hero, post_hero, root_specs) = build_root_vfx_layers(
                                &data,
                                &spr,
                                &root_vfx,
                                ctl.selection,
                                &root_clock,
                                &status_badge,
                                banner,
                                &white,
                                vp,
                            )?;
                            items.extend(pre_hero);
                            items.extend(glass(ShardOn::Shapes));
                            push_m7_hero(
                                &backdrop_pass,
                                &mut hero_pass,
                                &stage,
                                &white,
                                out,
                                hero_style(ctl.screen),
                                clip,
                                clip_t,
                                &hero_cam,
                                hero_look,
                                mask_id,
                                mask_tex,
                                &mut items,
                            )?;
                            items.extend(post_hero);
                            Some(root_specs)
                        }
                        Screen::Skill => {
                            let Some(sk) = ctl.skill.as_ref() else {
                                break Err(PresentError::Other("skill screen without state".into()));
                            };
                            skill_data.crosshair.anchor = project_evoker_canvas(
                                &hero_pass,
                                &stage,
                                clip,
                                clip_t,
                                &hero_cam,
                                out,
                                vp,
                            )
                            .unwrap_or_else(|| placeholder_crosshair(&skill_data.param).anchor);
                            // First, so that the GPU draws him while the page is put together.
                            let mut his = Vec::new();
                            push_m7_hero(
                                &backdrop_pass,
                                &mut hero_pass,
                                &stage,
                                &white,
                                out,
                                hero_style(ctl.screen),
                                clip,
                                clip_t,
                                &hero_cam,
                                hero_look,
                                mask_id,
                                mask_tex,
                                &mut his,
                            )?;
                            let (clock, _) = ctl.skill_time(now);
                            let l = build_skill_items(sk, &skill_data, &data.plg, &sheet, &icons.sheet, clock, banner, &white, vp)?;
                            items.extend(l.under);
                            items.extend(glass(ShardOn::Shapes));
                            items.extend(his);
                            items.extend(l.over);
                            Some(l.specs)
                        }
                        Screen::System | Screen::Config | Screen::Shortcuts | Screen::Camp(_) => {
                            let missing = |what: &str| PresentError::Other(format!("{what} screen without state"));
                            // First, so that the GPU draws him while the page is put together.
                            let card = ctl.screen == Screen::Camp(CampScreenKind::Status) && ctl.camp.as_ref().is_some_and(|c| c.stats().shows_card());
                            let mut his = Vec::new();
                            if card {
                                // The portrait has his place.
                            } else if guests.takes_the_stage() {
                                guests.draw(&mut hero_pass, &white, out, now, still, ctl.camp.as_ref().map_or(0.0, |c| c.detail().nearness()), &mut his)?;
                            } else {
                                push_m7_hero(
                                    &backdrop_pass,
                                    &mut hero_pass,
                                    &stage,
                                    &white,
                                    out,
                                    hero_style(ctl.screen),
                                    clip,
                                    clip_t,
                                    &hero_cam,
                                    hero_look,
                                    mask_id,
                                    mask_tex,
                                    &mut his,
                                )?;
                            }
                            stand_aside(&mut his, ctl.config.as_ref().filter(|_| ctl.screen == Screen::Config).map_or(0.0, p3r_ui::ConfigState::openness), vp);
                            let l = match ctl.screen {
                                Screen::System => {
                                    let Some(sys) = ctl.system.as_ref() else { break Err(missing("system")) };
                                    sys_params.elapsed = hero_elapsed;
                                    sys_params.hand = project_raised_hand(&hero_pass, &stage, clip, clip_t, &hero_cam, out, vp);
                                    build_system_items(sys, &system_data, &sys_params, &sheet, &icons.sheet, banner, &white, vp)?
                                }
                                Screen::Config => {
                                    let Some(cfg_state) = ctl.config.as_ref() else { break Err(missing("config")) };
                                    build_config_items(cfg_state, &data.plg, classroom.as_ref(), &sheet, &icons.sheet, banner, &white, vp)?
                                }
                                Screen::Shortcuts => build_shortcuts_items(&ctl.keys, &data.plg, &sheet, &icons.sheet, banner, &white, vp)?,
                                _ => {
                                    let Some(camp_state) = ctl.camp.as_ref() else { break Err(missing("camp")) };
                                    build_camp_items(camp_state, &data.plg, &sheet, &icons.sheet, banner, Some(&party), preview.picture(), &white, vp)?
                                }
                            };
                            let mut under = l.under;
                            put_under_people(&mut under, l.people, &mut his, ctl.screen);
                            items.extend(under);
                            if !card {
                                items.extend(glass(ShardOn::Shapes));
                            }
                            items.extend(his);
                            items.extend(l.over);
                            Some(l.specs)
                        }
                    };
                    if let Some(specs) = specs {
                        let (text_item, report) =
                            fonts.build(&specs).map_err(|e| AppError::Render(e.to_string()))?;
                        items.extend(text_item);
                        scrolling = report.scrolling > 0;
                        for c in report.fallback_chars {
                            if !fallback_chars.contains(c) {
                                fallback_chars.push(c);
                                eprintln!(
                                    "p3r-daemon: no game font has {c:?} (U+{:04X}); drawn from a system font",
                                    c as u32
                                );
                            }
                        }
                        if let Some(old) = atlas_id.replace(fonts.atlas_texture_id()) {
                            if old != fonts.atlas_texture_id() {
                                renderer.forget_ui_texture(old);
                            }
                        }
                    }
                    if let Some(w) = &wipe {
                        items.extend(w.items(now, out, &wipe_art, &white, kept.as_ref().map(KeptUi::id)));
                    }
                    wl.set_opaque(!wipe.is_some_and(|w| w.kind.shows_desktop()));
                    let r = t.draw_and_present(
                        [out.0 as f32, out.1 as f32],
                        [0.0, 0.0, out.0 as f32, out.1 as f32],
                        [0.0, 0.0, 0.0, 1.0],
                        &items,
                    );
                    last_items = items;
                    if matches!(r, Err(PresentError::OutOfDate)) && attempt < 2 {
                        attempt += 1;
                        let (w, h) = wl.physical_size().unwrap_or(out);
                        match t.resize(w, h) {
                            Ok(()) => continue,
                            Err(e) if is_surface_lost_error(&e) => break Err(PresentError::Lost),
                            Err(e) => return Err(AppError::Render(e.to_string())),
                        }
                    }
                    break r;
                };
                match result {
                    Ok(()) => {
                        if wipe.is_none() {
                            kept = None;
                        }
                        frames_total += 1;
                        let done = Instant::now();
                        if let (true, Some(w)) = (std::mem::take(&mut unseen), wipe.as_mut()) {
                            w.start = done;
                            if w.kind == WipeKind::Open {
                                screen_entered_at = done;
                            }
                        }
                        // The deadline test uses the time the scene was built: a banner whose deadline passed while
                        // this frame was being drawn still needs the frame that erases it.
                        ctl.policy.after_frame(now, done, done.saturating_duration_since(now).saturating_sub(t.waited));
                        if scrolling {
                            // Measured from the end of the frame: a slow present must not let the deadline lapse.
                            ctl.policy.animate_until(done + Duration::from_millis(100));
                        }
                        write_stats(
                            &cfg.stats_file,
                            &device,
                            frames_total,
                            &ctl,
                            wl.has_keyboard_focus(),
                            &fallback_chars,
                        );
                    }
                    Err(PresentError::Lost) => {
                        unmap!();
                        ctl.surface_closed();
                        drain_cues(&mut ctl, audio.as_ref());
                    }
                    Err(PresentError::OutOfDate) => ctl.policy.mark_dirty(),
                    // Nothing free yet: the frame stays wanted and is retried after the events below are served.
                    Err(PresentError::NotReady) => {}
                    Err(e) => return Err(AppError::Render(e.to_string())),
                }
            } else {
                // Wanted a frame but cannot draw one: leave no invisible overlay holding the keyboard.
                unmap!();
                ctl.surface_closed();
                drain_cues(&mut ctl, audio.as_ref());
            }
        }

        if let Some(w) = closing.filter(|_| closing_drawn.elapsed() >= ctl.policy.full_interval()) {
            let now = Instant::now();
            closing_drawn = now;
            wl.set_opaque(false);
            let drawn = match present.as_mut() {
                Some(t) if now < w.end() => {
                    let out = t.extent();
                    let mut items = last_items.clone();
                    items.extend(w.items(now, out, &wipe_art, &white, None));
                    let size = [out.0 as f32, out.1 as f32];
                    t.draw_and_present(size, [0.0, 0.0, size[0], size[1]], [0.0, 0.0, 0.0, 1.0], &items)
                }
                _ => Err(PresentError::Lost),
            };
            if !matches!(drawn, Ok(()) | Err(PresentError::NotReady)) {
                unmap!();
            }
        }

        let now = Instant::now();
        let closing_wake = closing.is_some().then(|| ctl.policy.full_interval().saturating_sub(closing_drawn.elapsed()));
        let repeat_wake = if ctl.is_visible() {
            wl.next_repeat_timeout(now)
        } else {
            None
        };
        // Nothing else wakes the loop when the pictures are ready.
        let icons_wake = (badge_read.is_some() || icons.is_waiting() || guests.is_waiting() || item_page.is_waiting() || party.is_waiting() || preview.is_waiting()).then_some(Duration::from_millis(30));
        let hear_wake = listener_of_sound.as_ref().filter(|l| l.0.is_some()).map(|l| (l.1 + HEAR).saturating_duration_since(now));
        let job_wake = (job.is_some() || keeper.is_waiting() || mixer.is_waiting() || pages.is_waiting() || keeper.seconds_left(now).is_some()).then_some(Duration::from_millis(100));
        let timeout = opt_min(opt_min(ctl.policy.next_wake(now), opt_min(repeat_wake, closing_wake)), opt_min(opt_min(icons_wake, job_wake), opt_min(opt_min(link_watch.wake(now), opt_min(stats_watch.wake(now), opt_min(program_watch.wake(now), service_watch.wake(now)))), hear_wake)));
        wl.wait(Some(listener.as_raw_fd()), timeout)?;
    }
}

fn forget_backdrop(renderer: &Renderer, snapshot: &mut Option<(u64, Arc<Texture>)>) {
    if let Some((id, _)) = snapshot.take() {
        renderer.forget_ui_texture(id);
    }
}

fn skill_cursor_rect(viewport: [f32; 4], scale: f32) -> (i32, i32, i32, i32) {
    let [x0, y0] = to_output([1110.0, 75.0], viewport);
    let [x1, y1] = to_output([1830.0, 120.0], viewport);
    let s = scale.max(0.1);
    (
        (x0 / s).round() as i32,
        (y0 / s).round() as i32,
        ((x1 - x0) / s).round().max(1.0) as i32,
        ((y1 - y0) / s).round().max(1.0) as i32,
    )
}

fn should_skip_keys_for_pending_actions(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|a| matches!(a, Action::Hide | Action::Quit))
}

fn opt_min(a: Option<Duration>, b: Option<Duration>) -> Option<Duration> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

fn is_surface_lost_error(err: &p3r_render::RenderError) -> bool {
    matches!(err, p3r_render::RenderError::Vulkan(msg) if msg.contains("SURFACE_LOST"))
}

fn drain_cues(ctl: &mut Controller, audio: &dyn CuePlayer) {
    for cue in ctl.take_cues() {
        audio.play(cue);
    }
}

/// Deep P3R navy fallback backdrop used if compositor screencopy fails or is refused.
pub fn fallback_backdrop() -> SnapshotImage {
    let px = [9u8, 18, 48, 255];
    SnapshotImage {
        width: 2,
        height: 2,
        rgba: [px, px, px, px].concat(),
    }
}

/// Opens the overlay and says what stands in the water: the screen as it is now, or the wallpaper if that is chosen and
/// the shell left it. The flag tells that it is the screen.
fn show<'r>(
    wl: &mut Wl,
    renderer: &'r Renderer,
    wallpapers: &mut Wallpapers,
    backdrop: MenuBackdrop,
) -> Result<(Arc<Texture>, bool, PresentTarget<'r>), AppError> {
    let wallpaper = match backdrop {
        MenuBackdrop::Screen => None,
        MenuBackdrop::Wallpaper => wl.next_output().and_then(|(name, size)| wallpapers.load(&name, size)),
    };
    let live = wallpaper.is_none();
    let snap = match wallpaper.map_or_else(|| wl.snapshot().map(snapshot_texture), Ok) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("p3r-daemon: screencopy snapshot failed ({e}); using P3R navy fallback backdrop");
            snapshot_texture(fallback_backdrop())
        }
    };
    let _ = wl.show()?;
    let (w, h) = wl.physical_size().ok_or(SurfaceError::Closed)?;
    let surface = wl.surface_ptr().ok_or(SurfaceError::Closed)?;
    // SAFETY: both pointers are live as long as `wl` keeps the surface, and the caller drops the target
    // before hiding it.
    let target = unsafe { renderer.present_target(wl.display_ptr(), surface, w, h) }.map_err(|e| AppError::Render(e.to_string()));
    match target {
        Ok(t) => Ok((snap, live, t)),
        Err(e) => {
            wl.hide();
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_fits_inside_and_is_centred() {
        assert_eq!(fit_viewport((1920, 1080)), [0.0, 0.0, 1920.0, 1080.0]);
        let wide = fit_viewport((2560, 1080));
        assert_eq!(wide, [320.0, 0.0, 1920.0, 1080.0]);
        // Nothing is ever cut off: 16:10, 3:2 and upright screens get room above and below.
        assert_eq!(fit_viewport((1920, 1200)), [0.0, 60.0, 1920.0, 1080.0]);
        let upright = fit_viewport((1080, 1920));
        assert!(upright[0] == 0.0 && upright[2] == 1080.0 && (upright[1] * 2.0 + upright[3] - 1920.0).abs() < 1e-2, "{upright:?}");
    }

    #[test]
    fn backdrop_covers_the_output_and_scene_points_land_inside_the_viewport() {
        let snap = SnapshotImage { width: 2, height: 2, rgba: vec![0; 16] };
        for out in [(1920u32, 1080u32), (2560, 1080), (1920, 1200), (942, 1010)] {
            let item = backdrop_item(&snap, out);
            assert_eq!(item.vertices[0].pos, [0.0, 0.0]);
            assert_eq!(item.vertices[2].pos, [out.0 as f32, out.1 as f32]);
            let vp = fit_viewport(out);
            let (a, b) = (to_output([0.0, 0.0], vp), to_output(CANVAS, vp));
            assert!((a[0] - vp[0]).abs() < 1e-3 && (a[1] - vp[1]).abs() < 1e-3);
            assert!(
                (b[0] - (vp[0] + vp[2])).abs() < 1e-2 && (b[1] - (vp[1] + vp[3])).abs() < 1e-2,
                "{out:?}: {b:?} vs {vp:?}"
            );
            assert!(vp[0] >= 0.0 && vp[1] >= 0.0 && ((vp[0] + vp[2] / 2.0) - out.0 as f32 / 2.0).abs() < 1e-2);
        }
    }

    #[test]
    fn resize_error_surface_lost_closes_overlay_instead_of_crashing() {
        assert!(is_surface_lost_error(&p3r_render::RenderError::Vulkan(
            "ERROR_SURFACE_LOST_KHR".into()
        )));
        assert!(!is_surface_lost_error(&p3r_render::RenderError::Vulkan(
            "swapchain extent (0, 600) has a zero side".into()
        )));
    }

    #[test]
    fn pending_hide_or_quit_skips_queued_keys_in_same_turn() {
        assert!(should_skip_keys_for_pending_actions(&[Action::Hide]));
        assert!(should_skip_keys_for_pending_actions(&[Action::None, Action::Quit]));
        assert!(!should_skip_keys_for_pending_actions(&[]));
        assert!(!should_skip_keys_for_pending_actions(&[Action::Show]));
    }

    #[test]
    fn fallback_backdrop_is_valid_2x2_p3r_navy() {
        let img = fallback_backdrop();
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(img.rgba.len(), 16);
        assert_eq!(&img.rgba[..4], &[9, 18, 48, 255]);
    }
}
