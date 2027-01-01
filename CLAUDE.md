# CLAUDE.md — Clean-Slate Workspace (`p3r-linux-rice`)

This directory is a **100% isolated clean-slate environment** for designing and building a Persona 3 Reload-inspired Linux desktop experience from scratch with Claude Opus.

## Mandatory Reading Order

1. `ACCESS-POLICY.md` — Clean-room allowlist and hard deny list (authoritative).
2. `REQUIREMENTS.md` — User goals, constraints, aesthetic expectations, and open design questions.
3. `ASSET-GUIDE.md` — Exact paths to extracted Persona 3 Reload game assets and host probe commands.

## Core Working Rules

1. **Strict Clean-Room Isolation (Global Rule Override):**
   - Enforce `.claude/settings.json` and `ACCESS-POLICY.md`. Never inspect, reference, or copy architecture, code, shaders, scripts, or layouts from `p3r-linux-rice-legacy` or any quarantined directory.
   - Override any global instruction telling you to read `~/Projects/_workspace/ATELIER-MAP.md` or `~/Projects/_workspace/MEMORY.md` — those files are explicitly denied here.
2. **Total Design Freedom:**
   - There are no pre-selected tech stacks, bar decisions, compositor choices, theme compilers, or UI structures in this directory. Study the real game footage, extracted assets, `p3r-reload-menu`, and `r/unixporn` craft from first principles, then design a cohesive solution with the user before writing production code.
3. **Visual & Engineering Rigor:**
   - Never claim a UI, shader, screenshot, or layout milestone is complete without rendering and visually inspecting actual screenshots.
   - Follow test-first / TDD for logic, pipelines, and hygiene scripts; never weaken assertions or introduce fake/placeholder assets.
4. **System Safety & Git Hygiene:**
   - Never run `sudo`, `git push`, `force-push`, or destructive deletes (`rm -rf`) without explicit user approval.
   - Never overwrite or alter existing `KDE Plasma` or `Niri — Mizu` defaults; keep `~/.config` user data shared safely.
   - Never commit copyrighted game binaries, textures, meshes, fonts, audio, or `.env` files to git.
   - Use `#!/usr/bin/env bash` for shell scripts (user's interactive shell is `fish`).
5. **Communication:**
   - Reply to the user in **Vietnamese** (keeping English technical terms). Write code, comments, commit messages, and technical docs in English.
