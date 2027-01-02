<h1 align="center">P3R Linux rice</h1>

<p align="center">
  The <i>Persona 3 Reload</i> Camp Menu as a working Linux desktop.<br>
  A <a href="https://github.com/YaLTeR/niri">niri</a> session with its own menu, bar, lock screen and login screen, written in Rust, Vulkan and QML.
</p>

<p align="center">
  <a href="https://p3r.minhthuan.dev/"><b>Try it in your browser</b></a> ·
  <a href="https://github.com/AtelierMizumi/p3r-linux-rice/releases/latest"><b>Watch the film</b></a> ·
  <a href="#install"><b>Install</b></a> ·
  <a href="docs/GUIDE.md">User guide</a> ·
  <a href="docs/SHOWCASE.md">All the pictures</a> ·
  <a href="README.vi.md">Tiếng Việt</a>
</p>

![The Camp Menu opens over the desktop, then the pages of an app launcher, a device, a window and the machine](docs/screenshots/2027-01-tour.webp)

> [!IMPORTANT]
> **You need your own copy of Persona 3 Reload.** There are no game files in this repository; a script builds them from your copy. This is an unofficial fan project, not affiliated with ATLUS, SEGA or Microsoft.

## What each page is for

<kbd>Super</kbd>+<kbd>Space</kbd> opens the menu. Every entry is a part of the desktop, and six of the pages have a second one behind them.

| Page | On this desktop | A closer look |
|---|---|---|
| **Skill** | Starts apps, finds windows and settings | |
| **Item** | Clipboard history, recent files, your folders | <kbd>Space</kbd> shows the picture, text, code or colour, and copies, opens or saves it |
| **Equip** | Speakers, microphones, screens, Bluetooth | <kbd>I</kbd> shows one device: volume, format, battery, resolution |
| **Persona** | Open windows and workspaces. Each program has a Persona of its own | <kbd>Space</kbd> shows what the program uses, and eight things to do with the window |
| **Stats** | How the machine is doing, read once a second | <kbd>Enter</kbd> opens a card for each part |
| **Quest** | Your tasks, background services, package updates | <kbd>I</kbd> shows one task or service; start, stop or restart it there |
| **Social Link** | Wi-Fi, VPN, WARP, Bluetooth | <kbd>Space</kbd> shows one connection, its signal as a rank from 1 to 10 |
| **Calendar** | Appointments and the days to the full moon | |
| **System** | Lock, sleep, log out, restart, shut down | <kbd>Enter</kbd> on Config: motion, sound, night light, touchpad, keyboard, power |

| | |
|---|---|
| ![Stats: eight parts of the machine as the party list](docs/screenshots/2027-01-stats.jpg) | ![The card of one part, with a portrait](docs/screenshots/2027-01-stats-card.jpg) |
| ![Persona: the page of one window](docs/screenshots/2027-01-persona-card.jpg) | ![Social Link: one connection with its tarot card](docs/screenshots/2027-01-link-card.jpg) |
| ![Equip: the page of one pair of speakers](docs/screenshots/2027-01-equip-card.jpg) | ![Item: a picture from the clipboard](docs/screenshots/2027-01-item-card.jpg) |
| ![Quest: a service that failed, and the button to start it](docs/screenshots/2027-01-quest-card.jpg) | ![Config, with the six groups of settings](docs/screenshots/2027-01-config.jpg) |

Around the menu, <kbd>Super</kbd>+<kbd>Tab</kbd> shows your workspaces as floors of Tartarus, messages arrive as the game's mail, the lock screen is the title screen, and each session on the login screen is a save slot.

## It keeps the game's hours

| ![The classroom window by day, with the cherry tree](docs/screenshots/2026-12-day.jpg) | ![The same window in the evening: the hero in front of the moon](docs/screenshots/2027-01-evening.jpg) | ![The same window in green during the Dark Hour](docs/screenshots/2027-01-dark-hour.jpg) |
|---|---|---|
| **6:00 to 17:00.** The cherry tree outside | **From 17:00.** The moon rises behind the hero | **0:00 to 1:00.** The Dark Hour: everything turns green and messages are only counted |

## Before you install

| | |
|---|---|
| **Your current desktop** | Stays. This is one more session on the login screen; Plasma and `~/.config/niri` are not changed. The login screen does get the P3R theme, unless you say `--no-login-theme` |
| **Graphics** | A card with Vulkan. Used daily on Intel Iris Xe, where the menu draws 60 frames a second on a 60 Hz screen. [How far AMD and NVIDIA were tried](docs/GUIDE.md#10-graphics-cards) |
| **Laptops with two cards** | The menu uses the Intel or AMD card and lets the NVIDIA one sleep |
| **Memory** | The menu process starts at about 290 MB and holds 420 to 510 MB once you have opened every page. Closed, it draws nothing |
| **Disk** | About 900 MB for the assets, once built |
| **The work** | Building the assets is the long part: you need the game's files, .NET and Blender. After that, other machines of yours only need the finished file |

## Install

**1. Get the code.**

```bash
git clone https://github.com/AtelierMizumi/p3r-linux-rice
cd p3r-linux-rice
```

**2. Build the assets** from your copy of the game: [the assets guide](docs/install-assets.md).

**3. Install the desktop.** `setup.sh` installs the packages, builds the menu and adds the session. It asks before it starts, and uses `sudo` only for packages and the session.

```bash
scripts/setup.sh --check      # optional: says what is missing, changes nothing
scripts/setup.sh
```

**4. Log out** and choose **P3R Desktop (Niri)**.

<details>
<summary><b>Options of setup.sh</b></summary>

| Option | What it does |
|---|---|
| `--check` | Says what is missing and changes nothing |
| `--dry-run` | Prints every command instead of running it |
| `--typing` | Also installs Vietnamese and Japanese typing, about 330 MB |
| `--no-login-theme` | Leaves the login screen as it is |
| `--boot-menu` | Also themes the Limine boot menu |
| `--no-packages` | Installs no packages; the programs must be there |

</details>

<details>
<summary><b>It already runs on another machine of yours</b></summary>

```bash
# on the machine that has it
scripts/setup.sh --export-assets ~/p3r-assets.tar.gz

# on the new one, with that file copied over and the repository cloned
scripts/setup.sh --assets ~/p3r-assets.tar.gz
```

The file holds parts of the game: keep it to yourself.

</details>

### Where it was tried

| Distribution | State |
|---|---|
| Arch, CachyOS and other relatives | Tested from an empty container; used daily on CachyOS |
| Fedora | Tested from an empty container (Fedora 45) |
| openSUSE Tumbleweed | Tested from an empty container, the same way |
| Debian testing, Ubuntu | `niri` is not in the repositories: install it first, then run the setup |
| Others | Install the programs yourself and use `--no-packages` |

Containers have no login screen, so a real login has only been done on CachyOS. Systems with a read-only `/usr`, such as Fedora Silverblue, are not supported.

## First keys

| Key | |
|---|---|
| <kbd>Super</kbd>+<kbd>Space</kbd> | The menu. Arrows move, <kbd>Enter</kbd> chooses, <kbd>Esc</kbd> goes back, letters search |
| <kbd>Super</kbd>+<kbd>D</kbd> | Start an app by name |
| <kbd>Super</kbd>+<kbd>Enter</kbd> | Terminal |
| <kbd>Super</kbd>+<kbd>Q</kbd> | Close the window |
| <kbd>Super</kbd>+<kbd>Tab</kbd> | The floors of Tartarus |
| <kbd>Super</kbd>+<kbd>N</kbd> | Messages |
| <kbd>Super</kbd>+<kbd>/</kbd> | Every other key, and a place to change them |

## Questions

<details>
<summary><b>Can I have only the menu, on Hyprland or Sway?</b></summary>

Not as it is. The menu is a layer-shell program, but windows, workspaces and screens are read from niri, and it has not been tried anywhere else.

</details>

<details>
<summary><b>Can you send me the assets?</b></summary>

No. They belong to the game. The setup takes them from your own copy, and the file it can export is for your own machines.

</details>

<details>
<summary><b>How do I update or remove it?</b></summary>

```bash
scripts/setup.sh --update               # then log out and in
sudo scripts/uninstall-session.sh       # other desktops stay as they are
```

Installed packages and your assets in `~/.local/share/p3r-desktop` stay until you delete them.

</details>

<details>
<summary><b>Something does not work</b></summary>

`p3r-daemon gpu` names the graphics card in use, and the logs are in `~/.local/state/p3r-desktop/`. The guide has [a table of problems and what to do](docs/GUIDE.md#13-when-something-is-wrong).

</details>

## How it is made

The menu is a Rust program that draws with Vulkan on a Wayland layer. Makoto is the game's own model with its own toon shading and animations. Layouts, shapes and timing are read from the extracted files; what the files don't say was measured on footage and written down in [`data/measured/`](data/measured/reference-frames.json), and what nobody knows yet is in [`data/unknown.json`](data/unknown.json). The bar, lock screen and wallpaper are Quickshell, the login screen is an SDDM theme.

Some pages have no model in the game: a clipboard and a Bluetooth headset are not things S.E.E.S. had to manage. Those are put together from the game's own shapes and pictures.

[Working on the rice](docs/DEVELOPMENT.md) · [Session and login screen](docs/install-session.md) · [Limine boot menu](docs/install-limine.md) · [Every key](docs/keybindings.md) · [The game's own menu in a browser](https://p3r-menu.minhthuan.dev/)

## License

The code is under the [MIT License](LICENSE). *Persona 3 Reload* and everything extracted from it belong to their owners (ATLUS / SEGA / Microsoft) and are not included.
