#![allow(dead_code)]

use crate::camp_ui::load_p3r_fonts_into;
use crate::loader::CharacterTheme;
use crate::mpris::{format_track_line, MprisState};
use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight};
use std::time::{SystemTime, UNIX_EPOCH};

const SYNODIC_MONTH_DAYS: f64 = 29.530588853;
const KNOWN_NEW_MOON_UNIX: i64 = 947_182_440; // 2000-01-06 18:14:00 UTC

#[repr(C)]
struct LibcTm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: i64,
    tm_zone: *const i8,
}

unsafe extern "C" {
    fn localtime_r(timep: *const i64, result: *mut LibcTm) -> *mut LibcTm;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoonPhaseInfo {
    pub label: &'static str,
    pub days_to_full: u8,
    pub illumination_pct: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalClock {
    pub month: u8,
    pub day: u8,
    pub weekday_idx: u8,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HudState {
    pub clock: LocalClock,
    pub moon: MoonPhaseInfo,
    pub workspace_label: String,
    pub mpris: Option<MprisState>,
    pub battery_pct: Option<u8>,
    pub on_ac: bool,
}

pub fn lunar_phase_from_unix(unix_secs: i64) -> MoonPhaseInfo {
    let delta_days = (unix_secs - KNOWN_NEW_MOON_UNIX) as f64 / 86_400.0;
    let age = delta_days.rem_euclid(SYNODIC_MONTH_DAYS);
    let half = SYNODIC_MONTH_DAYS * 0.5;
    let phase_norm = age / SYNODIC_MONTH_DAYS;
    let illum = (0.5 * (1.0 - (2.0 * std::f64::consts::PI * phase_norm).cos()) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;

    let dist_to_full = (age - half).abs();
    let label = if dist_to_full < 0.75 {
        "FULL"
    } else if age < 1.2 || age > SYNODIC_MONTH_DAYS - 1.2 {
        "NEW"
    } else if (age - SYNODIC_MONTH_DAYS * 0.25).abs() < 1.2
        || (age - SYNODIC_MONTH_DAYS * 0.75).abs() < 1.2
    {
        "HALF"
    } else if age < half {
        if age < SYNODIC_MONTH_DAYS * 0.25 {
            "CRESCENT"
        } else {
            "GIBBOUS"
        }
    } else if age < SYNODIC_MONTH_DAYS * 0.75 {
        "GIBBOUS"
    } else {
        "CRESCENT"
    };

    let days_to_full = if dist_to_full < 0.75 {
        0
    } else if age < half {
        (half - age).round().max(1.0) as u8
    } else {
        (SYNODIC_MONTH_DAYS - age + half).round().max(1.0) as u8
    };

    MoonPhaseInfo {
        label,
        days_to_full,
        illumination_pct: illum,
    }
}

pub fn weekday_short(idx: u8) -> &'static str {
    match idx {
        0 => "SUN",
        1 => "MON",
        2 => "TUE",
        3 => "WED",
        4 => "THU",
        5 => "FRI",
        _ => "SAT",
    }
}

pub fn period_label_for_hour(hour: u8) -> &'static str {
    match hour {
        0 => "DARK HOUR",
        1..=4 => "LATE NIGHT",
        5..=10 => "MORNING",
        11..=14 => "DAYTIME",
        15..=17 => "AFTER SCHOOL",
        _ => "EVENING",
    }
}

pub fn local_clock_now() -> LocalClock {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut tm = LibcTm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 126,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: -1,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    unsafe {
        localtime_r(&secs, &mut tm);
    }
    LocalClock {
        month: (tm.tm_mon + 1).clamp(1, 12) as u8,
        day: tm.tm_mday.clamp(1, 31) as u8,
        weekday_idx: tm.tm_wday.clamp(0, 6) as u8,
        hour: tm.tm_hour.clamp(0, 23) as u8,
        minute: tm.tm_min.clamp(0, 59) as u8,
    }
}

pub fn current_moon_phase() -> MoonPhaseInfo {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    lunar_phase_from_unix(secs)
}

pub struct HudRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
}

impl HudRenderer {
    pub fn new() -> Self {
        let mut font_system = FontSystem::new();
        load_p3r_fonts_into(&mut font_system);
        Self {
            font_system,
            swash_cache: SwashCache::new(),
        }
    }

    pub fn render_argb8888(
        &mut self,
        state: &HudState,
        theme: &CharacterTheme,
        width: u32,
        height: u32,
    ) -> Vec<u8> {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let mut buf = vec![0u8; w * h * 4];

        let bg_rgb = linear_to_srgb_u8(theme.colors.deep_bg);
        let pri_rgb = linear_to_srgb_u8(theme.primary);
        let hi_rgb = linear_to_srgb_u8(theme.highlight);
        let fg_rgb = linear_to_srgb_u8(theme.text_primary);
        let muted_rgb = linear_to_srgb_u8(theme.text_muted);

        // Angled P3R corner plate background + leading diagonal slash bar.
        for y in 0..h {
            let slant_x = ((h - 1 - y) * 26) / h.max(1);
            for x in 0..w {
                if x < slant_x {
                    continue;
                }
                let offset = x - slant_x;
                let (rgb, alpha) = if offset < 7 {
                    (hi_rgb, 250u8)
                } else if offset < 12 {
                    (pri_rgb, 240u8)
                } else {
                    (bg_rgb, 224u8)
                };
                put_premul_px(&mut buf, w, x, y, rgb[0], rgb[1], rgb[2], alpha);
            }
        }

        let date_str = format!(
            "{:02}/{:02} {}",
            state.clock.month,
            state.clock.day,
            weekday_short(state.clock.weekday_idx)
        );
        let clock_str = format!("{:02}:{:02}", state.clock.hour, state.clock.minute);
        let period_str = period_label_for_hour(state.clock.hour);
        let moon_str = if state.moon.days_to_full == 0 {
            format!("{} MOON  ({}%)", state.moon.label, state.moon.illumination_pct)
        } else {
            format!(
                "{}  NEXT FULL: {}d",
                state.moon.label, state.moon.days_to_full
            )
        };
        let pwr_str = match (state.on_ac, state.battery_pct) {
            (true, Some(pct)) => format!("{} | AC {}%", state.workspace_label, pct),
            (false, Some(pct)) => format!("{} | BAT {}%", state.workspace_label, pct),
            _ => format!("{} | AC", state.workspace_label),
        };
        let raw_mpris = state
            .mpris
            .as_ref()
            .map(format_track_line)
            .unwrap_or_else(|| format!("{}  READY", theme.label.to_uppercase()));
        let mpris_str: String = if raw_mpris.chars().count() > 38 {
            let prefix: String = raw_mpris.chars().take(35).collect();
            format!("{prefix}...")
        } else {
            raw_mpris
        };

        self.draw_text(
            &mut buf,
            w,
            h,
            &date_str,
            30,
            10,
            21.0,
            Weight::BLACK,
            Family::Name("FOT-SkipPro-E"),
            fg_rgb,
        );
        self.draw_text(
            &mut buf,
            w,
            h,
            &clock_str,
            156,
            13,
            17.0,
            Weight::BOLD,
            Family::Name("JetBrains Mono"),
            hi_rgb,
        );
        self.draw_text(
            &mut buf,
            w,
            h,
            period_str,
            222,
            15,
            12.5,
            Weight::SEMIBOLD,
            Family::Name("Be Vietnam Pro"),
            fg_rgb,
        );
        self.draw_text(
            &mut buf,
            w,
            h,
            &moon_str,
            30,
            44,
            13.5,
            Weight::BOLD,
            Family::Name("Be Vietnam Pro"),
            fg_rgb,
        );
        self.draw_text(
            &mut buf,
            w,
            h,
            &pwr_str,
            30,
            70,
            12.5,
            Weight::MEDIUM,
            Family::Name("JetBrains Mono"),
            muted_rgb,
        );
        self.draw_text(
            &mut buf,
            w,
            h,
            &mpris_str,
            30,
            98,
            12.5,
            Weight::NORMAL,
            Family::Name("Be Vietnam Pro"),
            hi_rgb,
        );

        buf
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
        font_size: f32,
        weight: Weight,
        family: Family<'_>,
        rgb: [u8; 3],
    ) {
        let metrics = Metrics::new(font_size, font_size * 1.25);
        let mut tbuf = Buffer::new(&mut self.font_system, metrics);
        tbuf.set_size(
            Some((width as i32 - left - 8).max(32) as f32),
            Some((height as i32 - top).max(16) as f32),
        );
        let attrs = Attrs::new().family(family).weight(weight);
        tbuf.set_text(text, &attrs, Shaping::Advanced, None);
        tbuf.shape_until_scroll(&mut self.font_system, false);

        let color = Color::rgba(rgb[0], rgb[1], rgb[2], 255);
        tbuf.draw(
            &mut self.font_system,
            &mut self.swash_cache,
            color,
            |x, y, w_px, h_px, c| {
                if c.a() == 0 || w_px == 0 || h_px == 0 {
                    return;
                }
                let gx = left + x;
                let gy = top + y;
                if gx < 0 || gy < 0 || (gx as usize) >= width || (gy as usize) >= height {
                    return;
                }
                blend_argb_px(buf, width, gx as usize, gy as usize, c.r(), c.g(), c.b(), c.a());
            },
        );
    }
}

fn linear_to_srgb_u8(lin: [f32; 3]) -> [u8; 3] {
    [
        (lin[0].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
        (lin[1].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
        (lin[2].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
    ]
}

#[allow(clippy::too_many_arguments)]
fn put_premul_px(buf: &mut [u8], width: usize, x: usize, y: usize, r: u8, g: u8, b: u8, a: u8) {
    let i = (y * width + x) * 4;
    let af = a as u16;
    buf[i] = ((b as u16 * af) / 255) as u8;
    buf[i + 1] = ((g as u16 * af) / 255) as u8;
    buf[i + 2] = ((r as u16 * af) / 255) as u8;
    buf[i + 3] = a;
}

#[allow(clippy::too_many_arguments)]
fn blend_argb_px(buf: &mut [u8], width: usize, x: usize, y: usize, r: u8, g: u8, b: u8, a: u8) {
    let i = (y * width + x) * 4;
    let sa = a as u32;
    let inv = 255 - sa;
    let sr = (r as u32 * sa) / 255;
    let sg = (g as u32 * sa) / 255;
    let sb = (b as u32 * sa) / 255;

    buf[i] = (sb + (buf[i] as u32 * inv) / 255).min(255) as u8;
    buf[i + 1] = (sg + (buf[i + 1] as u32 * inv) / 255).min(255) as u8;
    buf[i + 2] = (sr + (buf[i + 2] as u32 * inv) / 255).min(255) as u8;
    buf[i + 3] = (sa + (buf[i + 3] as u32 * inv) / 255).min(255) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_known_lunar_phases_and_period_labels() {
        let new_moon = lunar_phase_from_unix(KNOWN_NEW_MOON_UNIX);
        assert_eq!(new_moon.label, "NEW");
        assert!(new_moon.illumination_pct <= 2);

        let full_unix = KNOWN_NEW_MOON_UNIX + (14.765 * 86_400.0) as i64;
        let full_moon = lunar_phase_from_unix(full_unix);
        assert_eq!(full_moon.label, "FULL");
        assert_eq!(full_moon.days_to_full, 0);
        assert!(full_moon.illumination_pct >= 98);

        let half_unix = KNOWN_NEW_MOON_UNIX + (7.38 * 86_400.0) as i64;
        let half_moon = lunar_phase_from_unix(half_unix);
        assert_eq!(half_moon.label, "HALF");

        assert_eq!(period_label_for_hour(0), "DARK HOUR");
        assert_eq!(period_label_for_hour(8), "MORNING");
        assert_eq!(period_label_for_hour(16), "AFTER SCHOOL");
        assert_eq!(period_label_for_hour(22), "EVENING");
    }

    #[test]
    fn rasterizes_p3r_hud_card_with_cosmic_text() {
        let mut renderer = HudRenderer::new();
        let theme = CharacterTheme::default();
        let state = HudState {
            clock: LocalClock {
                month: 11,
                day: 27,
                weekday_idx: 5,
                hour: 23,
                minute: 5,
            },
            moon: MoonPhaseInfo {
                label: "FULL",
                days_to_full: 0,
                illumination_pct: 100,
            },
            workspace_label: "WS 1".to_string(),
            mpris: Some(MprisState {
                player_name: "org.mpris.MediaPlayer2.mpv".to_string(),
                title: "Color Your Night".to_string(),
                artist: "Lotus Juice".to_string(),
                playing: true,
            }),
            battery_pct: Some(85),
            on_ac: true,
        };

        let pixels = renderer.render_argb8888(&state, &theme, 360, 136);
        assert_eq!(pixels.len(), 360 * 136 * 4);
        // Bottom-left triangle corner outside the diagonal plate stays transparent, while right plate has glyphs.
        assert_eq!(pixels[3], 0);
        let opaque_count = pixels.chunks_exact(4).filter(|px| px[3] > 200).count();
        assert!(opaque_count > 30_000, "expected solid HUD plate pixels");
    }
}
