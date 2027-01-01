//! `p3r-daemon gpu`: which device the renderer picks, and whether this process holds an NVIDIA device open.
use p3r_render::{Policy, Renderer};

/// Count of open file descriptors of this process that point at an NVIDIA device node.
pub fn nvidia_device_fds() -> usize {
    let Ok(dir) = std::fs::read_dir("/proc/self/fd") else { return 0 };
    dir.flatten()
        .filter_map(|e| std::fs::read_link(e.path()).ok())
        .filter(|t| t.to_string_lossy().starts_with("/dev/nvidia"))
        .count()
}

pub fn report() -> Result<String, String> {
    let r = Renderer::new(Policy::for_this_machine()).map_err(|e| e.to_string())?;
    let i = r.device_info();
    Ok(format!("device: {}\nvendor: 0x{:04x}\nnvidia_device_fds: {}\n", i.name, i.vendor_id, nvidia_device_fds()))
}
