# Working on the rice

## Repository layout

```text
crates/
  p3r-data       Readers for extracted game UI, PLG, UIM, shader, and input assets
  p3r-pack       Local binary asset pack builder and recipe validator
  p3r-render     Vulkan renderer (ash), cached UI pass, text atlas, swapchain target
  p3r-ui         Pure screen scenes & state machines (Root, Skill, System, Config, Shortcuts)
  p3r-actions    Desktop entries, app launch/recents, screens, wpctl/brightnessctl/ddcutil/nmcli/power backends
  p3r-daemon     Wayland layer-shell overlay daemon, IPC, IME, audio cues, recovery fallback
  p3r-golden     Offscreen camera/edge/SSIM footage comparison and measurement tools
sddm/p3r-reload/ Pure Qt6 SDDM theme matching measured P3R palette (zero KDE dependencies)
shell/p3r-shell/ Quickshell wallpaper, top P3R HUD bar, OSD overlay, and PAM WlSessionLock
limine/          Limine 12 boot menu config template
session/         Isolated niri/mako/kitty configs, P3R Desktop login entry, SDDM drop-in
data/            Measured footage values (data/measured/) and explicit open unknowns (data/unknown.json)
docs/            Guides (install-*.md), SHOWCASE.md, screenshots/, videos/, milestone reports, specs & ADRs
scripts/         Installers/uninstallers, nested-niri test harness, wallpaper & showcase builders
site/            Showcase page, plain files
fonts/           Open fonts of the interface, installed with the session
tools/           Local extraction helper (requires owner P3R_AES_KEY in env)
```

## Build and test

Requires Rust, an Intel GPU with Vulkan (the tests ask for one), `niri`, Python 3 (`Pillow`, `numpy`), and Qt6 (`sddm-greeter-qt6` for SDDM preview):

```bash
# Full release workspace suite
P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace

# Interactive nested desktop preview (Mod = Alt; no sudo)
scripts/preview-desktop.sh --interactive

# Live compositor integration suite inside an isolated nested niri
P3R_NO_AUDIO=1 P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 \
  scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- \
  cargo test --release -p p3r-daemon -- --test-threads=1

# Session, SDDM, Asset Pack, and Limine installers
bash scripts/test_setup.sh
scripts/test-install.sh            # the whole setup on empty Arch, Fedora and openSUSE, with Docker
bash scripts/test_m6_scripts.sh
bash scripts/test_limine_theme.sh
python3 -m unittest scripts/test_build_boot.py
bash scripts/tests/install-assets.test.sh
```
