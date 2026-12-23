"""Le compagnon MCP traite uniquement le descripteur déjà ouvert par le serveur."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy.ndimage import gaussian_filter

from xisf_io import write_xisf

WORKER = Path(__file__).with_name("mcp_dust.py")


class WorkerTests(unittest.TestCase):
    def test_one_bayer_halo_from_the_open_file(self):
        y, x = np.mgrid[-300:301, -300:301]
        r = np.hypot(y, x)
        ring = gaussian_filter(((r < 60) & (r > 23)).astype("f"), 11.4)
        pixels = np.exp(x * 0.00026 - y * 0.00034 + 0.10 * ring).astype("f")
        pixels[::2, ::2] *= 0.72
        pixels[1::2, 1::2] *= 0.68
        with tempfile.TemporaryDirectory() as temp:
            for fmt in ("fits", "xisf"):
                with self.subTest(format=fmt):
                    source = Path(temp) / ("privé." + fmt)
                    header = fits.Header({"BAYERPAT": "RGGB"})
                    if fmt == "fits":
                        fits.writeto(source, pixels, header)
                    else:
                        with source.open("wb") as stream:
                            write_xisf(stream, header, pixels, [])
                    before = source.read_bytes()
                    with source.open("rb") as f:
                        result = subprocess.run(
                            [sys.executable, str(WORKER.resolve()), fmt],
                            stdin=f, cwd=temp, capture_output=True, check=True, timeout=60,
                        )
                    data = json.loads(result.stdout)
                    self.assertEqual(data["bayer"], "RGGB")
                    self.assertEqual(data["model"], "v4")
                    self.assertEqual(data["total"], 1)
                    self.assertEqual(data["zones"][0]["sign"], "bright")
                    self.assertNotIn("log_profile", data["zones"][0])
                    self.assertNotIn("profiles", data)
                    with source.open("rb") as f:
                        detailed = subprocess.run(
                            [sys.executable, str(WORKER.resolve()), fmt, "--profiles"],
                            stdin=f, cwd=temp, capture_output=True, check=True, timeout=60,
                        )
                    report = json.loads(detailed.stdout)
                    self.assertEqual(report["zones"], data["zones"])
                    self.assertEqual(report["profiles"][0]["id"], data["zones"][0]["id"])
                    self.assertEqual(len(report["profiles"][0]["log_profile"]), 15)
                    self.assertEqual(before, source.read_bytes())
                    self.assertEqual(list(Path(temp).iterdir()), [source])
                    source.unlink()
