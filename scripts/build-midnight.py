#!/usr/bin/env python3
"""Turns the game's Dark Hour clock into the two files MidnightScene.qml reads.

usage: build-midnight.py [--store EXTRACT_DIR] [--out DIR]

clock.bin: positions (3 f32) | joint, edge darkening (2 f32) per vertex | indices (u32) | bone rows (3 x 4 f32) per
joint per frame. clock.json has the counts. The output is game data: keep it out of git.
"""
import argparse, json, os, pathlib, struct, sys
import numpy as np

UI = "P3R/Content/Xrd777/UI/Wipe/DarkHour/Meshes"
# LimbDarkening of each clock's material instance (json/.../Wipe/DarkHour/Materials).
LIMB = {"Analog_00": .3, "Analog_01_1": 1.4, "Analog_01_2": 1.6, "Analog_03": 1.4, "Digital_00": 2.0, "Digital_01_1": 1.2,
        "Digital_01_2": 1.2, "Digital_02_1": 1.2, "Digital_02_2": 1.3, "Digital_03_1": 1.2, "Digital_03_2": 1.3,
        "Digital_03_3": 1.5, "Digital_04_1": 1.4, "Digital_04_2": 2.0, "Digital_05": 1.5}
TYPES = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Glb:
    def __init__(self, path):
        raw = pathlib.Path(path).read_bytes()
        n = struct.unpack_from("<I", raw, 12)[0]
        self.j, self.b = json.loads(raw[20:20 + n]), raw[28 + n:]

    def read(self, i):
        a = self.j["accessors"][i]
        v = self.j["bufferViews"][a["bufferView"]]
        t, k = np.dtype(TYPES[a["componentType"]]), WIDTH[a["type"]]
        step, off = v.get("byteStride") or t.itemsize * k, v.get("byteOffset", 0) + a.get("byteOffset", 0)
        return np.ndarray((a["count"], k), t, self.b, off, (step, t.itemsize)).copy()


def matrices(t, r, s):
    """(n, 4, 4) from translations, xyzw rotations and scales."""
    x, y, z, w = (r / np.linalg.norm(r, axis=1, keepdims=True)).T
    m = np.zeros((len(t), 4, 4))
    m[:, :3, 0] = np.stack([1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w)], 1) * s[:, :1]
    m[:, :3, 1] = np.stack([2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w)], 1) * s[:, 1:2]
    m[:, :3, 2] = np.stack([2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y)], 1) * s[:, 2:]
    m[:, :3, 3], m[:, 3, 3] = t, 1
    return m


def pose(mesh, clip):
    """Bone rows (frames, joints, 3, 4) of the mesh's skin under the clip's first animation."""
    nodes, anim = mesh.j["nodes"], clip.j["animations"][0]
    frames = max(mesh_len(clip, s) for s in anim["samplers"])
    tracks = {}
    for c in anim["channels"]:
        v = clip.read(anim["samplers"][c["sampler"]]["output"]).astype(float)
        if len(v) not in (1, frames):
            raise SystemExit(f"error: a track has {len(v)} keys, expected {frames}")
        tracks.setdefault(clip.j["nodes"][c["target"]["node"]].get("name"), {})[c["target"]["path"]] = np.broadcast_to(v, (frames, v.shape[1]))
    world = {}

    def visit(i, parent):
        n = nodes[i]
        if "matrix" in n:
            own = np.broadcast_to(np.array(n["matrix"], float).reshape(4, 4).T, (frames, 4, 4))
        else:
            tr = tracks.get(n.get("name"), {})
            get = lambda path, rest: tr.get(path, np.broadcast_to(np.array(n.get(path, rest), float), (frames, len(rest))))
            own = matrices(get("translation", [0, 0, 0]), get("rotation", [0, 0, 0, 1]), get("scale", [1, 1, 1]))
        world[i] = parent @ own
        for k in n.get("children", []):
            visit(k, world[i])

    for i in mesh.j["scenes"][mesh.j.get("scene", 0)]["nodes"]:
        visit(i, np.eye(4)[None])
    skin = mesh.j["skins"][0]
    bind = mesh.read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
    return np.stack([world[j] @ b for j, b in zip(skin["joints"], bind)], 1)[:, :, :3].astype(np.float32)


def mesh_len(clip, sampler):
    return clip.j["accessors"][sampler["output"]]["count"]


def limb(material):
    return next((v for k, v in LIMB.items() if material.endswith("_" + k)), 1.0)


def build(mesh, clips):
    pos, info, idx, base = [], [], [], 0
    for m in mesh.j["meshes"]:
        for p in m["primitives"]:
            a, i = p["attributes"], mesh.read(p["indices"])[:, 0].astype(np.uint32)
            joint, weight = mesh.read(a["JOINTS_0"]), mesh.read(a["WEIGHTS_0"])
            if weight[:, 0].min() < .999:
                raise SystemExit("error: the clock is expected to have one bone per vertex")
            q = mesh.read(a["POSITION"])
            pos.append(q)
            info.append(np.stack([joint[:, 0].astype(np.float32), np.full(len(q), limb(mesh.j["materials"][p["material"]]["name"]), np.float32)], 1))
            idx.append(i + base)
            base += len(q)
    poses = [pose(mesh, c) for c in clips]
    meta = {"vertices": base, "indices": int(sum(map(len, idx))), "joints": poses[0].shape[1], "frames": [len(p) for p in poses]}
    return meta, b"".join(np.concatenate(x).tobytes() for x in (pos, info, idx, poses))


def main():
    home = pathlib.Path.home()
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share")
    ap = argparse.ArgumentParser()
    ap.add_argument("--store", type=pathlib.Path, default=home / ".local/state/agent-artifacts/p3r-desktop-fresh/extract")
    ap.add_argument("--out", type=pathlib.Path, default=data / "p3r-desktop/midnight")
    o = ap.parse_args()
    files = [o.store / "meshes" / UI / "SK_UI_Wipe_DarkHour.glb"] + [o.store / "anims" / UI / f"A_UI_Wipe_DarkHour_Clock_{c}.glb" for c in ("in", "out")]
    for f in files:
        if not f.is_file():
            sys.exit(f"error: missing {f} (see docs/extracting-assets.md)")
    mesh, *clips = map(Glb, files)
    meta, blob = build(mesh, clips)
    o.out.mkdir(parents=True, exist_ok=True)
    # The description goes last: a reader that finds it finds the data too.
    for name, body in (("clock.bin", blob), ("clock.json", json.dumps(meta).encode())):
        part = o.out / (name + ".part")
        part.write_bytes(body)
        part.replace(o.out / name)
    print(f"midnight ready: {o.out} {meta}")


if __name__ == "__main__":
    main()
