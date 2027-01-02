# Key Bindings (`p3r-niri.kdl` + `DesktopErgonomic` / `P3rGame` + Pointer + IPC Deep-Links)

## 1. Compositor & Desktop Session Bindings (`session/p3r-niri.kdl`)

On the real `P3R Desktop (Niri)` session, the primary modifier is `Super` (inside `scripts/preview-desktop.sh --interactive`, `Alt` replaces `Super` to avoid colliding with your host compositor):

| Shortcut | Action |
|---|---|
| `Super+Space` | Camp Menu Root, from any screen; again closes (`p3r-niri-session --toggle root`) |
| `Super+D` | `SKILL`: search apps, open windows and desktop pages |
| `Super+S` | `EQUIP`: sound, screens, Bluetooth |
| `Super+W` | `SOCIAL LINK`: Wi-Fi, WARP, VPN, Bluetooth |
| `Super+Shift+V` | `ITEM`: clipboard and recent files |
| `Super+Alt+S` | `CONFIG` |
| `Super+/` (`F1` or `?` in the menu) | `SHORTCUTS`: every key on one page; `Escape` goes back to where it was pressed |
| `Super+BackSpace` | Next typing language of the fcitx5 profile: EN, VI, JA (`p3r-niri-session --ime next`) |
| `Super+Alt+Space` / `Super+Shift+Space` | Typing: straight to Vietnamese / Japanese |
| `Super+P` / `XF86Display` | Screens: extend, mirror, laptop only, other screen only (`--display MODE`); again goes to the next row |
| `Super+N` | Messages: arrows to choose, `Enter` opens, `Del` closes, `Shift+Del` closes all, `M` quiet (`--notes`) |
| `Super+Shift+N` | Quiet: messages are only counted (`--quiet`) |
| `Super+Return` / `Super+T` | Open P3R-themed Kitty terminal (`p3r-kitty.conf`) |
| `Super+Tab` | The floors of Tartarus: up/down a floor, left/right a window on it, `Enter` goes there, `Esc` closes (`--space`) |
| `Super+O` | Toggle Niri workspace overview |
| `Super+Q` / `Super+F` / `Super+V` | Close window / Maximize column / Toggle floating |
| `Super+Arrows` / `Super+Shift+Arrows` | Focus / Move window column |
| `Super+Shift+H` / `Super+Shift+L` | Move column left / right |
| `Super+Shift+Scroll` | Go through the columns sideways |
| `Super+Alt+V` | Switch focus between floating and tiling |
| `Super+1..9` / `Super+Shift+1..9` | Switch workspace / Move window to workspace |
| `Super+Escape` | Lock screen (`p3r-niri-session --lock` → Quickshell PAM `WlSessionLock`) |
| `Print` / `Super+Shift+S` | Interactive screenshot (`niri` screenshot) |
| `Super+Shift+R` | Record the screen in use: start, stop (`wf-recorder`) |
| `XF86AudioRaiseVolume` / `LowerVolume` / `Mute` | `wpctl` volume + `p3r-shell` OSD |
| `XF86AudioMicMute` | Mute the microphone in use; a card says which way it went |
| `XF86AudioPlay` / `Next` / `Prev` | Pause, next, previous of what is playing (else of the player steered last), with a card naming it |
| `XF86MonBrightnessUp` / `Down` | All screens by the same share (`p3r-daemon bright ±5%`: `brightnessctl`, `ddcutil`) + `p3r-shell` OSD |
| `Super+Shift+/` / `Super+Shift+E` | Show Niri hotkey overlay / Quit session |

Environment of the shell, for trying things out: `P3R_FAKE_TIME=2026-12-24T00:10` pins the clock, `P3R_DARK_HOUR=0`
turns the Dark Hour (00:00-01:00, green, messages only counted) off, `P3R_WALLPAPER_STYLE=picture` shows your own
wallpaper instead of the game's title scene, `living` always shows the scene.

Behind the menu stands the screen as it was when the menu opened, windows included; it does not move on until the menu is
opened again. `"menu_backdrop": "wallpaper"` in `~/.config/p3r-desktop/settings.json` shows the wallpaper alone.

## 2. Camp Menu Root Entries & Sub-screens (`p3r-daemon`)

Inside the Root Camp Menu, all 9 entries map directly (`1–9` instant jump on Root):

1. `SKILL` → Search and launcher (`fcitx5` IME + fuzzy ranking). From the first tab a search covers every application, open windows and desktop pages
2. `ITEM` → Clipboard history (`cliphist` / `wl-paste`) & recent files (`recently-used.xbel`)
3. `EQUIP` → Audio outputs and microphones (`pactl`, `wpctl`), screens (brightness, refresh rate, resolution, scaling, night light), motion & Bluetooth (`bluetoothctl`)
4. `PERSONA` → Live Niri windows, workspaces & Overview switcher
5. `STATUS` → System vitals (CPU, RAM, disk, battery, thermals) & ACPI power profile
6. `QUEST` → Personal tasks (`quests.json`), user `systemd` services & Arch package telemetry
7. `SOCIAL LINK` (`COMMU`) → NetworkManager profiles, Wi-Fi radio, networks in reach (join with a password, disconnect, forget) & paired Bluetooth devices, read again every 5 s
8. `CALENDAR` → Interactive monthly grid, synodic Moon Phase countdown & daily agenda notes
9. `SYSTEM` → Power & Config menu (`SHORTCUTS`, `CONFIG`, `LOCK`, `SLEEP`, `LOG OUT`, `RESTART`, `SHUT DOWN`)

## 3. Navigation Profiles (`DesktopErgonomic` Default & `P3rGame`)

### `DesktopErgonomic` (Default)

| Context | Key / Input | Action |
|---|---|---|
| `Root` | Any letter | Starts a search with that letter (`Space` confirms, digits jump) |
| Every menu | Arrow keys | Down / Up / Left / Right |
| Non-text menus except `Root` (`Item`..`Calendar`, `System`, `Config`, `Shortcuts`) | `j` / `k` / `h` / `l` | Down / Up / Left / Right (`W`/`A`/`S`/`D`/`SpaceBar`/`Z`/`M` also active) |
| Non-text menus | `Tab` / `Shift+Tab` | Next / Previous item or tab |
| Non-text menus (letters not on `Root`) | `g` / `G` (`Home` / `End`), `PageUp` / `PageDown` | Jump to first / last (or Today on `Calendar`) or page / month step |
| Non-text menus | `1`–`9` | Instant select (`Root`: open entry `1..9`; M10 lists / `System` / `Config`: slot jump) |
| Non-text menus (letters not on `Root`) | `r` / `F5` | Refresh live snapshot in-place (`Item`..`Calendar`, including Wi-Fi scan on `Commu`) |
| `EQUIP`, Audio page | Left / Right, `Space` or `M`, `Enter` | Volume of the selected output or microphone, mute, choose it (an output is unmuted too, a microphone stays as it is). Arrows never leave the page: that is `Tab` |
| `STATS` | `Enter`, arrows, `Escape` | Open the card of a row; on a card any arrow or `Tab` turns to another one, `Escape` goes back to the list. Left / Right change the power profile on the last row |
| `ITEM`, `PERSONA`, `SOCIAL LINK` | `Space` or `i`; `Left` / `Right`; `Up` / `Down`, `Enter`; `Escape` | Look closer at the chosen row; the next one; choose something to do with it; back to the list |
| `EQUIP`, `QUEST` | `i` | The same for a device, a task or a service. On Equip `Up` / `Down` go to the next device and `Left` / `Right`, `Space`, `Enter` do what they do in the list |
| `SOCIAL LINK` | `Enter`, `Delete` | Connect; on the Wi-Fi page the network in use asks once more before it disconnects. `Delete` twice forgets a saved profile |
| `SOCIAL LINK`, password field | Printable keys, `Backspace`, `Ctrl+U`, `Tab`, `Enter`, `Escape` | Type, erase, erase all, show or hide, connect, close the field |
| Non-text menus | `/` | Jump straight to `SKILL` application search |
| Non-text menus | `Escape` (`q` except on `Root`) | Back to previous screen, or to work after a direct open |
| `SKILL` launcher | Printable keys | Append directly to fuzzy search filter (or `fcitx5` IME preedit) |
| `SKILL` launcher | `Ctrl+J` / `Ctrl+N`, `Ctrl+K` / `Ctrl+P` | Next / Previous matched application |
| `SKILL` launcher | `Tab` / `Shift+Tab` | Cycle categories (`Recent`, `All apps`, `Games`, `Tools`) |
| `SKILL` launcher | `Ctrl+W` / `Ctrl+U` / `BackSpace` | Delete word / Clear search filter / Delete char |
| `SKILL` launcher | `Home` / `End` / `PageUp` / `PageDown` | First / Last / Page navigation |
| All screens (Wayland `wl_pointer`) | Hover, Left-Click, Right-Click, Scroll | Focus hovered row, activate clicked item, go back, or scroll list |

### `P3rGame` (`DefaultInput.ini` Strict Profile)

Set `"profile": "p3r_game"` in `keybindings.json` to restore strict `P3R/Config/DefaultInput.ini` bindings (`W/S/A/D`, `SpaceBar`, `L` as Cancel, `Z/M`) plus arrow keys/`Return`/`Escape`/`BackSpace`, without `j/k/h/l`, `1-9`, `/`, `Tab`, or `Ctrl+*` shortcuts.

## 4. IPC Deep-Link Commands

Target any screen or Config group directly from compositor hotkeys or scripts:

```bash
p3r-daemon show [root|skill|item|equip|persona|status|quest|commu|calendar|system|config|audio|display|network|power|input|shortcuts]
p3r-daemon toggle [root|skill|item|equip|persona|status|quest|commu|calendar|system|config|audio|display|network|power|input|shortcuts]
```
*(Aliases also accepted: `stats` → `status`, `social` / `social-link` → `commu`.)*

- When hidden: opens directly onto the requested target.
- When already visible on a different screen: switches smoothly to the target without closing.
- `toggle <target>` while already viewing `<target>` hides the overlay cleanly.
- `audio` and `display` open those pages of Equip, `network` Social Link, `power` the last row of Stats, `input` its group in Config.
- A screen opened directly from the desktop goes back to work with `Escape`; Root is only shown when asked for.
- `p3r-niri-session --toggle [screen]` takes the names above and exits 64 for any other name.

## 5. Owner Override File (`keybindings.json`)

Create `${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/keybindings.json` (or pass `--keymap PATH` / `P3R_KEYBINDINGS=PATH`):

```json
{
  "profile": "desktop_ergonomic",
  "confirm": ["Return", "F1"],
  "cancel": ["Escape", "q"],
  "up": ["Up", "k"],
  "down": ["Down", "j"]
}
```

Supported `"profile"` values: `"desktop_ergonomic"` (default) and `"p3r_game"`. Supported override keys: `"up"`, `"down"`, `"left"`, `"right"`, `"confirm"`, `"cancel"`, `"backspace"`. Supported key names include XKB/UE names (`Return`, `Escape`, `BackSpace`, `SpaceBar`, `Tab`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`, `Left`, `Right`, `F1`..`F12`, and single printable ASCII keys). Malformed JSON fails startup visibly with a `KeyMap` error instead of silently falling back.

## 6. Owner Files of the Session

- `~/.config/p3r-desktop/input.kdl`: touchpad, mouse and key repeat, written by the Config page from `settings.json`; do not edit it. `niri.kdl` is read after it and has the last word.
- `~/.config/p3r-desktop/niri.kdl`: workspaces, window rules and keys, included at the end of `p3r-niri.kdl`.
- `~/.config/p3r-desktop/keys.kdl`: keys changed on the Shortcuts page, written from `keys` in `settings.json` and read last of all; do not edit it. A key that was moved away from is bound to nothing, because niri cannot unbind one.
- `~/.config/p3r-desktop/startup.sh` (executable): programs to start at every login.

New screens stand to the right of the laptop, tops level: only `eDP-1` has a fixed place, niri lines the others up.

## Calendar, tasks and menu sounds

- **Calendar:** Enter goes into the chosen day, Up and Down choose an entry, Enter ticks a task off, Escape goes back to the month. F5 asks Google Calendar again; the menu does so by itself when its copy is older than 15 minutes.
- **Google Calendar** is read-only, through the private `.ics` links in `~/.config/mizu/gcal.json` (`{"calendars": [{"name": "Main", "url": "https://calendar.google.com/calendar/ical/…/basic.ics"}]}`, `chmod 600`). Events and the task list are shared with the Mizu rice in `~/.cache/mizu/state/`. Google Tasks are not part of these links.
- **Config:** Left and Right change a line, Enter switches it or opens its list, `Del` gives it its first value back, Tab and Shift+Tab change the group, Space mutes a sound line.
- **Menu sounds, message sound:** Config > Sound, 0 to 100 percent. Messages follow the menu until they are given a loudness of their own.
- **Volume and brightness keys:** `p3r-niri-session --vol up|down` and `--bright up|down` go as far as Config says; `+5%` and `-5%` stay what they are.
