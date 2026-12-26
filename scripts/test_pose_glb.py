"""The title pose: a mesh is skinned by an animation that lives in another file, matched by bone name."""
import importlib.util, json, struct, tempfile, unittest
from pathlib import Path

import numpy as np

spec = importlib.util.spec_from_file_location("pose_glb", Path(__file__).with_name("pose_glb.py"))
pg = importlib.util.module_from_spec(spec); spec.loader.exec_module(pg)


def glb(path, g, arrays):
    """arrays: (numpy array, glTF type); accessor N is array N."""
    data = b""; g = {**g, "asset": {"version": "2.0"}, "accessors": [], "bufferViews": []}
    kind = {np.dtype("f4"): 5126, np.dtype("u2"): 5123}
    for a, t in arrays:
        g["bufferViews"].append({"buffer": 0, "byteOffset": len(data), "byteLength": a.nbytes})
        g["accessors"].append({"bufferView": len(g["bufferViews"]) - 1, "componentType": kind[a.dtype], "count": len(a), "type": t})
        data += a.tobytes(); data += b"\0" * (-len(data) % 4)
    g["buffers"] = [{"byteLength": len(data)}]
    j = json.dumps(g).encode(); j += b" " * (-len(j) % 4)
    path.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(data)) + struct.pack("<I4s", len(j), b"JSON") + j + struct.pack("<I4s", len(data), b"BIN\0") + data)


class Pose(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        f = lambda *v: np.array(v, "f4")
        inverse = np.stack([np.eye(4, dtype="f4"), np.eye(4, dtype="f4")]); inverse[1, 3, :3] = (0, -1, 0)  # columns first, as glTF
        # An arm of two bones, each one long, along Y; the last vertex hangs on the second bone.
        glb(self.dir / "mesh.glb", {
            "nodes": [{"name": "root", "children": [1]}, {"name": "arm", "translation": [0, 1, 0]}, {"name": "body", "mesh": 0, "skin": 0}],
            "skins": [{"joints": [0, 1], "inverseBindMatrices": 3}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2}}]}]},
            [(f((0, 0, 0), (0, 2, 0)), "VEC3"), (np.array([[0, 0, 0, 0], [1, 0, 0, 0]], "u2"), "VEC4"), (f((1, 0, 0, 0), (1, 0, 0, 0)), "VEC4"), (inverse, "MAT4")])
        h = 0.5 ** 0.5
        # The other file has its bones in another order and one more; the arm turns by 90 degrees about Z within a second.
        glb(self.dir / "anim.glb", {
            "nodes": [{"name": "extra"}, {"name": "arm"}, {"name": "root"}],
            "animations": [{"samplers": [{"input": 0, "output": 1}], "channels": [{"sampler": 0, "target": {"node": 1, "path": "rotation"}}]}]},
            [(f(0, 1), "SCALAR"), (f((0, 0, 0, 1), (0, 0, h, h)), "VEC4")])

    def test_the_pose_moves_the_vertices(self):
        out = pg.pose(self.dir / "mesh.glb", self.dir / "anim.glb", 1.0, self.dir / "out.glb")
        g, data = pg.read(self.dir / "out.glb")
        np.testing.assert_allclose(pg.values(g, data, 0), [[0, 0, 0], [-1, 1, 0]], atol=1e-5)
        self.assertNotIn("skins", g); self.assertFalse(any("skin" in n for n in g["nodes"]))

    def test_the_start_of_the_clip_is_the_rest(self):
        pg.pose(self.dir / "mesh.glb", self.dir / "anim.glb", 0.0, self.dir / "out.glb")
        np.testing.assert_allclose(pg.values(*pg.read(self.dir / "out.glb"), 0), [[0, 0, 0], [0, 2, 0]], atol=1e-5)

    def test_a_pose_for_another_skeleton_is_refused(self):
        g, data = pg.read(self.dir / "anim.glb")
        for n in g["nodes"]: n["name"] = "x" + n["name"]
        pg.write(self.dir / "other.glb", g, data)
        with self.assertRaises(ValueError): pg.pose(self.dir / "mesh.glb", self.dir / "other.glb", 0.0, self.dir / "out.glb")


if __name__ == "__main__": unittest.main()
