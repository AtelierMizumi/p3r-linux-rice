# Installing the Persona 3 Reload Limine 12 Boot Menu Theme

This setup applies a Persona 3 Reload boot menu theme (`limine 12.11.1`, matching the measured footage palette and SDDM `p3r-reload` theme) **without modifying kernel command lines, LUKS UUIDs, CachyOS boot entries, or `limine-snapper-sync` snapshots**.

## What It Modifies

- Installs the generated procedural P3R wallpaper (zero copyrighted game files) into `/boot/limine/p3r-wallpaper.png` (`boot():/limine/p3r-wallpaper.png`).
- Inserts a single managed block (`# BEGIN p3r-desktop-fresh limine theme` ... `# END p3r-desktop-fresh limine theme`) into the **global header** of `limine.conf` (strictly above the first `^/` boot entry).
- Backs up your original config once to `<limine.conf>.p3r-orig`, comments out conflicting global header theme keys with `# [p3r-backup] `, and keeps `timeout:` + every boot entry (`/` / `/+Snapshots`) untouched byte-for-byte.
- Automatically detects `ENABLE_ENROLL_LIMINE_CONFIG=yes` in `/etc/default/limine` or `/etc/limine-entry-tool.conf` and runs `limine-enroll-config` if active.

## Preview Locally (No `sudo`)

Generate both the 1920x1080 wallpaper and simulated terminal mockup in `out/`:

```bash
python3 scripts/render-limine-wallpaper.py --out out/limine-wallpaper-1080p.png --mockup out/limine-preview-1080p.png
```

## Install (Owner-Run)

Check planned operations first with `--dry-run`:

```bash
scripts/install-limine-theme.sh --dry-run
```

Then install to `/boot` (ESP):

```bash
sudo scripts/install-limine-theme.sh
```

Optional flags:

- `--wallpaper /path/to/image.{png,jpg,bmp}` — use a custom wallpaper instead of the procedural P3R canvas
- `--resolution 1920x1080` — explicitly set `interface_resolution:` in `limine.conf`
- `--timeout 5` — explicitly set/override `timeout:` seconds
- `--esp-dir /boot` / `--limine-conf /boot/limine.conf` — override auto-detected ESP / config location

Notes for `fish` shell users: run via `sudo scripts/install-limine-theme.sh` (scripts use `#!/usr/bin/env bash`).

## Compatibility with `limine-mkinitcpio-hook` & `limine-snapper-sync`

- `limine-update` and `limine-snapper-sync` manage `/...` boot entries while preserving global header lines in `limine.conf`.
- Because `install-limine-theme.sh` is idempotent, re-running `sudo scripts/install-limine-theme.sh` after any major config regeneration refreshes the header block cleanly without duplicating `# [p3r-backup]` entries.

## Rollback / Uninstall (Owner-Run)

Removes the P3R managed block, uncomments `# [p3r-backup] ` lines back to their original state byte-for-byte, deletes `/boot/limine/p3r-wallpaper.*`, and re-runs `limine-enroll-config` if enabled:

```bash
sudo scripts/uninstall-limine-theme.sh
```
