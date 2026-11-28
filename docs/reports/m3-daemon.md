# M3 report: daemon on niri

Date: 2026-11-29. Outcome: `p3r-daemon` runs as a resident process, shows the Root scene as a layer-shell Overlay over a snapshot of the desktop, presents through a Vulkan swapchain on the Intel iGPU, and submits no frame while idle. Verified inside a nested niri window only; no keyboard input was injected (see `daemon.keys_end_to_end`).

## What exists
- `p3r-render`: `Renderer::new_for_present`, `PresentTarget` (swapchain, resize, out-of-date handling); `draw_ui` and presenting share one draw path (`Sink`). The Vulkan loader is restricted to the Intel driver file before first use.
- `p3r-daemon` (new): `ipc` (unix socket, single instance, stale socket replaced), `surface` (layer shell Overlay, exclusive keyboard, screencopy snapshot, poll loop), `snapshot` (shm conversion, output transform), `policy` (`FramePolicy`, `Controller`), `app` (Root scene over the snapshot), CLI `run | show | hide | toggle | quit | capture PNG | gpu`.
- `scripts/in-nested-niri.sh` (throw-away nested niri, nothing under `~/.config`), `scripts/preview-nested.sh`, `scripts/measure-daemon.sh`.

## Measured (nested niri, this machine, 30 s idle with the overlay shown)
| quantity | value |
|---|---|
| frames presented (after 1 frame at show) | 0 |
| process CPU time | 0 ticks (0.00 s) |
| DRM render engine time | 0 ns |
| NVIDIA device files held | 0 |
| NVIDIA runtime status before / after | active / active (another process holds it; "suspended" is not proven) |

Raw: `out/m3-idle.json`. Before the loader restriction the same process held **12** NVIDIA device files: earlier milestones' "Intel only" was not true at device-file level. Fixed and covered by `gpu_check_selects_intel_and_opens_no_nvidia_device`.

## Seen (out/m3-root.png, not committed)
Upright desktop snapshot over the whole output, with the five identified Root labels and the red wedge on SKILL drawn over it. Absent by design: Makoto (no recoverable composition or camera, `camp.compose_pass`), the game's monochrome pass (`daemon.backdrop_monochrome`), SYSTEM/STATS/CALENDAR/SOCIAL LINK labels (`ui.root_label_sources`). All Root parameters are the M2 placeholders (`render.chosen_constants.m3`).

## Findings
- niri refused SCTK `SlotPool` buffers for screencopy ("invalid buffer") with identical wire values; a plain memfd pool works. Cause unknown.
- Screencopy is in the output's physical orientation. The nested niri reports `Flipped180` and its capture arrives mirrored; the snapshot is turned upright with `wl_output.transform`. Only Normal and Flipped180 were checked against a compositor.

## Review fix pass
A fresh reviewer found a hang after an output is removed, a Vulkan/Wayland surface teardown order on close, an invisible overlay left holding the keyboard after a lost surface, a lost wakeup in the poll loop, a loader restriction that failed open after its first error, and a default-run test that loaded the NVIDIA driver. All fixed except that the first four have no automated test (they need a compositor-initiated unplug or close, which nested niri here cannot provoke). Deferred minors: ledger-m3.md.

## Not verified
Key input end to end (unit-tested mapping only); a real DRM output (nested only); multi-output (first listed output used); output rotation other than Flipped180; hot-unplug and compositor-initiated close (fixed by reading the code, never provoked); HiDPI scale (no `buffer_scale`, output would be blurry); the NVIDIA runtime-suspend claim.
