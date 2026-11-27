#![allow(dead_code)]

use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuPolicy {
    Auto,
    StrictIgpu,
    PreferDiscrete,
}

impl GpuPolicy {
    pub fn parse_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "strict-igpu" | "strict_igpu" => Self::StrictIgpu,
            "prefer-discrete" | "prefer_discrete" => Self::PreferDiscrete,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityTier {
    Full,
    Balanced,
    Lite,
}

impl QualityTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "FULL",
            Self::Balanced => "BALANCED",
            Self::Lite => "LITE",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Full => Self::Balanced,
            Self::Balanced => Self::Lite,
            Self::Lite => Self::Full,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityTierSetting {
    Auto,
    Full,
    Balanced,
    Lite,
}

impl QualityTierSetting {
    pub fn parse_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "full" => Self::Full,
            "balanced" => Self::Balanced,
            "lite" => Self::Lite,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareConfig {
    pub gpu_policy: GpuPolicy,
    pub quality_tier: QualityTierSetting,
}

impl Default for HardwareConfig {
    fn default() -> Self {
        Self {
            gpu_policy: GpuPolicy::Auto,
            quality_tier: QualityTierSetting::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerSource {
    Ac,
    Battery,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerPolicy {
    pub ac_fps: u32,
    pub battery_fps: u32,
    pub battery_static_background: bool,
    pub idle_pause_seconds: u64,
    pub fullscreen_fps: u32,
    pub hidden_overlay_fps: u32,
    pub overlay_ac_fps: u32,
}

impl Default for PowerPolicy {
    fn default() -> Self {
        Self {
            ac_fps: 60,
            battery_fps: 30,
            battery_static_background: false,
            idle_pause_seconds: 60,
            fullscreen_fps: 0,
            hidden_overlay_fps: 0,
            overlay_ac_fps: 60,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GovernorState {
    pub power_source: PowerSource,
    pub idle_secs: u64,
    pub fullscreen_occluded: bool,
    pub dpms_off: bool,
    pub overlay_visible: bool,
}

impl Default for GovernorState {
    fn default() -> Self {
        Self {
            power_source: PowerSource::Ac,
            idle_secs: 0,
            fullscreen_occluded: false,
            dpms_off: false,
            overlay_visible: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramePacing {
    Paused,
    Fps(u32),
}

#[derive(Debug, Clone)]
pub struct PowerGovernor {
    policy: PowerPolicy,
}

impl PowerGovernor {
    pub fn new(policy: PowerPolicy) -> Self {
        Self { policy }
    }

    pub fn background_pacing(&self, state: &GovernorState) -> FramePacing {
        if state.dpms_off || state.idle_secs >= self.policy.idle_pause_seconds {
            return FramePacing::Paused;
        }
        if state.fullscreen_occluded {
            return pacing_from_fps(self.policy.fullscreen_fps);
        }
        match state.power_source {
            PowerSource::Ac => pacing_from_fps(self.policy.ac_fps),
            PowerSource::Battery => {
                if self.policy.battery_static_background {
                    FramePacing::Paused
                } else {
                    pacing_from_fps(self.policy.battery_fps)
                }
            }
        }
    }

    pub fn overlay_pacing(&self, state: &GovernorState) -> FramePacing {
        if state.dpms_off {
            return FramePacing::Paused;
        }
        if !state.overlay_visible {
            return pacing_from_fps(self.policy.hidden_overlay_fps);
        }
        match state.power_source {
            PowerSource::Ac => pacing_from_fps(self.policy.overlay_ac_fps),
            PowerSource::Battery => pacing_from_fps(self.policy.battery_fps),
        }
    }
}

fn pacing_from_fps(fps: u32) -> FramePacing {
    if fps == 0 {
        FramePacing::Paused
    } else {
        FramePacing::Fps(fps)
    }
}

pub fn read_system_ram_mb(meminfo_path: &Path) -> u64 {
    let Ok(text) = fs::read_to_string(meminfo_path) else {
        return 16384;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: u64 = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            if kb > 0 {
                return kb / 1024;
            }
        }
    }
    16384
}

pub fn resolve_quality_tier(
    setting: QualityTierSetting,
    adapter_name: &str,
    device_type: wgpu::DeviceType,
    total_ram_mb: u64,
    cpu_threads: usize,
) -> QualityTier {
    match setting {
        QualityTierSetting::Full => return QualityTier::Full,
        QualityTierSetting::Balanced => return QualityTier::Balanced,
        QualityTierSetting::Lite => return QualityTier::Lite,
        QualityTierSetting::Auto => {}
    }

    let lower = adapter_name.to_ascii_lowercase();
    let legacy_igpu_tokens = [
        "uhd graphics 6",
        "hd graphics 5",
        "hd graphics 6",
        "hd graphics 4",
        "vega 3",
        "vega 6",
        "llvmpipe",
        "lavapipe",
    ];
    let is_legacy_or_sw = device_type == wgpu::DeviceType::Cpu
        || legacy_igpu_tokens.iter().any(|tok| lower.contains(tok));
    if is_legacy_or_sw || (total_ram_mb > 0 && total_ram_mb <= 8192) || cpu_threads <= 4 {
        return QualityTier::Lite;
    }

    let high_perf_igpu_tokens = ["iris xe", "arc", "radeon 780m", "radeon 680m", "rdna"];
    if device_type == wgpu::DeviceType::IntegratedGpu
        && total_ram_mb <= 12288
        && !high_perf_igpu_tokens.iter().any(|tok| lower.contains(tok))
    {
        return QualityTier::Balanced;
    }

    QualityTier::Full
}

pub fn effective_power_policy(base: &PowerPolicy, tier: QualityTier) -> PowerPolicy {
    match tier {
        QualityTier::Full => base.clone(),
        QualityTier::Balanced => PowerPolicy {
            ac_fps: base.ac_fps.min(30),
            battery_fps: base.battery_fps.min(30),
            battery_static_background: true,
            idle_pause_seconds: base.idle_pause_seconds,
            fullscreen_fps: base.fullscreen_fps,
            hidden_overlay_fps: base.hidden_overlay_fps,
            overlay_ac_fps: base.overlay_ac_fps.min(60),
        },
        QualityTier::Lite => PowerPolicy {
            ac_fps: 0,
            battery_fps: base.battery_fps.min(30),
            battery_static_background: true,
            idle_pause_seconds: base.idle_pause_seconds,
            fullscreen_fps: 0,
            hidden_overlay_fps: base.hidden_overlay_fps,
            overlay_ac_fps: base.overlay_ac_fps.min(30),
        },
    }
}

pub fn read_sysfs_power_status(sysfs_root: &Path) -> (PowerSource, Option<u8>) {
    let Ok(entries) = fs::read_dir(sysfs_root) else {
        return (PowerSource::Ac, None);
    };

    let mut has_battery = false;
    let mut ac_online = false;
    let mut battery_capacity: Option<u8> = None;

    for entry in entries.flatten() {
        let dir = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let supply_type = fs::read_to_string(dir.join("type"))
            .unwrap_or_default()
            .trim()
            .to_string();

        if supply_type == "Mains" || name.starts_with("ACAD") || name.starts_with("AC") {
            if let Ok(val) = fs::read_to_string(dir.join("online")) {
                if val.trim() == "1" {
                    ac_online = true;
                }
            }
        } else if supply_type == "Battery" || name.starts_with("BAT") {
            has_battery = true;
            if battery_capacity.is_none() {
                if let Ok(cap) = fs::read_to_string(dir.join("capacity")) {
                    if let Ok(parsed) = cap.trim().parse::<u8>() {
                        battery_capacity = Some(parsed.min(100));
                    }
                }
            }
        }
    }

    let source = if ac_online || !has_battery {
        PowerSource::Ac
    } else {
        PowerSource::Battery
    };
    (source, battery_capacity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn enforces_ac_battery_fullscreen_idle_dpms_and_hidden_pacing() {
        let gov = PowerGovernor::new(PowerPolicy::default());

        let ac_idle = GovernorState::default();
        assert_eq!(gov.background_pacing(&ac_idle), FramePacing::Fps(60));
        assert_eq!(gov.overlay_pacing(&ac_idle), FramePacing::Paused);

        let battery_state = GovernorState {
            power_source: PowerSource::Battery,
            ..Default::default()
        };
        assert_eq!(gov.background_pacing(&battery_state), FramePacing::Fps(30));

        let fullscreen_state = GovernorState {
            fullscreen_occluded: true,
            ..Default::default()
        };
        assert_eq!(gov.background_pacing(&fullscreen_state), FramePacing::Paused);

        let idle_paused = GovernorState {
            idle_secs: 60,
            ..Default::default()
        };
        assert_eq!(gov.background_pacing(&idle_paused), FramePacing::Paused);

        let dpms_paused = GovernorState {
            dpms_off: true,
            overlay_visible: true,
            ..Default::default()
        };
        assert_eq!(gov.background_pacing(&dpms_paused), FramePacing::Paused);
        assert_eq!(gov.overlay_pacing(&dpms_paused), FramePacing::Paused);

        let overlay_active_ac = GovernorState {
            overlay_visible: true,
            ..Default::default()
        };
        assert_eq!(gov.overlay_pacing(&overlay_active_ac), FramePacing::Fps(60));

        let static_gov = PowerGovernor::new(PowerPolicy {
            battery_static_background: true,
            ..PowerPolicy::default()
        });
        assert_eq!(static_gov.background_pacing(&battery_state), FramePacing::Paused);
    }

    #[test]
    fn reads_sysfs_ac_and_battery_fixtures() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("p3r-power-test-{nanos}"));
        let ac_dir = root.join("ACAD");
        let bat_dir = root.join("BAT1");
        fs::create_dir_all(&ac_dir).expect("create ac fixture");
        fs::create_dir_all(&bat_dir).expect("create bat fixture");

        fs::write(ac_dir.join("type"), "Mains\n").unwrap();
        fs::write(ac_dir.join("online"), "0\n").unwrap();
        fs::write(bat_dir.join("type"), "Battery\n").unwrap();
        fs::write(bat_dir.join("capacity"), "72\n").unwrap();

        assert_eq!(
            read_sysfs_power_status(&root),
            (PowerSource::Battery, Some(72))
        );

        fs::write(ac_dir.join("online"), "1\n").unwrap();
        assert_eq!(read_sysfs_power_status(&root), (PowerSource::Ac, Some(72)));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_low_spec_and_hardware_tiers_across_gpus() {
        assert_eq!(
            resolve_quality_tier(
                QualityTierSetting::Auto,
                "Intel(R) UHD Graphics 620 (KBL GT2)",
                wgpu::DeviceType::IntegratedGpu,
                8192,
                8,
            ),
            QualityTier::Lite
        );
        assert_eq!(
            resolve_quality_tier(
                QualityTierSetting::Auto,
                "Intel(R) Iris(R) Xe Graphics (ADL GT2)",
                wgpu::DeviceType::IntegratedGpu,
                16384,
                16,
            ),
            QualityTier::Full
        );
        assert_eq!(
            resolve_quality_tier(
                QualityTierSetting::Auto,
                "AMD Radeon Vega 3 Graphics",
                wgpu::DeviceType::IntegratedGpu,
                16384,
                4,
            ),
            QualityTier::Lite
        );
        assert_eq!(
            resolve_quality_tier(
                QualityTierSetting::Auto,
                "NVIDIA GeForce RTX 3060",
                wgpu::DeviceType::DiscreteGpu,
                32768,
                16,
            ),
            QualityTier::Full
        );

        let base = PowerPolicy::default();
        let lite = effective_power_policy(&base, QualityTier::Lite);
        assert_eq!(lite.ac_fps, 0);
        assert_eq!(lite.overlay_ac_fps, 30);
        assert!(lite.battery_static_background);

        let gov = PowerGovernor::new(lite);
        assert_eq!(gov.background_pacing(&GovernorState::default()), FramePacing::Paused);
        let overlay_ac = GovernorState {
            overlay_visible: true,
            ..Default::default()
        };
        assert_eq!(gov.overlay_pacing(&overlay_ac), FramePacing::Fps(30));
    }
}
