"""Freezes a skinned glb in a moment of an animation from another glb; bones are matched by name.

The game keeps a character's model and its poses in different files with different skeletons. The result has no skin left:
its vertices stand where the pose puts them.
"""
import json, struct

import numpy as np

SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
TYPES = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}


def read(path):
    b = path.read_bytes(); n = struct.unpack_from("<I", b, 12)[0]
    return json.loads(b[20:20 + n]), bytearray(b[28 + n:28 + n + struct.unpack_from("<I", b, 20 + n)[0]])


def write(path, g, data):
    j = json.dumps(g).encode(); j += b" " * (-len(j) % 4)
    path.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(data)) + struct.pack("<I4s", len(j), b"JSON") + j + struct.pack("<I4s", len(data), b"BIN\0") + bytes(data))


def values(g, data, index):
    """An accessor as a view into data: writing to it changes the file's bytes."""
    a = g["accessors"][index]; v = g["bufferViews"][a["bufferView"]]; kind = np.dtype(TYPES[a["componentType"]]); n = SIZES[a["type"]]
    at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], n), kind, data, at, (v.get("byteStride", kind.itemsize * n), kind.itemsize))


def turned(q):
    x, y, z, w = np.asarray(q, float) / np.linalg.norm(q)
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def moment(g, data, t):
    """name -> {path: value} of the first animation at t seconds."""
    out = {}
    for c in g["animations"][0]["channels"]:
        s = g["animations"][0]["samplers"][c["sampler"]]
        times, keys = values(g, data, s["input"])[:, 0], values(g, data, s["output"]).astype(float)
        i = int(np.clip(np.searchsorted(times, t, "right") - 1, 0, len(times) - 1)); j = min(i + 1, len(times) - 1)
        k = 0.0 if i == j or s.get("interpolation") == "STEP" else float(np.clip((t - times[i]) / (times[j] - times[i]), 0, 1))
        a, b = keys[i], keys[j]
        if c["target"]["path"] == "rotation" and a @ b < 0: b = -b
        out.setdefault(g["nodes"][c["target"]["node"]].get("name"), {})[c["target"]["path"]] = a + (b - a) * k
    return out


def pose(mesh, anim, t, out):
    g, data = read(mesh); moves = moment(*read(anim), t)
    joints = g["skins"][0]["joints"]
    if not any(g["nodes"][j].get("name") in moves for j in joints): raise ValueError(f"{anim} moves no bone of {mesh}")
    up = {c: i for i, n in enumerate(g["nodes"]) for c in n.get("children", [])}
    done = {}
    def world(i):
        if i not in done:
            n = g["nodes"][i]
            if "matrix" in n: m = np.array(n["matrix"], float).reshape(4, 4).T
            else:
                v = {"translation": (0, 0, 0), "rotation": (0, 0, 0, 1), "scale": (1, 1, 1), **n, **moves.get(n.get("name"), {})}
                m = np.eye(4); m[:3, :3] = turned(v["rotation"]) * np.asarray(v["scale"], float); m[:3, 3] = v["translation"]
            done[i] = world(up[i]) @ m if i in up else m
        return done[i]
    for node in g["nodes"]:
        if "skin" not in node: continue
        skin = g["skins"][node.pop("skin")]
        inverse = values(g, data, skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        bones = np.stack([world(j) for j in skin["joints"]]) @ inverse
        seen = set()
        for p in g["meshes"][node["mesh"]]["primitives"]:
            at = p["attributes"]
            if at["POSITION"] in seen: continue  # parts of one mesh may share their vertices
            seen.add(at["POSITION"])
            place = values(g, data, at["POSITION"]); total = np.zeros((len(place), 4, 4)); weight = np.zeros(len(place))
            for k in range(4):
                if f"JOINTS_{k}" not in at: break
                w = values(g, data, at[f"WEIGHTS_{k}"]).astype(float); kind = g["accessors"][at[f"WEIGHTS_{k}"]]["componentType"]
                if kind != 5126: w /= np.iinfo(TYPES[kind]).max
                total += np.einsum("vb,vbij->vij", w, bones[values(g, data, at[f"JOINTS_{k}"])]); weight += w.sum(1)
            now = np.einsum("vij,vj->vi", total, np.c_[place, np.ones(len(place))])[:, :3] / weight[:, None]
            place[:] = now
            g["accessors"][at["POSITION"]] |= {"min": now.min(0).tolist(), "max": now.max(0).tolist()}
        for k in ("translation", "rotation", "scale", "matrix"): node.pop(k, None)  # a skinned mesh stands where its bones do
    for p in (p for m in g["meshes"] for p in m["primitives"]):
        for k in [k for k in p["attributes"] if k.startswith(("JOINTS_", "WEIGHTS_"))]: del p["attributes"][k]
    g.pop("skins"); g.pop("animations", None)
    write(out, g, data)
    return out
