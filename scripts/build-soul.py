#!/usr/bin/env python3
"""Prepares the Personas of the Persona page and the tarot card in Makoto's hand on the Social Link page.

usage: build-soul.py [--store EXTRACT_DIR] [--card-store EXTRACT_DIR] [--out DIR]

The output holds game art: keep it out of git.
"""
import argparse, json, os, pathlib, shutil, sys, tempfile

from PIL import Image

PERSONA = "P3R/Content/Xrd777/Characters/Persona"
PLACES = "json/P3R/Content/Xrd777/UI/Tables/PersonaListLayoutDataAsset.uasset.json"
WORDS = "textures/P3R/Content/Xrd777/UI/Camp/Persona/Textures"
CARD = "Xrd777/Props/Pp2001"
# Number, model, name, arcana: 1 Fool, 2 Magician, 5 Emperor, 6 Hierophant, 7 Lovers, 11 Fortune, 15 Temperance, 16 Devil,
# 18 Star, 19 Moon, 20 Sun. The order must stay: the daemon gives every program the Persona at a fixed place in this list.
PERSONAS = (
    (64, "Ps1001_010", "Orpheus", 1), (106, "Ps0022_050", "Black Frost", 1), (94, "Ps0021_030", "Sati", 2),
    (79, "Ps0012_050", "King Frost", 5), (102, "Ps0022_010", "Shiisaa", 6), (80, "Ps0013_000", "Queen Medb", 7),
    (83, "Ps0013_030", "Kushi Mitama", 11), (119, "Ps0024_010", "Seiryu", 15), (152, "Ps0051_050", "Baphomet", 16),
    (120, "Ps0024_020", "Setanta", 18), (85, "Ps0013_050", "Gurulu", 19), (190, "Ps0071_010", "Yatagarasu", 20),
)


def build(store, card_store, out):
    """The new folder replaces the old one only when everything in it is made."""
    places = json.loads((store / PLACES).read_text())
    places = (places[0] if isinstance(places, list) else places)["Properties"]["Data"]
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".soul-") as tmp:
        new = pathlib.Path(tmp) / "new"; new.mkdir()

        def picture(source, name, mode):
            with Image.open(source) as im: im.convert(mode).save(new / name, compress_level=4)

        shutil.copyfile(card_store / "meshes" / CARD / "Models/SK_Pp2001_000.glb", new / "card.glb")
        for clip, name in (("UIA0023_BASE_CommuStart", "card-start"), ("UIA0024_BASE_CommuLoop", "card-loop")):
            shutil.copyfile(card_store / "anims" / CARD / f"AnmUI/A_Pp2001_{clip}.glb", new / f"{name}.glb")
        picture(card_store / "textures" / CARD / "Models/T_Pp2001_Backside_00.png", "card.png", "RGBA")

        index = []
        for number, model, name, arcana in PERSONAS:
            n = f"{number:04d}"
            shutil.copyfile(store / "meshes" / PERSONA / model / f"Models/SK_{model}.glb", new / f"{n}.glb")
            shutil.copyfile(store / "anims" / PERSONA / model / f"AnmBattle/A_{model}_BTL0001_BASE_Idle.glb", new / f"{n}-idle.glb")
            picture(store / "textures" / PERSONA / model / f"Models/T_{model}_00_Col.png", f"{n}.png", "RGB")
            picture(store / WORDS / f"T_Camp_ArcanaWord_{arcana:03d}.png", f"word-{arcana:03d}.png", "RGBA")
            row = places[number]
            index.append({"id": number, "name": name, "arcana": arcana, "fov": row["Fov"],
                          "place": [row["Location"][k] for k in "XYZ"], "turn": [row["Rotation"][k] for k in ("Pitch", "Yaw", "Roll")]})
        (new / "soul.json").write_text(json.dumps({"version": 1, "personas": index}) + "\n")
        if out.exists(): out.rename(pathlib.Path(tmp) / "old")
        new.rename(out)


def main():
    home = pathlib.Path.home()
    state = pathlib.Path(os.environ.get("XDG_STATE_HOME") or home / ".local/state") / "agent-artifacts"
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--store", type=pathlib.Path, default=state / "p3r-desktop-fresh/extract")
    ap.add_argument("--card-store", type=pathlib.Path, default=state / "p3r-re/2026-11/r2/raw")
    ap.add_argument("--out", type=pathlib.Path, default=data / "p3r-desktop/soul")
    o = ap.parse_args()
    try:
        build(o.store, o.card_store, o.out)
    except FileNotFoundError as e:
        sys.exit(f"error: missing {e.filename} (see docs/extracting-assets.md)")
    except (OSError, ValueError, KeyError, IndexError) as e:
        sys.exit(f"error: {e}")
    print(f"wrote {o.out}")


if __name__ == "__main__": main()
