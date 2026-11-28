# P3R Desktop — Architecture and Aesthetics Design

Status: draft for user review. Date: 2026-11-28. Path: architectural (brainstorming).
Authoritative inputs: `ACCESS-POLICY.md`, `REQUIREMENTS.md`, `ASSET-GUIDE.md`,
`docs/audit/2026-11-28-web-port-vs-game.md`, `data/uniform-layouts/*.json`.

## 1. Intent

Build a Persona 3 Reload-inspired Linux desktop menu that looks and moves like the
game's Camp menu, because it is driven by the game's own data, shaders and
algorithms rather than by eye. The owner is a licensed owner of the game and uses
it as a daily-driver session on an Intel iGPU laptop that also has an RTX 3050.

Success means:
1. A selectable SDDM Wayland session (`p3r-niri`) usable daily, coexisting with
   KDE Plasma and Niri — Mizu without touching their defaults.
2. A safe, non-destructive nested preview before anyone installs the session.
3. Frames that match the game footage by measurement (SSIM and per-region
   metrics), not by opinion. The deployed web port never did (SSIM ~0.43–0.54
   against a 0.97 gate; audit section 0).
4. A GitHub showcase that contains no game asset (bring-your-own-assets).
5. Near-zero idle GPU; runs on the Intel iGPU without waking the RTX 3050.
6. fcitx5 (EN/VI/JP) works; long labels truncate or marquee.
7. v1 focus character: Makoto Blue (PC0051).

### Hard rules carried from the owner
- Nothing is built by eye. Every value comes from (a) game assets, or (b) a
  labelled measurement of footage. A value that is neither is recorded as
  **unknown** and asked about. No third source is permitted.
- No Denuvo circumvention, no hooking, no patching, no disassembly (ACCESS-POLICY).
  Extraction from paks into the agent-artifact namespace, running the game
  normally, and reading community RE material as *leads only* are allowed.
- Replies to the owner in Vietnamese; code, comments, commits and docs in English.
- No `sudo`, `git push`, or destructive deletes without explicit approval; no
  game asset in git; never alter KDE Plasma or Niri — Mizu defaults.

## 2. Non-goals (v1)

- Menu entries other than Root, SKILL and SYSTEM (see section 9 for the roadmap).
- Characters other than Makoto Blue.
- Redistributing any asset, shader binary, or footage.
- Bypassing Denuvo or reading game process memory.
- Replacing the compositor's own window management.
- Re-implementing the game's C++ by guesswork. Behaviour absent from paks is
  either measured from footage (labelled) or left unknown.

## 3. What the audit established (inputs to the design)

- Engine is UE 4.27; paks contain two trees, Xrd777 and Astrea. Which tree the
  game uses for Makoto in Camp is decided in compiled C++ and is **unresolved**.
  Milestone 1 settles it by render-and-compare.
- The Camp character chain is `DT_CampCharaLookAdjust` row (per screen) →
  `MPC_CampCharaLookAdjust` → `MM_CH_Camp_OpMk_Astrea`. The Xrd777 material has no
  parameter collection, so the port was feeding Astrea-only data into the Xrd777
  recipe.
- The camp pixel shader's second texture read is a screen-aligned render-target
  (backdrop) sample: `UV = (SV_Position.xy − ViewRectMin) × InvViewSize`.
  This is the monochrome desktop-through-water pass.
- Uniform buffer layouts recovered for MaterialCollection0, the camp Material
  buffer and the outline Material buffer (`data/uniform-layouts/`). View and
  Primitive buffers are only partially known (roles with confidence grades).
- Footage: selection snaps to the new row; the red wedge has a short scale pop,
  with no slide or overshoot; opening is a ~28-frame full-screen splash.
- Open items that block fidelity claims are listed in section 11.

## 4. Architecture

One custom renderer driven by game data. Rust, Vulkan via `ash`, consuming the
game's original SPIR-V. A resident, event-driven daemon hosts it as a
layer-shell Overlay surface inside the `niri` compositor under its own session.

```
 install time (once, user-run)            run time
 pak ─► p3r-extract (.NET) ─► extract dir ─► p3r-pack ─► asset pack + manifest
                                                              │
 desktop snapshot ─► p3r-daemon ◄── keys/IPC                  ▼
        │               │                              p3r-data (reader)
        ▼               ▼                                     │
   backdrop tex ─► p3r-ui (state, scene) ─► p3r-render (Vulkan, swapchain | PNG)
                        │
                        ▼
                  p3r-actions (launch, settings, session exit)
```

### 4.1 Components

| Component | Single responsibility | Depends on |
|---|---|---|
| `p3r-extract` (.NET, install only) | Read pak with CUE4Parse, write extract dir. Written fresh; no code copied from the old `Extractor`. Decryption key from environment only. | pak |
| `p3r-pack` | Convert extract dir to an asset pack; write provenance manifest. | extract dir |
| `p3r-data` (lib) | Only reader of pack and `measured/`; typed access; refuses unlabelled values. | pack |
| `p3r-render` (lib) | Vulkan; consumes SPIR-V, uniform layouts, scene description; targets swapchain or offscreen image. | `p3r-data` |
| `p3r-ui` (lib) | Menu state machine (Root, SKILL, SYSTEM), transitions, camera, scene description. | `p3r-data` |
| `p3r-actions` (lib) | Launch apps, system settings, lock, session exit. No graphics knowledge. | OS |
| `p3r-daemon` (bin) | Wayland layer-shell, input, snapshot, lifecycle, idle policy. | all libs |
| `p3r-golden` (dev tool) | Offscreen render of a named frame and comparison with local footage. | `p3r-render`, `p3r-ui` |

### 4.2 Boundaries (testable seams)
- Only `p3r-data` knows the pack format. Renderer and UI never open files.
- Only `p3r-render` knows Vulkan. UI emits a backend-neutral **scene description**
  (draw items, material refs, parameter values, camera, time).
- `p3r-actions` is pure OS work and runs in tests without a GPU.
- `p3r-daemon` is thin glue; logic lives in libraries.

### 4.3 Rendering rules
- Original SPIR-V (from `dxil-spirv`) is used directly. GLSL via `spirv-cross` is
  for inspection only, never shipped as the runtime path.
- Uniform buffers are filled from `data/uniform-layouts/*.json` (View, Primitive,
  MaterialCollection0, Material in binding order). Slots whose role is not
  proven are not filled by guess; the milestone that needs them records the
  unknown and measures.
- Backdrop: desktop snapshot → game's monochrome pass → sampled by the camp
  shader at the screen-aligned UV above.
- One pipeline, two targets: swapchain for display, image for PNG. No separate
  "test renderer".
- Idle: no frame is submitted when nothing animates. The daemon wakes on input
  or a timer owned by an active transition only.

### 4.4 Compositor and session
- Compositor: `niri`. New session `p3r-niri` (SDDM entry). The previous session
  was renamed `p3r-niri-legacy`; the owner edits its `Name=` if SDDM still shows
  the old label.
- Surface: layer-shell, Overlay layer, exclusive keyboard interactivity while
  open.
- GPU: restrict Vulkan ICD and select device by vendor/PCI id to the Intel iGPU;
  never fall back silently to the RTX 3050 (report instead).
- Preview: a nested compositor window, so nothing system-wide changes.
- Installing the session (writing under `/usr/share/wayland-sessions`) is a
  script the owner runs; the agent never runs `sudo`.

### 4.5 Input, audio, text
- Key bindings come from the game's `DefaultInput.ini`, plus a PC alias layer
  (documented, owner-editable). Rebinding is data, not code.
- Audio cues via PipeWire. Cue files are part of the BYO asset pack.
- Text: shaping and fallback must handle EN, VI and JP. Long labels truncate with
  an ellipsis or marquee, never overflow the panel. fcitx5 composition must not
  swallow navigation keys; this is checked in the nested preview.

## 5. Data model

Two classes of data, no third:

1. **Asset data** — from paks (textures, SPIR-V, DataTables, material parameter
   sets, MPC values). Manifest entry records source asset path and tree
   (Xrd777/Astrea).
2. **`measured/`** — from footage: transition timings, camera heights, anything
   not present in paks. Every entry records source frame range, method, and
   tool version. Reports must call it "measured from footage, not from original
   code".

Pack manifest (provenance) per entry: `id`, `class` (`asset` | `measured`),
`source`, `sha256`, `extractedWith`. `p3r-data` rejects entries missing a class.
`unknown.md` lists values that are neither, each with the question to ask.

Repository layout (planned):
```
crates/p3r-{data,render,ui,actions,daemon,pack,golden}/
tools/p3r-extract/            # .NET, install-time only
data/uniform-layouts/         # already present: recovered layouts (committed)
data/measured/                # labelled measurements (committed; no frames)
docs/{audit,superpowers/specs,adr}/
scripts/                      # user-run install/uninstall (bash)
```
Nothing from the pack, extract dir, footage or golden outputs is committed.

## 6. Menu mapping (design decision, not reconstruction)

| Camp entry | Desktop function | Version |
|---|---|---|
| (Root) | Menu hub with Makoto and party silhouettes | v1 |
| SKILL | Application launcher (each app is a "skill"; Evoker reticle on selection) | v1 |
| SYSTEM | Settings: audio, display, network, power, lock, session exit; Config sub-screen | v1 |
| ITEM | Quick actions and clipboard | v1.x |
| EQUIP | Appearance: theme, wallpaper | v1.x |
| PERSONA | Open windows and workspaces | v1.x |
| STATS | System status (CPU, RAM, battery) | v1.x |
| QUEST | To-do | v1.x |
| SOCIAL LINK | Notifications and contacts | v1.x |
| CALENDAR | Calendar | v1.x |

System/Config must be functionally rich (REQUIREMENTS), not decorative.
The Item screen is still the **first rendering milestone** (section 7) because it
exercises Makoto's navy-multiply look and decides the material tree, even though
the Item function ships after v1.

## 7. Milestones

Each milestone ends with rendered, inspected images (CLAUDE.md) and, where a
frame exists, a measured comparison. TDD for all logic.

- **M0 — Extract and pack.** `p3r-extract`, `p3r-pack`, `p3r-data`, manifest and
  validation. Pure-logic tests (layout parsing, opcode decoding, manifest rules).
- **M1 — One Item frame of Makoto, offscreen.** Resolves Xrd777 vs Astrea by
  rendering both candidates and comparing to footage. Validates the outline pass,
  backdrop sampling, navy multiply (face and outline kept, no shading), and hard
  shadow falling only on the white band. Output: a decision recorded as an ADR
  plus numeric scores. If the match is poor, the gap is investigated, not
  tuned by eye.
- **M2 — Root.** Makoto's large figure on the left and the nine entries centre-right,
  as in the footage (owner approved this layout in the 2026-11-28 mockup; there is no party
  panel on Root); splash open
  (~28 frames) measured from footage.
- **M3 — Daemon on niri.** Layer-shell Overlay, snapshot backdrop, idle policy,
  GPU selection, nested preview.
- **M4 — SKILL launcher.** Four-streak crosshair centred on Makoto's Evoker with
  90° rotation on selection change (timing from footage into `measured/`);
  selection snap and wedge scale pop; marquee/truncation; fcitx5 check.
- **M5 — SYSTEM and Config.** Functional settings; Makoto Config pose verified.
- **M6 — Session and polish.** `p3r-niri` session script, PipeWire cues,
  `DefaultInput.ini` bindings plus alias layer, docs, showcase.

## 8. Testing

- **Pure tests (run anywhere, written first):** pack builder, manifest class
  rule, uniform layout parser, preshader opcode decoder, menu state machine,
  transition curves, `p3r-actions`.
- **Golden-frame tests (local only):** `p3r-golden` renders a named frame
  through the display pipeline to PNG and compares with footage frames in the
  owner's extract directory. If assets or footage are missing the test is
  **skipped with a stated reason**, never reported as passed. Thresholds are
  recorded per region, not one global SSIM.
- **Visual inspection:** screenshots of every milestone are viewed, not just
  scored.
- **Integration:** nested-preview run of the daemon; idle GPU usage sampled;
  device-selection test on the dual-GPU machine.
- **Regression record:** each fixed fidelity issue gets a golden case.

## 9. Extensibility (design for later, build nothing speculative)

- **More menu entries:** each screen is a data row (LookAdjust row + scene
  builder + action provider). Adding ITEM, EQUIP, … is adding a module that
  implements one `Screen` trait; no renderer change.
- **More characters:** characters are pack entries keyed by id (PC00xx); the
  Makoto-specific code is limited to data.
- **Other material trees:** M1's decision is stored as a tree selector in data;
  the other tree stays loadable for comparison.
- **Action providers:** `p3r-actions` exposes a provider trait (apps,
  settings, clipboard, notifications) so new desktop functions plug in without
  touching UI or renderer.
- **Other compositors:** the daemon isolates layer-shell behind a small surface
  trait; sway/Hyprland support would add a surface implementation only.
- **Pack versioning:** manifest carries a schema version; `p3r-data` migrates or
  refuses cleanly.
- **Backends:** the scene description is backend-neutral; a second renderer is
  possible but is not planned.

## 10. Error handling

- Missing or corrupt pack: refuse to render stand-ins; show a minimal text menu
  with enough function to exit the session, plus the reason.
- Unknown value required at runtime: build-time/startup error naming the entry
  in `unknown.md`; never a silent default.
- No suitable Intel device: report, do not fall back to the discrete GPU.
- Action failure (app missing, setting rejected): visible message in the menu;
  no silent close.
- Daemon crash: session script restarts it with back-off; a crash loop falls
  back to the text menu.

## 11. Open items and risks

Unverified or unresolved (from the audit; each blocks a fidelity claim until
closed):
1. Xrd777 vs Astrea for Camp Makoto — decided by M1.
2. `[11].y` and `[12].x` of the camp Material buffer depend on inferred Add/Sub
   opcodes (05/06).
3. Outline Near/Far assignment rests on opcode bytes only.
4. Second parameter collection `B1ADECAC-…` of the outline material is unidentified.
5. View and Primitive buffer member layouts are not recoverable from public docs;
   only slot roles with confidence grades exist.
6. Preshader-based expressions of other materials are not decoded.
7. Item, Equip, Config and Stats on the deployed page were not captured; port
   selection motion and splash were not measured.
8. Behaviour only in C++ (timings, camera choice) has no source except
   footage; each such value goes to `measured/` or stays unknown.

Risks:
- **Legal.** Demo images/video contain Atelier/SEGA material. The repo ships a
  non-affiliation notice and no assets; whether to post any game imagery is the
  owner's call and carries takedown risk. Code licence: MIT; assets are outside it.
- **Extraction key.** Community-known key is read from the environment only and
  never written to the repo or logs.
- **Dual GPU.** Device selection is by vendor/PCI id; behaviour on other
  machines is untested.
- **Fidelity ceiling.** If footage-measured values cannot reach the gate, the
  report states the gap and its source instead of tuning by eye.

## 12. Decisions log (rounds 2–4, accepted by the owner)

Rust + `ash` with original SPIR-V; niri with session `p3r-niri`; layer-shell
Overlay; resident event-driven daemon; ICD restriction and vendor/PCI device
selection; install-time asset pack with provenance manifest; desktop snapshot
through the game's monochrome pass; `DefaultInput.ini` bindings plus PC alias
layer; PipeWire cues; nested preview and user-run install script; own
extract tool (CUE4Parse, .NET install-only); one pipeline with two render
targets; local-only golden tests that skip with a reason; `measured/` data
class; menu mapping with v1 = Root + SKILL + SYSTEM; MIT licence with the
showcase-media decision left to the owner.
