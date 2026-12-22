import assert from "node:assert/strict";
import test from "node:test";
import {
  batches,
  candidates,
  choice,
  emptyProject,
  groupKey,
  plans,
  quality,
  recipe,
  retained,
  targetKey,
  targets,
  weights,
} from "../src/ui/stack-model.ts";

const frame = (i, extra = {}) => ({
  path: "/nuit/" + i + ".fits",
  hash: String(i),
  kind: "light",
  object: "IC 5070",
  filter: "L",
  night: i <= 2 ? "2026-09-10" : "2026-09-11",
  date: "2026-09-11",
  camera: "ASI294",
  exposure: 120,
  bin: [1, 1],
  gain: 121,
  offset: 0,
  bayer: "RGGB",
  channels: 1,
  bits: 16,
  width: 4144,
  height: 2822,
  metrics: { stars: 200, width: 3, round: 0.9, background: 130, gradient: 4, noise: 2 },
  ...extra,
});
function project() {
  const p = emptyProject();
  p.frames = [1, 2, 3, 4].map((i) => frame(i));
  p.frames.push(frame(5, { filter: "L Pro" }));
  p.folder = "/travail";
  p.target = targetKey(p.frames[0]);
  return p;
}

test("deux nuits de même libellé nécessitent une décision et des associations par groupe", () => {
  const p = project();
  assert.equal(targets(p).length, 2);
  assert.throws(() => plans(p, true), /filtre/);
  recipe(p).nights = "together";
  assert.throws(() => plans(p, true), /associations/);
  for (const g of batches(retained(p), groupKey)) choice(p, g[0]).confirmed = true;
  const [whole] = plans(p, true);
  assert.equal(whole.groups.length, 2);
  assert.equal(whole.confirmedFilter, true);
  assert.ok(whole.groups.flatMap((g) => g.lights).every((f) => f.filter === "L"));
  recipe(p).nights = "separate";
  assert.equal(plans(p, true).length, 2);
  p.excluded = ["2"];
  assert.throws(() => plans(p, true), /deux poses/);
});
test("la durée filtre les darks avant comptage, la caméra et le gain restent contrôlés", () => {
  const p = project();
  for (const [i, extra] of [{ exposure: 300 }, { camera: "ASI533" }, { gain: 200 }, {}].entries())
    p.frames.push(frame(i + 10, { kind: "dark", ...extra }));
  const lots = candidates(p, p.frames[0], "dark");
  assert.equal(lots.length, 3);
  assert.equal(lots[0].frames[0].hash, "13");
  assert.equal(lots.filter((x) => x.errors.length).length, 2);
  const c = choice(p, p.frames[0]);
  c.links.dark = ["13"];
  c.confirmed = true;
  assert.equal(choice(p, p.frames[2]).confirmed, false);
  assert.deepEqual(choice(p, p.frames[2]).links, {});
});
test("une mesure absente ne vaut pas zéro et une traînée ne change pas le tri", () => {
  const g = [frame(1), frame(2), frame(3)];
  g[1].metrics.stars = 28;
  g[0].metrics.trail = [1, 2, 100, 150];
  const q = quality(g);
  assert.equal(q[1].score, 14);
  assert.equal(q[0].score, 100);
  assert.match(q[0].alerts.join(), /Traînée/);
  assert.equal(quality([g[0]])[0].score, null);
  assert.equal(quality([g[0], frame(7, { metrics: null })])[1].score, null);
});
test("les poids ont une moyenne de un, indépendante des notes de tri", () => {
  const frames = [frame(1), frame(2)].map((f) => ({ ...f, registration: { gain: 1 } }));
  frames[1].metrics.noise = 1;
  frames[1].metrics.width = 6;
  const s = { method: "weighted", priority: "balanced" };
  assert.deepEqual(
    weights({ frames }, s).map((n) => +n.toFixed(5)),
    [0.66667, 1.33333],
  );
  assert.deepEqual(
    weights({ frames }, { ...s, priority: "sharp" }).map((n) => +n.toFixed(5)),
    [1.6, 0.4],
  );
  assert.deepEqual(weights({ frames }, { ...s, priority: "faint" }), [0.4, 1.6]);
  assert.deepEqual(weights({ frames }, { ...s, method: "median" }), [1, 1]);
});

test("les flats de part et d’autre de minuit restent ensemble jusqu’à une longue pause", async () => {
  const { lots } = await import("../src/ui/stack-model.ts");
  const flats = ["2026-09-10T23:59:58", "2026-09-11T00:00:02", "2026-09-11T00:32:00"].map((date, i) =>
    frame(i, { date, night: date.slice(0, 10), kind: "flat", exposure: 1 }),
  );
  assert.deepEqual(
    lots(flats).map((g) => g.length),
    [2, 1],
  );
  flats[1].gain = 200;
  assert.equal(lots(flats).length, 3);
});

test("le bilan garde la nuit choisie, même après sauvegarde et nouvelle intégration", async () => {
  const { activeReport, laterIntegration, reportNights, originIndex, stackInput } = await import("../src/ui/stack-model.ts");
  const p = project();
  const report = (path, hash, lights) => ({
    path, hash,
    plan: { groups: [{ lights }] },
    preparation: { frames: lights, seconds: lights.length * 120, bounds: { width: 4200, height: 2900, channels: 3 } },
  });
  const a = report("a", "123", p.frames.slice(0, 2));
  const b = report("b", "456", p.frames.slice(2, 4));
  p.reports = [a, b];
  assert.equal(activeReport(p), 1);
  p.activeReport = 0;
  assert.equal(activeReport(JSON.parse(JSON.stringify(p))), 0);
  assert.equal(laterIntegration(p.reports, 0), -1);
  assert.deepEqual(reportNights(a), ["2026-09-10"]);
  assert.deepEqual(stackInput(a), { hash: "123", poses: 2, seconds: 240, width: 4200, height: 2900, channels: 3 });
  p.reports.push({ ...a, path: "copie" });
  assert.equal(originIndex(p.reports, { hash: "123", path: "copie" }), 2);
  assert.equal(originIndex(p.reports, { hash: "456", path: "déplacé" }), 1);
  assert.equal(laterIntegration(p.reports, 0), -1);
  p.reports.push(report("les-deux", "789", p.frames.slice(0, 4)));
  assert.equal(laterIntegration(p.reports, 0), 3);
  assert.equal(laterIntegration(p.reports, 1), 3);
});

test("deux intégrations homonymes proposent des fichiers de traitement distincts", async () => {
  const { outputName } = await import("../src/ui/stack-model.ts");
  const base = "IC_5070-3-poses";
  assert.equal(outputName(base, null), base);
  assert.notEqual(outputName(base, { hash: "a".repeat(64) }), outputName(base, { hash: "b".repeat(64) }));
});

test("un écart de température est signalé sans interdire le dark, et classe les lots", async () => {
  const p = project();
  const light = p.frames.find((f) => f.kind === "light");
  light.temp = -10;
  const dark = (i, temp, date) => ({ ...light, path: "/d/" + i, hash: "d" + i, kind: "dark", temp, date, night: date.slice(0, 10), filter: "" });
  p.frames = [light, dark(1, 20, "2026-10-02T00:00:00"), dark(2, -9, "2026-01-02T00:00:00")];
  const lots = candidates(p, light, "dark");
  assert.deepEqual(lots.map((l) => [l.frames[0].hash, l.errors.length, l.warnings.length]), [["d2", 0, 0], ["d1", 0, 1]]);
});
test("un flat sans niveau noir est signalé avant validation", async () => {
  const { cautions } = await import("../src/ui/stack-model.ts");
  const none = { dark: [], flat: [], darkFlat: [], bias: [] };
  const flat = [frame(1, { kind: "flat" })];
  assert.equal(cautions(none, [frame(2)]).length, 0);
  assert.equal(cautions({ ...none, flat }, [frame(2)]).length, 2);
  assert.equal(cautions({ ...none, flat, dark: [frame(3)] }, [frame(2)]).length, 1);
  assert.equal(cautions({ ...none, flat, bias: [frame(3)] }, [frame(2)]).length, 0);
  assert.equal(cautions({ ...none, flat: [{ ...flat[0], master: true }], dark: [frame(3)] }, [frame(2)]).length, 0);
});
test("les poses mises de côté sortent du plan sans décaler les mesures", async () => {
  const { withoutAsides } = await import("../src/ui/stack-model.ts");
  const plan = { groups: [{ lights: [frame(1)] }, { lights: [frame(2), frame(3)] }] };
  const cut = withoutAsides(plan, { asides: [{ hash: "1" }, { hash: "2" }] });
  assert.deepEqual(cut.groups.map((g) => g.lights.map((f) => f.hash)), [["3"]]);
  assert.equal(withoutAsides(plan, {}).groups.length, 2);
});
test("le rejet s’annonce dès cinq poses", async () => {
  const { rejection, defaults } = await import("../src/ui/stack-model.ts");
  assert.match(rejection("auto", 4), /au moins 5 poses/);
  assert.match(rejection("winsor", 4), /au moins 5 poses/);
  assert.match(rejection("auto", 5), /bruit de chaque pose/);
  assert.equal(rejection("none", 200), "Sans rejet");
  assert.equal(defaults().cosmetic, true);
});
