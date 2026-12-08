#!/usr/bin/env python3
import importlib.util
import os
import sys
import unittest
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
MOD_PATH = os.path.join(HERE, "measure-ui-colours.py")


def load_module():
    spec = importlib.util.spec_from_file_location("measure_ui_colours", MOD_PATH)
    if spec is None or spec.loader is None:
        raise ImportError(f"cannot load {MOD_PATH}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class MeasureUiColoursTests(unittest.TestCase):
    def test_accepts_tight_uniform_roi_and_erodes_fringe(self):
        mod = load_module()
        img = np.zeros((30, 30, 3), dtype=np.uint8)
        # Put a bright patch with an anti-aliased 1px grey fringe.
        img[4:24, 4:24] = [180, 180, 180]
        img[5:23, 5:23] = [107, 245, 254]
        res = mod.measure_roi(
            img,
            "tight_cyan",
            (0, 0, 30, 30),
            lambda p: (p[..., 0] > 90) & (p[..., 1] > 170) & (p[..., 2] > 170),
            erode=True,
        )
        self.assertTrue(res["accepted"], res)
        self.assertEqual(res["medianRgb"], [107, 245, 254])
        self.assertEqual(res["stdMax"], 0.0)
        self.assertGreaterEqual(res["pixelCount"], 40)

    def test_rejects_contaminated_bimodal_roi(self):
        mod = load_module()
        img = np.zeros((20, 20, 3), dtype=np.uint8)
        img[:, :10] = [20, 200, 255]
        img[:, 10:] = [140, 240, 255]
        res = mod.measure_roi(
            img,
            "noisy_cyan",
            (0, 0, 20, 20),
            lambda p: p[..., 2] > 200,
            erode=False,
        )
        self.assertFalse(res["accepted"])
        self.assertGreater(res["stdMax"], 12.0)
        self.assertIn("std", res["rejectionReason"])

    def test_rejects_too_few_pixels(self):
        mod = load_module()
        img = np.zeros((20, 20, 3), dtype=np.uint8)
        img[5:10, 5:10] = [255, 255, 255]  # 25 px < 40
        res = mod.measure_roi(
            img,
            "tiny_white",
            (0, 0, 20, 20),
            lambda p: p[..., 0] > 240,
            erode=False,
        )
        self.assertFalse(res["accepted"])
        self.assertLess(res["pixelCount"], 40)
        self.assertIn("count", res["rejectionReason"])


if __name__ == "__main__":
    unittest.main()
