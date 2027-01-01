# P3R Linux rice

A Linux desktop that looks and moves like the *Persona 3 Reload* Camp Menu, from the boot screen to the app launcher. Written in Rust and Vulkan for [niri](https://github.com/YaLTeR/niri).

![The menu opens over the desktop and starts an app, then the window switcher, the workspaces and the lock screen](docs/screenshots/2027-01-tour.webp)

[Website](https://p3r.minhthuan.dev/) · [Install](#install) · [Play the menu in your browser](https://p3r-menu.minhthuan.dev/) · [All the pictures](docs/SHOWCASE.md) · [User guide](docs/GUIDE.md) · [Keybindings](docs/keybindings.md) · [Tiếng Việt](README.vi.md)

> [!IMPORTANT]
> You need your own copy of Persona 3 Reload. The repository has **no game files** in it; you build them from your copy. Unofficial fan project, not affiliated with ATLUS, SEGA or Microsoft.

## It keeps the game's hours

| ![The classroom window by day, with the cherry tree](docs/screenshots/2026-12-day.jpg) | ![The same window in the evening: the hero in front of the moon](docs/screenshots/2027-01-evening.jpg) | ![The same window in green during the Dark Hour](docs/screenshots/2027-01-dark-hour.jpg) |
|---|---|---|
| **By day** the cherry tree stands outside, from six to five | **In the evening** the moon rises behind the hero | **At midnight** the Dark Hour comes, and stays until one |

## The menu does real work

Press <kbd>Super</kbd>+<kbd>Space</kbd>. The entries of the Camp Menu open the parts of the desktop.

| | |
|---|---|
| ![The app launcher with Makoto upside down beside the list](docs/screenshots/2026-12-skill.jpg) | **Skill starts apps.**<br>Type a few letters of the name and press Enter. |
| **Equip picks the gear.**<br>Speakers and microphones, Bluetooth, and every screen: refresh rate, resolution, scaling, night light and brightness. | ![Brightness, refresh rate, resolution and scaling of two screens](docs/screenshots/2026-12-displays.jpg) |
| ![A Persona stands for the program of the chosen window](docs/screenshots/2026-12-persona.jpg) | **Persona is the window switcher.**<br>Every program has a Persona of its own. |
| **Social Link is Wi-Fi.**<br>Networks and VPNs are people you know. New ones ask for a password. | ![The list of networks as Social Links](docs/screenshots/2026-12-social-link.jpg) |
| ![Choosing a workspace as a floor of Tartarus](docs/screenshots/2026-12-space.jpg) | **Workspaces are floors of Tartarus.**<br><kbd>Super</kbd>+<kbd>Tab</kbd> climbs the tower. |

`Item` is the clipboard and your recent files, `Calendar` counts down to the full moon, `System` locks, sleeps and shuts down, and `Config` sets the rest. Notifications arrive as the game's mail, the lock screen is its title screen, and each session on the login screen is a save slot.

## Good to know

- **It lives beside your current desktop.** It is a session of its own on the login screen. Plasma and `~/.config/niri` stay as they are, and one script removes the session again. The packages and your assets stay until you delete them.
- **It is quiet when idle.** A closed menu draws nothing. An open one reaches 60 frames a second on a 60 Hz screen with Intel Iris Xe.
- **It leaves the NVIDIA card asleep** on laptops that also have an Intel or AMD one.
- **It is built from the game's data.** Layouts, shapes and animation are read from the extracted files. What they don't say is measured from footage and written down in [`data/measured/`](data/measured/reference-frames.json); what is still unknown is in [`data/unknown.json`](data/unknown.json).

## Install

1. Get the code:

   ```bash
   git clone https://github.com/AtelierMizumi/p3r-linux-rice
   cd p3r-linux-rice
   ```

2. Build the assets from your copy of the game with [the assets guide](docs/install-assets.md). This is the part that takes time.
3. Install the desktop:

   ```bash
   scripts/setup.sh
   ```

Log out and choose **P3R Desktop (Niri)**.

`setup.sh` installs the packages, builds the menu and themes the login screen. It asks before it starts and calls `sudo` only for packages and the session.

| Option | What it does |
|---|---|
| `--check` | Says what is missing and changes nothing |
| `--dry-run` | Prints every command instead of running it |
| `--typing` | Also installs Vietnamese and Japanese typing, about 330 MB |
| `--no-login-theme` | Leaves the login screen as it is |
| `--boot-menu` | Also themes the Limine boot menu |

<details>
<summary><b>It already runs on another machine of yours</b></summary>

```bash
# on the machine that has it
scripts/setup.sh --export-assets ~/p3r-assets.tar.gz

# on the new one, with that file copied over
git clone https://github.com/AtelierMizumi/p3r-linux-rice
cd p3r-linux-rice
scripts/setup.sh --assets ~/p3r-assets.tar.gz
```

The file holds parts of the game: keep it to yourself.

</details>

| Distribution | State |
|---|---|
| Arch, CachyOS and other relatives | Tested from an empty container; used daily on CachyOS |
| Fedora | Tested from an empty container (Fedora 45) |
| openSUSE Tumbleweed | Tested from an empty container, the same way |
| Debian testing, Ubuntu | `niri` is not in the repositories: install it first, then run the setup |
| Others | Install the programs yourself and use `--no-packages` |

Containers have no login screen, so a real login has only been done on CachyOS. The desktop is used daily on one laptop with Intel graphics; the [guide](docs/GUIDE.md#10-graphics-cards) says how far AMD and NVIDIA cards were tried. Systems with a read-only `/usr`, such as Fedora Silverblue, are not supported.

**Update:** `scripts/setup.sh --update`, then log out and in.
**Remove:** `sudo scripts/uninstall-session.sh`.

More: [working on the rice](docs/DEVELOPMENT.md) · [session and login screen](docs/install-session.md) · [Limine boot menu](docs/install-limine.md) · [keybindings](docs/keybindings.md)

## License

Code in this repository is licensed under the MIT License; see [`LICENSE`](LICENSE).  
Extracted *Persona 3 Reload* game assets are not included and remain the property of their respective owners (ATLUS / SEGA / Microsoft).
