# Access Policy (Clean-Room Fresh Start)

Deny by default. Never open, list, search, hash, cite, or copy from any path outside the allowlist below.
Never run broad recursive scans (`find`, `rg`, `fd`, `locate`, `ls -R`, `du`) over `~`, `/`, `~/Projects`, `~/.claude`, `~/.codex`, or `~/.gemini`.

## Environment Variables

| Variable | Value |
|---|---|
| `P3R_EXTRACT_DIR` | `/home/thuanc177/.local/state/agent-artifacts/p3r-re/2026-11/r2` |
| `P3R_PAKS_DIR` | `/mnt/Baracuda/SteamLibrary/steamapps/common/P3R/P3R/Content/Paks` |
| `P3R_REF_WEB_DIR` | `/home/thuanc177/Projects/Apps/p3r-reload-menu` |

## Read + Write Allowlist

- `/home/thuanc177/Projects/Apps/p3r-linux-rice/` — This clean-slate repository.
- A brand-new, dedicated cache/data/artifact namespace you choose for this fresh build (for example `$XDG_CACHE_HOME/p3r-fresh/`, `$XDG_DATA_HOME/p3r-fresh/`, `$XDG_STATE_HOME/agent-artifacts/p3r-desktop-fresh/`). **Explicitly forbidden:** do NOT reuse `~/.cache/p3r-rice/`, `~/.cache/p3r-preview/`, `~/.local/share/p3r-linux-rice/`, `~/.local/share/fonts/p3r-rice/`, or `~/.local/state/agent-artifacts/p3r-linux-rice/`.
- Standard toolchain caches (`~/.cache/uv`, `~/.local/share/pnpm`, `~/.cargo`, `~/.rustup`, etc.).

## Read-Only Allowlist

- `$P3R_EXTRACT_DIR` (`/home/thuanc177/.local/state/agent-artifacts/p3r-re/2026-11/r2/`) — Real extracted Persona 3 Reload assets, gameplay footage, ground-truth frames, material/shader dumps, and audio.
- `$P3R_PAKS_DIR` (`/mnt/Baracuda/SteamLibrary/steamapps/common/P3R/P3R/Content/Paks/`) — Read-only Steam P3R archives. Extracting from them is allowed (BYO-Assets); every output goes to this project's own namespace, `$XDG_STATE_HOME/agent-artifacts/p3r-desktop-fresh/extract/`, never into `$P3R_EXTRACT_DIR` and never into the pak directory.
- **Game executable (revised 2026-11-28 by the owner):** running `P3R.exe` normally through Steam is allowed, for example to capture reference footage or screenshots. Still forbidden: disassembling, patching, injecting into or hooking the process, and anything that circumvents Denuvo or any anti-tamper. This matches the non-circumvention rule in `REQUIREMENTS.md`, which is unchanged.
- **Community RE material (revised 2026-11-28):** reading public P3R/UE documentation and type dumps (for example `p3rpc.nativetypes`, `UE.Toolkit.GeneratedTypes`) is allowed as Leads for names and layouts only. Never copy code or values from third-party remakes of the menu.
- `$P3R_REF_WEB_DIR` (`/home/thuanc177/Projects/Apps/p3r-reload-menu/`) — Canonical 1:1 Persona 3 Reload web Camp Menu reference (start at `docs/agents/MEMORY.md` and observe its own `docs/agents/ACCESS-POLICY.md`).

## Quarantined / Explicitly Denied (Do Not Read, Search, or Cite)

1. **Prior desktop rice attempt (isolated for clean slate):**
   - `/home/thuanc177/Projects/Apps/p3r-linux-rice-legacy/`
   - `~/.cache/p3r-rice/`, `~/.cache/p3r-preview/`, `~/.local/share/p3r-linux-rice/`, `~/.local/share/fonts/p3r-rice/`, `~/.local/state/agent-artifacts/p3r-linux-rice/`
2. **Legacy quarantined builds & free VRM models:**
   - `/mnt/Baracuda/Archives/p3r-legacy-quarantine/`
   - `~/Projects/Apps/ateliermizumi-p3r-v2/`
   - `~/Projects/Experiments/atelier-hero-vrm/`
   - `~/Projects/Experiments/midnight-atelier-codex/`
   - Any free `*.vrm` character models.
3. **Cross-agent state & private credentials:**
   - `~/Projects/_workspace/` (including `ATELIER-MAP.md` and `MEMORY.md`)
   - `~/.gemini/antigravity/brain/`, `~/.codex/`
   - `~/.ssh/`, `~/.gnupg/`, or personal tokens/credentials outside project scope.
