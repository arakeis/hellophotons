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
  assert.match(form.html(), /FWHM 3 ± 1 nm/);
  c.snapshot.definition.sourceUrls = ["file:///tmp/unsafe"];
  assert.equal(validFilterChoice(c), false);
  c.snapshot.definition.sourceUrls = [];
  c.snapshot.version++;
  assert.equal(validFilterChoice(c), false);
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
  const c = filterChoice("Antlia Triband RGB Ultra");
  const keys = profileKeys(" ASI ", "Antlia Triband RGB Ultra", c.kind, c);
  const [legacy] = profileKeys("ASI", "Antlia Triband RGB Ultra", c.kind);
  assert.equal(legacy, 'hp.color.response.["asi","antlia triband rgb ultra","light-pollution"]');
  assert.equal(keys[1], legacy);
  const old = { ...c, snapshot: undefined, confirmed: true };
  assert.equal(profileKeys("ASI", c.raw, c.kind, old)[1], legacy);
  const revision = structuredClone(c);
  revision.record.revision = revision.snapshot.definition.revision = 2;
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
