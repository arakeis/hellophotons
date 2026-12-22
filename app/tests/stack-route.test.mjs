import test from "node:test";
import assert from "node:assert/strict";
import {
  choice,
  emptyProject,
  groupKey,
  recipe,
  rehash,
  retained,
  selected,
  sameLabels,
  sameLinks,
  targetKey,
} from "../src/ui/stack-model.ts";
import {
  applyPick,
  askFilters,
  classify,
  darkOptions,
  forecast,
  objects,
  pendingPlans,
  pickFor,
  probableDarks,
  results,
  seriesKeys,
  suggestSeries,
  toggleDark,
  visible,
  issueGroups,
  discardedFlats,
  unclassify,
} from "../src/ui/stack-route.ts";
import { darkHtml, filtersHtml, nightsHtml, objectHtml } from "../src/ui/stack-steps.ts";
let counter = 0;
const good = {
  background: 700,
  noise: 20,
  stars: 3000,
  gradient: 30,
  invalid: 0,
  saturation: 0,
  round: 0.9,
  width: 3,
  trail: null,
};
const faint = { ...good, background: 18, noise: 7, gradient: 10, brightStructure: false };
function group(n, props = {}) {
  return Array.from({ length: n }, () => {
    const hash = "h" + ++counter;
    return {
      hash,
      path: "/obs/" + hash + ".fits",
      kind: "light",
      object: "IC 5070",
      filter: "L",
      night: "2026-09-10",
      exposure: 120,
      date: "2026-09-10T21:00:00",
      camera: "ASI294",
      gain: 121,
      offset: 0,
      temp: -10,
      width: 4144,
      height: 2822,
      bayer: "RGGB",
      bin: [1, 1],
      channels: 1,
      bits: 16,
      library: false,
      master: false,
      metrics: good,
      creator: "",
      ...props,
    };
  });
}
const second = "2026-09-11";
const project = (...parts) => ({ ...emptyProject(), frames: parts.flat(), folder: "/work" });
const weastro = () =>
  project(
    group(110),
    group(3, { filter: "L Pro" }),
    group(136, { night: second }),
    group(148, { object: "NGC 7023", exposure: 180 }),
  );
const counts = (p) =>
  pendingPlans(p, true)
    .map((plan) => plan.groups.flatMap((g) => g.lights).length)
    .sort((a, b) => a - b);
function apply(p, pick) {
  applyPick(p, pick);
  suggestSeries(p);
}
test("la cible précède les filtres et deux nuits communes demandent une confirmation", () => {
  const p = weastro(),
    fields = objects(p),
    pick = pickFor(p, fields[0]);
  assert.deepEqual(
    fields.map((g) => g.length),
    [249, 148],
  );
  assert.match(objectHtml(fields), /249 poses de 120 s/);
  assert.match(nightsHtml(pick), /113 poses/);
  assert.equal(pick.mode, "together");
  assert.ok(askFilters(pick));
  assert.equal(forecast(pick).sets.length, 2);
  assert.throws(() => apply(p, pick), /Confirme/);
  pick.confirmed = true;
  apply(p, pick);
  assert.deepEqual(counts(p), [3, 246]);
  assert.equal(results(p)[0].summary.questions.length, 0);
  assert.deepEqual(counts(JSON.parse(JSON.stringify(p))), [3, 246]);
  assert.equal(askFilters(pickFor(p, fields[1])), false);
});
test("une nuit choisie ne modifie pas les exclusions des autres nuits", () => {
  const p = weastro(),
    pick = pickFor(p, objects(p)[0]);
  pick.mode = "one";
  pick.night = second;
  p.excluded = [p.frames[0].hash];
  assert.equal(visible(pick).length, 1);
  assert.equal(askFilters(pick), false);
  apply(p, pick);
  assert.deepEqual(counts(p), [136]);
  assert.deepEqual(p.excluded, [p.frames[0].hash]);
  assert.ok(selected(p).every((f) => f.night === second));
  const next = pickFor(p, objects(p)[0]);
  next.mode = "separate";
  apply(p, next);
  assert.deepEqual(counts(p), [3, 109, 136]);
});
test("des noms harmonisés conservent les originaux et la sélection après réécriture", () => {
  const p = weastro(),
    pick = pickFor(p, objects(p)[0]);
  pick.rows[1].filter = "L";
  pick.confirmed = true;
  apply(p, pick);
  assert.deepEqual(counts(p), [249]);
  const f = p.frames[110];
  assert.equal(p.originals[f.hash].filter, "L Pro");
  // Le retour au nom initial annule la correction en mémoire avant toute écriture.
  assert.match(filtersHtml(pick), /L Pro/);
  pick.rows[1].filter = "L Pro";
  pick.rows[2].include = false;
  apply(p, pick);
  assert.deepEqual(counts(p), [3, 110]);
  assert.equal(p.originals[f.hash], undefined);
  rehash(p, new Map([[f.hash, "new"]]));
  f.hash = "new";
  assert.deepEqual(counts(p), [3, 110]);
});
test("une série décochée, même après renommage, ne rejoint pas le calcul", () => {
  const p = weastro(),
    pick = pickFor(p, objects(p)[0]);
  pick.rows[0].include = false;
  pick.rows[1].filter = "L";
  pick.confirmed = true;
  apply(p, pick);
  assert.deepEqual(counts(p), [139]);
  assert.equal(retained(p).length, 139);
  assert.equal(p.excluded.length, 0);
});
test("le capteur reste une barrière et une série impossible bloque la file avant tout départ", () => {
  const p = project(group(6), group(1, { camera: "ASI533" }));
  apply(p, pickFor(p, objects(p)[0]));
  assert.equal(seriesKeys(p).length, 2);
  assert.throws(() => pendingPlans(p, true), /deux poses/);
  assert.equal(choice(p, p.frames[0]).confirmed, false);
});
test("les choix manuels de calibration ne sont pas remplacés lors d’une fusion", () => {
  const p = weastro(),
    pick = pickFor(p, objects(p)[0]);
  for (const f of [p.frames[0], p.frames[110]])
    p.choices[groupKey(f)] = { links: { dark: [f.hash] }, confirmed: true, auto: false };
  pick.rows[1].filter = "L";
  pick.confirmed = true;
  assert.throws(() => apply(p, pick), /calibrations différentes/);
  assert.equal(p.frames[110].filter, "L Pro");
});
const unknown = {
  kind: "unknown",
  metrics: faint,
  path: "/cal/DARK_120S.fit",
  offset: null,
  night: "2022-04-03",
  date: "2022-04-03T22:00:00",
};
test("un dark doit être sombre, non saturé, sans structure lumineuse et compatible", () => {
  const p = project(
    group(6),
    group(5, unknown),
    ...[
      { brightStructure: true },
      { brightStructure: undefined },
      { saturation: 0.6 },
      { background: 600 },
      { noise: 0 },
      { gradient: 300 },
      { invalid: 1 },
    ].map((metrics) => group(1, { ...unknown, metrics: { ...faint, ...metrics } })),
    ...[
      { exposure: 180 },
      { gain: 0 },
      { offset: 4 },
      { camera: "autre" },
      { master: true },
      { library: true },
      { missing: true },
    ].map((x) => group(1, { ...unknown, ...x })),
  );
  apply(p, pickFor(p, objects(p)[0]));
  const [lot] = probableDarks(p);
  assert.equal(lot.frames.length, 5);
  assert.match(darkHtml(lot, new Set()), /Offset inconnu/);
  assert.throws(() => classify(p, [p.frames[0]]), /sélection/);
});
test("classement partiel, association volontaire et retrait, sans changer les réglages", () => {
  const p = project(group(6), group(30, unknown));
  apply(p, pickFor(p, objects(p)[0]));
  const lot = probableDarks(p)[0];
  classify(p, lot.frames.slice(1));
  suggestSeries(p);
  assert.equal(probableDarks(p)[0].frames.length, 1);
  const c = choice(p, p.frames[0]);
  assert.equal(c.links.dark.length, 0);
  assert.equal(darkOptions(p)[0].free.length, 1);
  toggleDark(p, 0);
  suggestSeries(p);
  assert.equal(pendingPlans(p, true)[0].groups[0].calibration.dark.length, 29);
  assert.equal(p.originals[lot.frames[1].hash].kind, "unknown");
  toggleDark(p, 0);
  suggestSeries(p);
  assert.equal(c.links.dark.length, 0);
  assert.equal(recipe(p).nights, "together");
  assert.equal(p.target, targetKey(p.frames[0]));
});
test("les noms de cible et de filtre ne peuvent pas ajouter du HTML", () => {
  const p = project(group(4, { object: '<img onerror="x">', filter: "<script>" }));
  assert.doesNotMatch(objectHtml(objects(p)) + filtersHtml(pickFor(p, objects(p)[0])), /<img|<script>/);
});
test("une fusion conserve les liens de la série renommée si la destination était automatique", () => {
  const dark = group(6, { kind: "dark" });
  const p = project(group(6), group(4, { filter: "L Pro" }), dark);
  const pick = pickFor(p, objects(p)[0]);
  p.choices[groupKey(p.frames[0])] = { links: {}, auto: true, confirmed: false };
  const links = { dark: dark.slice(0, 5).map((f) => f.hash) };
  p.choices[groupKey(p.frames[6])] = { links, auto: false, confirmed: true };
  pick.rows[1].filter = "L";
  pick.confirmed = true;
  apply(p, pick);
  assert.deepEqual(choice(p, p.frames[0]), { links, auto: false, confirmed: false });
  assert.deepEqual(counts(p), [10]);
});
test("annuler un classement retire les associations et rétablit la proposition", () => {
  const p = project(group(6), group(5, unknown));
  apply(p, pickFor(p, objects(p)[0]));
  const lot = probableDarks(p)[0];
  classify(p, lot.frames);
  toggleDark(p, 0);
  assert.equal(pendingPlans(p, true)[0].groups[0].calibration.dark.length, 5);
  for (const f of lot.frames) {
    unclassify(p, f);
    Object.assign(f, p.originals[f.hash]);
  }
  suggestSeries(p);
  assert.equal(darkOptions(p).length, 0);
  assert.equal(probableDarks(p)[0].frames.length, 5);
  assert.equal(pendingPlans(p, true)[0].groups[0].calibration.dark.length, 0);
});
test("une température trop éloignée interdit l’association rapide des darks proposés", () => {
  const p = project(group(5), group(5, { ...unknown, temp: -4 }));
  apply(p, pickFor(p, objects(p)[0]));
  classify(p, probableDarks(p)[0].frames);
  assert.equal(darkOptions(p)[0].free.length, 0);
  toggleDark(p, 0);
  assert.equal(pendingPlans(p, true)[0].groups[0].calibration.dark.length, 0);
});
test("les problèmes regroupent les flats d’une séance par état et ignorent les lots étrangers", () => {
  const flat = { kind: "flat", filter: "", exposure: 0.002 };
  const p = project(
    group(6),
    group(3, flat),
    group(2, { ...flat, exposure: 0.003 }),
    group(4, { ...flat, metrics: { ...good, saturation: 0.98 } }),
    group(2, { ...flat, night: "2026-03-15", date: "2026-03-15T22:00:00" }),
    group(3, { ...unknown, exposure: 180 }),
    group(2, unknown),
  );
  apply(p, pickFor(p, objects(p)[0]));
  assert.deepEqual(
    issueGroups(p).map((g) => g.length),
    [2, 5],
  );
  assert.deepEqual(discardedFlats(p).map(g=>g.length), [4]);
});
test("réouverture d’un projet aux clés triées, puis annulation du renommage", () => {
  const p = weastro();
  const pick = pickFor(p, objects(p)[0]);
  pick.rows[1].filter = "L";
  pick.confirmed = true;
  apply(p, pick);
  const reopened = JSON.parse(JSON.stringify(p), (_key, value) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)))
      : value,
  );
  assert.equal(reopened.scope.mode, p.scope.mode);
  assert.deepEqual(reopened.scope.hashes, p.scope.hashes);
  const back = pickFor(reopened, objects(reopened)[0]);
  assert.ok(back.confirmed);
  back.rows.find((row) => row.original === "L Pro").filter = "L Pro";
  const f = reopened.frames[110],
    old = reopened.originals[f.hash];
  apply(reopened, back);
  assert.deepEqual(counts(reopened), [3, 246]);
  assert.ok(sameLabels(old, f));
  assert.deepEqual(reopened.originals, {});
  assert.ok(sameLinks({ dark: ["a"], flat: ["b"] }, { flat: ["b"], dark: ["a"] }));
  assert.ok(!sameLinks({ dark: ["a"] }, { dark: ["b"] }));
});

test("les exclusions de flats restent propres à la focale, la saturation est prioritaire", () => {
  const wrong = group(6,{kind:"flat",filter:"",focal:120});
  const burnt = group(6,{kind:"flat",filter:"",focal:120,metrics:{...good,saturation:1}});
  const p = project(group(12,{focal:800}),wrong,burnt,group(6,{object:"Autre",focal:120}));
  p.target = targetKey(p.frames[0]);
  assert.deepEqual(discardedFlats(p),[wrong,burnt]);
  assert.deepEqual(issueGroups(p),[]);
  p.target = targetKey(p.frames.at(-1));
  assert.deepEqual(discardedFlats(p),[burnt]);
  assert.deepEqual(issueGroups(p),[wrong]);
  for (const f of selected(p)) f.focal=null;
  assert.deepEqual(issueGroups(p),[wrong]);
});
test("un flat saturé isolé ne condamne pas les autres et un ancien lien incompatible disparaît", () => {
  const flat = {kind:"flat", exposure:2, focal:800};
  const goodFlats = group(6,flat);
  const p = project(group(6,{focal:800}),goodFlats,group(1,{...flat,metrics:{...good,saturation:1}}),
    group(6,{kind:"dark",filter:""}),group(6,{kind:"darkFlat",filter:"",exposure:2}));
  apply(p,pickFor(p,objects(p)[0]));
  const c = choice(p,selected(p)[0]);
  assert.deepEqual(c.links.flat,goodFlats.map(f=>f.hash));
  c.auto=false;
  for(const f of goodFlats) f.focal=120;
  suggestSeries(p);
  assert.deepEqual(c.links.flat,[]);
  assert.deepEqual(c.links.darkFlat,[]);
  assert.equal(c.links.dark.length,6);
});
