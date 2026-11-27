# Persona 3 Reload 3D Linux Rice

Canonical domain vocabulary for the `p3r-linux-rice` Wayland desktop shell, offline asset pipeline, three-session isolation boundary, and single-source theme engine.

## Session & Isolation

**P3R Session**:
The standalone Wayland login session (`Niri — P3R`, flagged by `P3R_RICE=1`) running parallel to `Niri — Mizu` and `KDE Plasma`.
_Avoid_: P3R mode, persona profile, custom DE

**Primary Output**:
The single monitor designated to host the animated 3D `Background Surface`, preferring an external display (`HDMI-A-1`) before falling back to the internal panel (`eDP-1`).
_Avoid_: Main screen, desktop monitor

**Focused Output**:
The monitor currently holding compositor input focus where the `Overlay Surface` opens on demand.
_Avoid_: Active monitor, target display

**Escape Hatch**:
A terminal or compositor-exit keybind owned directly by Niri (`Mod+Return`, `Mod+Shift+E`) so session recovery never depends on the shell daemon.
_Avoid_: Failsafe shortcut, emergency fallback

**Zero-Leakage Boundary**:
The separation rule keeping user state (`~/.config` bookmarks, history, credentials, `fcitx5`) shared while confining visual overrides exclusively to the `P3R Session`.
_Avoid_: Sandboxed home, isolated config

## 3D Shell & Rendering

**Background Surface**:
The `Layer::Background` Wayland surface rendering the monochrome classroom scene, `WaterLight` caustics, and character on the `Primary Output`, or a solid theme backdrop on secondary outputs.
_Avoid_: Wallpaper daemon, live background

**HUD Surface**:
The non-focusable `Layer::Top` corner readout showing date, weekday, time, moon phase, workspace, and active media state.
_Avoid_: Status bar, top panel

**Overlay Surface**:
The `Layer::Overlay` full-screen Camp Menu (`SKILL`, `EQUIP`, `ITEM`, `STATUS`, `SYSTEM`) toggled by `Super`, hidden at zero render cost when inactive.
_Avoid_: App drawer, popup menu

**One-Shot Freeze Capture**:
A single compositor screen grab captured immediately when opening the `Overlay Surface` so `CaRtOp Cutout` materials refract the frozen desktop behind the character.
_Avoid_: Live screencast, background stream

**Power Governor**:
The shell frame-pacing policy scaling render cadence across AC (`60 FPS`), battery (`30 FPS` or static), and paused states (`0 FPS` when hidden, idle, fullscreen-occluded, or DPMS-off).
_Avoid_: FPS limiter, battery mode

**GPU Policy**:
The adapter-selection rule (`auto`, `strict-igpu`, or `prefer-discrete`) isolating hybrid laptops to the integrated GPU while supporting AMD APUs, Gen8–Gen11 Intel iGPUs (`intel_hasvk_icd.json`), and single-dGPU desktops cleanly.
_Avoid_: GPU override, driver hack

**Hardware Profile**:
The effective rendering quality tier (`full`, `balanced`, or `lite`) resolved automatically from GPU class, system RAM, and CPU thread count—or set explicitly—to keep constrained machines (such as ThinkPad X280) cool and responsive.
_Avoid_: Low mode, potato preset

**Baked Asset Cache**:
The pre-compiled `.p3rbin` geometry/animation bundle and `KTX2/BC7` GPU texture set stored outside git for sub-40 ms cold startup.
_Avoid_: Raw models, asset dump

**CaRtOp Cutout**:
A screen-aligned flat graphic material projecting the monochrome backdrop through hair and outer garments with zero Fresnel rim or directional shading.
_Avoid_: Toon hair shader, translucent cutout

**OlOpCamp Outline**:
A back-face extruded silhouette shell (`BackSide`, outward normal sign `+1`) framing Camp Menu characters with crisp ink borders.
_Avoid_: Rim stroke, inverted hull

**F_camp Conversion**:
The procedural material-partitioning rule converting Field character meshes (`PC0002`–`PC0010`) into flat graphic Camp Menu shaders (`CaRtOp`, bleached `CaBaOp`, unlit `CaFiOp`, `CaEyOp`).
_Avoid_: Character port, skin recolor

## Theme & Hot-Switch

**Character Theme**:
A named visual preset (`Makoto Blue`, `Kirijo Crimson`) bundling high-energy shell accents, Midnight Ink reading palettes, and character shader overrides.
_Avoid_: Skin, color scheme

**Theme Source**:
The single authoritative TOML definition (`themes/p3r-theme.toml`) from which every desktop and application theme artifact is compiled.
_Avoid_: Master config, palette manifest

**Generated Artifacts**:
The derived per-application configuration and style files written into the user cache directory by the theme compiler.
_Avoid_: Compiled themes, output configs

**Live Hot-Switch**:
The synchronized compilation and soft reload updating Niri, shell, terminal, editor, browser, and notifications within 300 ms without restarting the session.
_Avoid_: Theme refresh, live reload
