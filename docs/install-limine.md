# Installing the Persona 3 Reload Limine 12 Boot Menu Theme

This setup applies a Persona 3 Reload boot menu theme (tried with Limine 12.12) **without modifying kernel command lines, LUKS UUIDs, CachyOS boot entries, or `limine-snapper-sync` snapshots**.

## What It Modifies

- Installs the picture made by `scripts/build-boot.py` from your copy of the game (`~/.local/share/p3r-desktop/boot/wallpaper.png`) into `/boot/limine/p3r-wallpaper.png` (`boot():/limine/p3r-wallpaper.png`).
- Inserts a single managed block (`# BEGIN p3r-desktop-fresh limine theme` ... `# END p3r-desktop-fresh limine theme`) into the **global header** of `limine.conf` (strictly above the first `^/` boot entry).
- Backs up your original config once to `<limine.conf>.p3r-orig`, comments out conflicting global header theme keys with `# [p3r-backup] `, and keeps `timeout:` + every boot entry (`/` / `/+Snapshots`) untouched byte-for-byte.
- Automatically detects `ENABLE_ENROLL_LIMINE_CONFIG=yes` in `/etc/default/limine`, `/etc/limine-entry-tool.conf` or `/etc/limine-entry-tool.d/` and runs `limine-enroll-config` if active.

## Build the Picture and Preview (No `sudo`)

The boot menu is the game's title menu at night: the classroom of the title scene and the logo. Limine always writes its
list in the middle, so the picture is darker there. Build the title scene first (`scripts/build-title.py`, see
[`extracting-assets.md`](extracting-assets.md)), then:

```bash
scripts/build-boot.py
scripts/preview-limine.sh out/limine-preview-1080p.png
```

The preview installs the theme into a throw-away folder and boots the real Limine in QEMU, about 20 seconds. It needs
`qemu`, `edk2-ovmf` and `limine`, and never touches `/boot`.

The key hints at the top are hidden, because they would lie over the logo. The keys work: arrows and `Enter`, `E` edits an
entry, `S` opens the firmware setup.

## Install (Owner-Run)

Check planned operations first with `--dry-run`:

```bash
sudo scripts/install-limine-theme.sh --dry-run
```

Then install to `/boot` (ESP). `scripts/setup.sh --boot-menu` does the same as part of the whole setup:

```bash
sudo scripts/install-limine-theme.sh
```

Optional flags:

- `--wallpaper /path/to/image.{png,jpg,bmp}` — use a picture of your own. Without this and without the picture of `build-boot.py` nothing is changed; links are refused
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

## Cài bằng wizard (khuyến nghị)

`scripts/boot-menu-wizard.sh` làm lần lượt 9 bước: kiểm tra UEFI, tìm phân vùng EFI, xác định bootloader, kiểm tra ảnh, xem trước thay đổi, hỏi xác nhận, cài, rồi in lệnh gỡ. Không có bước nào ghi vào `/boot` trước khi bạn đồng ý.

```bash
scripts/build-boot.py                 # tạo ảnh boot (một lần)
scripts/boot-menu-wizard.sh           # wizard; sẽ hỏi mật khẩu sudo khi cần
```

- Máy có nhiều bootloader: thêm `--bootloader limine`.
- Màn hình không phải 1920x1080: thêm `--resolution WxH`.
- Bootloader được hỗ trợ: Limine, rEFInd và GRUB. Wizard tự dò; systemd-boot không có menu ảnh nên wizard chỉ báo và không đổi gì.
- Gỡ theme rEFInd: `sudo scripts/install-refind-theme.sh --esp-dir /boot --restore`.
- Gỡ theme GRUB: `sudo scripts/install-grub-theme.sh --grub-dir /boot/grub --restore`.
- GRUB chỉ đọc ảnh PNG, JPG hoặc TGA; wizard sẽ chạy `grub-mkconfig` sau khi ghi.
- Gỡ theme: `sudo scripts/uninstall-limine-theme.sh`.
