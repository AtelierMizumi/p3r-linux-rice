# M6 report: Session and polish

Date: 2026-12-01. Outcome: `p3r-daemon` now reads its menu bindings from packed `P3R/Config/DefaultInput.ini` plus an optional owner-editable JSON alias layer (`~/.config/p3r-desktop/keybindings.json`), plays the 8 extracted UI WAV cues non-blockingly via `pw-play` (`NullPlayer` when `P3R_NO_AUDIO=1`), supports deterministic `wl_keyboard::RepeatInfo` key repeat, HiDPI `wl_surface.set_buffer_scale` physical scaling, focused multi-output selection via `niri msg --json focused-output`, optional `zwp_text_input_v3` IME composition on Skill search (`Filter: <query>[<preedit>]`), atomic `0o700`/`0o600` socket creation, a crash-loop supervisor with minimal recovery menu (`p3r-daemon fallback`), and owner-run `p3r-niri` SDDM session install/uninstall scripts preserving `KDE Plasma`, `Niri`, and `p3r-niri-legacy`. **Not** verified on real hardware: live SDDM login, exclusive keyboard / physical 2x HiDPI output, live Telex/Japanese `fcitx5` composition on DRM output, and NVIDIA PCI `runtime_status=suspended`.

## What exists
- `p3r-data`: `input_config.rs` (`DefaultInputTable::parse` for `[/Script/Engine.InputSettings]`), `audio.rs` (`UiCue::ALL` 8 UI cues, `validate_wav_header`), `tests/m6_assets.rs`; `data/pack-recipe.json` updated to 132 entries (`pack-dev.before-m6` preserved at 123 entries).
- `p3r-ui`: `skill.rs` (`preedit`, `set_preedit`, `Filter: <filter>[<preedit>]` rendering, clearing preedit on category change and `Back`).
- `p3r-daemon`:
  - `input.rs`: `KeyMap` merging `DefaultInput.ini` + JSON `AliasOverrides` (`deny_unknown_fields`); printable game keys (`W/A/S/D/SpaceBar/L/K/O/E/R`) navigate on `Root`/`System`/`Config`/`Shortcuts` and type into `Filter:` on `Screen::Skill`.
  - `audio.rs`: `CuePlayer` (`PwPlayPlayer` with `0o700`/`0o600` runtime WAV cache, `strip_daemon_env`, non-head-of-line-blocking `try_wait` reaper, `NullPlayer`, `FakePlayer`).
  - `repeat.rs` & `surface.rs`: `KeyRepeat` (`MAX_CATCHUP_REPEATS = 4`, cleared on focus loss/capability removal), `choose_output_index`, `physical_size`, `set_buffer_scale`, optional `ZwpTextInputManagerV3` / `ZwpTextInputV3` (`Dispatch2`).
  - `ime.rs`: double-buffered `ImeState` (`done` commit, UTF-8 safe `delete_before_bytes`, `ime_should_be_active`), `Controller::apply_ime` & `Wl::reset_ime`.
  - `ipc.rs` & `fallback.rs`: atomic `0o700` staging dir + `0o600` chmod + rename; `p3r-daemon fallback --reason MSG [--no-tty]` (`EXIT_RETRY = 10`, `EXIT_QUIT_SESSION = 11`).
- Session, scripts & docs: `session/p3r-niri.desktop`, `session/p3r-niri.kdl` (validated with `niri validate`), `scripts/p3r-niri-session.sh` (`--supervise` synchronous FIFO stderr capture + backoff + fallback), `scripts/install-session.sh`, `scripts/uninstall-session.sh`, `scripts/check-nvidia-suspend.sh`, `scripts/preview-m6.sh`, `scripts/test_m6_scripts.sh`, `scripts/install-assets.sh` (space-safe array commands), `docs/install-session.md`, `docs/keybindings.md`.

## Measured idle (30 s, nested niri with stubbed CLIs, `P3R_NO_AUDIO=1`)
| Screen | Frames delta | CPU ticks delta | GPU render engine (ns) | NVIDIA device fds |
|---|---|---|---|---|
| `m6` (`out/m6-idle.json`) | 0 | 0 | 0 | 0 |

## Visually inspected (`out/m6-*`)
- `out/m6-skill-ime-preedit.png` (`1920x1080`): `Filter: app[あい]` renders crisply in cyan above the right-hand list with zero overlap; Vietnamese (`Tiếng Việt`) and Japanese (`日本語`) text render cleanly.
- `out/m6-hidpi2x-root.png` & `out/m6-hidpi2x-skill.png` (`3840x2160`): all Root labels/wedges and Skill categories/list/crosshair scale proportionally to full 4K physical pixels.
- `out/m6-nested-skill.png` & `out/m6-nested-system.png` (`942x1010` nested niri): live `kitty` client backdrop behind Skill and SYSTEM overlays with fit-height centering.
- `out/m6-fallback.txt`: clean boxed recovery menu showing reason and `[1] Retry P3R Menu / [2] Open Terminal / [3] Exit Wayland Session`.

## Review fix pass (`deep-thinker` Task 3 + whole-branch M6 reviews)
- **Task 3 fixes (`49ee95b4`):** cleared focus/mods/repeat on `SeatHandler::remove_capability`/`remove_seat`, fixed `nested_m6_surface.rs` dynamic scale race, skipped queued keys when IPC `Hide`/`Quit` arrives, cleaned `Wl::snapshot`/`Wl::show` error state, made `p3r-nested-niri.kdl` ready/socket writes atomic.
- **Whole-branch M6 fixes (`6a415baa`):**
  1. Replaced async `>(tee ...)` in `scripts/p3r-niri-session.sh` with a synchronous FIFO + `wait` so fast-crash stderr (`asset pack:`, `pack asset `) is never lost.
  2. Added `EXIT_QUIT_SESSION = 11` in `fallback.rs` + `niri msg action quit --skip-confirmation` in `p3r-niri-session.sh` so `[3] Exit Wayland Session` exits niri cleanly instead of stranding the user.
  3. Added `Controller::take_ime_reset` + `Wl::reset_ime` (`policy.rs`, `surface.rs`, `app.rs`) so Skill category switches or `Escape` clearing active preedit reset compositor/`fcitx5` state cleanly (`category_switch_and_cancel_with_active_preedit_request_ime_reset` TDD RED->GREEN).
  4. Fixed `wezterm start --`, split `$TERMINAL` into array args, and restored TTY interactive fallback in `p3r-niri-session.sh`.
  5. Updated `audio.rs` reaper to poll `try_wait()` so a stalled `pw-play` cannot block shorter cues behind it; expanded `session/p3r-niri.kdl` basic window binds; fixed duplicate text in `install-assets.sh`.

## Verification (run after final M6 edits)
- `P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release -p p3r-daemon -- --quiet` -> **95 passed, 0 failed** (41 unit + 54 integration)
- `P3R_NO_AUDIO=1 P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- cargo test --release -p p3r-daemon -- --test-threads=1 --quiet` -> **95 passed, 0 failed**
- `bash scripts/test_m6_scripts.sh` -> **13/13 PASS**; `bash scripts/tests/install-assets.test.sh` -> **9/9 PASS**; `niri validate -c session/p3r-niri.kdl` -> valid.

## Owner Hardware Checks (required outside nested niri)
1. Run `sudo scripts/install-session.sh` (after `scripts/install-session.sh --dry-run`), then confirm `P3R (Niri)`, `KDE Plasma`, and `Niri — Mizu` all appear and boot cleanly in SDDM.
2. On a real DRM session, verify keyboard repeat, exclusive keyboard capture, HiDPI 2x scaling (if on a 2x output), and live `fcitx5` Telex/Japanese composition in Skill search.
3. Run `scripts/check-nvidia-suspend.sh` in the active `P3R (Niri)` session to confirm `nvidia_device_fds=0` and NVIDIA PCI `runtime_status=suspended`.
