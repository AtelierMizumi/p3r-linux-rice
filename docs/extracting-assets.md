# Extracting game assets for research

`scripts/install-assets.sh` builds the pack the desktop runs on. This page is about the other job: looking things up
in the owner's copy of the game while designing. The key is needed once; everything after that works without it.

| Step | Command | Key |
|---|---|---|
| Search the file list | `p3r-extract find '**/UI/**Moon**' --index <index.json>` | no |
| Copy raw files into the store | `scripts/grab-assets.sh [--dry-run] [SET...]` | yes |
| Raw files to PNG, GLB, JSON | `p3r-extract convert --store <dir> [--match GLOB] [--kinds texture,mesh,anim,json] [--force]` | no |

`p3r-extract` stands for `dotnet tools/p3r-extract/bin/Release/net10.0/p3r-extract.dll`. Sets are the files of
`data/asset-sets`: one glob per line, `*` stays in a directory, `**` crosses them, `!` excludes. `common.txt` always applies.

- A grab follows imports (skeletons, codecs, parent materials, textures) and adds the payload files. English text wins
  over other languages. Finished files are kept, so a stopped run can be repeated; failures are listed in
  `<store>/grab-failures.json`.
- `convert` keeps files it already made. After a new grab use `--force`: references that were missing are filled in.
- Models are LOD 0 without materials; HDR textures are cut at 1. Sound banks stay raw.
- The store holds game files: never commit it. Default: `$XDG_STATE_HOME/agent-artifacts/p3r-desktop-fresh/extract`.

Why no key: the packages keep their IoStore layout, and the container that names the engine classes, `global.utoc`, is
not encrypted. The grab copies it into the store, so the game disk can stay unmounted.

## The midnight clocks

`scripts/build-midnight.py` turns the converted Dark Hour clock into `~/.local/share/p3r-desktop/midnight`. No key is
needed. Run it once after converting, and again after a change to the script. Try the scene in the session with
`p3r-niri-session --midnight`.

## The HUD's art

`scripts/build-hud.py` cuts the date display, moons, words, water, floor digits, mail screen, party figures and the
classroom of the brightness setting into `~/.local/share/p3r-desktop/hud`. No key is needed; it needs Pillow. The shell and
the daemon read the folder at their next start. Without it the bar keeps its drawn date and Config shows the night light on
plain white.

## The title screen: desktop and lock

`scripts/grab-assets.sh title`, a `convert`, then `scripts/build-title.py` render the game's title level into
`~/.local/share/p3r-desktop/title`. No key is needed for the last two; it needs Blender, Pillow and numpy and takes about
five minutes on the processor. The camera is `data/title-fit.json`, the places of the words `shell/p3r-shell/TitleLayout.js`.
The desktop shows the window shot, the lock both. The hero is the game's own model in the pose of its title animation
(`scripts/pose_glb.py`), and the blue light at night is the game's filter `MI_EN_P_TitleFil`. Without the folder, or with a
broken picture, the desktop is a plain colour and the lock shows the same words on plain blue. Check the lock without touching a
real password: `scripts/off-screen.sh -- scripts/test-lock.sh out/lock`.

## The day change

`scripts/build-day-change.py` turns the game's day change into `~/.local/share/p3r-desktop/day-change` in a second or two; no
key is needed. It plays at the first unlock of a new day over an empty desktop. Try it with `p3r-niri-session --day-change`.
The date last shown is in `~/.local/state/p3r-desktop/day-shown`.

## The floors of Tartarus

`scripts/build-space.py` puts the screen for choosing a floor into `~/.local/share/p3r-desktop/space` in a few seconds: the tower
joined from its three pictures, sky, clouds, moon and its shadows, digits and words. No key is needed; it needs Pillow and numpy.
Without the folder `Super+Tab` opens niri's overview. The places of the clouds are the game's own (`DT_DungeonTransferTable`); the
moon, the tower and the alarm mark were measured on footage.

## Personas and the tarot card

`scripts/build-soul.py` puts seventeen Personas (the hero's, his friends' and the best known others) and the card Makoto holds on Social Link into `~/.local/share/p3r-desktop/soul`
(about 115 MB) from the extracted game files, `--store`, and the raw card model, `--card-store`. No key is needed. Another machine
gets the folder with `setup.sh --assets`. The places, turns and words of the Personas are the game's own (`PersonaListLayoutDataAsset`,
`DT_CampParamPersona`), and so are their three pictures, their light and the formula of their material (`MB_CH_SiBaMkPs`). A program keeps its Persona: which one follows from its name.
Without the folder both pages show Makoto alone.

## The boot menu

`scripts/build-boot.py` puts the picture of the Limine boot menu into `~/.local/share/p3r-desktop/boot`: the night classroom made
by `build-title.py` with the game's logo where the title menu has it. No key is needed; it needs Pillow and numpy. See
[`install-limine.md`](install-limine.md).

## The login screen

`scripts/build-login.py` puts the art of the Load-style login screen into `~/.local/share/p3r-desktop/login`: two atlases, the
word LOAD, the game's list font, and the wallpaper Mizu remembers in the colours of the save screen (`--wallpaper FILE` for
another). No key is needed; it needs Pillow and numpy. `install-session.sh` copies the folder into the SDDM theme, so run both
again after changing the wallpaper: the greeter never reads a home folder.
