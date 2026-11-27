use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct PerfTelemetry {
    pub cold_start_ms: f64,
    pub hidden_frame_callbacks_per_sec: f64,
    pub rss_mb: f64,
    pub vram_mb: f64,
    pub active_frame_p95_ms: f64,
    pub capture_ms: f64,
    pub gpu_vendor: String,
    pub nvidia_nodes_opened: usize,
    pub surface_recovery_ok: bool,
    pub recovery_rss_delta_mb: f64,
}

pub fn read_self_rss_mb() -> f64 {
    let Ok(status) = fs::read_to_string("/proc/self/status") else {
        return 0.0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb: f64 = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            return kb / 1024.0;
        }
    }
    0.0
}

pub fn count_nvidia_nodes_opened() -> usize {
    let mut nvidia_nodes = HashSet::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("renderD") {
                continue;
            }
            let vendor_path = entry.path().join("device/vendor");
            if let Ok(vendor) = fs::read_to_string(vendor_path) {
                if vendor.trim().eq_ignore_ascii_case("0x10de") {
                    nvidia_nodes.insert(format!("/dev/dri/{name}"));
                }
            }
        }
    }

    let mut count = 0usize;
    if let Ok(fds) = fs::read_dir("/proc/self/fd") {
        for fd in fds.flatten() {
            if let Ok(target) = fs::read_link(fd.path()) {
                let s = target.to_string_lossy();
                if nvidia_nodes.iter().any(|n| s.contains(n)) {
                    count += 1;
                }
            }
        }
    }
    if let Ok(maps) = fs::read_to_string("/proc/self/maps") {
        for line in maps.lines() {
            let lower = line.to_ascii_lowercase();
            if lower.contains("nvidia_icd") || lower.contains("libglx_nvidia") {
                count += 1;
            }
        }
    }
    count
}

pub fn percentile_95(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let idx = ((sorted.len() as f64) * 0.95).ceil() as usize;
    let clamped = idx.saturating_sub(1).min(sorted.len() - 1);
    sorted[clamped]
}

pub fn write_telemetry_json(path: &Path, telemetry: &PerfTelemetry) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(telemetry).map_err(std::io::Error::other)?;
    fs::write(path, json)
}
