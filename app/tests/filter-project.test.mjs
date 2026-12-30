import assert from "node:assert/strict";
import test from "node:test";
import {
  filterChoice,
  filterCatalogue,
  manualFilter,
  selectFilter,
  validFilterChoice,
} from "../src/ui/filter-model.ts";
import { FilterForm } from "../src/ui/filter-form.ts";
import { profileKeys, readProfile } from "../src/ui/filter-profile.ts";
import {
  bindFrameFilters,
  choice,
  emptyProject,
  mismatch,
  reportFilterChoice,
  sameOptics,
  targetKey,
  targets,
} from "../src/ui/stack-model.ts";
import { assignFilter } from "../src/ui/stack-summary.ts";

const frame = (hash, kind = "light") => ({
  hash,
  kind,
  filter: "SV220",
  object: "IC 5070",
  night: "2026-09-10",
  bin: [1, 1],
});
const pick = (model) =>
  selectFilter(
    "SV220",
    filterCatalogue.find((f) => f.model === model),
  );
const narrow = pick("SV220 3nm Ha OIII");
const wide = pick("SV220 7nm Ha OIII");

test("le détail documenté est celui du projet, indépendant du catalogue actuel", () => {
  for (const r of filterCatalogue) {
    const c = selectFilter("Roue 2", r);
    assert.ok(validFilterChoice(c), r.id);
    assert.notEqual(c.snapshot.definition, r);
    assert.deepEqual(c.snapshot.definition, r);
  }
  const c = structuredClone(narrow);
  c.record.revision = c.snapshot.definition.revision = 42;
  c.snapshot.definition.notes.fr = "Ancienne définition";
  const form = new FilterForm();
  form.load("p", c.raw, JSON.parse(JSON.stringify(c)), "Image");
  assert.match(form.html(), /Ancienne définition/);
  assert.match(form.html(), /<td>3 ± 1<\/td>/);
  c.snapshot.definition.sourceUrls = ["file:///tmp/unsafe"];
  assert.equal(validFilterChoice(c), false);
  c.snapshot.definition.sourceUrls = [];
  c.snapshot.version++;
  assert.equal(validFilterChoice(c), false);
});

test("le NBZ enregistré en révision 1 conserve ses inconnues et son profil", () => {
  const raw = "IDAS NBZ";
  const current = filterChoice(raw);
  assert.deepEqual(current.record, { id: "idas-nbz", revision: 2 });
  const original = structuredClone(current.snapshot.definition);
  original.revision = 1;
  original.reviewedAt = "2026-12-28";
  original.sourceUrls = ["https://www.idasfilters.com/en/products/nbz-ii.html"];
  original.notes.fr = "Ancienne génération citée par IDAS";
  for (const band of original.passbands) band.fwhmNm = band.toleranceNm = null;
  const saved = JSON.parse(JSON.stringify(selectFilter(raw, original)));
  assert.ok(validFilterChoice(saved));
  const form = new FilterForm();
  form.load("p", raw, saved, "Image");
  assert.match(form.html(), /Ancienne génération/);
  assert.doesNotMatch(form.html(), /12 ± 0,4/);
  const keys = (c) => profileKeys("ASI", raw, c.kind, c);
  assert.equal(keys(saved).length, 2);
  assert.equal(keys(current).length, 1);
  assert.ok(!keys(saved).includes(keys(current)[0]));
  form.load("nouveau", raw, current, "Image");
  assert.equal(form.html().match(/<td>12 ± 0,4<\/td>/g)?.length, 2);
  assert.match(form.html(), /idas\.uno/);
});

test("SV240 sans format garde les deux choix, les flats restent propres à chaque variante", () => {
  const raw = "SV240";
  const generic = filterChoice(raw);
  assert.equal(generic.snapshot.status, "ambiguous");
  assert.equal(generic.record, undefined);
  assert.equal(generic.snapshot.candidates.length, 2);
  const a = filterChoice("SVBONY SV240 2″");
  const b = filterChoice("SV240 1,25″");
  assert.equal(a.record.id, "svbony-sv240-w9191a");
  assert.equal(b.record.id, "svbony-sv240-w9191b");
  assert.deepEqual(filterChoice("W9191A").record, a.record);
  assert.deepEqual(filterChoice("W9191B").record, b.record);
  assert.match(a.snapshot.definition.notes.fr, /24, 20 et 115 nm/);
  assert.match(b.snapshot.definition.notes.fr, /25, 22 et 115 nm/);
  const light = { ...frame("a"), filter: raw, filterChoice: generic };
  const flat = { ...frame("b", "flat"), filter: raw, filterChoice: generic };
  assert.equal(sameOptics(light, flat), false);
  light.filterChoice = selectFilter(raw, a.snapshot.definition);
  flat.filterChoice = selectFilter(raw, b.snapshot.definition);
  assert.equal(sameOptics(light, flat), false);
  flat.filterChoice = selectFilter(raw, a.snapshot.definition);
  assert.equal(sameOptics(light, flat), true);
});

test("la fiche générique SV240 sauvegardée reste lisible sans attribuer un diamètre", () => {
  const old = selectFilter("SV240", {
    id: "svbony-sv240", revision: 1, origin: "built-in", manufacturer: "SVBONY", model: "SV240",
    physicalKind: "multi", processingKind: "multiband", aliases: ["SV240"], passbands: [],
    reviewedAt: "2026-12-28", dataStatus: "manufacturer-specification", transmissionCurve: null,
    sourceUrls: ["https://www.svbony.com/products/sv240-multi-narrowband-filter"],
    notes: { fr: "Fiche générique du projet", en: "Generic project record" },
  });
  const restored = JSON.parse(JSON.stringify(old));
  assert.ok(validFilterChoice(restored));
  const form = new FilterForm();
  form.load("p", old.raw, restored, "Image");
  assert.match(form.html(), /Fiche générique du projet/);
  assert.doesNotMatch(form.html(), /W9191[AB]|115 nm/);
});

test("les largeurs du L-eNhance restent uniquement dans la copie de révision 1", () => {
  const current = filterChoice("L-eNhance");
  assert.deepEqual(current.snapshot.definition.passbands.map(b => [b.lines, b.fwhmNm]), [
    ["Hα", null], ["Hβ + OIII", null],
  ]);
  const old = structuredClone(current.snapshot.definition);
  old.revision = 1;
  old.passbands[0].fwhmNm = 10;
  old.passbands[1].fwhmNm = 24;
  const form = new FilterForm();
  form.load("p", current.raw, selectFilter(current.raw, old), "Image");
  assert.match(form.html(), /Hα<\/th>[^]*?<td>10<\/td>/);
  assert.match(form.html(), /Hβ \+ OIII<\/th>[^]*?<td>24<\/td>/);
  assert.match(form.html(), /data-revision="latest"/);
  assert.match(form.html(), /Source non vérifiée/);
});

test("une fiche personnelle reste lisible hors ligne sans création d’alias", () => {
  const personal = {
    id: "user-8",
    revision: 2,
    model: "Jardin",
    manufacturer: "",
    origin: "user",
    aliases: ["Roue 8"],
    physicalKind: "tri",
    processingKind: "multiband",
  };
  const c = selectFilter("Roue 8", personal);
  personal.model = "Modification";
  personal.aliases.length = 0;
  assert.equal(c.snapshot.definition.model, "Jardin");
  assert.deepEqual(c.snapshot.definition.aliases, ["Roue 8"]);
  const form = new FilterForm();
  form.load("p", c.raw, c, "Image");
  assert.match(form.html(), /Jardin/);
  assert.equal(filterChoice(c.raw).snapshot.status, "unknown");
  assert.equal(manualFilter(c.raw, "Jardin", "unknown").record, undefined);
});

test("une collision sépare les modèles, refuse les flats et annule l’accord sans substituer un lot", () => {
  const a = frame("a"),
    b = frame("b"),
    flat = frame("f", "flat");
  const p = { ...emptyProject(), frames: [a, b, flat] };
  bindFrameFilters(p, new Set(["a", "b", "f"]));
  assert.equal(sameOptics(a, b), false);
  assert.ok(mismatch("flat", flat, a, a.filter).includes("filter"));
  p.target = targetKey(a);
  Object.assign(choice(p, a), { confirmed: true, auto: true, links: { flat: ["f"] } });
  assignFilter(p, [a, flat], narrow);
  assert.equal(sameOptics(a, flat), true);
  assert.deepEqual(choice(p, a), { links: { flat: ["f"] }, confirmed: false, auto: false });
  assignFilter(p, [b], wide);
  assert.equal(targets(p).length, 2);
  assert.equal(sameOptics(a, b), false);
  choice(p, a).confirmed = true;
  assignFilter(p, [flat], wide);
  assert.equal(choice(p, a).confirmed, false);
  assert.deepEqual(choice(p, a).links.flat, ["f"]);
  assert.ok(mismatch("flat", flat, a, a.filter).includes("filter"));
  assert.equal(sameOptics(b, flat), true);
  assert.equal(sameOptics({ ...b, filter: "Autre" }, flat), false);
  assert.equal(a.filter, "SV220");
});

test("un bilan garde les choix calculés après modification ou suppression de l’inventaire", () => {
  const a = frame("a"),
    b = frame("b");
  const p = { ...emptyProject(), frames: [a, b] };
  assignFilter(p, [a, b], narrow);
  const report = {
    plan: { groups: [{ lights: structuredClone(p.frames) }] },
    preparation: { frames: [{ hash: "a" }, { hash: "b" }] },
  };
  assignFilter(p, [a, b], wide);
  assert.deepEqual(reportFilterChoice(p, report), narrow);
  assert.deepEqual(reportFilterChoice(emptyProject(), report), narrow);
  report.plan.groups[0].lights[0].filterChoice = wide;
  assert.equal(reportFilterChoice(p, report), undefined);
});

test("un projet antérieur conserve ses réglages et ses liens sans adopter une nouvelle définition", () => {
  const a = frame("a");
  const old = {
    raw: "SV220",
    name: "Modèle 2026",
    kind: "multiband",
    confirmed: true,
    record: { id: "user-8", revision: 1 },
  };
  const p = { ...emptyProject(), frames: [a], target: targetKey(a), filterChoices: { a: old } };
  p.recipes[p.target] = { nights: "one", references: {}, settings: { method: "mean" } };
  Object.assign(choice(p, a), { confirmed: true, links: { flat: ["f"] } });
  bindFrameFilters(p);
  assert.equal(p.target, targetKey(a));
  assert.equal(p.recipes[p.target].settings.method, "mean");
  assert.deepEqual(choice(p, a).links.flat, ["f"]);
  assert.equal(choice(p, a).confirmed, false);
  assert.equal(a.filterChoice.snapshot, undefined);
});

test("les profils historiques ne passent pas à un homonyme ou à une autre caméra", () => {
  const revision = filterChoice("Antlia Triband RGB Ultra");
  assert.equal(revision.record.revision, 2);
  const c = structuredClone(revision);
  c.record.revision = c.snapshot.definition.revision = 1;
  const keys = profileKeys(" ASI ", "Antlia Triband RGB Ultra", c.kind, c);
  const [legacy] = profileKeys("ASI", "Antlia Triband RGB Ultra", c.kind);
  assert.equal(legacy, 'hp.color.response.["asi","antlia triband rgb ultra","light-pollution"]');
  assert.equal(keys[1], legacy);
  const old = { ...c, snapshot: undefined, confirmed: true };
  assert.equal(profileKeys("ASI", c.raw, c.kind, old)[1], legacy);
  assert.equal(profileKeys("ASI", c.raw, c.kind, revision).length, 1);
  const data = new Map([[legacy, JSON.stringify({ name: "Historique" })]]);
  const storage = { getItem: (key) => data.get(key) ?? null };
  assert.equal(readProfile(storage, keys).name, "Historique");
  assert.equal(readProfile(storage, profileKeys("autre", c.raw, c.kind, c)), null);
  data.set(keys[0], "null");
  assert.equal(readProfile(storage, keys), null);
  assert.equal(readProfile(storage, [legacy]).name, "Historique");
  assert.equal(profileKeys("ASI", "SV220", narrow.kind, narrow).length, 1);
  assert.notDeepEqual(profileKeys("ASI", "SV220", narrow.kind, narrow), profileKeys("ASI", "SV220", wide.kind, wide));
  assert.equal(profileKeys("ASI", "L", c.kind, c).length, 1);
  assert.deepEqual(profileKeys(null, c.raw, c.kind, c), []);
});
