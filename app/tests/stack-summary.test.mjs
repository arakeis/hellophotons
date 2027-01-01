import assert from "node:assert/strict";
import test from "node:test";
import { filterChoice } from "../src/ui/filter-model.ts";
import { batches, candidates, cautions, choice, darkFlatLimit, DARK_FLAT_SECONDS, emptyProject, forgetMissing, groupKey, ignoredHeat, limits, lots, mainTarget, merge, plans, recipe, refusal, retained, selected, targetKey } from "../src/ui/stack-model.ts";
import { accepted, answer, carry, focusChange, ownTriage, setTriage, sharpOnly, space, suggest, summarize } from "../src/ui/stack-summary.ts";

const good = { stars: 200, width: 3, round: 0.9, background: 130, gradient: 4, noise: 2, saturation: 0, invalid: 0, trail: null };
let id = 0;
const frame = (extra = {}) => ({
  path: `/prises/${extra.kind ?? "light"}/${++id}.fits`,
  hash: "h" + id,
  kind: "light",
  object: "IC 5070",
  filter: "L",
  night: "2026-09-10",
  date: "2026-09-10T22:00:00",
  camera: "ASI294",
  exposure: 120,
  temp: -10,
  gain: 121,
  offset: 30,
  focal: 800,
  bin: [1, 1],
  bayer: "RGGB",
  channels: 1,
  bits: 16,
  bytes: 1,
  width: 4144,
  height: 2822,
  master: false,
  library: false,
  creator: "",
  metrics: good,
  ...extra,
});
const many = (n, extra) => Array.from({ length: n }, () => frame(extra));
const dark = (n, extra = {}) => many(n, { kind: "dark", object: "", filter: "", ...extra });
const flat = (n, extra = {}) => many(n, { kind: "flat", object: "", exposure: 2, temp: -10, ...extra });
const darkFlat = (n, extra = {}) => many(n, { kind: "darkFlat", object: "", filter: "", exposure: 2, ...extra });
const bias = (n, extra = {}) => many(n, { kind: "bias", object: "", filter: "", exposure: 0.001, ...extra });
function project(...sets) {
  const p = emptyProject();
  p.frames = sets.flat();
  p.folder = "/travail";
  p.target = targetKey(p.frames.find((f) => f.kind === "light"));
  suggest(p);
  return p;
}
const line = (p, name) => summarize(p).lines.find((l) => l.id === name);
const links = (p) => choice(p, retained(p)[0]).links;

test("sans Bayer, le résultat monochrome est annoncé avant le calcul sans inventer de motif", () => {
  const mono = project(many(8, { camera: "ASI2600MC Pro", bayer: "" }));
  assert.match(line(mono, "mono").text, /Bayer/);
  assert.equal(summarize(mono).blocker, "");
  assert.equal(line(project(many(8, { channels: 3, bayer: "" })), "mono"), undefined);
  assert.equal(line(project(many(8)), "mono"), undefined);
});

test("les propositions de flats d’une autre nuit ne relisent pas l’inventaire par fichier", () => {
  const otherNight = { night: "2026-09-12", date: "2026-09-12T22:00:00" };
  const measure = (count) => {
    const p = project(many(count), dark(20), flat(15, otherNight), darkFlat(15, otherNight));
    const frames = p.frames;
    // Compter les accès à la collection, sans seuil de temps dépendant du poste.
    let reads = 0;
    Object.defineProperty(p, "frames", { get() { reads++; return frames; } });
    const result = summarize(p);
    assert.ok(result.lines.some((l) => l.id === "flat"));
    assert.ok(result.questions.length);
    return reads;
  };
  assert.equal(measure(32), measure(1000));
});

test("une nuit complète part sans question, calibrations reliées", () => {
  const p = project(many(8), dark(20), flat(15), darkFlat(15));
  const s = summarize(p);
  assert.deepEqual([s.questions.length, s.blocker], [0, ""]);
  assert.deepEqual([links(p).dark.length, links(p).flat.length, links(p).darkFlat.length, links(p).bias.length], [20, 15, 15, 0]);
  assert.deepEqual(s.lines.map((l) => l.state), ["ok", "ok", "ok", "ok"]);
  // Lire le récapitulatif ne vaut pas accord.
  assert.throws(() => plans(p, true), /associations/);
  const [plan] = accepted(p);
  assert.equal(plan.groups[0].calibration.confirmSetup, true);
  assert.ok(space(p) > 1e9);
});
test("un lot douteux n’est pas relié et la raison est donnée", () => {
  for (const [extra, reason] of [
    [{ offset: null }, /offset non renseigné/],
    [{ temp: 15 }, /25 °C d’écart/],
    [{ temp: null }, /température non renseignée/],
    [{ gain: 200 }, /gain/],
    [{ exposure: 60 }, /darks de 120 s.*60 s/],
  ]) {
    const p = project(many(8), dark(20, extra));
    assert.deepEqual(links(p).dark, []);
    assert.match(line(p, "dark").text, reason);
    assert.equal(summarize(p).blocker, "");
  }
  const few = project(many(8), dark(2));
  assert.match(line(few, "dark").text, /2 images seulement/);
  assert.match(line(project(many(8)), "dark").text, /Aucun dark/);
  // Inconnu des deux côtés : l’appareil n’écrit pas cette information.
  const silent = project(many(8, { offset: null, temp: null }), dark(20, { offset: null, temp: null }));
  assert.equal(links(silent).dark.length, 20);
});
test("le lot le plus proche en température puis en date est retenu", () => {
  const near = dark(10, { temp: -9.5, night: "2026-08-01", date: "2026-08-01T22:00:00", path: "/a/d.fits" });
  const p = project(many(8), dark(10, { night: "2026-03-15", date: "2026-03-15T22:00:00" }), near.map((f, i) => ({ ...f, path: `/a/${i}.fits` })), dark(10, { temp: -8, night: "2026-09-10", path: "/b/x.fits" }));
  assert.deepEqual(links(p).dark, near.map((f) => f.hash));
});
test("un flat demande un niveau noir pour lui et pour les brutes", () => {
  assert.deepEqual(links(project(many(8), flat(15), darkFlat(15))).flat, []);
  const p = project(many(8), dark(20), flat(15));
  assert.deepEqual(links(p).flat, []);
  assert.match(line(p, "flat").text, /dark-flats ou des bias/);
  const b = project(many(8), dark(20), flat(15), bias(30));
  assert.deepEqual([links(b).flat.length, links(b).bias.length], [15, 30]);
  accepted(b);
  const only = project(many(8), flat(15), bias(30));
  assert.deepEqual([links(only).dark.length, links(only).flat.length, links(only).bias.length], [0, 15, 30]);
  assert.match(line(only, "dark").title, /avec un bias/);
});
test("des flats d’une autre session posent une seule question", () => {
  const p = project(many(8), dark(20), flat(15, { night: "2026-08-01", date: "2026-08-01T22:00:00" }), darkFlat(15));
  let s = summarize(p);
  assert.deepEqual(s.questions.map((q) => q.id), ["flats"]);
  assert.match(s.blocker, /question/);
  assert.match(s.questions[0].text, /Ils datent du 1er août 2026\./);
  assert.deepEqual(links(p).flat, []);
  answer(p, "flats", "yes");
  s = summarize(p);
  assert.deepEqual([s.blocker, links(p).flat.length, links(p).darkFlat.length], ["", 15, 15]);
  assert.match(s.questions[0].text, /1er août 2026/);
  answer(p, "flats", "no");
  assert.deepEqual([summarize(p).blocker, links(p).flat.length], ["", 0]);
  assert.equal(summarize(p).questions[0].value, "no");
});
test("les poses faibles sont proposées à l’écart puis reprises à la demande", () => {
  const p = project(many(12), many(3, { metrics: { ...good, stars: 40 } }));
  assert.equal(retained(p).length, 12);
  assert.match(line(p, "triage").title, /3 poses proposées/);
  setTriage(p, false);
  assert.equal(retained(p).length, 15);
  suggest(p);
  assert.equal(retained(p).length, 15);
  setTriage(p, true);
  assert.equal(retained(p).length, 12);
  // Un nouvel inventaire recalcule la proposition.
  p.frames.push(...many(1, { metrics: { ...good, stars: 40 } }));
  suggest(p);
  assert.equal(p.excluded.length, 4);
});
test("un choix fait à la main n’est jamais remplacé", () => {
  const p = project(many(8), dark(20));
  Object.assign(choice(p, retained(p)[0]), { auto: false, links: { dark: [] } });
  suggest(p);
  assert.deepEqual(links(p).dark, []);
  p.excluded = [retained(p)[0].hash];
  suggest(p);
  assert.equal(p.excluded.length, 1);
  // Projet enregistré avant le récapitulatif.
  const old = emptyProject();
  old.frames = [...many(12), ...many(2, { metrics: { ...good, stars: 20 } })];
  old.target = targetKey(old.frames[0]);
  old.excluded = [old.frames[0].hash];
  suggest(old);
  assert.deepEqual(old.excluded, [old.frames[0].hash]);
});
test("plusieurs nuits : filtre, nuit isolée et réglages incompatibles", () => {
  const second = { night: "2026-09-11", date: "2026-09-11T22:00:00" };
  const p = project(many(8), many(1, second));
  assert.deepEqual(summarize(p).questions.map((q) => q.id), ["nights"]);
  answer(p, "nights", "separate");
  assert.deepEqual(summarize(p).questions.map((q) => [q.id, q.value]), [["nights", "separate"], ["single", ""]]);
  answer(p, "single", "drop");
  assert.deepEqual([retained(p).length, summarize(p).blocker], [8, ""]);
  const gains = project(many(8), many(6, { gain: 200 }));
  const [q] = summarize(gains).questions;
  assert.deepEqual([q.id, q.options.length], ["variant", 2]);
  answer(gains, "variant", q.options[0][0]);
  assert.deepEqual([retained(gains).length, summarize(gains).blocker], [8, ""]);
  // Des nuits séparées peuvent avoir chacune leur gain.
  const apart = project(many(8), many(6, { ...second, gain: 200 }));
  answer(apart, "nights", "separate");
  assert.equal(summarize(apart).blocker, "");
  assert.equal(accepted(apart).length, 2);
});
test("dossier absent, petit groupe et type inconnu sont annoncés", () => {
  const p = project(many(3), many(2, { kind: "unknown" }));
  p.folder = "";
  const s = summarize(p);
  assert.match(s.blocker, /enregistrer/);
  assert.match(line(p, "safe").text, /au moins 5 poses/);
  assert.match(line(p, "unknown").title, /2 images/);
  assert.match(line(p, "triage").text, /trop peu/);
});
test("deux nuits de durées différentes reçoivent chacune leur dark", () => {
  const second = { night: "2026-09-11", exposure: 180 };
  const p = project(many(8), many(8, second), dark(20), dark(20, { exposure: 180 }));
  recipe(p).nights = "together";
  const sizes = batches(retained(p), groupKey).map((g) => choice(p, g[0]).links.dark.length);
  assert.deepEqual(sizes, [20, 20]);
  assert.match(line(p, "dark").title, /40 darks/);
  const half = project(many(8), many(8, second), dark(20));
  assert.match(line(half, "dark").title, /8 poses sur 16/);
});

const at = (night, hour, extra = {}) => ({ night, date: `${night}T${hour}:00:00`, ...extra });
test("les flats de l’aube suivent la nuit qui vient de finir", () => {
  const dawn = [flat(15, at("2026-09-11", "05")), flat(15, at("2026-09-12", "05"))];
  const p = project(many(8), many(8, at("2026-09-11", "22")), dark(20), darkFlat(15), ...dawn);
  recipe(p).nights = "together";
  const found = batches(retained(p), groupKey).map((g) => choice(p, g[0]).links.flat[0]);
  assert.deepEqual(found, dawn.map((d) => d[0].hash));
  assert.deepEqual(summarize(p).questions.map((q) => q.id), ["nights"]);
});
test("un réglage se choisit nuit par nuit quand elles sont séparées", () => {
  const p = project(many(8), many(3, { gain: 200 }), many(10, at("2026-09-11", "22", { gain: 300 })));
  assert.deepEqual(summarize(p).questions.map((q) => q.id), ["nights"]);
  answer(p, "nights", "separate");
  const q = summarize(p).questions.find((x) => x.id === "variant");
  assert.deepEqual([q.night, q.options.length], ["2026-09-10", 2]);
  assert.match(q.options[0][1], /Gain 121/);
  answer(p, "variant", q.options[0][0], q.night);
  const s = summarize(p);
  assert.deepEqual([s.lights.length, s.images, s.blocker], [18, 2, ""]);
});
test("un réglage non renseigné reste compatible avec celui qui est choisi", () => {
  const p = project(many(8), many(2, { gain: null }), many(3, { gain: 200 }));
  const [q] = summarize(p).questions;
  assert.equal(q.options.length, 2);
  answer(p, "variant", q.options[0][0]);
  assert.deepEqual([retained(p).length, summarize(p).questions.length], [10, 0]);
});
test("les associations que le moteur refuse bloquent avant le calcul", () => {
  const p = project(many(8), dark(20), flat(15), bias(30));
  const c = choice(p, retained(p)[0]);
  c.auto = false;
  c.links.flat = [];
  let s = summarize(p);
  assert.match(s.blocker, /Associations/);
  assert.match(line(p, "dark").warnings.join(), /inclut déjà le bias/);
  assert.deepEqual([line(p, "dark").state, line(p, "flat").warnings], ["ask", undefined]);
  const q = project(many(8), dark(20), flat(15), darkFlat(15));
  choice(q, retained(q)[0]).auto = false;
  q.frames.filter((f) => f.kind === "flat").slice(0, 3).forEach((f) => (f.filter = "Ha"));
  assert.match(line(q, "flat").warnings.join(), /Flats.*filtre/);
  const l = frame();
  const base = { dark: [], flat: [], darkFlat: [], bias: [] };
  assert.equal(refusal(l, base), undefined);
  assert.match(refusal(l, { ...base, darkFlat: darkFlat(2) }).text, /sans flat/);
  assert.match(refusal(l, { ...base, flat: flat(1, { master: true }), darkFlat: darkFlat(2) }).text, /déjà corrigé/);
  assert.match(refusal(l, { ...base, dark: dark(2, { exposure: 60 }) }).text, /durée/);
});
test("un master entier d’une autre profondeur n’est pas relié", () => {
  const p = project(many(8), dark(1, { master: true, bits: 32 }));
  assert.deepEqual(links(p).dark, []);
  assert.match(line(p, "dark").text, /profondeur/);
  assert.equal(links(project(many(8), dark(1, { master: true, bits: -32 }))).dark.length, 1);
});
test("les poses sans étoiles sont proposées à l’écart", () => {
  const cloudy = { metrics: { ...good, stars: 1 } };
  const p = project(many(12), many(5, cloudy));
  assert.equal(retained(p).length, 12);
  assert.match(line(p, "triage").text, /presque aucune étoile/);
  assert.equal(retained(project(many(3), many(1, cloudy))).length, 3);
  const all = project(many(6, cloudy));
  assert.deepEqual([retained(all).length, line(all, "triage").state], [6, "none"]);
  assert.match(line(all, "triage").title, /Presque aucune étoile/);
});
test("une correction de filtre garde les exclusions comme propositions", () => {
  const p = project(many(12), many(3, { metrics: { ...good, stars: 40 } }));
  for (const f of p.frames) f.filter = "L Pro";
  p.target = targetKey(p.frames[0]);
  suggest(p);
  assert.match(line(p, "triage").title, /3 poses proposées/);
  assert.equal(p.excluded.length, 3);
});
test("durée absente et Drizzle impossible sont annoncés avec une action", () => {
  const p = project(many(8, { exposure: 0 }), dark(20));
  assert.match(summarize(p).blocker, /Durée/);
  assert.doesNotMatch(line(p, "dark").text, /0 s/);
  const two = project(many(2));
  recipe(two).settings.drizzle = true;
  assert.match(summarize(two).blocker, /Drizzle/);
  assert.equal(line(two, "drizzle").action[0], "noDrizzle");
});
test("un fichier réécrit garde ses choix, un fichier absent bloque", () => {
  const p = project(many(8), dark(20));
  p.excluded = [p.frames[0].hash];
  setTriage(p, false);
  p.excluded = [p.frames[0].hash];
  const next = p.frames.map((f) => ({ ...f }));
  next[0].hash = "nouveau";
  const lost = next.splice(1, 1)[0];
  merge(p, next, []);
  suggest(p);
  assert.deepEqual([p.frames.length, p.excluded], [28, ["nouveau"]]);
  assert.match(summarize(p).blocker, /absents/);
  assert.match(line(p, "missing").more[0], new RegExp(lost.path));
  forgetMissing(p, summarize(p).lost);
  suggest(p);
  assert.deepEqual([retained(p).length, summarize(p).blocker], [6, ""]);
  // Le disque est rebranché : la pose revient.
  merge(p, [...p.frames.map((f) => ({ ...f })), { ...lost }], []);
  assert.equal(retained(p).length, 7);
});
test("retirer un dossier de calibrations retire ses liens proposés, pas les choix", () => {
  const p = project(many(8), dark(20, { library: true }));
  assert.equal(links(p).dark.length, 20);
  const lights = () => p.frames.filter((f) => f.kind === "light").map((f) => ({ ...f }));
  const manual = structuredClone(p);
  merge(p, lights(), []);
  suggest(p);
  assert.deepEqual([p.frames.length, links(p).dark.length], [8, 0]);
  choice(manual, manual.frames.find((f) => f.kind === "light")).auto = false;
  merge(manual, lights(), []);
  assert.match(summarize(manual).blocker, /absents/);
});
test("une nouvelle nuit repose les questions, un groupe sans calibration choisi à la main reste tel quel", () => {
  const p = project(many(8), dark(20), flat(15, { ...at("2026-08-10", "22") }), darkFlat(15));
  answer(p, "flats", "yes");
  merge(p, [...p.frames, ...many(8, at("2026-12-20", "22"))].map((f) => ({ ...f })), []);
  suggest(p);
  assert.deepEqual(summarize(p).questions.map((q) => [q.id, q.value]), [["nights", ""], ["flats", ""]]);
  const old = project(many(8), dark(20));
  old.choices = { [groupKey(old.frames[0])]: { links: {}, confirmed: true } };
  merge(old, [...old.frames, ...many(1)].map((f) => ({ ...f })), []);
  suggest(old);
  assert.deepEqual(links(old), {});
});
test("le conseil dépend de la cause", () => {
  const p = project(many(8, { filter: "" }), dark(20), flat(15, { filter: "" }), darkFlat(15));
  assert.match(line(p, "flat").more.join(), /filtre des flats et des brutes/);
  const short = project(many(8), dark(20, { exposure: 60 }));
  assert.doesNotMatch(line(short, "dark").more.join(), /choisir un lot/);
  // Le niveau noir manque : c’est la vraie cause, pas la date.
  const old = project(many(8), dark(20), flat(15, at("2026-08-10", "22")));
  assert.match(line(old, "flat").text, /dark-flats ou des bias/);
});
test("la cible la plus longuement photographiée s’ouvre en premier", () => {
  const p = emptyProject();
  p.frames = [...many(3, { filter: "L Pro", night: "2026-08-01" }), ...many(20)];
  assert.equal(mainTarget(p), targetKey(p.frames[5]));
});
test("la durée seule ne désigne plus les images inconnues comme des darks", () => {
  const p = project(many(8), many(30, { kind: "unknown" }), dark(20, { exposure: 60 }));
  assert.match(line(p, "dark").text, /30 images de type inconnu durent 120 s/);
  assert.doesNotMatch(line(p, "dark").text, /tes darks/);
});

const faint = { ...good, stars: 40 };
const relabel = (p, frames, edits) => {
  for (const f of frames) {
    const keys = [targetKey(f), groupKey(f)];
    p.originals[f.hash] ??= { kind: f.kind, object: f.object, filter: f.filter, creator: f.creator };
    Object.assign(f, edits);
    carry(p, f, ...keys);
    p.target = targetKey(f);
  }
};
const lose = (p, gone) => {
  merge(p, p.frames.filter((f) => !gone.includes(f) && !f.missing).map((f) => ({ ...f })), []);
  suggest(p);
};

test("des calibrations débranchées bloquent, un seul dark absent ne prive pas du lot", () => {
  const set = () => [many(8), dark(20), flat(15), darkFlat(15)];
  const one = project(...set());
  lose(one, [one.frames.find((f) => f.kind === "dark")]);
  assert.deepEqual([links(one).dark.length, links(one).flat.length, summarize(one).blocker], [19, 15, ""]);
  const all = project(...set());
  lose(all, all.frames.filter((f) => f.kind !== "light"));
  let s = summarize(all);
  assert.match(s.blocker, /absents/);
  assert.match(s.lines[0].title, /^50 fichiers introuvables/);
  assert.match(line(all, "dark").text, /Les darks du projet sont introuvables/);
  forgetMissing(all, summarize(all).lost);
  suggest(all);
  s = summarize(all);
  assert.equal(s.blocker, "");
  assert.match(line(all, "dark").text, /Aucun dark/);
  // Les dark-flats seuls manquent : les flats ne sont plus utilisables.
  const black = project(...set());
  lose(black, black.frames.filter((f) => f.kind === "darkFlat"));
  assert.match(summarize(black).lines[0].title, /^15 fichiers/);
  // Des darks d’une autre durée n’auraient pas servi.
  const other = project(many(8), dark(20, { exposure: 60 }));
  lose(other, other.frames.filter((f) => f.kind === "dark"));
  assert.equal(summarize(other).blocker, "");
});
test("sans aucune brute présente, le projet ne se vide pas", () => {
  const p = project(many(8));
  lose(p, p.frames.slice());
  assert.equal(summarize(p).lines[0].action[0], "scan");
});
test("corriger un filtre et y revenir garde les propositions et les choix", () => {
  const p = project(many(12), many(3, { metrics: faint }), dark(20));
  assert.equal(retained(p).length, 12);
  const lights = p.frames.filter((f) => f.kind === "light");
  for (const filter of ["L Pro", "L"]) {
    relabel(p, lights, { filter });
    suggest(p);
    assert.match(line(p, "triage").title, /3 poses proposées/);
  }
  setTriage(p, false);
  Object.assign(choice(p, lights[0]), { links: {}, confirmed: true, auto: false });
  recipe(p).settings.method = "median";
  relabel(p, lights, { filter: "Ha" });
  suggest(p);
  assert.deepEqual([retained(p).length, links(p).dark ?? [], recipe(p).settings.method], [15, [], "median"]);
});
test("un master flat de la nuit passe avant les vieux flats du projet", () => {
  const old = { night: "2026-08-01", date: "2026-08-01T22:00:00" };
  const p = project(many(8), dark(20), flat(15, old), darkFlat(15), flat(1, { master: true, library: true }));
  assert.deepEqual([summarize(p).questions.length, links(p).flat.length, summarize(p).blocker], [0, 1, ""]);
});
test("le refus d’un flat ne se transforme pas en défaut des flats", () => {
  const p = project(many(8), dark(20), flat(15), darkFlat(15));
  Object.assign(choice(p, retained(p)[0]), { links: { dark: links(p).dark }, confirmed: false, auto: false });
  assert.match(line(p, "flat").text, /pas relié/);
  // Continuer sans un dark absent garde le refus des flats.
  lose(p, [p.frames.find((f) => f.kind === "dark")]);
  forgetMissing(p, summarize(p).lost);
  suggest(p);
  assert.deepEqual([links(p).dark.length, links(p).flat], [19, []]);
  const q = project(many(8), dark(20), flat(15), darkFlat(15));
  for (const f of q.frames) if (f.kind === "flat") f.filter = "Ha";
  choice(q, retained(q)[0]).auto = false;
  assert.match(line(q, "flat").text, /« Ha » pour des brutes « L »/);
});
test("une pose oubliée reste écartée à son retour, un fichier homonyme n’hérite de rien", () => {
  const p = project(many(8));
  const f = p.frames[0],
    copy = { ...f };
  ownTriage(p);
  p.excluded = [f.hash];
  lose(p, [f]);
  forgetMissing(p, p.frames);
  merge(p, [...p.frames.map((x) => ({ ...x })), copy], []);
  assert.equal(retained(p).length, 7);
  merge(p, p.frames.map((x) => (x.hash === f.hash ? { ...x, hash: "autre", date: "2026-12-20T22:00:00", night: "2026-12-20" } : { ...x })), []);
  assert.deepEqual([p.excluded, p.frames.length], [[], 8]);
});
test("une série de darks passe minuit sans être coupée", () => {
  const at = (i) => new Date(Date.UTC(2026, 8, 10, 23, 40) + i * 121000).toISOString().slice(0, 19);
  const set = Array.from({ length: 20 }, (_, i) => dark(1, { date: at(i), night: at(i).slice(0, 10), path: `/d/${i}.fits` })[0]);
  assert.ok(new Set(set.map((f) => f.night)).size === 2);
  assert.deepEqual(lots(set).map((l) => l.length), [20]);
  assert.equal(lots([...set, ...dark(5, { date: "2026-09-14T22:00:00", night: "2026-09-14", path: "/d/x.fits" })]).length, 2);
});
test("les recettes que le moteur refuse sont annoncées", () => {
  assert.match(summarize(project(many(8, { bayer: "XTRANS" }))).blocker, /Bayer/);
  const p = project(many(4), many(4, { gain: 200 }));
  for (const g of batches(retained(p), groupKey)) choice(p, g[0]).confirmed = true;
  assert.throws(() => plans(p, true), /gain/);
  const unit = { bits: -32, metrics: { ...good, background: 0.02 } };
  assert.deepEqual(links(project(many(8, unit), dark(1, { master: true, bits: -32, metrics: { ...good, background: 500 } }))).dark, []);
  assert.equal(links(project(many(8, unit), dark(1, { master: true, bits: -32, metrics: { ...good, background: 0.01 } }))).dark.length, 1);
});
test("les phrases restent justes sans date et quand presque tout est faible", () => {
  const none = { night: "", date: "" };
  const p = project(many(4, none), many(3, { ...none, gain: 200 }), many(4));
  recipe(p).nights = "separate";
  assert.match(summarize(p).questions.find((q) => q.id === "variant").title, /pour la nuit sans date \?/);
  const weak = project(many(3, { metrics: { ...good, stars: 1 } }), many(1, { metrics: { ...good, round: 0.4 } }), many(1));
  const t = line(weak, "triage");
  assert.deepEqual([t.state, /moins de deux/.test(t.text)], ["none", true]);
});
test("une baisse de netteté en cours de nuit est signalée, même si elle domine", () => {
  const at = (i) => new Date(Date.UTC(2026, 8, 10, 20) + i * 120000).toISOString().slice(0, 19);
  const night = (widths) => widths.map((width, i) => frame({ date: at(i), metrics: { ...good, width } }));
  const wave = (n, w) => Array.from({ length: n }, (_, i) => w + 0.1 * Math.sin(7 * i));
  // 36 poses nettes, puis 112 plus larges qui s’améliorent peu à peu.
  const p = project(night([...wave(36, 4.7), ...wave(112, 6).map((w, i) => w + 0.6 - i / 110)]));
  const l = line(p, "focus");
  assert.match(l.title, /^112 poses moins nettes/);
  assert.match(l.text, /à partir de 21:12 UTC, les étoiles sont \d+ % plus larges/);
  assert.equal(l.action[0], "inspect:36");
  assert.deepEqual([retained(p).length, summarize(p).blocker, line(p, "triage").title], [148, "", "Toutes les poses sont gardées"]);
  const series = (...parts) => focusChange(night(parts.flatMap(([n, w]) => wave(n, w))));
  assert.match(series([20, 6], [20, 4.7]).when, /^avant 20:40 UTC$/);
  // Mise au point refaite : seules les poses du milieu sont comptées.
  for (const [a, b, c] of [[15, 40, 15], [20, 20, 20], [30, 30, 10], [10, 20, 5]]) {
    const x = series([a, 4], [b, 5.6], [c, 4]);
    assert.equal(x.soft.length, b, `${a} ${b} ${c}`);
    assert.match(x.when, /^de 2\d:\d\d à 2\d:\d\d UTC$/);
  }
  assert.match(series([20, 5.6], [20, 4], [20, 5.6]).when, /^avant .* et à partir de /);
  // Une nuit régulière, une dérive légère ou une pose isolée ne disent rien.
  for (const w of [wave(40, 4.7), wave(40, 4.7).map((x, i) => x + i / 100), [...wave(20, 4.7), 9, ...wave(20, 4.7)]])
    assert.equal(focusChange(night(w)), undefined);
});
// 12 poses nettes de 120 s, puis 36 plus larges de 25 %.
const drift = (extra = {}) =>
  Array.from({ length: 48 }, (_, i) =>
    frame({
      date: new Date(Date.UTC(2026, 8, 10, 20) + i * 120000).toISOString().slice(0, 19),
      metrics: { ...good, width: i < 12 ? 4 : 5 },
      ...extra,
    }),
  );
test("n’empiler que les poses nettes montre l’échange et reste réversible", () => {
  const p = project(drift(), dark(20));
  const l = line(p, "focus");
  assert.deepEqual(l.also, ["sharpOnly", "N’empiler que les poses nettes"]);
  assert.match(l.text, /4,0 px en moyenne au lieu de 4,8, mais 24 min de pose au lieu de 1 h 36/);
  assert.match(l.more.join(" "), /environ 2 fois plus de bruit/);
  // Rien ne change sans clic.
  assert.equal(retained(p).length, 48);
  sharpOnly(p, true);
  assert.deepEqual([retained(p).length, line(p, "focus"), summarize(p).blocker, links(p).dark.length], [12, undefined, "", 20]);
  assert.match(line(p, "sharp").title, /^36 poses moins nettes à l’écart/);
  assert.match(line(p, "sharp").text, /^Étoiles de 4,0 px en moyenne au lieu de 4,8\. Il reste 24 min de pose sur 1 h 36/);
  assert.equal(line(p, "triage").title, "12 poses gardées");
  assert.equal(accepted(p)[0].groups[0].lights.length, 12);
  // Le choix survit à un nouveau calcul des propositions et à l’enregistrement.
  const q = JSON.parse(JSON.stringify(p));
  suggest(q);
  assert.equal(retained(q).length, 12);
  sharpOnly(q, false);
  assert.deepEqual([retained(q).length, line(q, "sharp"), line(q, "focus").title], [48, undefined, l.title]);
});
test("les poses nettes et le tri proposé sont deux choix distincts", () => {
  const set = drift();
  set[3].metrics = { ...good, width: 4, stars: 20 };
  set[30].metrics = { ...good, width: 5, stars: 20 };
  set[40].metrics = { ...good, width: 5, stars: 1 };
  const p = project(set);
  assert.equal(retained(p).length, 45);
  sharpOnly(p, true);
  // Les trois poses faibles restent proposées par la note, dans la partie floue comme ailleurs.
  assert.deepEqual([retained(p).length, p.triage[p.target].hashes.length], [11, 3]);
  assert.match(line(p, "sharp").title, /^34 poses/);
  setTriage(p, false);
  assert.equal(retained(p).length, 12);
  setTriage(p, true);
  assert.equal(retained(p).length, 11);
  sharpOnly(p, false);
  assert.equal(retained(p).length, 45);
  // Une pose écartée à la main le reste après le retour en arrière.
  ownTriage(p);
  p.excluded = [set[20].hash];
  sharpOnly(p, true);
  sharpOnly(p, false);
  assert.deepEqual(p.excluded, [set[20].hash]);
});
test("reprendre une pose à la main ou corriger le filtre garde le choix des poses nettes", () => {
  const p = project(drift());
  sharpOnly(p, true);
  const back = selected(p)[20];
  ownTriage(p);
  p.excluded = p.excluded.filter((h) => h !== back.hash);
  assert.match(line(p, "sharp").title, /^35 poses/);
  const old = p.target;
  relabel(p, p.frames.slice(), { filter: "Ha" });
  suggest(p);
  assert.notEqual(p.target, old);
  assert.deepEqual([retained(p).length, /^35 poses/.test(line(p, "sharp").title)], [13, true]);
  sharpOnly(p, false);
  assert.equal(retained(p).length, 48);
});
test("avec une image par nuit, l’échange ne compte que la nuit concernée", () => {
  const p = project(drift(), many(30, { night: "2026-09-12", date: "2026-09-12T22:00:00" }));
  answer(p, "nights", "separate");
  assert.match(line(p, "focus").text, /24 min de pose au lieu de 1 h 36/);
  answer(p, "nights", "together");
  assert.match(line(p, "focus").text, /1 h 24 de pose au lieu de 2 h 36/);
  // Une autre nuit encore moins nette : aucun gain n’est promis.
  const q = project(drift(), many(40, { night: "2026-09-12", date: "2026-09-12T22:00:00", metrics: { ...good, width: 6 } }));
  answer(q, "nights", "together");
  assert.match(line(q, "focus").text, /pas plus fines en moyenne/);
});
test("le clic écarte exactement les poses annoncées", () => {
  const minutes = (text, word) => text.match(new RegExp(`(?:(\\d+) h )?(\\d+)(?: min)? de pose ${word}`)).slice(1).reduce((a, x) => 60 * a + +(x ?? 0), 0);
  const check = (p) => {
    const before = retained(p).length,
      l = line(p, "focus");
    const [n, left] = [parseInt(l.title), minutes(l.text, "au lieu")];
    sharpOnly(p, true);
    assert.deepEqual([before - retained(p).length, 2 * retained(p).length], [n, left]);
    assert.equal(parseInt(line(p, "sharp").title), n);
    sharpOnly(p, false);
    assert.equal(retained(p).length, before);
  };
  // Des poses nettes riches en étoiles ne déclassent pas leurs voisines après coup.
  const rich = drift();
  rich.forEach((f, i) => (f.metrics = { ...f.metrics, stars: i < 4 ? 110 : i < 12 ? 200 : 100 }));
  check(project(rich));
  // Poses sans étoile dans la partie floue, gardées à la demande de la personne.
  const cloudy = drift();
  for (const i of [24, 25, 26, 40, 47]) cloudy[i].metrics = { ...good, width: 0, stars: 0 };
  cloudy[30].metrics = null;
  const p = project(cloudy);
  check(p);
  setTriage(p, false);
  assert.match(line(p, "focus").title, /^36 poses/);
  check(p);
  // La partie floue peut être minoritaire.
  const short = drift();
  short.forEach((f, i) => (f.metrics = { ...good, width: i < 40 ? 4 : 5 }));
  const q = project(short);
  assert.match(line(q, "focus").text, /4,0 px en moyenne au lieu de 4,2/);
  check(q);
});
test("reprendre les poses floues ne rend pas celles que la note écartait", () => {
  const set = drift();
  for (const i of [20, 25, 30, 35, 40]) set[i].metrics = { ...good, width: 5, stars: 1 };
  const p = project(set);
  assert.equal(retained(p).length, 43);
  sharpOnly(p, true);
  ownTriage(p);
  sharpOnly(p, false);
  assert.equal(retained(p).length, 43);
  // Tout garder s’applique au tri, pas au choix des poses nettes.
  setTriage(p, true);
  sharpOnly(p, true);
  setTriage(p, false);
  assert.equal(retained(p).length, 12);
  setTriage(p, true);
  ownTriage(p);
  sharpOnly(p, false);
  assert.equal(retained(p).length, 43);
});
test("le choix des poses nettes suit les corrections et les réponses", () => {
  // Aller-retour de filtre sans repasser par le récapitulatif, tri manuel.
  const p = project(drift());
  setTriage(p, false);
  sharpOnly(p, true);
  relabel(p, p.frames.slice(), { filter: "Ha" });
  relabel(p, p.frames.slice(), { filter: "L" });
  suggest(p);
  assert.deepEqual([retained(p).length, /^36 poses/.test(line(p, "sharp").title)], [12, true]);
  // La partie floue seule sous un autre filtre : plus rien à comparer.
  const q = project(drift());
  sharpOnly(q, true);
  relabel(q, q.frames.slice(12), { filter: "Ha" });
  suggest(q);
  assert.deepEqual([retained(q).length, line(q, "sharp"), line(q, "focus")], [36, undefined, undefined]);
  // Un autre réglage choisi ensuite : les poses floues écartées ne reviennent pas contre lui.
  const r = project(drift(), drift({ gain: 200, metrics: good }));
  sharpOnly(r, true);
  answer(r, "variant", JSON.stringify([200, 30]));
  assert.deepEqual([retained(r).length, line(r, "sharp"), summarize(r).blocker], [48, undefined, ""]);
});
test("chaque image par nuit a son propre échange, chaque période une seule phrase", () => {
  const b = drift({ night: "2026-09-12" }).map((f, i) => ({ ...f, date: f.date.replace("-10T", "-12T"), metrics: { ...good, width: i < 38 ? 6 : 7.5 } }));
  const p = project(drift(), b);
  answer(p, "nights", "separate");
  const { text, more } = line(p, "focus");
  assert.match(text, /pour la nuit du 10 septembre 2026 : étoiles de 4,0 px en moyenne au lieu de 4,8, mais 24 min de pose au lieu de 1 h 36/);
  assert.match(text, /pour la nuit du 12 septembre 2026 : étoiles de 6,0 px en moyenne au lieu de 6,3, mais 1 h 16 de pose au lieu de 1 h 36/);
  assert.match(more.join(" "), /du 10 septembre 2026, compte environ 2 fois .*du 12 septembre 2026, compte environ 12 %/);
  const steps = drift();
  steps.forEach((f, i) => (f.metrics = { ...good, width: [4, 5, 6.2, 7.5][Math.floor(i / 12)] }));
  assert.match(focusChange(steps).when, /^à partir de 20:\d\d UTC$/);
});
test("les fichiers absents d’une autre cible gardent leurs corrections", () => {
  const p = project(many(8), many(5, { filter: "", object: "M 31" }));
  const main = p.target,
    far = p.frames.filter((f) => f.object === "M 31");
  relabel(p, far, { filter: "Ha" });
  p.target = main;
  lose(p, [...far, p.frames.find((f) => f.filter === "L")]);
  assert.match(summarize(p).lines[0].title, /^1 fichier introuvable/);
  forgetMissing(p, summarize(p).lost);
  suggest(p);
  assert.deepEqual([summarize(p).blocker, p.frames.length, Object.keys(p.originals).length], ["", 12, 5]);
});
test("les propositions survivent à une correction de nom, même avec un réglage déjà choisi", () => {
  const p = project(many(12), many(3, { metrics: faint }), many(4, { gain: 200 }));
  answer(p, "variant", JSON.stringify([121, 30]));
  assert.equal(retained(p).length, 12);
  relabel(p, p.frames.slice(), { object: "Pélican" });
  suggest(p);
  assert.equal(retained(p).length, 12);
  assert.match(line(p, "triage").title, /3 poses proposées/);
});
test("revenir à un ancien nom garde le dernier choix fait à la main", () => {
  const p = project(many(12), many(3, { metrics: faint }), dark(20));
  const lights = p.frames.filter((f) => f.kind === "light");
  relabel(p, lights, { filter: "Ha" });
  suggest(p);
  setTriage(p, false);
  Object.assign(choice(p, lights[0]), { links: {}, confirmed: false, auto: false });
  recipe(p).settings.method = "median";
  relabel(p, lights, { filter: "L" });
  suggest(p);
  assert.deepEqual([retained(p).length, links(p).dark ?? [], recipe(p).settings.method], [15, [], "median"]);
});

test("des dark-flats trop froids sont signalés, pas déclarés absents", () => {
  const p = project(many(8), dark(20), flat(15, { temp: -5, exposure: 15 }), dark(15, { exposure: 15 }));
  assert.match(line(p, "flat").text, /ont des dark-flats, à vérifier : 5 °C d’écart de température/);
  assert.deepEqual(links(p).flat, []);
  const q = project(many(8), dark(20), flat(15));
  assert.match(line(q, "flat").text, /Il manque des dark-flats/);
});
test("la température des dark-flats courts ne compte pas, et la durée limite se règle", () => {
  const sets = (exposure, temp = -4) => [many(8), dark(20), flat(15, { temp: 2, exposure }), darkFlat(15, { exposure, temp })];
  const wide = (p) => ["flat", "darkFlat"].map((k) => links(p)[k].length);
  try {
    for (const exposure of [0.002, 3.364581, DARK_FLAT_SECONDS]) {
      const p = project(...sets(exposure));
      assert.deepEqual(wide(p), [15, 15]);
      const { state, warnings, more } = line(p, "flat");
      assert.deepEqual([state, warnings], ["ok", undefined]);
      assert.equal(more.filter((x) => /6 °C d’écart avec les flats, ignoré car une pose aussi courte/.test(x)).length, 1);
      accepted(p);
    }
    // Un écart sans importance ne s’explique pas, une température absente ne bloque plus.
    assert.ok(!line(project(...sets(2, 1)), "flat").more.some((x) => /°C/.test(x)));
    assert.deepEqual(wide(project(...sets(2, null))), [15, 15]);
    assert.deepEqual(wide(project(...sets(10.5))), [0, 0]);
    assert.match(line(project(...sets(12, null)), "flat").text, /température non renseignée/);

    const p = project(...sets(2));
    limits.darkFlatSeconds = 0;
    // Un choix proposé suit le réglage, un choix fait à la main reste et se signale.
    const mine = structuredClone(p);
    Object.assign(choice(mine, retained(mine)[0]), { auto: false });
    for (const x of [p, mine]) suggest(x);
    assert.deepEqual([wide(p), wide(mine)], [[0, 0], [15, 15]]);
    assert.match(line(p, "flat").text, /à vérifier : 6 °C d’écart/);
    assert.match(line(mine, "flat").warnings.join(), /Dark-flat et flat : 6 °C/);
    limits.darkFlatSeconds = 30;
    suggest(p);
    assert.deepEqual([wide(p), wide(project(...sets(30)))], [[15, 15], [15, 15]]);
    // Au-delà de la valeur de départ, l’application ne promet rien : c’est un choix.
    assert.ok(line(project(...sets(30)), "flat").more.some((x) => /ignoré selon ton réglage/.test(x)));
    limits.darkFlatSeconds = DARK_FLAT_SECONDS;
    assert.ok(line(project(...sets(2, -1.3)), "flat").more.some((x) => /3,3 °C d’écart/.test(x)));
    // La date départage les lots, même si le plus ancien est plus proche en température ou n’en a pas.
    for (const temp of [null, 2]) {
      const old = darkFlat(15, { temp, night: "2025-01-01", date: "2025-01-01T22:00:00" });
      const near = darkFlat(15, { temp: 0 });
      const q = project(many(8), dark(20), flat(15, { temp: 2 }), old, near);
      assert.deepEqual(links(q).darkFlat, near.map((f) => f.hash));
    }
    // Les darks des brutes gardent leur limite, même pour des poses courtes.
    const short = project(many(8, { exposure: 5 }), dark(20, { exposure: 5, temp: 0 }));
    assert.deepEqual(links(short).dark, []);
    assert.match(line(short, "dark").text, /10 °C d’écart/);
  } finally {
    limits.darkFlatSeconds = DARK_FLAT_SECONDS;
  }
  const none = { dark: [], flat: [], darkFlat: [], bias: [] };
  assert.equal(ignoredHeat(none), "");
  assert.deepEqual(cautions(none, many(2)), []);
  assert.deepEqual(["0", "2.5", "60", "", " ", null, "-1", "61", "abc", "NaN"].map(darkFlatLimit), [0, 2.5, 60, ...Array(7).fill(undefined)]);
});

test("les masters XISF sont proposés sans deviner le filtre ou le gain", () => {
  const xisf = { master: true, bits: -32, creator: "PixInsight", path: "/master/dark.xisf" };
  const black = dark(1, xisf), field = flat(1, { ...xisf, path: "/master/flat.xisf" });
  const ready = project(many(4), black, field);
  assert.deepEqual(links(ready).dark, [black[0].hash]);
  assert.deepEqual(links(ready).flat, [field[0].hash]);
  assert.deepEqual(links(ready).darkFlat, []);

  const review = project(many(4, { filter: "" }), dark(1, { ...xisf, gain: null }),
    flat(1, { ...xisf, path: "/master/flat.xisf", filter: "NoFilter" }));
  assert.deepEqual(links(review).dark, []);
  assert.deepEqual(links(review).flat, []);
  assert.equal(line(review, "dark").action[0], "reviewMaster:dark:0");
  assert.match(line(review, "flat").action[0], /^reviewFlatFilter:0:/);
  const wrong = project(many(4), dark(1, { ...xisf, exposure: 300 }), flat(1, { ...xisf, filter: "Ha" }));
  assert.equal(line(wrong, "dark").action, undefined);
  assert.equal(line(wrong, "flat").action, undefined);
});

test("les indications de calibration PixInsight empêchent une seconde correction", () => {
  const lights = many(4, { applied: ["dark", "flat"] });
  const master = { master: true, bits: -32 };
  const p = project(lights, dark(1, master), flat(1, master), bias(10));
  assert.deepEqual(links(p), { dark: [], flat: [], bias: [], darkFlat: [] });
  assert.match(line(p, "dark").title, /déjà corrigé/);
  assert.match(line(p, "flat").title, /déjà appliqué/);
  assert.notEqual(groupKey(lights[0]), groupKey({ ...lights[0], applied: undefined }));
  assert.match(refusal(lights[0], { dark: dark(1, master), flat: [], bias: [], darkFlat: [] }).text, /déjà appliquée/);
});

test("un master flat sans filtre exige une déclaration avant rapprochement", () => {
  const lights = many(4, { filter: "", filterChoice: filterChoice("") });
  const master = flat(1, { master: true, filter: "NoFilter", filterChoice: filterChoice("NoFilter") });
  const errors = () => candidates(project(lights, master), lights[0], "flat")[0].errors;
  assert.deepEqual(errors(), ["filter"]);
  for (const f of lights) f.filter = "NoFilter";
  assert.deepEqual(errors(), []);
  for (const f of lights) f.filterChoice = filterChoice("R");
  assert.deepEqual(errors(), ["filter"]);
});
