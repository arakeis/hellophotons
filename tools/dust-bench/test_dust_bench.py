import io
import json
import tempfile
import threading
import unittest
import unittest.mock
import urllib.error
import urllib.request
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import numpy as np

import crops
import maps
import skycrops
import validate
from maps import flatten, spots, stamp
from remote import RemoteZip


class Spots(unittest.TestCase):
    def setUp(self):
        self.rng = np.random.default_rng(7)
        y, x = np.mgrid[0:300, 0:400]
        self.vignette = -0.25 * (((x - 200) / 250) ** 2 + ((y - 150) / 250) ** 2) ** 1.5

    def noisy(self, *dust):
        z = self.vignette + self.rng.normal(0, 0.001, self.vignette.shape)
        for x, y, r, hole, depth in dust:
            k, _ = stamp(r, hole)
            n = k.shape[0] // 2
            z[y - n : y + n + 1, x - n : x + n + 1] -= depth * k
        return flatten(z)

    def test_rings_of_any_size_are_found_once(self):
        dust = [(90, 90, 7, 0.35, 0.02), (300, 80, 20, 0.4, 0.01), (210, 200, 37, 0.35, 0.03), (60, 220, 5, 0, 0.015)]
        found = spots(self.noisy(*dust))
        self.assertEqual(len(found), len(dust))
        for x, y, r, _, depth in dust:
            d, a, b, q = min(found, key=lambda s: np.hypot(s[1] - x, s[2] - y))
            self.assertLess(np.hypot(a - x, b - y), max(1.5, 0.1 * r))
            self.assertAlmostEqual(q / r, 1, delta=0.2)
            self.assertAlmostEqual(d / depth, 1, delta=0.25)

    def test_a_clean_flat_has_no_dust(self):
        self.assertEqual(spots(self.noisy()), [])


class Server(ThreadingHTTPServer):
    daemon_threads = True


def serve(handler):
    server = Server(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


class Remote(unittest.TestCase):
    def test_reads_members_despite_a_cut_answer(self):
        big = np.random.default_rng(1).bytes(1_500_000)
        packed = io.BytesIO()
        with zipfile.ZipFile(packed, "w", zipfile.ZIP_DEFLATED) as z:
            z.writestr("a.fits", big)
            z.writestr("b.fits", b"petit")
        body, cuts = packed.getvalue(), []

        class Files(BaseHTTPRequestHandler):
            def do_HEAD(self):
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()

            def do_GET(self):
                a, b = (int(v) for v in self.headers["Range"].removeprefix("bytes=").split("-"))
                part = body[a : b + 1]
                self.send_response(206)
                self.send_header("Content-Length", str(len(part)))
                self.end_headers()
                # La première grande réponse s'arrête en chemin.
                if len(part) > 1_200_000 and not cuts:
                    cuts.append(1)
                    part = part[:700_000]
                    self.close_connection = True
                self.wfile.write(part)

            def log_message(self, *_):
                pass

        server = serve(Files)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        archive = RemoteZip(f"http://127.0.0.1:{server.server_port}/x.zip")
        self.assertEqual(archive.names(), ["a.fits", "b.fits"])
        self.assertEqual(archive.read_all(["a.fits", "b.fits"]), [big, b"petit"])
        self.assertTrue(cuts)


class Crops(unittest.TestCase):
    def test_a_crop_holds_one_dust_at_most(self):
        points = [dict(x=300, y=300, r=40), dict(x=380, y=300, r=30), dict(x=900, y=500, r=40), dict(x=5, y=500, r=40)]
        self.assertEqual([crops.isolated(p, points, 1200, 1000) for p in points], [False, False, True, False])
        self.assertFalse(crops.isolated(dict(x=600, y=500, r=90), [], 1200, 1000))
        holes = crops.empty(points, 5, 1200, 1000, 3)
        self.assertEqual(len(holes), 5)
        for hole in holes:
            self.assertTrue(all(crops.apart(hole, p) > hole["r"] + p["r"] for p in points))

    def test_the_view_keeps_the_dust_centred_and_drops_the_slope(self):
        y, x = np.mgrid[0:600, 0:800]
        flat = (1 + x / 2000) * np.where(np.hypot(x - 150, y - 300) < 50, 0.97, 1)
        gray, field = crops.view(flat, dict(x=150, y=300, r=50))
        self.assertEqual(field, 300)
        cells = gray.shape[0]
        v, u = np.mgrid[0:cells, 0:cells] - cells / 2 + 0.5
        distance = np.hypot(u, v) * field / cells
        self.assertLess(gray[distance < 42].max(), 0.1)
        self.assertLess(np.abs(gray[distance > 62] - 0.5).max(), 0.05)


class SkyCrops(unittest.TestCase):
    def test_a_shadow_stays_grey_and_centred_despite_stars_and_slope(self):
        y, x = np.mgrid[0:600, 0:800]
        shade = np.where(np.hypot(x - 400, y - 300) < 50, 0.97, 1)
        image = np.stack([level * (1 + x / 4000) * shade for level in (0.01, 0.02, 0.03)])
        image[:, 200:206, 300:306] = 1
        image[:, :160] = np.nan
        seen, field = skycrops.colour(image, dict(x=400, y=300, r=50))
        cells = seen.shape[0]
        v, u = np.mgrid[0:cells, 0:cells] - cells / 2 + 0.5
        distance = np.hypot(u, v) * field / cells
        self.assertEqual((field, seen.shape[2]), (300, 3))
        self.assertTrue(np.isfinite(seen).all())
        self.assertLess(np.ptp(seen[distance < 40], axis=1).max(), 0.02)
        self.assertLess(seen[distance < 40].max(), np.median(seen[distance > 65]) - 0.2)

    def test_an_empty_place_is_far_from_dust_and_on_a_flat_answer(self):
        truth = np.zeros((100, 120))
        y, x = np.indices(truth.shape)
        truth[np.hypot(x - 30, y - 30) < 8] = -0.01
        dust = [dict(x=30, y=30, r=8)]
        self.assertTrue(skycrops.clear(dict(x=80, y=60, r=8), truth, dust))
        self.assertFalse(skycrops.clear(dict(x=45, y=30, r=8), truth, dust))
        self.assertFalse(skycrops.clear(dict(x=30, y=30, r=8), truth, []))
        self.assertFalse(skycrops.clear(dict(x=3, y=60, r=8), truth, dust))


class Pairs(unittest.TestCase):
    def test_two_stacks_keep_the_same_piece_of_sky(self):
        from pairs import common

        sky = np.arange(3 * 40 * 50).reshape(3, 40, 50)
        views = sky[:, 2:35, 4:44], sky[:, 3:38, 1:43]
        one, two = common(views, [dict(x=-10, y=-20), dict(x=-13, y=-19)])
        self.assertEqual(one.shape, (3, 32, 39))
        np.testing.assert_array_equal(one, two)


class Whole(unittest.TestCase):
    def test_the_pedestal_only_lifts_a_sky_that_is_too_rough(self):
        import whole

        rng = np.random.default_rng(4)
        fine = 0.05 * (1 + 0.005 * rng.normal(size=(3, 200, 240)))
        self.assertEqual(np.abs(whole.pedestal(fine)).max(), 0)
        rough = 0.05 * (1 + 0.12 * rng.normal(size=(3, 200, 240)))
        base = whole.pedestal(rough)
        self.assertGreater(base.min(), 0.05)
        self.assertLessEqual(whole.grain(np.log(rough + base).mean(0)), whole.LEVEL)

    def test_a_map_of_blocks_lands_on_its_pixels(self):
        import whole

        fix = np.zeros((10, 12), "f4")
        fix[4, 6] = -1
        wide = whole.spread(fix, (slice(2, 12), slice(3, 15)), (90, 100))
        self.assertEqual(wide.shape, (90, 100))
        y, x = np.unravel_index(wide.argmin(), wide.shape)
        self.assertEqual((y // whole.STEP, x // whole.STEP), (6, 9))


class Validation(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.store = validate.Store(Path(folder.name) / "reponses/crops.json")
        prepared = [dict(id=i, flat="deneb", x=10, y=20, r=30, field=240, image="AAAA", reach=1600, around="AAAA") for i in ("a", "b")]
        self.server = Server(("127.0.0.1", 0), BaseHTTPRequestHandler)
        self.port = self.server.server_port
        self.server.RequestHandlerClass = validate.handler(self.store, self.port, prepared)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def ask(self, path, body=None, **headers):
        if body is not None:
            headers.setdefault("Content-Type", "application/json")
            body = json.dumps(body).encode()
        request = urllib.request.Request(f"http://127.0.0.1:{self.port}{path}", body, headers)
        try:
            with urllib.request.urlopen(request) as r:
                return r.status, r.read()
        except urllib.error.HTTPError as error:
            with error:
                return error.code, b""

    def test_answers_survive_and_keep_their_place(self):
        for key, reply in (("a", "yes"), ("b", "no"), ("a", "unsure")):
            self.assertEqual(self.ask(f"/crops/{key}", dict(reply=reply))[0], 204)
        shown = json.loads(self.ask("/crops")[1])
        self.assertEqual(shown["answers"], {"a": "unsure", "b": "no"})
        saved = validate.Store(self.store.path).read()["a"]
        self.assertEqual([saved[k] for k in ("flat", "x", "y", "r")], ["deneb", 10, 20, 30])

    def test_a_sky_answer_names_its_stack(self):
        crop = dict(id="a", stack="ngc6960-est", x=1, y=2, r=3, image="AAAA")
        saved = validate.check(dict(reply="yes"), crop)
        saved.pop("saved")
        self.assertEqual(saved, dict(stack="ngc6960-est", x=1, y=2, r=3, reply="yes"))

    def test_a_review_shows_only_the_doubts_until_they_are_answered(self):
        old = dict(flat="deneb", x=10, y=20, r=30, reply="yes", saved="2026-01-01T00:00:00")
        self.store.path.parent.mkdir(parents=True)
        self.store.path.write_text(json.dumps({"a": old, "b": old}))
        self.store.doubts.write_text(json.dumps(dict(since="2026-01-02T00:00:00", crops=["b"])))
        crops = [dict(id=i, flat="deneb", x=10, y=20, r=30, field=240, image="AAAA", reach=1600, around="AAAA") for i in ("a", "b")]
        self.server.RequestHandlerClass = validate.handler(self.store, self.port, crops)
        shown = json.loads(self.ask("/crops")[1])
        self.assertEqual(([c["id"] for c in shown["crops"]], shown["answers"]), (["b"], {"a": "yes"}))
        self.ask("/crops/b", dict(reply="no"))
        self.assertEqual(json.loads(self.ask("/crops")[1])["answers"], {"a": "yes", "b": "no"})
        self.assertEqual(self.store.review(), [])

    def test_a_page_left_open_does_not_block_a_new_one(self):
        server, port = validate.serve(self.store, [], self.port)
        self.addCleanup(server.server_close)
        self.assertGreater(port, self.port)

    def test_the_page_never_learns_where_a_crop_comes_from(self):
        self.assertEqual(set(json.loads(self.ask("/crops")[1])["crops"][0]), {"id", "r", "field", "image", "reach", "around"})

    def test_bad_answers_change_nothing(self):
        self.ask("/crops/a", dict(reply="yes"))
        before = self.store.path.read_bytes()
        for bad in (dict(reply="autre"), {}, [], None):
            self.assertEqual(self.ask("/crops/a", bad or [])[0], 400)
        self.assertEqual(self.ask("/crops/inconnu", dict(reply="yes"))[0], 404)
        self.assertEqual(self.store.path.read_bytes(), before)

    def test_other_pages_and_files_stay_out(self):
        self.assertEqual(self.ask("/crops", Origin="https://exemple.org")[0], 403)
        self.assertEqual(self.ask("/crops", Host="exemple.org")[0], 403)
        self.assertEqual(self.ask("/crops/a", dict(reply="yes"), **{"Content-Type": "text/plain"})[0], 403)
        for path in ("/validate.py", "/../validate.py", "/validation/crops.json"):
            self.assertEqual(self.ask(path)[0], 404)


class Simulator(unittest.TestCase):
    def test_shadows_darken_and_halos_brighten(self):
        try:
            import torch

            import simulate
        except ImportError:
            self.skipTest("PyTorch absent")
        torch.manual_seed(4)
        truth, dark, bright, weight, places = simulate.dust(200, "cpu")
        self.assertTrue(torch.isfinite(truth).all())
        self.assertTrue(((weight >= 1) & (weight <= 20)).all())
        # Loin de toute poussière, rien ne change.
        far = torch.nn.functional.max_pool2d(torch.maximum(dark, bright), 41, 1, 20) < 0.01
        self.assertLess(truth[far].abs().max(), 2e-3)
        self.assertLess(truth[(dark > 0.9) & (bright < 0.01)].mean(), -0.001)
        self.assertGreater(truth[(bright > 0.9) & (dark < 0.01)].mean(), 0.001)

    def test_the_label_says_what_remains_not_where_it_comes_from(self):
        try:
            import torch

            from simulate import visible
        except ImportError:
            self.skipTest("PyTorch absent")
        area = torch.ones(1, 1, 4, 4)
        ring = torch.ones_like(area)
        ring[..., 1:3, 1:3] = 0  # Le trou d'un anneau.

        def labels(shadow, halo, faint=0.003):
            light, over = -shadow * ring, halo * ring
            net, back = light + over, torch.maximum(-light, over)
            return [visible(net, back, area, torch.tensor(0.02), faint, sign) for sign in (-1, 1)]

        for shadow, halo, dark, bright in (
            (0.02, 0, 1, 0),  # Pas de flat.
            (0.02, 0.02, 0, 0),  # Le flat fait son travail.
            (0.02, 0.04, 0, 1),  # Flat deux fois trop fort : un vrai halo, trou compris.
            (0, 0.02, 0, 1),
            (0.02, 0.008, 1, 0),  # Flat trop faible : il reste une ombre.
        ):
            seen = labels(shadow, halo)
            self.assertAlmostEqual(float(seen[0].min()), dark, delta=0.02)
            self.assertAlmostEqual(float(seen[1].min()), bright, delta=0.02)

    def test_a_scene_shows_the_cut_dust_against_the_real_border(self):
        try:
            import torch

            import simulate
        except ImportError:
            self.skipTest("PyTorch absent")
        rng = np.random.default_rng(0)
        with tempfile.TemporaryDirectory() as folder:
            answer = np.zeros((4, 300, 400), "f2")
            answer[1, 140:160, :12] = 1  # Ombre coupée par le bord gauche.
            places = np.array([[2, 150, 10, 1], [200, 150, 10, 1]], "f4")
            path = Path(folder) / "ciel.npz"
            np.savez(path, views=rng.normal(0, 0.01, (2, 300, 400)).astype("f2"), answer=answer, places=places)
            scenes = simulate.Scenes([path], "cpu")
            for _ in range(20):
                i, j = scenes.corner((300, 400), places[0])
                self.assertEqual(j, 0)
                self.assertTrue(i < 150 < i + simulate.SIZE)
            torch.manual_seed(1)
            np.random.seed(1)
            z, truth, area, known = simulate.batch(8, "cpu", scenes, scenes)
        self.assertEqual([t.shape[1] for t in (z, truth, area, known)], [2, 1, 2, 1])
        self.assertGreater(float(area[:, 0].amax((1, 2)).sum()), 0)


class Trial(unittest.TestCase):
    def test_no_sky_of_the_trial_is_ever_learned(self):
        from skies import FIELDS, TRIAL

        self.assertLessEqual(set(TRIAL), set(FIELDS))
        try:
            import bank
        except ImportError:
            self.skipTest("PyTorch absent")
        asked = []

        class Pool:
            def __init__(self, *_):
                pass

            def __enter__(self):
                return self

            def __exit__(self, *_):
                pass

            def map(self, work, jobs, **_):
                asked.extend(j[0] for j in jobs if work is bank.sky)
                return []

        with tempfile.TemporaryDirectory() as folder:
            for name in FIELDS:
                (Path(folder) / f"{name}.npz").touch()
            with (
                unittest.mock.patch.multiple(bank, TARGET=Path(folder), BANK=Path(folder) / "b", ProcessPoolExecutor=Pool, flats=lambda n: []),
                unittest.mock.patch("sys.argv", ["bank.py"]),
                unittest.mock.patch("builtins.print"),
            ):
                bank.main()
        self.assertEqual(set(asked), set(FIELDS) - set(TRIAL))

    def test_a_real_dust_keeps_its_depth_and_leaves_the_sky_alone(self):
        try:
            import trial
        except ImportError:
            self.skipTest("PyTorch absent")
        z = np.random.default_rng(3).normal(0, 0.0003, (200, 220))
        k, _ = stamp(12, 0.35)
        n = k.shape[0] // 2
        z[100 - n : 101 + n, 110 - n : 111 + n] -= 0.01 * k
        cut = trial.shape(z, dict(x=110.5 * 6, y=100.5 * 6, r=72))
        d = np.hypot(*(np.mgrid[:128, :128] - 64))
        self.assertAlmostEqual(cut[(d > 6) & (d < 10)].mean(), -1, delta=0.08)
        self.assertEqual(np.abs(cut[d > 21]).max(), 0)
        # Coupée par le bord, elle garde sa moitié visible.
        truth = np.zeros((90, 80))
        trial.lay(truth, cut, 0, 40)
        np.testing.assert_array_equal(truth[40, :20], cut[64, 64:84])


class Mend(unittest.TestCase):
    def test_the_correction_reaches_past_the_zone_then_fades(self):
        try:
            import sky
        except ImportError:
            self.skipTest("PyTorch absent")
        zone = np.zeros((40, 40), bool)
        zone[10:20, 10:20] = True
        fix = sky.mend(np.full((40, 40), -1.0, "f4"), [zone])
        self.assertEqual((fix[15, 15], fix[15, 22], fix[15, 26]), (-1, -1, 0))
        self.assertTrue(-1 < fix[15, 24] < 0)
        self.assertEqual(np.abs(sky.mend(fix, [])).max(), 0)


class Views(unittest.TestCase):
    def test_mixing_erases_the_nebula_and_keeps_the_shadow(self):
        try:
            from bank import views
            from network import Network, restore
        except ImportError:
            self.skipTest("PyTorch absent")
        import torch

        rng = np.random.default_rng(2)
        y, x = np.mgrid[:120, :160]
        nebula = 0.01 * np.sin(x / 9) * np.cos(y / 11)
        shadow = -0.01 * (np.hypot(x - 80, y - 60) < 9)
        z = np.stack([k * nebula for k in (3, 1, 0.6)]) + shadow + rng.normal(0, 0.0003, (3, 120, 160))
        grey, mixed = views(z)
        self.assertLess((mixed - shadow).std(), 0.15 * (grey - shadow).std())
        # Posée avant le mélange, l'ombre garde sa force : on peut donc la poser après.
        kept = ((mixed - views(z - shadow)[1]) * shadow).sum() / (shadow**2).sum()
        self.assertAlmostEqual(kept, 1, delta=0.03)
        # Le grain n'est pas multiplié.
        self.assertLess(maps.grain(mixed), 1.3 * maps.grain(grey))
        # Une vue de plus ne change rien tant que les deux sont identiques.
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "one.pt"
            one = Network().eval()
            torch.save(one.state_dict(), path)
            flat = torch.randn(1, 1, 48, 48) * 0.01
            gap = (one(flat) - restore(path, inputs=2).eval()(flat)).abs().max()
        self.assertLess(float(gap.detach()), 1e-3)


class Progress(unittest.TestCase):
    def test_progress_is_measured_then_estimated(self):
        from suivi import state

        self.assertIsNone(state("27 ciels : m20", 5))
        log = "  900 écart 1.9000  200 s\n 1800 écart 1.8000  400 s\n"
        self.assertAlmostEqual(state(log, 0)["share"], 0.2)
        self.assertAlmostEqual(state(log, 100)["share"], 0.25)
        # Sans nouvelle mesure, l'estimation ne dépasse pas la prochaine et le retard se voit.
        stuck = state(log, 9999)
        self.assertAlmostEqual(stuck["share"], 0.3)
        self.assertTrue(stuck["late"])
        self.assertTrue(state(log + "241599 paramètres\n", 0)["done"])


class Skies(unittest.TestCase):
    def test_uncorrected_dust_of_the_new_series_is_left_out(self):
        try:
            import paste
        except ImportError:
            self.skipTest("PyTorch absent")
        with tempfile.TemporaryDirectory() as folder, unittest.mock.patch.object(paste, "TARGET", Path(folder)):
            sky = np.random.default_rng(1).normal(100, 1, (3, 80, 776)).astype("f4")
            for name in ("virgo", "m78"):
                np.savez(Path(folder) / f"{name}.npz", sky=sky, info='{"R": 1, "G": 1, "B": 1}')
            width = {name: planes[0].shape[2] for name, planes in paste.skies().items()}
        self.assertEqual(width, {"virgo": paste.SCAR, "m78": 776})


if __name__ == "__main__":
    unittest.main()
