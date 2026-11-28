# Project Requirements (`p3r-desktop-fresh`)

> Pure user requirements, hard constraints, and aesthetic goals — with zero inherited implementation architecture so design can start completely fresh.

---

## 1. Ultimate Deliverables

1. **Complete Desktop Rice & SDDM-Selectable Session:**
   - Installable as a selectable Wayland session in **SDDM** and immediately usable as a daily driver after login.
   - Safe non-destructive preview mode (e.g., nested session / test script without requiring `sudo`) during development.
2. **GitHub Showcase & Documentation Worthy of 500+ Stars:**
   - Complete, polished `README.md`, installation guide, verified compositor showcase screenshots, hero animation/demo video, and clear license + legal non-affiliation notice.
   - Visual cohesion, detail density, and "eye candy" informed by high-performing `r/unixporn` showcases — balanced with genuine daily-driver usability ("busy workspace" proof alongside clean showcase frames).

---

## 2. Character Scope & Asset Policy

- **v1 Focus:** Deliver high-craft execution for **Makoto Blue (`PC0051`)** first rather than shipping half-finished multi-character variants. Keep data/configuration cleanly extensible if additional characters are added in future versions.
- **Authentic Game Assets Only (BYO-Assets):**
  - Use only real extracted *Persona 3 Reload* models, animations, textures, fonts, shaders, and UI audio cues locally.
  - **Strictly forbidden:** Free `*.vrm` models, synthetic geometric silhouettes, placeholder typography, or committing copyrighted game binaries/assets to git.
  - Support a clean Bring-Your-Own-Assets onboarding path for legitimate Steam P3R owners (never hardcode decryption keys, bypass Denuvo, or modify `P3R.exe`).

---

## 3. System, Hardware & Coexistence Constraints

### Three-Session Zero-Leakage Isolation
- Must coexist cleanly beside existing **`KDE Plasma`** and **`Niri — Mizu`** sessions without altering their defaults or configurations.
- Keep `XDG_CONFIG_HOME` (`~/.config`) shared so bookmarks, browser history, git credentials, and `fcitx5` state remain intact across sessions.
- Isolate **only** the visual/desktop-environment layer per app using native flags, profiles, environment variables, or session-scoped config paths.

### Host OS & GPU Portability
- **Host OS:** Arch Linux (CachyOS kernel), Wayland desktop, user interactive shell `fish` (all automation scripts must begin with `#!/usr/bin/env bash` and note any `fish`-specific commands).
- **Hybrid GPU Laptop:** Intel Iris Xe integrated GPU (`0x8086`) + NVIDIA RTX 3050 Mobile discrete GPU (`0x10de`).
  - Custom shell / overlay rendering must run cleanly on the **integrated GPU** without waking the discrete NVIDIA GPU.
  - Never hardcode `/dev/dri/renderD128` or `/dev/dri/renderD129` (DRM render node numbering can vary across boots).
  - Keep rendering architecture portable and scalable for lower-power integrated GPUs (e.g., ThinkPad X280 / Intel UHD 620).
- **Daily-Driver Essentials:**
  - Near-zero idle/hidden GPU drain when menus/overlays are closed.
  - Working input method (`fcitx5` EN/VI/JP) compatibility.
  - Never run `sudo` or destructive commands (`rm -rf`) automatically in agent scripts without explicit human execution/confirmation.

---

## 4. Aesthetic, UX & Craft Expectations (Open for Fresh Architecture)

No tech stack, compositor config, shader structure, or UI layout is locked in yet. Design from first principles after studying real game footage (`$P3R_EXTRACT_DIR/footage/`), canonical UI studies (`$P3R_REF_WEB_DIR`), and complete game-UI ecosystems:

1. **Desktop vs. Menu Bar Question:**
   - Research and decide deliberately whether to include a persistent desktop bar or replace traditional bar utilities seamlessly (e.g., studying how *osu!lazer* builds a self-contained, cohesive game-UI shell where system controls, launchers, notifications, workspaces, audio, and quick overlays feel complete without traditional OS chrome gaps).
2. **Authentic P3R Visual & VFX Fidelity:**
   - Ground every animation, reticle, silhouette, and camera framing in real game footage and extracted Unreal assets rather than guessing.
   - Example specific fidelity expectation: in the inverted Makoto Skill view, the **4-streak rotating crosshair** must be centered on **Makoto's Evoker**, not on the selected list row.
3. **Typography, Alignment & Long-Label Handling:**
   - Balance visual density and panel proportions carefully (avoid cramped status panels or unbalanced column splits).
   - Never let long menu labels or hardware/app names wrap awkwardly onto multiple lines — keep menu items crisp on a single line (e.g., via horizontal hover/focus marquee scrolling or clean truncation/layout).
4. **Complete System / Config Experience:**
   - The System/Config experience must feel authentically designed and functionally rich (settings, hardware profile/power controls, appearance controls), not an afterthought.
5. **Visual Proof Before Completion:**
   - Inspect real rendered compositor screenshots before concluding visual quality. If it looks off or incomplete, diagnose and refine against primary references rather than rationalizing defects.
