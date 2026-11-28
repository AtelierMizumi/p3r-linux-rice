//! The daemon must never wake the discrete GPU. The first test skips without P3R_REQUIRE_GPU=1 (it fails instead
//! when set); the second also needs P3R_ALLOW_NVIDIA_PROBE=1 because it deliberately loads the NVIDIA driver.
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_p3r-daemon"))
}

fn gpu_required() -> bool {
    std::env::var("P3R_REQUIRE_GPU").as_deref() == Ok("1")
}

#[test]
fn gpu_check_selects_intel_and_opens_no_nvidia_device() {
    let out = bin().arg("gpu").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if !out.status.success() {
        assert!(!gpu_required(), "no usable Intel device: {}", String::from_utf8_lossy(&out.stderr));
        eprintln!("skipped: no usable Intel device (set P3R_REQUIRE_GPU=1 to fail instead)");
        return;
    }
    assert!(text.contains("vendor: 0x8086"), "{text}");
    assert!(text.contains("nvidia_device_fds: 0"), "the daemon holds an NVIDIA device open:\n{text}");
}

#[test]
fn only_nvidia_icd_is_refused_with_a_message() {
    // Loading the NVIDIA driver opens its device and can wake the discrete GPU: opt in explicitly.
    if std::env::var("P3R_ALLOW_NVIDIA_PROBE").as_deref() != Ok("1") {
        eprintln!("skipped: loads the NVIDIA driver; set P3R_ALLOW_NVIDIA_PROBE=1 to run");
        return;
    }
    let icd = std::path::Path::new("/usr/share/vulkan/icd.d/nvidia_icd.json");
    if !icd.exists() {
        eprintln!("skipped: no NVIDIA ICD file on this machine");
        return;
    }
    let out = bin().arg("gpu").env("VK_DRIVER_FILES", icd).output().unwrap();
    assert!(!out.status.success(), "must refuse, got: {}", String::from_utf8_lossy(&out.stdout));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("0x8086") || err.to_lowercase().contains("intel"), "{err}");
}
