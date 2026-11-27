# ADR-0007: Makoto Blue v1 Scope and Clean BYO-Assets Distribution

- **Status:** Accepted
- **Date:** 2026-11-28
- **Vocabulary:** [GLOSSARY.md](../../GLOSSARY.md)

## Context

`p3r-linux-rice` relies on copyrighted meshes, animations, KTX2 textures, fonts, and PipeWire UI audio cues extracted from Persona 3 Reload (`PC0051` Makoto Yuki). Simultaneously:
1. Publicly redistributing extracted game assets inside this git repository is strictly prohibited.
2. Kirijo (`PC0005`) requires incomplete `F_camp` shader modifications and unfinished asset mappings that are not yet ready for daily-driver SDDM release.
3. Creating synthetic geometric approximations ("fake assets") would degrade visual fidelity and violate the clean-room visual standard.

## Decision

1. **Makoto Blue (`PC0051`) Exclusive v1 Release:**
   - The v1 SDDM session (`Niri — P3R`), `p3r-baker`, and public showcase focus exclusively on **Makoto Blue (`PC0051`)**.
   - Multi-character schema extensibility remains intact in `themes/p3r-theme.toml` (`kirijo` entry preserved for future phases), while runtime packaging and user-facing workflows target Makoto end-to-end.
2. **Real BYO-Assets Pipeline (Zero Fake Assets):**
   - `p3r-shell` requires real baked `PC0051.p3rbin` and `KTX2/BC7` textures and exits cleanly with actionable instructions if missing rather than falling back to procedural silhouettes.
   - Steam owners run `scripts/extract-p3r-steam.sh` (auto-detects Steam P3R `Content/Paks/`, validates exported raw files, invokes `p3r-baker bake --character PC0051`, and installs fonts & audio cues).
   - `scripts/package-asset-pack.sh` and `scripts/install-asset-pack.sh` allow users or maintainers to build and verify (`SHA256SUMS`) a standalone `p3r-makoto-assets-v1.tar.zst` bundle hosted externally (outside git).
3. **Curated Media Allowlist in `.gitignore`:**
   - Only reviewed, size-bounded screenshots and lightweight animations under `docs/showcase/` (`*.png`, `*.webp`, `*.gif`, each `<= 8 MiB`) may be tracked in git, enforced by `tests/test_phase0_foundation.sh`.

## Consequences

- `main` remains 100% DMCA-clean and free of binary game blobs.
- First-time SDDM users have two clear, verified asset onboarding paths (official Steam extraction or SHA256-verified Makoto asset pack) without any degraded fake visuals.
