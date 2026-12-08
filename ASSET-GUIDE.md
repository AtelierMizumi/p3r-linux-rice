# Factual Asset & Host Discovery Guide

> This file lists only verified on-disk asset locations and read-only commands for inspecting the host environment. It contains zero design decisions or prior implementation schemas.

---

## 1. Environment Paths (Verified)

```bash
export P3R_EXTRACT_DIR="/home/thuanc177/.local/state/agent-artifacts/p3r-re/2026-11/r2"
export P3R_PAKS_DIR="/mnt/Baracuda/SteamLibrary/steamapps/common/P3R/P3R/Content/Paks"
export P3R_REF_WEB_DIR="/home/thuanc177/Projects/Apps/p3r-reload-menu"
```

*(Note: `/mnt/Baracuda` must be mounted for Steam pak access. `$P3R_EXTRACT_DIR` already contains extracted meshes, animations, textures, fonts, shaders, props, footage, and audio ready to inspect.)*

---

## 2. Extracted Asset Directory Map (`$P3R_EXTRACT_DIR`)

| Subpath | Contents | Notes |
|---|---|---|
| `footage/` | `4d6x1CIgLSc.mp4`, `4d6x1CIgLSc.en.vtt`, `4d6x1CIgLSc.en-orig.vtt`, `p3r-ui.mp4` | Ground-truth gameplay & pause-menu videos |
| `ground-truth/` | `4d6x1CIgLSc/`, `p3r-ui/` | Extracted frame sequences from reference footage |
| `raw/meshes/Xrd777/Characters/Player/PC0051/Models/` | `SK_PC0051_BaseSkelton.glb`, `SK_PC0051_C002.glb`, `SK_PC0051_F000.glb`, `SK_PC0051_H000.glb` (+ `.mesh.json`) | Makoto Yuki Camp/Player skeleton, body/outfit, face, and hair meshes (`PC0001..PC0010` and `Characters/Persona/` also present) |
| `raw/anims/Xrd777/Characters/Player/PC0051/AnmUI/` | `A_PC0051_UIA0001..UIA0012*.glb` (+ `.anim.json`) | Makoto Camp Menu Start/Loop animations (`CampTop`, `CampSkill`, `CampItem`, `Campequip`, `CampSTATUS`, `CampQUEST`, etc.) |
| `raw/textures/Xrd777/Characters/Player/PC0051/` | `Models/` PNG + `.tex.json` textures | Character albedo/mask/color textures |
| `raw/textures/Xrd777/UI/` | `Camp/`, `Common/`, `Configuration/`, `Facility/`, `KeyHelp/`, `PartyPanel/`, `SaveLoad/` | Extracted 2D UI sprites, portraits, masks, and curve textures |
| `raw/fonts/Xrd777/Font/` | `FOT-SkipPro-E.otf`, `Font_FOT-SkipStd-E.otf`, `Amrys-Medium.otf` (+ `.font.json`, `.ufont.json`) | Official game fonts (local use only) |
| `raw/props/` | `Prop_Headphones.glb`, `Prop_MP3Player.glb`, `props-manifest.json` | Extracted character props |
| `raw/json/` & `raw/` | `index.json`, `manifest.jsonl`, `Xrd777/`, `Astrea/`, `L10N/` | Extracted asset index & metadata tables |
| `shaders/` | `manifest.json` + Unreal material/shader subfolders | Extracted material graphs & parameter dumps (list subfolders read-only) |
| `audio/` | `cues/` (218 files), `bgm/` (276 files), `manifest.json` | Extracted UI sound effects & BGM (M6 packs 8 UI WAV cues via `scripts/install-assets.sh --audio-cues`) |
| `raw/raw/P3R/Config/` | `DefaultInput.ini` | Packed by M6 for `KeyMap` action mappings |

### Targeted Read-Only Inspection Commands

```bash
# List Makoto meshes and animations
ls -la "$P3R_EXTRACT_DIR/raw/meshes/Xrd777/Characters/Player/PC0051/Models/"
ls -la "$P3R_EXTRACT_DIR/raw/anims/Xrd777/Characters/Player/PC0051/AnmUI/"

# List extracted UI texture folders & shader material folders
find "$P3R_EXTRACT_DIR/raw/textures/Xrd777/UI" -maxdepth 2 -type d
find "$P3R_EXTRACT_DIR/shaders" -maxdepth 1 -type d | sort

# Inspect canonical 1:1 web Camp Menu reference repository (read its ACCESS-POLICY first)
sed -n '1,60p' "$P3R_REF_WEB_DIR/docs/agents/MEMORY.md"
sed -n '1,70p' "$P3R_REF_WEB_DIR/docs/agents/ACCESS-POLICY.md"
```

---

## 3. Host Environment Discovery Commands (Read-Only)

Run these when designing your architecture to inspect actual packages, GPUs, compositors, and sessions on the machine:

```bash
# GPU & Vulkan ICD discovery (no hardcoded renderD* assumptions)
ls -la /usr/share/vulkan/icd.d/
for card in /sys/class/drm/renderD*; do
  echo "$card vendor=$(cat "$card/device/vendor" 2>/dev/null) uevent=$(grep -m1 PCI_SLOT_NAME "$card/device/uevent" 2>/dev/null)"
done

# Existing SDDM Wayland sessions (must remain untouched unless installing your own session explicitly)
ls -la /usr/share/wayland-sessions/

# Available developer/desktop tools
for bin in rustc cargo node pnpm python3 uv niri gamescope ghostty mako yazi btop fastfetch fcitx5 ffmpeg jq; do
  printf '%-12s -> %s\n' "$bin" "$(command -v "$bin" 2>/dev/null || echo 'not found')"
done
```
