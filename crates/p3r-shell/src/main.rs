mod anim;
mod camp_ui;
mod capture;
mod gpu;
mod hud;
mod loader;
mod mpris;
mod niri;
mod power;
mod telemetry;
mod wayland;

use crate::gpu::prebuild_gpu;
use crate::loader::{default_baked_dir, load_baked_assets, load_shell_config};
use crate::power::GpuPolicy;
use crate::wayland::{run_shell, socket_path};
use std::env;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Instant;

fn send_socket_command(cmd: &str) -> Result<(), String> {
    let sock = socket_path();
    let mut stream = UnixStream::connect(&sock)
        .map_err(|e| format!("failed to connect to {}: {e}", sock.display()))?;
    stream
        .write_all(cmd.as_bytes())
        .map_err(|e| format!("failed to send '{cmd}': {e}"))?;
    Ok(())
}

fn main() {
    let boot_start = Instant::now();
    let args: Vec<String> = env::args().collect();
    let mut spike_bench = false;
    let mut baked_dir = default_baked_dir();
    let mut theme_path: Option<PathBuf> = None;
    let mut socket_cmd: Option<String> = None;

    let mut idx = 1;
    while idx < args.len() {
        match args[idx].as_str() {
            "--spike-bench" => {
                spike_bench = true;
                idx += 1;
            }
            "--toggle" => {
                socket_cmd = Some("toggle".to_string());
                idx += 1;
            }
            "--show" => {
                socket_cmd = Some("show".to_string());
                idx += 1;
            }
            "--hide" => {
                socket_cmd = Some("hide".to_string());
                idx += 1;
            }
            "--quit" => {
                socket_cmd = Some("quit".to_string());
                idx += 1;
            }
            "--tab" if idx + 1 < args.len() => {
                socket_cmd = Some(format!("tab:{}", args[idx + 1]));
                idx += 2;
            }
            "--query" if idx + 1 < args.len() => {
                socket_cmd = Some(format!("query:{}", args[idx + 1]));
                idx += 2;
            }
            "--baked-dir" if idx + 1 < args.len() => {
                baked_dir = PathBuf::from(&args[idx + 1]);
                idx += 2;
            }
            "--theme" if idx + 1 < args.len() => {
                theme_path = Some(PathBuf::from(&args[idx + 1]));
                idx += 2;
            }
            other => {
                eprintln!(
                    "usage: p3r-shell [--spike-bench] [--baked-dir DIR] [--theme FILE] [--toggle|--show|--hide|--quit|--tab TAB|--query TEXT]\nunknown option: {other}"
                );
                std::process::exit(64);
            }
        }
    }

    if let Some(cmd) = socket_cmd {
        if let Err(err) = send_socket_command(&cmd) {
            eprintln!("p3r-shell: {err}");
            std::process::exit(1);
        }
        return;
    }

    let telemetry_out = env::var("P3R_TELEMETRY_OUT")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    let load_dir = baked_dir.clone();
    let assets_thread = std::thread::spawn(move || load_baked_assets(&load_dir, "PC0051"));
    let shell_config = load_shell_config(theme_path.as_deref());
    let baked_dir_gpu = baked_dir.clone();
    let theme_gpu = shell_config.active_character().colors;
    let mut hw_gpu = shell_config.hardware.clone();
    if spike_bench && env::var_os("P3R_GPU_POLICY").is_none() && hw_gpu.gpu_policy == GpuPolicy::Auto {
        // Preserve strict integrated GPU check in spike benchmarks unless user overrides policy.
        hw_gpu.gpu_policy = GpuPolicy::Auto;
    }
    let gpu_thread =
        std::thread::spawn(move || prebuild_gpu(assets_thread, &baked_dir_gpu, theme_gpu, hw_gpu));

    if let Err(err) = run_shell(
        boot_start,
        gpu_thread,
        shell_config,
        spike_bench,
        telemetry_out,
    ) {
        eprintln!("p3r-shell: {err}");
        std::process::exit(1);
    }
}
