import assert from "node:assert/strict";
import test from "node:test";
import { gainActions, gainOptions, gainSheet } from "../src/ui/stack-gain.ts";
import { accepted, proposeLinks, suggest, summarize } from "../src/ui/stack-summary.ts";
import {
  approveGain,
  clearDark,
  withoutAsides,
  batches,
  candidates,
  choice,
  emptyProject,
  groupKey,
  plans,
  quality,
  recipe,
  refusal,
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
test("ASI533MC Pro · seul le gain distingue les darks 302 et 304 pour une brute à 304", () => {
  const p = emptyProject();
  const light = frame(1, { camera: "ZWO ASI533MC Pro", gain: 304, offset: 50, temp: -10 });
  const dark = { ...light, kind: "dark", master: true };
  const match = { ...dark, hash: "304", path: "304.fits" };
  const other = { ...dark, gain: 302, hash: "302", path: "302.fits" };
  p.frames = [light, other, match];
  const lots = candidates(p, light, "dark");
  assert.deepEqual(lots.map(lot => [lot.frames[0].gain, lot.errors]), [[304, []], [302, ["gain"]]]);
  const check = (d) => refusal(light, { dark: [d], flat: [], darkFlat: [], bias: [] });
  assert.equal(check(match), undefined);
  assert.equal(check(other)?.on, "dark");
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

function gainProject(extra = {}) {
  const p = emptyProject();
  const lights = [1, 2].map((i) => frame(i, { gain: 304, temp: -10 }));
  const dark = frame(3, { kind: "dark", master: true, gain: 302, temp: -10, path: "/nuit/<test>.fits", ...extra });
  p.frames = [...lights, dark];
  p.folder = "/travail";
  p.target = targetKey(lights[0]);
  suggest(p);
  return { p, lights, dark, c: choice(p, lights[0]) };
}

test("un écart de gain est proposé sans être appliqué, un master compatible reste prioritaire", () => {
  const { p, lights, dark, c } = gainProject();
  const [offer] = gainOptions(p, lights);
  assert.equal(offer.blocked, false);
  assert.match(gainActions(p, lights, 0, false), /304.+302/);
  const sheet = (stage) => gainSheet(p, offer, "gain-0-0", stage, new Map());
  assert.match(sheet("offer"), /pixels chauds/);
  assert.doesNotMatch(sheet("offer"), /gain:accept|<test>/);
  assert.match(sheet("confirm"), /gain:accept/);
  assert.doesNotMatch(sheet("skip"), /gain:accept/);
  assert.deepEqual(accepted(p)[0].groups[0].calibration.dark, []);
  p.frames.push({ ...dark, gain: 304, hash: "ok", path: "ok.fits" });
  suggest(p);
  assert.deepEqual(c.links.dark, ["ok"]);
  assert.deepEqual(gainOptions(p, lights), []);
});

test("l’accord porte sur les lots exacts et reste visible après sauvegarde et mise à l’écart au recalage", () => {
  const { p, lights, dark, c } = gainProject({ master: false });
  p.frames.push({ ...dark, hash: "4", path: "/nuit/4.fits" });
  const [option] = gainOptions(p, lights);
  assert.equal(option.darks.length, 2);
  approveGain(p, lights, option.darks);
  const copy = JSON.parse(JSON.stringify(p));
  copy.frames.reverse();
  suggest(copy);
  const [plan] = accepted(copy);
  assert.deepEqual(plan.groups[0].calibration.darkGainOverride, c.darkGainOverride);
  assert.match(summarize(copy).lines.find((l) => l.id === "dark").warnings.join(), /304.+302/);
  const reduced = withoutAsides(plan, { asides: [{ hash: "2" }] });
  assert.deepEqual(reduced.groups[0].calibration.darkGainOverride.lights, ["1"]);
  assert.deepEqual(plan.groups[0].calibration.darkGainOverride.lights, ["1", "2"]);
  p.frames[1].hash = "nouvelle";
  assert.throws(() => accepted(p), /Vérifie à nouveau/);
  suggest(p);
  assert.deepEqual(c.links.dark, []);
  assert.equal(c.darkGainOverride, undefined);
  proposeLinks(copy);
  assert.deepEqual(accepted(copy)[0].groups[0].calibration.dark, []);
});

test("aucun accord de gain ne lève une autre incompatibilité", () => {
  for (const extra of [{ offset: 2 }, { camera: "Autre" }, { exposure: 60 }, { gain: null }, { kind: "bias" }]) {
    const { p, lights, dark } = gainProject(extra);
    const options = gainOptions(p, lights);
    assert.ok(options.every((o) => o.blocked));
    if (extra.offset) {
      const sheet = gainSheet(p, options[0], "gain-0-0", "confirm", new Map());
      assert.match(sheet, /offset diffère/);
      assert.doesNotMatch(sheet, /gain:confirm|gain:accept/);
    }
    assert.throws(() => approveGain(p, lights, [dark]));
  }
});

test("gain supérieur, retrait de l’accord et absence de double soustraction du bias", () => {
  const { p, lights, dark, c } = gainProject({ gain: 320 });
  p.frames.push(frame(4, { kind: "bias", master: true, gain: 304 }));
  suggest(p);
  assert.deepEqual(c.links.bias, ["4"]);
  const [offer] = gainOptions(p, lights);
  assert.match(gainSheet(p, offer, "gain-0-0", "confirm", new Map()), /points sombres.+bias/);
  approveGain(p, lights, [dark]);
  assert.deepEqual(c.links.bias, []);
  assert.equal(gainOptions(p, lights)[0].active, true);
  clearDark(c);
  assert.equal(c.darkGainOverride, undefined);
  assert.deepEqual(c.links.dark, []);
});

test("le même master sur deux nuits requiert deux décisions et conserve l’alerte de température", () => {
  const { p, lights, dark } = gainProject({ temp: 0 });
  const next = [7, 8].map((i) => frame(i, { gain: 304, temp: -10 }));
  p.frames.push(...next);
  recipe(p).nights = "together";
  suggest(p);
  approveGain(p, lights, [dark]);
  const [first, second] = accepted(p)[0].groups;
  assert.equal(first.calibration.darkGainOverride.darkGain, 302);
  assert.deepEqual(second.calibration.dark, []);
  assert.equal(second.calibration.darkGainOverride, undefined);
  assert.equal(gainOptions(p, next)[0].active, false);
  const warnings = summarize(p).lines.find((l) => l.id === "dark").warnings;
  assert.ok(warnings.some((w) => w.includes("10") && w.includes("°")));
});
