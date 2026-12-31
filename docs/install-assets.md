# Installing assets (bring your own game)

The repo contains no game asset. You build a local asset pack from your own Steam copy of Persona 3 Reload.

```bash
export P3R_AES_KEY=...            # community-known pak key; read from the environment only, never stored
scripts/install-assets.sh --paks "/path/to/P3R/Content/Paks" --pack "$HOME/.local/share/p3r-desktop/pack-dev"
```

Building the assets needs more programs than the desktop itself, so `scripts/setup.sh` does not install them. You can
remove them again afterwards. Blender draws the title scene only:

| Distribution | Command |
|---|---|
| Arch | `sudo pacman -S --needed dotnet-sdk-10.0 python-numpy python-pillow python-fonttools blender` |
| Fedora | `sudo dnf install dotnet-sdk-10.0 python3-numpy python3-pillow python3-fonttools blender` |
| openSUSE | `sudo zypper install python313-numpy python313-Pillow python313-fonttools blender`, and the .NET SDK from Microsoft |
| Debian, Ubuntu | `sudo apt install python3-numpy python3-pil python3-fonttools blender`, and the .NET SDK from Microsoft |

 The script extracts the assets listed in `data/pack-recipe.json`
into a work dir under `$XDG_STATE_HOME/p3r-desktop/`, builds the pack with `p3r-pack`, and prints how many values in
`data/unknown.json` are still open. Do not point `--pack` at the pak directory; `p3r-extract` refuses output inside it.

The menu reads `~/.local/share/p3r-desktop/pack-dev`. The scenes beside it (title, date display, Dark Hour, day change,
login) are built by the scripts in [`extracting-assets.md`](extracting-assets.md); without them the desktop is plainer.

With everything built, `scripts/setup.sh --export-assets FILE.tar.gz` saves it for your other machines, and
`scripts/setup.sh --assets FILE.tar.gz` puts it in place there. No key and no game are needed on them.
