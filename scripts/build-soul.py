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
FRONT = (320, 456)
# Number, model, name, arcana. The faces of the game: the hero's own, those of his friends, and the best known of the others.
# The order must stay: the daemon gives every program the Persona at a fixed place in this list. No table names the models
# of the higher numbers; they were told apart by looking at them.
PERSONAS = (
    (64, "Ps1001_010", "Orpheus", 1), (128, "Ps1005_010", "Thanatos", 14), (183, "Ps1002_010", "Messiah", 21),
    (65, "Ps1001_011", "Orpheus Telos", 1), (4, "Ps1002_030", "Trismegistus", 2), (2, "Ps1002_020", "Isis", 7),
    (6, "Ps1002_040", "Caesar", 5), (8, "Ps1002_050", "Artemisia", 4), (10, "Ps1002_060", "Juno", 3),
    (12, "Ps1002_070", "Athena", 8), (14, "Ps1002_080", "Kala-Nemi", 9), (15, "Ps1001_100", "Castor", 6),
    (16, "Ps1001_090", "Cerberus", 12), (108, "Ps0022_070", "Jack Frost", 2), (46, "Ps0001_110", "Alice", 14),
    (204, "Ps0083_000", "Lucifer", 21), (184, "Ps0064_000", "Metatron", 22),
)


def light(default, own):
    """The colours of the light on one Persona: those of its row in the table, else those of the page."""
    values = {}
    for env in (default, own):
        for p in env["ScalarParameters"]: values[p["ParameterName"]] = p["DefaultValue"]
        for p in env["VectorParameters"]: values[p["ParameterName"]] = [p["DefaultValue"][k] for k in "RGB"]
    away, right, up = values["DirectionalLight"]  # The axes of Unreal; the renderer has right, up, towards the viewer.
    return {"direction": [right, up, -away], "light": values["LightColor"], "shadow": values["ShadowColor"],
            "high": values["HiLightColor"], "rim": values["RimLightColor"], "high_bias": values["RimHiLightBias"]}


def card_fronts(art):
    """The fronts of the arcana 0 to 20 in one sheet, seven beside each other. Of its texture the card shows the part from
    15 to 85 hundredths. The alpha of these pictures is where they glow, not where they are seen."""
    wide, high = FRONT
    sheet = Image.new("RGB", (wide * 7, high * 3))
    for n in range(21):
        with Image.open(art / f"T_Pp2001_030_{n:04d}.png") as im:
            part = im.convert("RGB").resize((wide, high), Image.Resampling.LANCZOS, box=(0.15 * 1024, 0, 0.85 * 1024, 1024))
        sheet.paste(part, (n % 7 * wide, n // 7 * high))
    return sheet


def card_folder(store, card_store):
    """Where the card's files of one kind are: in the store when the set `card` was grabbed, else in a store of its own."""
    inside = pathlib.Path("P3R/Content") / CARD
    if (store / "meshes" / inside / "Models/SK_Pp2001_000.glb").exists(): return lambda kind: store / kind / inside
    return lambda kind: card_store / kind / CARD


def build(store, card_store, out):
    """The new folder replaces the old one only when everything in it is made."""
    places = json.loads((store / PLACES).read_text())
    card = card_folder(store, card_store)
    table = (places[0] if isinstance(places, list) else places)["Properties"]
    places = table["Data"]
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".soul-") as tmp:
        new = pathlib.Path(tmp) / "new"; new.mkdir()

        def picture(source, name, mode):
            with Image.open(source) as im: im.convert(mode).save(new / name, compress_level=4)

        shutil.copyfile(card("meshes") / "Models/SK_Pp2001_000.glb", new / "card.glb")
        for clip, name in (("UIA0023_BASE_CommuStart", "card-start"), ("UIA0024_BASE_CommuLoop", "card-loop")):
            shutil.copyfile(card("anims") / f"AnmUI/A_Pp2001_{clip}.glb", new / f"{name}.glb")
        for clip, name in (("UIA0025_BASE_CommuListStart", "list-start"), ("UIA0026_BASE_CommuListLoop", "list-loop"),
                           ("UIA0027_BASE_CommuListCancel", "list-cancel")):
            shutil.copyfile(card("anims") / f"AnmUI/A_Pp2001_{clip}.glb", new / f"card-{name}.glb")
        picture(card("textures") / "Models/T_Pp2001_Backside_00.png", "card.png", "RGBA")
        card_fronts(card("textures") / "Models").save(new / "card-fronts.png", compress_level=4)

        index = []
        for number, model, name, arcana in PERSONAS:
            n = f"{number:04d}"
            shutil.copyfile(store / "meshes" / PERSONA / model / f"Models/SK_{model}.glb", new / f"{n}.glb")
            shutil.copyfile(store / "anims" / PERSONA / model / f"AnmBattle/A_{model}_BTL0001_BASE_Idle.glb", new / f"{n}-idle.glb")
            # Colour with the painted shade in its alpha, the colour of the shade, and the mask of rim light and gloss.
            for kind, end, mode in (("Col", "", "RGBA"), ("ShC", "-shade", "RGB"), ("MkA", "-mask", "RGB")):
                picture(store / "textures" / PERSONA / model / f"Models/T_{model}_00_{kind}.png", f"{n}{end}.png", mode)
            picture(store / WORDS / f"T_Camp_ArcanaWord_{arcana:03d}.png", f"word-{arcana:03d}.png", "RGBA")
            row = places[number]
            index.append({"id": number, "name": name, "arcana": arcana, "fov": row["Fov"], "light": light(table["Environment"], row["Environment"]),
                          "place": [row["Location"][k] for k in "XYZ"], "turn": [row["Rotation"][k] for k in ("Pitch", "Yaw", "Roll")]})
        (new / "soul.json").write_text(json.dumps({"version": 2, "personas": index}) + "\n")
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
