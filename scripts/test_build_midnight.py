"""Run: python3 -m unittest scripts/test_build_midnight.py"""
import importlib.util, json, pathlib, struct, tempfile, unittest
import numpy as np

spec = importlib.util.spec_from_file_location("bm", pathlib.Path(__file__).with_name("build-midnight.py"))
bm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bm)


def glb(path, doc, arrays):
    blob, views, accs = b"", [], []
    kinds = {1: "SCALAR", 3: "VEC3", 4: "VEC4", 16: "MAT4"}
    for a in arrays:
        a = a.reshape(len(a), -1)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": a.nbytes})
        accs.append({"bufferView": len(views) - 1, "count": len(a), "type": kinds[a.shape[1]],
                     "componentType": next(k for k, t in bm.TYPES.items() if a.dtype == t)})
        blob += a.tobytes() + b"\0" * (-a.nbytes % 4)
    j = json.dumps(doc | {"bufferViews": views, "accessors": accs}).encode()
    j += b" " * (-len(j) % 4)
    path.write_bytes(struct.pack("<4sIIII", b"glTF", 2, 28 + len(j) + len(blob), len(j), 0x4E4F534A) + j + struct.pack("<II", len(blob), 0x004E4942) + blob)
    return bm.Glb(path)


class Build(unittest.TestCase):
    def make(self, d, weights=1.0):
        bind = np.eye(4, dtype=np.float32)
        bind[3, 0] = -1  # column-major: the joint rests at x = 1
        mesh = glb(d / "m.glb", {
            "scenes": [{"nodes": [0]}], "nodes": [{"name": "root", "children": [1]}, {"name": "hand", "translation": [1, 0, 0]}],
            "skins": [{"joints": [1], "inverseBindMatrices": 4}], "materials": [{"name": "MI_Clock_Digital_05"}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2}, "indices": 3, "material": 0}]}]},
            [np.array([[2, 0, 0], [1, 0, 0], [1, 1, 0]], np.float32), np.zeros((3, 4), np.uint8),
             np.array([[weights, 0, 0, 0]] * 3, np.float32), np.array([[0], [1], [2]], np.uint16), bind.reshape(1, 16)])
        h = np.sqrt(.5)
        clip = glb(d / "c.glb", {"nodes": [{"name": "hand"}], "animations": [{
            "channels": [{"sampler": 0, "target": {"node": 0, "path": "rotation"}}, {"sampler": 1, "target": {"node": 0, "path": "scale"}}],
            "samplers": [{"input": 0, "output": 1}, {"input": 0, "output": 2}]}]},
            [np.array([[0], [1]], np.float32), np.array([[0, 0, 0, 1], [0, 0, h, h]], np.float32), np.array([[1, 1, 1], [2, 2, 2]], np.float32)])
        return mesh, clip

    def test_a_vertex_follows_its_bone(self):
        with tempfile.TemporaryDirectory() as d:
            mesh, clip = self.make(pathlib.Path(d))
            p = bm.pose(mesh, clip)
            v = np.array([2, 0, 0, 1])
            np.testing.assert_allclose(p[0, 0] @ v, [2, 0, 0], atol=1e-6)
            np.testing.assert_allclose(p[1, 0] @ v, [1, 2, 0], atol=1e-6)  # a quarter turn about the joint, twice the size

    def test_layout(self):
        with tempfile.TemporaryDirectory() as d:
            mesh, clip = self.make(pathlib.Path(d))
            meta, blob = bm.build(mesh, [clip, clip])
            self.assertEqual(meta, {"vertices": 3, "indices": 3, "joints": 1, "frames": [2, 2]})
            self.assertEqual(len(blob), 3 * 12 + 3 * 8 + 3 * 4 + 4 * 48)
            self.assertAlmostEqual(struct.unpack_from("<f", blob, 40)[0], 1.5, places=5)  # Digital_05

    def test_blended_vertices_are_refused(self):
        with tempfile.TemporaryDirectory() as d:
            mesh, clip = self.make(pathlib.Path(d), .5)
            with self.assertRaises(SystemExit):
                bm.build(mesh, [clip])


if __name__ == "__main__":
    unittest.main()
