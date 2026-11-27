#![allow(dead_code)]

use crate::hud::{current_moon_phase, local_clock_now, period_label_for_hour, weekday_short};
use crate::loader::CharacterTheme;
use crate::mpris::{format_track_line, MprisState};
use crate::niri::NiriSnapshot;
use crate::power::{PowerSource, QualityTier};
use cosmic_text::{
    Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampTab {
    Root,
    Skill,
    Item,
    Equip,
    Persona,
    Status,
    System,
}

impl CampTab {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "root" | "top" | "main" => Some(Self::Root),
            "skill" | "apps" | "launcher" => Some(Self::Skill),
            "item" | "media" | "clipboard" => Some(Self::Item),
            "equip" | "settings" => Some(Self::Equip),
            "persona" | "hardware" => Some(Self::Persona),
            "status" | "system_status" => Some(Self::Status),
            "system" | "config" => Some(Self::System),
            _ => None,
        }
    }

    pub fn clip_key(self) -> &'static str {
        match self {
            Self::Root | Self::Persona => "top",
            Self::Skill => "skill",
            Self::Item => "item",
            Self::Equip => "equip",
            Self::Status => "status",
            Self::System => "system",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Root => "CAMP",
            Self::Skill => "SKILL",
            Self::Item => "ITEM",
            Self::Equip => "EQUIP",
            Self::Persona => "PERSONA",
            Self::Status => "STATUS",
            Self::System => "SYSTEM",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Root => "COMMAND MENU // MAKOTO BLUE",
            Self::Skill => "APP LAUNCHER & DESKTOP SKILLS",
            Self::Item => "MPRIS AUDIO & CLIPBOARD VAULT",
            Self::Equip => "AUDIO, DISPLAY & RADIO CONTROLS",
            Self::Persona => "ORPHEUS // GPU & 3D RIG TELEMETRY",
            Self::Status => "SYSTEM METRICS & NIRI WORKSPACES",
            Self::System => "SHELL CONFIG & SESSION POWER",
        }
    }
}

pub const ROOT_MENU_ITEMS: [(CampTab, &str, &str); 6] = [
    (CampTab::Skill, "SKILL", "Launch applications"),
    (CampTab::Item, "ITEM", "Media & clipboard"),
    (CampTab::Equip, "EQUIP", "Audio & hardware"),
    (CampTab::Persona, "PERSONA", "3D rig & GPU tier"),
    (CampTab::Status, "STATUS", "Metrics & workspaces"),
    (CampTab::System, "SYSTEM", "Config & power"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopAppEntry {
    pub name: String,
    pub comment: String,
    pub exec: String,
    pub exec_argv: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SystemMetrics {
    pub cpu_pct: u8,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub volume_pct: u8,
    pub muted: bool,
    pub brightness_pct: u8,
    pub wifi_status: String,
    pub bt_status: String,
    pub clipboard_items: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CampUiState {
    pub tab: CampTab,
    pub root_cursor: usize,
    pub list_cursor: usize,
    pub search_query: String,
    pub search_focused: bool,
    pub status_confirm_quit: bool,
    pub quality_tier: QualityTier,
    pub gpu_vendor: String,
    pub adapter_name: String,
    pub power_source: PowerSource,
    pub battery_pct: Option<u8>,
    pub mpris: Option<MprisState>,
    pub niri: Option<NiriSnapshot>,
    pub apps: Vec<DesktopAppEntry>,
    pub metrics: SystemMetrics,
    pub bone_count: usize,
    pub tri_count: usize,
    pub vram_mb: f64,
    pub sfx_enabled: bool,
    pub version: u64,
}

impl CampUiState {
    pub fn new(
        quality_tier: QualityTier,
        gpu_vendor: String,
        adapter_name: String,
        bone_count: usize,
        tri_count: usize,
        vram_mb: f64,
    ) -> Self {
        Self {
            tab: CampTab::Root,
            root_cursor: 0,
            list_cursor: 0,
            search_query: String::new(),
            search_focused: false,
            status_confirm_quit: false,
            quality_tier,
            gpu_vendor,
            adapter_name,
            power_source: PowerSource::Ac,
            battery_pct: None,
            mpris: None,
            niri: None,
            apps: Vec::new(),
            metrics: sample_fast_metrics(),
            bone_count,
            tri_count,
            vram_mb,
            sfx_enabled: true,
            version: 1,
        }
    }

    pub fn filtered_apps(&self) -> Vec<&DesktopAppEntry> {
        let q = self.search_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.apps.iter().collect();
        }
        self.apps
            .iter()
            .filter(|app| {
                app.name.to_ascii_lowercase().contains(&q)
                    || app.comment.to_ascii_lowercase().contains(&q)
                    || app.exec.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn current_list_len(&self) -> usize {
        match self.tab {
            CampTab::Root => ROOT_MENU_ITEMS.len(),
            CampTab::Skill => self.filtered_apps().len(),
            CampTab::Item => 3 + self.metrics.clipboard_items.len().min(6),
            CampTab::Equip => 4,
            CampTab::Persona => 1,
            CampTab::Status => self
                .niri
                .as_ref()
                .map(|s| s.workspaces.len())
                .unwrap_or(1)
                .max(1),
            CampTab::System => 4,
        }
    }

    pub fn set_tab(&mut self, tab: CampTab) {
        if self.tab != tab {
            self.tab = tab;
            self.list_cursor = 0;
            self.status_confirm_quit = false;
            self.search_focused = tab == CampTab::Skill && !self.search_query.is_empty();
            if let Some(pos) = ROOT_MENU_ITEMS.iter().position(|(t, _, _)| *t == tab) {
                self.root_cursor = pos;
            }
            self.version = self.version.wrapping_add(1);
        }
    }

    pub fn move_cursor(&mut self, delta: isize) {
        let len = self.current_list_len();
        if len == 0 {
            return;
        }
        let cur = if self.tab == CampTab::Root {
            &mut self.root_cursor
        } else {
            &mut self.list_cursor
        };
        let next = ((*cur as isize + delta).rem_euclid(len as isize)) as usize;
        if *cur != next {
            *cur = next;
            self.status_confirm_quit = false;
            self.version = self.version.wrapping_add(1);
        }
    }

    pub fn refresh_dynamic(&mut self) {
        self.metrics = sample_fast_metrics();
        self.version = self.version.wrapping_add(1);
    }

    pub fn merge_background_probe(
        &mut self,
        apps: Option<Vec<DesktopAppEntry>>,
        slow: SystemMetrics,
    ) {
        if let Some(a) = apps {
            if self.apps.is_empty() {
                self.apps = a;
            }
        }
        let fast = sample_fast_metrics();
        self.metrics = SystemMetrics {
            cpu_pct: fast.cpu_pct,
            ram_used_mb: fast.ram_used_mb,
            ram_total_mb: fast.ram_total_mb,
            ..slow
        };
        self.version = self.version.wrapping_add(1);
    }

    pub fn push_search_char(&mut self, ch: char) {
        self.search_query.push(ch);
        self.list_cursor = 0;
        self.version = self.version.wrapping_add(1);
    }

    pub fn pop_search_char(&mut self) {
        if self.search_query.pop().is_some() {
            self.list_cursor = 0;
            self.version = self.version.wrapping_add(1);
        }
    }
}

fn quality_tier_label(t: QualityTier) -> &'static str {
    match t {
        QualityTier::Full => "FULL",
        QualityTier::Balanced => "BALANCED",
        QualityTier::Lite => "LITE",
    }
}

pub fn marquee_offset_px(text_width_px: f32, max_width_px: f32, elapsed_sec: f32) -> f32 {
    if text_width_px <= max_width_px + 2.0 {
        return 0.0;
    }
    let overflow = text_width_px - max_width_px + 18.0;
    let speed = 52.0; // px/s smooth scroll
    let pause = 0.85;
    let travel = overflow / speed;
    let cycle = pause + travel + pause;
    let phase = elapsed_sec.max(0.0) % cycle;
    if phase < pause {
        0.0
    } else if phase < pause + travel {
        (phase - pause) * speed
    } else {
        overflow
    }
}

pub fn play_cue(sfx_enabled: bool, file_name: &str) {
    if !sfx_enabled {
        return;
    }
    let Some(path) = find_cue_file(file_name) else {
        return;
    };
    let _ = Command::new("pw-play")
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn find_cue_file(file_name: &str) -> Option<PathBuf> {
    if let Ok(extract_dir) = env::var("P3R_EXTRACT_DIR") {
        let p = PathBuf::from(extract_dir).join("audio/cues").join(file_name);
        if p.is_file() {
            return Some(p);
        }
    }
    let data_home = env::var("XDG_DATA_HOME").unwrap_or_else(|_| {
        let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        format!("{home}/.local/share")
    });
    let installed = PathBuf::from(&data_home)
        .join("p3r-linux-rice/audio")
        .join(file_name);
    if installed.is_file() {
        return Some(installed);
    }
    let home = env::var("HOME").unwrap_or_default();
    if !home.is_empty() {
        let fallback = PathBuf::from(home)
            .join(".local/state/agent-artifacts/p3r-re/2026-11/r2/audio/cues")
            .join(file_name);
        if fallback.is_file() {
            return Some(fallback);
        }
    }
    None
}

fn find_portrait_image() -> Option<(u32, u32, Vec<u8>)> {
    let mut candidates = Vec::new();
    if let Ok(extract_dir) = env::var("P3R_EXTRACT_DIR") {
        candidates.push(
            PathBuf::from(extract_dir)
                .join("raw/textures/Xrd777/UI/Camp/Status/Textures/T_UI_Camp_Status_Character_0001.png"),
        );
    }
    let data_home = env::var("XDG_DATA_HOME").unwrap_or_else(|_| {
        let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        format!("{home}/.local/share")
    });
    candidates.push(PathBuf::from(&data_home).join("p3r-linux-rice/T_UI_Camp_Status_Character_0001.png"));
    if let Ok(home) = env::var("HOME") {
        candidates.push(
            PathBuf::from(home).join(
                ".local/state/agent-artifacts/p3r-re/2026-11/r2/raw/textures/Xrd777/UI/Camp/Status/Textures/T_UI_Camp_Status_Character_0001.png",
            ),
        );
    }
    for path in candidates {
        if path.is_file() {
            if let Ok(img) = image::open(&path) {
                let resized = img.resize_to_fill(220, 220, image::imageops::FilterType::Triangle);
                let rgba = resized.to_rgba8();
                let (w, h) = rgba.dimensions();
                return Some((w, h, rgba.into_raw()));
            }
        }
    }
    None
}

pub fn load_p3r_fonts_into(font_system: &mut FontSystem) {
    let mut dirs = Vec::new();
    let data_home = env::var("XDG_DATA_HOME").unwrap_or_else(|_| {
        let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        format!("{home}/.local/share")
    });
    dirs.push(PathBuf::from(&data_home).join("fonts/p3r-rice"));
    if let Ok(extract_dir) = env::var("P3R_EXTRACT_DIR") {
        dirs.push(PathBuf::from(extract_dir).join("raw/fonts/Xrd777/Font"));
    }
    if let Ok(home) = env::var("HOME") {
        dirs.push(
            PathBuf::from(home)
                .join(".local/state/agent-artifacts/p3r-re/2026-11/r2/raw/fonts/Xrd777/Font"),
        );
    }
    let mut loaded = HashSet::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if matches!(ext.to_ascii_lowercase().as_str(), "otf" | "ttf") {
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        if loaded.insert(name) {
                            let _ = font_system.db_mut().load_font_file(&p);
                        }
                    }
                }
            }
        }
    }
}

pub fn scan_desktop_apps() -> Vec<DesktopAppEntry> {
    let mut dirs = Vec::new();
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let data_home = env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
    dirs.push(PathBuf::from(data_home).join("applications"));
    dirs.push(PathBuf::from("/usr/local/share/applications"));
    dirs.push(PathBuf::from("/usr/share/applications"));

    let mut seen_names = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            if let Some(parsed) = parse_desktop_file(&p) {
                if seen_names.insert(parsed.name.clone()) {
                    out.push(parsed);
                }
            }
        }
    }

    let priority = [
        "ghostty",
        "zen browser",
        "yazi",
        "neovim",
        "btop",
        "visual studio code",
        "steam",
        "obs studio",
        "pavucontrol",
        "firefox",
    ];
    out.sort_by(|a, b| {
        let pa = priority
            .iter()
            .position(|k| a.name.to_ascii_lowercase().contains(k))
            .unwrap_or(999);
        let pb = priority
            .iter()
            .position(|k| b.name.to_ascii_lowercase().contains(k))
            .unwrap_or(999);
        pa.cmp(&pb).then_with(|| a.name.cmp(&b.name))
    });
    out
}

fn parse_desktop_file(path: &Path) -> Option<DesktopAppEntry> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name: Option<String> = None;
    let mut comment: Option<String> = None;
    let mut exec_raw: Option<String> = None;
    let mut no_display = false;
    let mut hidden = false;
    let mut is_app = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "Type" => is_app = v.trim() == "Application",
            "Name" if name.is_none() => name = Some(v.trim().to_string()),
            "Comment" | "GenericName" if comment.is_none() => comment = Some(v.trim().to_string()),
            "Exec" if exec_raw.is_none() => exec_raw = Some(v.trim().to_string()),
            "NoDisplay" => no_display = v.trim().eq_ignore_ascii_case("true"),
            "Hidden" => hidden = v.trim().eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if !is_app || no_display || hidden {
        return None;
    }
    let name = name?;
    let exec_raw = exec_raw?;
    let exec_argv: Vec<String> = exec_raw
        .split_whitespace()
        .filter(|tok| !tok.starts_with('%'))
        .map(|s| s.trim_matches('"').to_string())
        .collect();
    if exec_argv.is_empty() {
        return None;
    }
    Some(DesktopAppEntry {
        name,
        comment: comment.unwrap_or_else(|| "Desktop application".to_string()),
        exec: exec_raw,
        exec_argv,
    })
}

pub fn sample_fast_metrics() -> SystemMetrics {
    let mut m = SystemMetrics {
        brightness_pct: 80,
        wifi_status: "Connected".to_string(),
        bt_status: "Ready".to_string(),
        ..SystemMetrics::default()
    };
    if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
        let mut total_kb = 0u64;
        let mut avail_kb = 0u64;
        for line in mem.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
        }
        m.ram_total_mb = total_kb / 1024;
        m.ram_used_mb = total_kb.saturating_sub(avail_kb) / 1024;
    }

    if let Ok(load) = fs::read_to_string("/proc/loadavg") {
        if let Some(one_min) = load.split_whitespace().next().and_then(|s| s.parse::<f32>().ok()) {
            let cpus = std::thread::available_parallelism()
                .map(|n| n.get() as f32)
                .unwrap_or(8.0);
            m.cpu_pct = ((one_min / cpus) * 100.0).round().clamp(1.0, 100.0) as u8;
        }
    }
    m
}

pub fn sample_system_metrics() -> SystemMetrics {
    let mut m = sample_fast_metrics();

    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            m.muted = txt.contains("[MUTED]");
            for tok in txt.split_whitespace() {
                if let Ok(v) = tok.parse::<f32>() {
                    m.volume_pct = (v * 100.0).round().clamp(0.0, 150.0) as u8;
                }
            }
        }
    }

    if let Ok(out) = Command::new("brightnessctl").args(["-m"]).output() {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            if let Some(pct_str) = txt.split(',').nth(3) {
                if let Ok(v) = pct_str.trim().trim_end_matches('%').parse::<u8>() {
                    m.brightness_pct = v;
                }
            }
        }
    } else {
        m.brightness_pct = 80;
    }

    m.wifi_status = "Connected".to_string();
    if let Ok(out) = Command::new("nmcli")
        .args(["-t", "-f", "TYPE,STATE,CONNECTION", "dev"])
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                if line.starts_with("wifi:connected:") {
                    m.wifi_status = line.split(':').nth(2).unwrap_or("Connected").to_string();
                    break;
                } else if line.starts_with("wifi:disconnected") {
                    m.wifi_status = "Disconnected".to_string();
                }
            }
        }
    }

    m.bt_status = "Ready".to_string();
    if let Ok(out) = Command::new("cliphist").arg("list").output() {
        if out.status.success() {
            m.clipboard_items = String::from_utf8_lossy(&out.stdout)
                .lines()
                .take(6)
                .map(|l| {
                    l.split_once('\t')
                        .map(|(_, body)| body.trim().to_string())
                        .unwrap_or_else(|| l.trim().to_string())
                })
                .filter(|s| !s.is_empty())
                .collect();
        }
    }

    m
}

pub struct CampUiRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    portrait_rgba: Option<(u32, u32, Vec<u8>)>,
}

impl CampUiRenderer {
    pub fn new() -> Self {
        let mut font_system = FontSystem::new();
        load_p3r_fonts_into(&mut font_system);
        Self {
            font_system,
            swash_cache: SwashCache::new(),
            portrait_rgba: find_portrait_image(),
        }
    }

    pub fn render_rgba8(
        &mut self,
        state: &CampUiState,
        theme: &CharacterTheme,
        width: u32,
        height: u32,
        elapsed_sec: f32,
    ) -> Vec<u8> {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let mut buf = vec![0u8; w * h * 4];

        let pri = linear_to_srgb_u8(theme.primary);
        let hi = linear_to_srgb_u8(theme.highlight);
        let bg = linear_to_srgb_u8(theme.colors.deep_bg);
        let fg = linear_to_srgb_u8(theme.text_primary);
        let muted = linear_to_srgb_u8(theme.text_muted);
        let crimson = [229u8, 26, 46];
        let dark_ink = [3u8, 16, 36];

        let sx = (w as f32) / 1920.0;
        let sy = (h as f32) / 1080.0;

        // Top-left skewed P3R section banner + calendar/clock badge
        self.draw_top_banner(&mut buf, w, h, sx, sy, state, pri, hi, bg, fg, muted);

        match state.tab {
            CampTab::Root => {
                self.draw_root_menu(&mut buf, w, h, sx, sy, state, pri, hi, bg, fg, muted, crimson, dark_ink);
            }
            CampTab::Skill => {
                // Evoker-centered 4-beam clockwise crosshair aligned to CampSkillLoop Makoto hand
                let cx = (w as f32) * 0.502;
                let cy = (h as f32) * 0.195;
                draw_evoker_crosshair(&mut buf, w, h, cx, cy, elapsed_sec, hi);
                self.draw_skill_panel(
                    &mut buf,
                    w,
                    h,
                    sx,
                    sy,
                    state,
                    elapsed_sec,
                    pri,
                    hi,
                    bg,
                    fg,
                    muted,
                    crimson,
                    dark_ink,
                );
            }
            CampTab::Item => {
                self.draw_item_panel(&mut buf, w, h, sx, sy, state, elapsed_sec, pri, hi, bg, fg, muted, crimson, dark_ink);
            }
            CampTab::Equip => {
                self.draw_equip_panel(&mut buf, w, h, sx, sy, state, pri, hi, bg, fg, muted, crimson, dark_ink);
            }
            CampTab::Persona => {
                self.draw_persona_panel(&mut buf, w, h, sx, sy, state, pri, hi, bg, fg, muted, crimson);
            }
            CampTab::Status => {
                self.draw_status_panel(&mut buf, w, h, sx, sy, state, pri, hi, bg, fg, muted, crimson, dark_ink);
            }
            CampTab::System => {
                self.draw_system_panel(&mut buf, w, h, sx, sy, state, pri, hi, bg, fg, muted, crimson, dark_ink);
            }
        }

        // Bottom control footer
        self.draw_footer(&mut buf, w, h, sx, sy, state, pri, hi, bg, fg, muted);

        buf
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_top_banner(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
    ) {
        // Left header diagonal shard
        let bw = (520.0 * sx).round();
        let bh = (94.0 * sy).round();
        fill_parallelogram(buf, w, h, 36.0 * sx, 26.0 * sy, bw, bh, -24.0 * sx, bg, 224);
        fill_parallelogram(buf, w, h, 36.0 * sx, 26.0 * sy, 10.0 * sx, bh, -24.0 * sx, hi, 250);
        fill_parallelogram(
            buf,
            w,
            h,
            46.0 * sx,
            (26.0 * sy) + bh - (6.0 * sy),
            bw - 14.0 * sx,
            6.0 * sy,
            -3.0 * sx,
            pri,
            240,
        );

        self.draw_text(
            buf,
            w,
            h,
            state.tab.title(),
            (66.0 * sx) as i32,
            (32.0 * sy) as i32,
            (w as i32) / 2,
            40.0 * sy,
            Weight::BLACK,
            Family::Name("FOT-SkipPro-E"),
            fg,
            0.0,
        );
        self.draw_text(
            buf,
            w,
            h,
            state.tab.subtitle(),
            (66.0 * sx) as i32,
            (84.0 * sy) as i32,
            (w as i32) / 2,
            14.5 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            hi,
            0.0,
        );

        // Top-center quick tab breadcrumb bar (clear of both left CAMP banner & top-right date plate)
        let tab_bar_x = 580.0 * sx;
        let tab_bar_w = 720.0 * sx;
        fill_parallelogram(buf, w, h, tab_bar_x, 32.0 * sy, tab_bar_w, 38.0 * sy, -14.0 * sx, bg, 224);
        let tabs_line = "1:SKILL   2:ITEM   3:EQUIP   4:PERSONA   5:STATUS   6:SYSTEM";
        self.draw_text(
            buf,
            w,
            h,
            tabs_line,
            (tab_bar_x + 22.0 * sx) as i32,
            (41.0 * sy) as i32,
            (tab_bar_w - 36.0 * sx) as i32,
            13.5 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            muted,
            0.0,
        );

        // Top-right opaque date/time/moon badge covering underlying frozen Field HUD cleanly
        let clk = local_clock_now();
        let moon = current_moon_phase();
        let date_chip = format!(
            "{:02}/{:02} {}  {:02}:{:02}  {}  //  {}",
            clk.month,
            clk.day,
            weekday_short(clk.weekday_idx),
            clk.hour,
            clk.minute,
            period_label_for_hour(clk.hour),
            moon.label
        );
        let chip_w = 530.0 * sx;
        let chip_x = (w as f32) - chip_w - (24.0 * sx);
        fill_parallelogram(buf, w, h, chip_x - 28.0 * sx, 8.0 * sy, chip_w + 56.0 * sx, 166.0 * sy, -24.0 * sx, bg, 255);
        fill_parallelogram(buf, w, h, chip_x, 26.0 * sy, chip_w, 48.0 * sy, -18.0 * sx, [9, 28, 62], 255);
        fill_parallelogram(buf, w, h, chip_x, 26.0 * sy, 8.0 * sx, 48.0 * sy, -18.0 * sx, hi, 255);
        self.draw_text(
            buf,
            w,
            h,
            &date_chip,
            (chip_x + 22.0 * sx) as i32,
            (38.0 * sy) as i32,
            (chip_w - 34.0 * sx) as i32,
            15.5 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            fg,
            0.0,
        );
        let sys_chip = format!(
            "TIER: {}  //  GPU: {}  //  MAKOTO BLUE",
            quality_tier_label(state.quality_tier),
            state.gpu_vendor
        );
        self.draw_text(
            buf,
            w,
            h,
            &sys_chip,
            (chip_x + 18.0 * sx) as i32,
            (92.0 * sy) as i32,
            (chip_w - 28.0 * sx) as i32,
            13.5 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            hi,
            0.0,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_root_menu(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
        crimson: [u8; 3],
        dark_ink: [u8; 3],
    ) {
        // Center-left diagonal backing rail behind ROOT menu items (keeps Makoto unobstructed on left)
        fill_parallelogram(
            buf,
            w,
            h,
            560.0 * sx,
            205.0 * sy,
            500.0 * sx,
            560.0 * sy,
            -95.0 * sx,
            bg,
            208,
        );
        fill_parallelogram(
            buf,
            w,
            h,
            552.0 * sx,
            205.0 * sy,
            10.0 * sx,
            560.0 * sy,
            -95.0 * sx,
            pri,
            245,
        );

        for (idx, (_, label, desc)) in ROOT_MENU_ITEMS.iter().enumerate() {
            let active = idx == state.root_cursor;
            let base_y = (234.0 + (idx as f32) * 82.0) * sy;
            let base_x = (615.0 - (idx as f32) * 14.0) * sx;
            let row_w = if active { 435.0 * sx } else { 385.0 * sx };
            let row_h = if active { 64.0 * sy } else { 54.0 * sy };

            if active {
                fill_parallelogram(
                    buf,
                    w,
                    h,
                    base_x - 10.0 * sx,
                    base_y - 5.0 * sy,
                    row_w,
                    row_h,
                    -22.0 * sx,
                    crimson,
                    245,
                );
                fill_parallelogram(
                    buf,
                    w,
                    h,
                    base_x + 8.0 * sx,
                    base_y + 3.0 * sy,
                    row_w - 14.0 * sx,
                    row_h - 6.0 * sy,
                    -22.0 * sx,
                    hi,
                    250,
                );
            } else {
                fill_parallelogram(
                    buf,
                    w,
                    h,
                    base_x,
                    base_y,
                    row_w,
                    row_h,
                    -18.0 * sx,
                    [9, 26, 56],
                    205,
                );
            }

            let title_col = if active { dark_ink } else { fg };
            let desc_col = if active { dark_ink } else { muted };
            self.draw_text(
                buf,
                w,
                h,
                label,
                (base_x + 30.0 * sx) as i32,
                (base_y + (if active { 9.0 } else { 11.0 }) * sy) as i32,
                (170.0 * sx) as i32,
                (if active { 28.0 } else { 23.0 }) * sy,
                Weight::BLACK,
                Family::Name("FOT-SkipPro-E"),
                title_col,
                0.0,
            );
            self.draw_text(
                buf,
                w,
                h,
                desc,
                (base_x + 205.0 * sx) as i32,
                (base_y + (if active { 19.0 } else { 17.0 }) * sy) as i32,
                (180.0 * sx) as i32,
                14.5 * sy,
                Weight::SEMIBOLD,
                Family::Name("Be Vietnam Pro"),
                desc_col,
                0.0,
            );
        }

        // Right-side summary Telemetry Card (clear of center ROOT menu and right edge)
        let card_x = 1230.0 * sx;
        let card_y = 220.0 * sy;
        let card_w = 635.0 * sx;
        let card_h = 440.0 * sy;
        fill_parallelogram(buf, w, h, card_x, card_y, card_w, card_h, -28.0 * sx, bg, 226);
        fill_parallelogram(buf, w, h, card_x, card_y, 8.0 * sx, card_h, -28.0 * sx, hi, 250);

        self.draw_text(
            buf,
            w,
            h,
            "SEES FIELD TELEMETRY",
            (card_x + 30.0 * sx) as i32,
            (card_y + 24.0 * sy) as i32,
            420,
            16.0 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            hi,
            0.0,
        );

        let ws_line = state
            .niri
            .as_ref()
            .and_then(|s| s.workspaces.iter().find(|ws| ws.is_focused))
            .map(|ws| format!("WORKSPACE  : WS {}", ws.idx))
            .unwrap_or_else(|| "WORKSPACE  : WS 1".to_string());
        let tier_line = format!(
            "TIER / GPU : {} ({})",
            quality_tier_label(state.quality_tier),
            state.gpu_vendor
        );
        let mem_line = format!(
            "MEMORY     : {:.1} / {:.1} GiB  (CPU {}%)",
            state.metrics.ram_used_mb as f32 / 1024.0,
            state.metrics.ram_total_mb as f32 / 1024.0,
            state.metrics.cpu_pct
        );
        let audio_line = format!(
            "AUDIO / BL : VOL {}%{}  //  BL {}%",
            state.metrics.volume_pct,
            if state.metrics.muted { " [MUTED]" } else { "" },
            state.metrics.brightness_pct
        );
        let net_line = format!("NETWORK    : {}", state.metrics.wifi_status);
        let media_line = state
            .mpris
            .as_ref()
            .map(format_track_line)
            .unwrap_or_else(|| "AUDIO IDLE : No MPRIS stream".to_string());

        let rows = [
            ws_line,
            tier_line,
            mem_line,
            audio_line,
            net_line,
            media_line,
        ];
        for (i, line) in rows.iter().enumerate() {
            let ry = card_y + (76.0 + (i as f32) * 52.0) * sy;
            fill_parallelogram(
                buf,
                w,
                h,
                card_x + 24.0 * sx,
                ry,
                card_w - 60.0 * sx,
                40.0 * sy,
                -10.0 * sx,
                [10, 30, 62],
                205,
            );
            let txt_w = (card_w - 92.0 * sx) as i32;
            self.draw_text(
                buf,
                w,
                h,
                line,
                (card_x + 40.0 * sx) as i32,
                (ry + 10.0 * sy) as i32,
                txt_w,
                15.0 * sy,
                Weight::MEDIUM,
                Family::Name("JetBrains Mono"),
                if i == 5 { hi } else { fg },
                0.0,
            );
        }

        // HP/SP style telemetry bars under header card
        draw_p3r_bar(buf, w, h, card_x + 28.0 * sx, card_y + 394.0 * sy, 200.0 * sx, 12.0 * sy, state.metrics.cpu_pct as f32 / 100.0, hi, [18, 44, 88]);
        let ram_frac = if state.metrics.ram_total_mb > 0 {
            (state.metrics.ram_used_mb as f32) / (state.metrics.ram_total_mb as f32)
        } else {
            0.35
        };
        draw_p3r_bar(buf, w, h, card_x + 250.0 * sx, card_y + 394.0 * sy, 200.0 * sx, 12.0 * sy, ram_frac, [242, 201, 76], [18, 44, 88]);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_skill_panel(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        elapsed_sec: f32,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
        crimson: [u8; 3],
        dark_ink: [u8; 3],
    ) {
        let px = 1140.0 * sx;
        let py = 148.0 * sy;
        let pw = 720.0 * sx;
        let ph = 815.0 * sy;
        fill_parallelogram(buf, w, h, px, py, pw, ph, -28.0 * sx, bg, 224);
        fill_parallelogram(buf, w, h, px, py, 10.0 * sx, ph, -28.0 * sx, hi, 250);

        // Live Search Bar
        let sb_x = px + 34.0 * sx;
        let sb_y = py + 24.0 * sy;
        let sb_w = pw - 86.0 * sx;
        let sb_h = 54.0 * sy;
        fill_parallelogram(buf, w, h, sb_x, sb_y, sb_w, sb_h, -16.0 * sx, [10, 32, 68], 240);
        fill_parallelogram(buf, w, h, sb_x, sb_y, 7.0 * sx, sb_h, -16.0 * sx, pri, 255);
        let query_disp = if state.search_query.is_empty() {
            "TYPE TO FILTER APPS  (e.g. ghostty, zen, btop)...".to_string()
        } else {
            format!("SEARCH > {}_", state.search_query)
        };
        self.draw_text(
            buf,
            w,
            h,
            &query_disp,
            (sb_x + 26.0 * sx) as i32,
            (sb_y + 15.0 * sy) as i32,
            (sb_w - 48.0 * sx) as i32,
            18.0 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            if state.search_query.is_empty() { muted } else { hi },
            0.0,
        );

        let apps: Vec<DesktopAppEntry> = state.filtered_apps().into_iter().cloned().collect();
        let max_visible = 9usize;
        let start = state.list_cursor.saturating_sub(max_visible - 1);
        let label_max_w = (pw - 260.0 * sx).max(160.0);

        for (slot, app_idx) in (start..apps.len().min(start + max_visible)).enumerate() {
            let app = &apps[app_idx];
            let active = app_idx == state.list_cursor;
            let ry = py + (104.0 + (slot as f32) * 74.0) * sy;
            let rx = px + 36.0 * sx - (slot as f32) * 2.5 * sx;
            let rw = pw - 88.0 * sx;
            let rh = 60.0 * sy;

            if active {
                fill_parallelogram(buf, w, h, rx - 8.0 * sx, ry - 4.0 * sy, rw, rh, -16.0 * sx, crimson, 245);
                fill_parallelogram(buf, w, h, rx + 4.0 * sx, ry, rw - 10.0 * sx, rh - 4.0 * sy, -16.0 * sx, hi, 250);
            } else {
                fill_parallelogram(buf, w, h, rx, ry, rw, rh, -14.0 * sx, [11, 29, 60], 208);
            }

            let title_col = if active { dark_ink } else { fg };
            let sub_col = if active { dark_ink } else { muted };
            let text_w = self.measure_single_line_width(&app.name, 22.0 * sy, Weight::BOLD, Family::Name("FOT-SkipPro-E"));
            let scroll = if active {
                marquee_offset_px(text_w, label_max_w, elapsed_sec)
            } else {
                0.0
            };

            self.draw_text(
                buf,
                w,
                h,
                &app.name,
                (rx + 28.0 * sx) as i32,
                (ry + 11.0 * sy) as i32,
                label_max_w as i32,
                22.0 * sy,
                Weight::BOLD,
                Family::Name("FOT-SkipPro-E"),
                title_col,
                scroll,
            );
            let exec_bin = app
                .exec
                .split_whitespace()
                .next()
                .and_then(|s| s.rsplit('/').next())
                .unwrap_or("");
            self.draw_text(
                buf,
                w,
                h,
                exec_bin,
                (rx + rw - 185.0 * sx) as i32,
                (ry + 18.0 * sy) as i32,
                (165.0 * sx) as i32,
                14.0 * sy,
                Weight::MEDIUM,
                Family::Name("JetBrains Mono"),
                sub_col,
                0.0,
            );
        }

        if apps.is_empty() {
            self.draw_text(
                buf,
                w,
                h,
                "NO MATCHING SKILL FOUND",
                (px + 60.0 * sx) as i32,
                (py + 140.0 * sy) as i32,
                400,
                22.0 * sy,
                Weight::BOLD,
                Family::Name("FOT-SkipPro-E"),
                crimson,
                0.0,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_item_panel(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        elapsed_sec: f32,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
        crimson: [u8; 3],
        dark_ink: [u8; 3],
    ) {
        let px = 1140.0 * sx;
        let py = 152.0 * sy;
        let pw = 720.0 * sx;
        let ph = 810.0 * sy;
        fill_parallelogram(buf, w, h, px, py, pw, ph, -28.0 * sx, bg, 224);
        fill_parallelogram(buf, w, h, px, py, 10.0 * sx, ph, -28.0 * sx, hi, 250);

        // Now Playing Card
        fill_parallelogram(buf, w, h, px + 36.0 * sx, py + 24.0 * sy, pw - 90.0 * sx, 130.0 * sy, -18.0 * sx, [10, 32, 68], 235);
        let track = state
            .mpris
            .as_ref()
            .map(format_track_line)
            .unwrap_or_else(|| "NO ACTIVE MPRIS PLAYER DETECTED".to_string());
        self.draw_text(
            buf,
            w,
            h,
            "MPRIS PLAYBACK CONTROLLER",
            (px + 62.0 * sx) as i32,
            (py + 38.0 * sy) as i32,
            400,
            15.0 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            hi,
            0.0,
        );
        self.draw_text(
            buf,
            w,
            h,
            &track,
            (px + 62.0 * sx) as i32,
            (py + 72.0 * sy) as i32,
            (pw - 150.0 * sx) as i32,
            21.0 * sy,
            Weight::BOLD,
            Family::Name("Be Vietnam Pro"),
            fg,
            0.0,
        );

        let mut rows: Vec<(String, String)> = vec![
            ("PREVIOUS TRACK".to_string(), "MPRIS Prev".to_string()),
            ("PLAY / PAUSE TOGGLE".to_string(), "MPRIS Toggle".to_string()),
            ("NEXT TRACK".to_string(), "MPRIS Next".to_string()),
        ];
        for clip in state.metrics.clipboard_items.iter().take(6) {
            rows.push((format!("CLIP: {clip}"), "Copy -> wl-copy".to_string()));
        }

        for (i, (label, tag)) in rows.iter().enumerate() {
            let active = i == state.list_cursor;
            let ry = py + (182.0 + (i as f32) * 66.0) * sy;
            let rx = px + 36.0 * sx;
            let rw = pw - 90.0 * sx;
            if active {
                fill_parallelogram(buf, w, h, rx - 6.0 * sx, ry - 3.0 * sy, rw, 54.0 * sy, -14.0 * sx, crimson, 245);
                fill_parallelogram(buf, w, h, rx + 4.0 * sx, ry, rw - 10.0 * sx, 50.0 * sy, -14.0 * sx, hi, 250);
            } else {
                fill_parallelogram(buf, w, h, rx, ry, rw, 50.0 * sy, -12.0 * sx, [11, 29, 60], 208);
            }
            let max_w = rw - 230.0 * sx;
            let tw = self.measure_single_line_width(label, 17.5 * sy, Weight::BOLD, Family::Name("Be Vietnam Pro"));
            let scroll = if active { marquee_offset_px(tw, max_w, elapsed_sec) } else { 0.0 };
            self.draw_text(
                buf,
                w,
                h,
                label,
                (rx + 26.0 * sx) as i32,
                (ry + 12.0 * sy) as i32,
                max_w as i32,
                17.5 * sy,
                Weight::BOLD,
                Family::Name("Be Vietnam Pro"),
                if active { dark_ink } else { fg },
                scroll,
            );
            self.draw_text(
                buf,
                w,
                h,
                tag,
                (rx + rw - 180.0 * sx) as i32,
                (ry + 15.0 * sy) as i32,
                (155.0 * sx) as i32,
                13.5 * sy,
                Weight::MEDIUM,
                Family::Name("JetBrains Mono"),
                if active { dark_ink } else { muted },
                0.0,
            );
        }
        let _ = pri;
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_equip_panel(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
        crimson: [u8; 3],
        dark_ink: [u8; 3],
    ) {
        let px = 1140.0 * sx;
        let py = 160.0 * sy;
        let pw = 720.0 * sx;
        let ph = 640.0 * sy;
        fill_parallelogram(buf, w, h, px, py, pw, ph, -28.0 * sx, bg, 224);
        fill_parallelogram(buf, w, h, px, py, 10.0 * sx, ph, -28.0 * sx, hi, 250);

        let rows = [
            (
                "AUDIO OUTPUT VOLUME",
                format!(
                    "{}%{}",
                    state.metrics.volume_pct,
                    if state.metrics.muted { " [MUTED]" } else { "" }
                ),
                (state.metrics.volume_pct as f32 / 100.0).clamp(0.0, 1.0),
                "Left/Right: +-5%",
            ),
            (
                "AUDIO MUTE TOGGLE",
                if state.metrics.muted {
                    "MUTED".to_string()
                } else {
                    "ACTIVE".to_string()
                },
                if state.metrics.muted { 0.0 } else { 1.0 },
                "Enter: Toggle",
            ),
            (
                "DISPLAY BACKLIGHT",
                format!("{}%", state.metrics.brightness_pct),
                (state.metrics.brightness_pct as f32 / 100.0).clamp(0.0, 1.0),
                "Left/Right: +-10%",
            ),
            (
                "WIRELESS NETWORK",
                state.metrics.wifi_status.clone(),
                1.0,
                "nmcli status",
            ),
        ];

        for (i, (title, val, frac, hint)) in rows.iter().enumerate() {
            let active = i == state.list_cursor;
            let ry = py + (36.0 + (i as f32) * 140.0) * sy;
            let rx = px + 36.0 * sx;
            let rw = pw - 90.0 * sx;
            if active {
                fill_parallelogram(buf, w, h, rx - 8.0 * sx, ry - 4.0 * sy, rw, 114.0 * sy, -18.0 * sx, crimson, 245);
                fill_parallelogram(buf, w, h, rx + 4.0 * sx, ry, rw - 10.0 * sx, 108.0 * sy, -18.0 * sx, hi, 248);
            } else {
                fill_parallelogram(buf, w, h, rx, ry, rw, 108.0 * sy, -16.0 * sx, [10, 30, 62], 216);
            }
            let tc = if active { dark_ink } else { fg };
            let mc = if active { dark_ink } else { muted };
            self.draw_text(buf, w, h, title, (rx + 28.0 * sx) as i32, (ry + 16.0 * sy) as i32, 340, 20.0 * sy, Weight::BOLD, Family::Name("FOT-SkipPro-E"), tc, 0.0);
            self.draw_text(buf, w, h, val, (rx + rw - 240.0 * sx) as i32, (ry + 16.0 * sy) as i32, 210, 20.0 * sy, Weight::BLACK, Family::Name("JetBrains Mono"), tc, 0.0);
            draw_p3r_bar(buf, w, h, rx + 28.0 * sx, ry + 58.0 * sy, rw - 250.0 * sx, 14.0 * sy, *frac, if active { bg } else { pri }, [5, 16, 38]);
            self.draw_text(buf, w, h, hint, (rx + 28.0 * sx) as i32, (ry + 80.0 * sy) as i32, 260, 13.0 * sy, Weight::MEDIUM, Family::Name("JetBrains Mono"), mc, 0.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_persona_panel(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
        crimson: [u8; 3],
    ) {
        let px = 1140.0 * sx;
        let py = 160.0 * sy;
        let pw = 720.0 * sx;
        let ph = 660.0 * sy;
        fill_parallelogram(buf, w, h, px, py, pw, ph, -28.0 * sx, bg, 224);
        fill_parallelogram(buf, w, h, px, py, 10.0 * sx, ph, -28.0 * sx, crimson, 250);

        self.draw_text(buf, w, h, "ORPHEUS // FOOL ARCANA", (px + 42.0 * sx) as i32, (py + 28.0 * sy) as i32, 500, 32.0 * sy, Weight::BLACK, Family::Name("FOT-SkipPro-E"), hi, 0.0);
        self.draw_text(buf, w, h, "MAKOTO YUKI  (PC0051 MAKOTO BLUE)", (px + 42.0 * sx) as i32, (py + 74.0 * sy) as i32, 560, 17.0 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), fg, 0.0);

        let specs = [
            format!("VULKAN ADAPTER : {} ({})", state.adapter_name, state.gpu_vendor),
            format!("QUALITY TIER   : {} (3D KTX2/BC7 + WGSL)", quality_tier_label(state.quality_tier)),
            format!("SKELETON RIG   : {} bones / {} triangles", state.bone_count, state.tri_count),
            "CAMERA OPTICS  : Locked VFOV 21.52 deg (F_camp off)".to_string(),
            format!("GPU MEMORY     : {:.1} MiB static+RT VRAM", state.vram_mb),
            format!("POWER STATE    : {:?} ({}%)", state.power_source, state.battery_pct.unwrap_or(100)),
        ];
        for (i, line) in specs.iter().enumerate() {
            let ry = py + (140.0 + (i as f32) * 76.0) * sy;
            fill_parallelogram(buf, w, h, px + 36.0 * sx, ry, pw - 90.0 * sx, 58.0 * sy, -14.0 * sx, [10, 30, 62], 215);
            self.draw_text(buf, w, h, line, (px + 60.0 * sx) as i32, (ry + 17.0 * sy) as i32, (pw - 130.0 * sx) as i32, 16.5 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), if i % 2 == 0 { fg } else { muted }, 0.0);
        }
        let _ = pri;
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_status_panel(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
        crimson: [u8; 3],
        dark_ink: [u8; 3],
    ) {
        // Left -11.45 deg tilted Status Plate so CampSTATUSLoop Makoto shines cleanly on the right
        let px = 48.0 * sx;
        let py = 148.0 * sy;
        let pw = 760.0 * sx;
        let ph = 815.0 * sy;
        fill_parallelogram(buf, w, h, px, py, pw, ph, -34.0 * sx, bg, 228);
        fill_parallelogram(buf, w, h, px, py, 10.0 * sx, ph, -34.0 * sx, hi, 250);

        // Portrait badge top-right of Status card
        if let Some((pw_img, ph_img, ref rgba)) = self.portrait_rgba {
            let dst_x = (px + pw - 260.0 * sx) as i32;
            let dst_y = (py + 28.0 * sy) as i32;
            blit_rgba_scaled(buf, w, h, rgba, pw_img, ph_img, dst_x, dst_y, (190.0 * sx) as u32, (190.0 * sy) as u32);
        }

        self.draw_text(buf, w, h, "MAKOTO YUKI", (px + 42.0 * sx) as i32, (py + 30.0 * sy) as i32, 420, 34.0 * sy, Weight::BLACK, Family::Name("FOT-SkipPro-E"), fg, 0.0);
        self.draw_text(buf, w, h, "LV 99  //  NIRI SCROLLABLE WAYLAND SHELL", (px + 42.0 * sx) as i32, (py + 78.0 * sy) as i32, 440, 15.5 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), hi, 0.0);

        let cpu_str = format!("CPU LOAD  : {:>3}%", state.metrics.cpu_pct);
        let ram_str = format!("RAM USED  : {} / {} MiB", state.metrics.ram_used_mb, state.metrics.ram_total_mb);
        let pwr_str = format!("POWER     : {:?}  ({}%)", state.power_source, state.battery_pct.unwrap_or(100));
        self.draw_text(buf, w, h, &cpu_str, (px + 42.0 * sx) as i32, (py + 122.0 * sy) as i32, 400, 17.5 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), fg, 0.0);
        draw_p3r_bar(buf, w, h, px + 42.0 * sx, py + 152.0 * sy, 380.0 * sx, 12.0 * sy, state.metrics.cpu_pct as f32 / 100.0, hi, [10, 30, 62]);
        self.draw_text(buf, w, h, &ram_str, (px + 42.0 * sx) as i32, (py + 178.0 * sy) as i32, 400, 17.5 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), fg, 0.0);
        let ram_f = if state.metrics.ram_total_mb > 0 { state.metrics.ram_used_mb as f32 / state.metrics.ram_total_mb as f32 } else { 0.35 };
        draw_p3r_bar(buf, w, h, px + 42.0 * sx, py + 208.0 * sy, 380.0 * sx, 12.0 * sy, ram_f, [242, 201, 76], [10, 30, 62]);
        self.draw_text(buf, w, h, &pwr_str, (px + 42.0 * sx) as i32, (py + 236.0 * sy) as i32, 400, 16.0 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), muted, 0.0);

        self.draw_text(buf, w, h, "NIRI WORKSPACES (ENTER TO SWITCH)", (px + 42.0 * sx) as i32, (py + 296.0 * sy) as i32, 500, 16.0 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), hi, 0.0);

        let workspaces: Vec<(u8, String, bool)> = state
            .niri
            .as_ref()
            .map(|s| {
                s.workspaces
                    .iter()
                    .map(|ws| {
                        let nm = ws
                            .name
                            .clone()
                            .filter(|n| !n.is_empty())
                            .unwrap_or_else(|| format!("Workspace {}", ws.idx));
                        (ws.idx, nm, ws.is_focused)
                    })
                    .collect()
            })
            .unwrap_or_else(|| vec![(1, "Workspace 1".to_string(), true)]);

        for (i, (ws_idx, ws_name, focused)) in workspaces.iter().take(7).enumerate() {
            let active = i == state.list_cursor;
            let ry = py + (336.0 + (i as f32) * 64.0) * sy;
            let rx = px + 40.0 * sx;
            let rw = pw - 96.0 * sx;
            if active {
                fill_parallelogram(buf, w, h, rx - 6.0 * sx, ry - 3.0 * sy, rw, 52.0 * sy, -14.0 * sx, crimson, 245);
                fill_parallelogram(buf, w, h, rx + 4.0 * sx, ry, rw - 10.0 * sx, 48.0 * sy, -14.0 * sx, hi, 250);
            } else {
                fill_parallelogram(buf, w, h, rx, ry, rw, 48.0 * sy, -12.0 * sx, [11, 29, 60], 210);
            }
            let row_label = format!("WS {ws_idx}  //  {ws_name}");
            let badge = if *focused { "ACTIVE" } else { "READY" };
            self.draw_text(buf, w, h, &row_label, (rx + 26.0 * sx) as i32, (ry + 12.0 * sy) as i32, (rw - 160.0 * sx) as i32, 18.0 * sy, Weight::BOLD, Family::Name("JetBrains Mono"), if active { dark_ink } else { fg }, 0.0);
            self.draw_text(buf, w, h, badge, (rx + rw - 120.0 * sx) as i32, (ry + 14.0 * sy) as i32, 100, 14.0 * sy, Weight::BLACK, Family::Name("JetBrains Mono"), if active { dark_ink } else if *focused { hi } else { muted }, 0.0);
        }
        let _ = pri;
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_system_panel(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
        crimson: [u8; 3],
        dark_ink: [u8; 3],
    ) {
        let px = 1140.0 * sx;
        let py = 160.0 * sy;
        let pw = 720.0 * sx;
        let ph = 660.0 * sy;
        fill_parallelogram(buf, w, h, px, py, pw, ph, -28.0 * sx, bg, 224);
        fill_parallelogram(buf, w, h, px, py, 10.0 * sx, ph, -28.0 * sx, hi, 250);

        let actions = [
            (
                "QUALITY TIER PROFILE",
                quality_tier_label(state.quality_tier).to_string(),
                "Cycle Full / Balanced / Lite",
            ),
            (
                "CHARACTER PRESET & THEME",
                "MAKOTO BLUE (v1)".to_string(),
                "Recompile p3r-theme & reload Niri",
            ),
            (
                "UI AUDIO SOUND CUES",
                if state.sfx_enabled {
                    "ENABLED".to_string()
                } else {
                    "MUTED".to_string()
                },
                "Toggle PipeWire P3R menu SFX",
            ),
            (
                if state.status_confirm_quit {
                    "CONFIRM EXIT NIRI SESSION?"
                } else {
                    "EXIT NIRI — P3R SESSION"
                },
                if state.status_confirm_quit {
                    "PRESS ENTER".to_string()
                } else {
                    "LOGOUT".to_string()
                },
                "Return cleanly to SDDM login",
            ),
        ];

        for (i, (title, val, desc)) in actions.iter().enumerate() {
            let active = i == state.list_cursor;
            let ry = py + (40.0 + (i as f32) * 145.0) * sy;
            let rx = px + 36.0 * sx;
            let rw = pw - 90.0 * sx;
            if active {
                fill_parallelogram(buf, w, h, rx - 8.0 * sx, ry - 4.0 * sy, rw, 114.0 * sy, -18.0 * sx, crimson, 245);
                fill_parallelogram(buf, w, h, rx + 4.0 * sx, ry, rw - 10.0 * sx, 108.0 * sy, -18.0 * sx, hi, 248);
            } else {
                fill_parallelogram(buf, w, h, rx, ry, rw, 108.0 * sy, -16.0 * sx, [10, 30, 62], 216);
            }
            let tc = if active { dark_ink } else { fg };
            let mc = if active { dark_ink } else { muted };
            self.draw_text(buf, w, h, title, (rx + 28.0 * sx) as i32, (ry + 18.0 * sy) as i32, 380, 21.0 * sy, Weight::BLACK, Family::Name("FOT-SkipPro-E"), tc, 0.0);
            self.draw_text(buf, w, h, val, (rx + rw - 230.0 * sx) as i32, (ry + 18.0 * sy) as i32, 200, 19.0 * sy, Weight::BLACK, Family::Name("JetBrains Mono"), if active { dark_ink } else { hi }, 0.0);
            self.draw_text(buf, w, h, desc, (rx + 28.0 * sx) as i32, (ry + 62.0 * sy) as i32, 420, 14.5 * sy, Weight::MEDIUM, Family::Name("Be Vietnam Pro"), mc, 0.0);
        }
        let _ = pri;
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_footer(
        &mut self,
        buf: &mut [u8],
        w: usize,
        h: usize,
        sx: f32,
        sy: f32,
        state: &CampUiState,
        pri: [u8; 3],
        hi: [u8; 3],
        bg: [u8; 3],
        fg: [u8; 3],
        muted: [u8; 3],
    ) {
        let fh = 42.0 * sy;
        let fy = (h as f32) - fh - 16.0 * sy;
        let fx = 36.0 * sx;
        let fw = (w as f32) - 72.0 * sx;
        fill_parallelogram(buf, w, h, fx, fy, fw, fh, -16.0 * sx, bg, 224);
        fill_parallelogram(buf, w, h, fx, fy, 8.0 * sx, fh, -16.0 * sx, pri, 250);

        let hint = if state.tab == CampTab::Root {
            "[Up/Down] Select   [Enter] Open Tab   [1-6] Quick Jump   [/] Search Apps   [Esc / Super] Close"
        } else {
            "[1-6 / 0] Switch Tab   [Up/Down] Navigate   [Enter] Activate   [Backspace] Back   [Esc] Close"
        };
        self.draw_text(
            buf,
            w,
            h,
            hint,
            (fx + 28.0 * sx) as i32,
            (fy + 11.0 * sy) as i32,
            (fw - 280.0 * sx) as i32,
            15.0 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            fg,
            0.0,
        );
        self.draw_text(
            buf,
            w,
            h,
            "P3R-LINUX-RICE // MAKOTO v1",
            (fx + fw - 270.0 * sx) as i32,
            (fy + 12.0 * sy) as i32,
            245,
            13.5 * sy,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            hi,
            0.0,
        );
        let _ = muted;
    }

    fn measure_single_line_width(
        &mut self,
        text: &str,
        font_size: f32,
        weight: Weight,
        family: Family<'_>,
    ) -> f32 {
        let metrics = Metrics::new(font_size.max(8.0), font_size.max(8.0) * 1.25);
        let mut tbuf = Buffer::new(&mut self.font_system, metrics);
        tbuf.set_size(Some(4096.0), Some(font_size.max(8.0) * 1.6));
        let attrs = Attrs::new().family(family).weight(weight);
        tbuf.set_text(text, &attrs, Shaping::Advanced, None);
        tbuf.shape_until_scroll(&mut self.font_system, false);
        tbuf.layout_runs()
            .map(|r| r.line_w)
            .fold(0.0f32, f32::max)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        buf: &mut [u8],
        width: usize,
        height: usize,
        text: &str,
        left: i32,
        top: i32,
        clip_width: i32,
        font_size: f32,
        weight: Weight,
        family: Family<'_>,
        rgb: [u8; 3],
        scroll_offset_px: f32,
    ) {
        let fs = font_size.max(8.0);
        let metrics = Metrics::new(fs, fs * 1.25);
        let mut tbuf = Buffer::new(&mut self.font_system, metrics);
        tbuf.set_size(Some(4096.0), Some(fs * 1.6));
        let attrs = Attrs::new().family(family).weight(weight);
        tbuf.set_text(text, &attrs, Shaping::Advanced, None);
        tbuf.shape_until_scroll(&mut self.font_system, false);

        let clip_min_x = left.max(0);
        let clip_max_x = (left + clip_width.max(16)).min(width as i32);
        let shift_x = (scroll_offset_px.round()) as i32;
        let color = Color::rgba(rgb[0], rgb[1], rgb[2], 255);

        tbuf.draw(
            &mut self.font_system,
            &mut self.swash_cache,
            color,
            |x, y, w_px, h_px, c| {
                if c.a() == 0 || w_px == 0 || h_px == 0 {
                    return;
                }
                let gx = left - shift_x + x;
                let gy = top + y;
                if gx < clip_min_x || gx >= clip_max_x || gy < 0 || (gy as usize) >= height {
                    return;
                }
                blend_straight_rgba(buf, width, gx as usize, gy as usize, c.r(), c.g(), c.b(), c.a());
            },
        );
    }
}

fn draw_evoker_crosshair(
    buf: &mut [u8],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    elapsed_sec: f32,
    accent: [u8; 3],
) {
    let base_angle = elapsed_sec * 0.72; // Clockwise rotation
    let inner_r = (w as f32) * 0.022;
    let outer_r = (w as f32) * 0.24;
    let base_half = (w as f32) * 0.0018;
    let tip_half = (w as f32) * 0.0052;

    for beam in 0..4 {
        let theta = base_angle + (beam as f32) * std::f32::consts::FRAC_PI_2;
        let dx = theta.cos();
        let dy = theta.sin();
        let nx = -dy;
        let ny = dx;

        let p0 = (cx + dx * inner_r - nx * base_half, cy + dy * inner_r - ny * base_half);
        let p1 = (cx + dx * inner_r + nx * base_half, cy + dy * inner_r + ny * base_half);
        let p2 = (cx + dx * outer_r + nx * tip_half, cy + dy * outer_r + ny * tip_half);
        let p3 = (cx + dx * outer_r - nx * tip_half, cy + dy * outer_r - ny * tip_half);
        fill_quad(buf, w, h, p0, p1, p2, p3, [255, 255, 255], 196);
    }

    // Center Evoker reticle halo
    draw_circle_ring(buf, w, h, cx, cy, (w as f32) * 0.028, 3.0, accent, 210);
    draw_circle_ring(buf, w, h, cx, cy, (w as f32) * 0.056, 1.5, [255, 255, 255], 115);
}

#[allow(clippy::too_many_arguments)]
fn draw_circle_ring(
    buf: &mut [u8],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    rgb: [u8; 3],
    alpha: u8,
) {
    let r_min = (radius - thickness).max(0.0);
    let r_max = radius + thickness;
    let x0 = ((cx - r_max - 1.0).floor() as isize).max(0) as usize;
    let x1 = ((cx + r_max + 1.0).ceil() as isize).min((w - 1) as isize) as usize;
    let y0 = ((cy - r_max - 1.0).floor() as isize).max(0) as usize;
    let y1 = ((cy + r_max + 1.0).ceil() as isize).min((h - 1) as isize) as usize;

    for y in y0..=y1 {
        let dy = (y as f32) - cy;
        for x in x0..=x1 {
            let dx = (x as f32) - cx;
            let d = (dx * dx + dy * dy).sqrt();
            if d >= r_min && d <= r_max {
                let edge = ((thickness - (d - radius).abs()) + 0.5).clamp(0.0, 1.0);
                let a = ((alpha as f32) * edge).round() as u8;
                blend_straight_rgba(buf, w, x, y, rgb[0], rgb[1], rgb[2], a);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_p3r_bar(
    buf: &mut [u8],
    w: usize,
    h: usize,
    x: f32,
    y: f32,
    total_w: f32,
    bar_h: f32,
    frac: f32,
    fill_rgb: [u8; 3],
    track_rgb: [u8; 3],
) {
    fill_parallelogram(buf, w, h, x, y, total_w, bar_h, -8.0, track_rgb, 220);
    let fw = (total_w * frac.clamp(0.02, 1.0)).max(8.0);
    fill_parallelogram(buf, w, h, x, y, fw, bar_h, -8.0, fill_rgb, 245);
}

#[allow(clippy::too_many_arguments)]
fn fill_parallelogram(
    buf: &mut [u8],
    w: usize,
    h: usize,
    x: f32,
    y: f32,
    rect_w: f32,
    rect_h: f32,
    skew_top_dx: f32,
    rgb: [u8; 3],
    alpha: u8,
) {
    let p0 = (x + skew_top_dx, y);
    let p1 = (x + skew_top_dx + rect_w, y);
    let p2 = (x + rect_w, y + rect_h);
    let p3 = (x, y + rect_h);
    fill_quad(buf, w, h, p0, p1, p2, p3, rgb, alpha);
}

#[allow(clippy::too_many_arguments)]
fn fill_quad(
    buf: &mut [u8],
    w: usize,
    h: usize,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    rgb: [u8; 3],
    alpha: u8,
) {
    let min_x = p0.0.min(p1.0).min(p2.0).min(p3.0).floor().max(0.0) as usize;
    let max_x = (p0.0.max(p1.0).max(p2.0).max(p3.0).ceil() as usize).min(w.saturating_sub(1));
    let min_y = p0.1.min(p1.1).min(p2.1).min(p3.1).floor().max(0.0) as usize;
    let max_y = (p0.1.max(p1.1).max(p2.1).max(p3.1).ceil() as usize).min(h.saturating_sub(1));
    if min_x > max_x || min_y > max_y {
        return;
    }

    for py in min_y..=max_y {
        let y = py as f32 + 0.5;
        for px in min_x..=max_x {
            let x = px as f32 + 0.5;
            if point_in_convex_quad(x, y, p0, p1, p2, p3) {
                blend_straight_rgba(buf, w, px, py, rgb[0], rgb[1], rgb[2], alpha);
            }
        }
    }
}

#[inline]
fn point_in_convex_quad(
    x: f32,
    y: f32,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
) -> bool {
    let cross = |a: (f32, f32), b: (f32, f32)| -> f32 { (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0) };
    let c0 = cross(p0, p1);
    let c1 = cross(p1, p2);
    let c2 = cross(p2, p3);
    let c3 = cross(p3, p0);
    (c0 >= 0.0 && c1 >= 0.0 && c2 >= 0.0 && c3 >= 0.0)
        || (c0 <= 0.0 && c1 <= 0.0 && c2 <= 0.0 && c3 <= 0.0)
}

#[allow(clippy::too_many_arguments)]
fn blit_rgba_scaled(
    buf: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_x: i32,
    dst_y: i32,
    out_w: u32,
    out_h: u32,
) {
    if out_w == 0 || out_h == 0 || src_w == 0 || src_h == 0 {
        return;
    }
    for y in 0..out_h as i32 {
        let gy = dst_y + y;
        if gy < 0 || (gy as usize) >= dst_h {
            continue;
        }
        let sy = ((y as u32 * src_h) / out_h) as usize;
        for x in 0..out_w as i32 {
            let gx = dst_x + x;
            if gx < 0 || (gx as usize) >= dst_w {
                continue;
            }
            let sx = ((x as u32 * src_w) / out_w) as usize;
            let si = (sy * (src_w as usize) + sx) * 4;
            if si + 3 < src.len() && src[si + 3] > 0 {
                blend_straight_rgba(buf, dst_w, gx as usize, gy as usize, src[si], src[si + 1], src[si + 2], src[si + 3]);
            }
        }
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn blend_straight_rgba(buf: &mut [u8], width: usize, x: usize, y: usize, r: u8, g: u8, b: u8, a: u8) {
    if a == 0 {
        return;
    }
    let i = (y * width + x) * 4;
    if a == 255 || buf[i + 3] == 0 {
        buf[i] = r;
        buf[i + 1] = g;
        buf[i + 2] = b;
        buf[i + 3] = a;
        return;
    }
    let sa = a as f32 / 255.0;
    let da = buf[i + 3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-4 {
        return;
    }
    let blend = |sc: u8, dc: u8| -> u8 {
        let num = (sc as f32) * sa + (dc as f32) * da * (1.0 - sa);
        (num / out_a).round().clamp(0.0, 255.0) as u8
    };
    buf[i] = blend(r, buf[i]);
    buf[i + 1] = blend(g, buf[i + 1]);
    buf[i + 2] = blend(b, buf[i + 2]);
    buf[i + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn linear_to_srgb_u8(lin: [f32; 3]) -> [u8; 3] {
    [
        (lin[0].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
        (lin[1].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
        (lin[2].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_camp_tabs_and_marquee_scroll_is_single_line() {
        assert_eq!(CampTab::parse("skill"), Some(CampTab::Skill));
        assert_eq!(CampTab::parse("STATUS"), Some(CampTab::Status));
        assert_eq!(CampTab::parse("invalid"), None);
        assert_eq!(CampTab::Skill.clip_key(), "skill");
        assert_eq!(CampTab::Status.clip_key(), "status");

        // Short labels never scroll
        assert_eq!(marquee_offset_px(120.0, 200.0, 2.0), 0.0);
        // Overflowing labels pause initially, then scroll positively, then clamp cleanly
        assert_eq!(marquee_offset_px(320.0, 200.0, 0.2), 0.0);
        assert!(marquee_offset_px(320.0, 200.0, 2.0) > 10.0);
    }

    #[test]
    fn renders_camp_root_and_skill_crosshair_without_empty_frame() {
        let mut renderer = CampUiRenderer::new();
        let theme = CharacterTheme::default();
        let mut state = CampUiState::new(
            QualityTier::Full,
            "0x8086".to_string(),
            "Intel Iris Xe".to_string(),
            417,
            33429,
            42.0,
        );
        let root_px = renderer.render_rgba8(&state, &theme, 960, 540, 0.4);
        assert_eq!(root_px.len(), 960 * 540 * 4);
        let non_zero_root = root_px.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(non_zero_root > 40_000);

        state.set_tab(CampTab::Skill);
        let skill_px = renderer.render_rgba8(&state, &theme, 960, 540, 1.2);
        let non_zero_skill = skill_px.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(non_zero_skill > 40_000);
    }
}
