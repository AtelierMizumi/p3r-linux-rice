#!/usr/bin/env python3
"""Unit tests for scripts/measure-outline-profile.py (synthetic images only)."""
import importlib.util
import os
import unittest

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
MOD_PATH = os.path.join(HERE, "measure-outline-profile.py")


def load_module():
    spec = importlib.util.spec_from_file_location("measure_outline_profile", MOD_PATH)
    if spec is None or spec.loader is None:
        raise ImportError(f"cannot load {MOD_PATH}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def white_with_vertical_line(x0: int, width: int, rgb=(40, 60, 120)) -> np.ndarray:
    img = np.full((40, 60, 3), 255, dtype=np.uint8)
    img[:, x0 : x0 + width] = rgb
    return img


class MeasureOutlineProfileTests(unittest.TestCase):
    def test_three_px_dark_line_has_three_px_fwhm_and_its_colour(self):
        mod = load_module()
        img = white_with_vertical_line(28, 3)
        res = mod.measure_probe(img, "v3", (15.0, 20.0, 45.0, 20.0), scale=1.0)
        self.assertTrue(res["accepted"], res)
        self.assertAlmostEqual(res["fwhmPx"], 3.0, delta=0.5)
        self.assertEqual(res["coreRgb"], [40, 60, 120])
        self.assertEqual(res["sideARgb"], [255, 255, 255])
        self.assertEqual(res["sideBRgb"], [255, 255, 255])

    def test_one_px_line_is_thinner_than_three_px_line(self):
        mod = load_module()
        one = mod.measure_probe(white_with_vertical_line(30, 1), "v1", (15.0, 20.0, 45.0, 20.0), scale=1.0)
        self.assertTrue(one["accepted"], one)
        self.assertAlmostEqual(one["fwhmPx"], 1.0, delta=0.5)

    def test_scale_converts_width_to_reference_pixels(self):
        mod = load_module()
        img = white_with_vertical_line(28, 2)
        res = mod.measure_probe(img, "v2", (15.0, 20.0, 45.0, 20.0), scale=1.5)
        self.assertAlmostEqual(res["fwhmPx"], 3.0, delta=0.75)

    def test_diagonal_probe_measures_perpendicular_width(self):
        mod = load_module()
        img = np.full((60, 60, 3), 255, dtype=np.uint8)
        yy, xx = np.mgrid[0:60, 0:60]
        # Line x - y = 0 with perpendicular half-thickness 1.5 px (3 px wide).
        img[np.abs(xx - yy) / np.sqrt(2.0) <= 1.5] = [0, 0, 0]
        res = mod.measure_probe(img, "diag", (40.0, 20.0, 20.0, 40.0), scale=1.0)
        self.assertTrue(res["accepted"], res)
        self.assertAlmostEqual(res["fwhmPx"], 3.0, delta=0.75)

    def test_silhouette_line_between_bright_and_blue_sides_is_measured(self):
        # A charcoal silhouette outline between pale skin and a mid-blue backdrop: it is
        # darker than the skin but barely darker than the blue in luma, so the band must be
        # found by colour difference from both sides, not by a luma dip.
        mod = load_module()
        img = np.zeros((40, 60, 3), dtype=np.uint8)
        img[:, :28] = [196, 234, 240]
        img[:, 28:33] = [42, 47, 58]
        img[:, 33:] = [26, 58, 154]
        res = mod.measure_probe(img, "sil", (15.0, 20.0, 45.0, 20.0), scale=1.0)
        self.assertTrue(res["accepted"], res)
        self.assertAlmostEqual(res["fwhmPx"], 5.0, delta=0.75)
        self.assertEqual(res["coreRgb"], [42, 47, 58])

    def test_plain_edge_between_two_colours_is_not_a_line(self):
        mod = load_module()
        img = np.zeros((40, 60, 3), dtype=np.uint8)
        img[:, :30] = [255, 255, 255]
        img[:, 30:] = [26, 58, 154]
        res = mod.measure_probe(img, "edge", (15.0, 20.0, 45.0, 20.0), scale=1.0)
        self.assertFalse(res["accepted"], res)

    def test_flat_probe_without_a_line_is_rejected(self):
        mod = load_module()
        img = np.full((40, 60, 3), 255, dtype=np.uint8)
        res = mod.measure_probe(img, "flat", (15.0, 20.0, 45.0, 20.0), scale=1.0)
        self.assertFalse(res["accepted"])
        self.assertIn("contrast", res["rejectionReason"])

    def test_probe_outside_image_is_rejected(self):
        mod = load_module()
        img = white_with_vertical_line(28, 3)
        res = mod.measure_probe(img, "oob", (-5.0, 20.0, 45.0, 20.0), scale=1.0)
        self.assertFalse(res["accepted"])
        self.assertIn("outside", res["rejectionReason"])

    def test_summary_groups_by_class_and_flags_lines_below_the_control_ceiling(self):
        mod = load_module()
        results = [
            {"name": "c1", "class": "control", "accepted": True, "fwhmPx": 2.0, "coreRgb": [120, 140, 200], "contrast": 60.0},
            {"name": "s1", "class": "silhouette", "accepted": True, "fwhmPx": 2.4, "coreRgb": [150, 165, 190], "contrast": 150.0},
            {"name": "h1", "class": "hair_edge", "accepted": True, "fwhmPx": 2.9, "coreRgb": [15, 40, 161], "contrast": 40.0},
        ]
        summary = mod.summarize(results)
        self.assertEqual(summary["controlContrastMax"], 60.0)
        self.assertEqual(sorted(summary["classes"]), ["control", "hair_edge", "silhouette"])
        self.assertEqual(summary["classes"]["silhouette"]["fwhmPxMedian"], 2.4)
        self.assertEqual(summary["classes"]["silhouette"]["aboveControl"], 1)
        self.assertEqual(summary["classes"]["hair_edge"]["aboveControl"], 0)
        self.assertEqual(summary["belowControl"], ["h1"])


if __name__ == "__main__":
    unittest.main()
