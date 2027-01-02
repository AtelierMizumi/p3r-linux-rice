# Installing assets (bring your own game)

The repo contains no game asset. You build a local asset pack from your own Steam copy of Persona 3 Reload.

```bash
export P3R_AES_KEY=...            # community-known pak key; read from the environment only, never stored
scripts/install-assets.sh --paks "/path/to/P3R/Content/Paks" --pack "$HOME/.local/share/p3r-desktop/pack-dev"
```

Building the assets needs these programs. `scripts/setup.sh` installs Rust and the compiler itself; the others are for
this step only, and you can remove them again afterwards. Blender draws the title scene only:

| Distribution | Command |
|---|---|
| Arch | `sudo pacman -S --needed gcc rust dotnet-sdk-10.0 python-numpy python-pillow blender` |
| Fedora | `sudo dnf install gcc cargo dotnet-sdk-10.0 python3-numpy python3-pillow blender` |
| openSUSE | `sudo zypper install gcc cargo python313-numpy python313-Pillow blender`, and the .NET SDK from Microsoft |
| Debian, Ubuntu | `sudo apt install gcc cargo python3-numpy python3-pil blender`, and the .NET SDK from Microsoft |

The script extracts the assets listed in `data/pack-recipe.json`
into a work dir under `$XDG_STATE_HOME/p3r-desktop/`, builds the pack with `p3r-pack`, and prints how many values in
`data/unknown.json` are still open. Do not point `--pack` at the pak directory; `p3r-extract` refuses output inside it.

The menu reads `~/.local/share/p3r-desktop/pack-dev`. `--pack` must name a folder that does not exist yet: to build it again,
for example after an update that shows more of the game, move the old one away first.

## The scenes beside the menu

The wallpaper, lock screen, date display, Dark Hour, day change, workspaces, Personas and login screen are folders of their own.
Without them the desktop works and is plainer. Copy their files out of the game once, then build them in this order:

```bash
scripts/grab-assets.sh --paks "/path/to/P3R/Content/Paks"   # asks for the key, copies and converts; repeat it if it was stopped
scripts/build-title.py        # wallpaper and lock screen, about five minutes
scripts/build-hud.py          # date display, moons, mail
scripts/build-midnight.py     # the clocks of the Dark Hour
scripts/build-day-change.py
scripts/build-space.py        # the floors of Tartarus
scripts/build-soul.py         # the Personas and the tarot card
scripts/build-login.py --wallpaper PICTURE   # the login screen over a picture of yours
```

What each one makes is in [`extracting-assets.md`](extracting-assets.md).

## On your other machines

With everything built, `scripts/setup.sh --export-assets FILE.tar.gz` saves it for your other machines, and
`scripts/setup.sh --assets FILE.tar.gz` puts it in place there. No key and no game are needed on them.
