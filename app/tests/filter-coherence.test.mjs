import assert from "node:assert/strict";
import test from "node:test";
import { filterChoice, sameFilterChoice, selectFilter, validFilterChoice } from "../src/ui/filter-model.ts";
import { profileKeys, readProfile } from "../src/ui/filter-profile.ts";
import { unknownSource } from "../src/ui/filter-spectrum.ts";
import { choice, emptyProject, handoffFilterChoice, reportFilterChoice, sameOptics } from "../src/ui/stack-model.ts";
import { compactPlan, restorePlan } from "../src/ui/stack-spectra.ts";
import { assignFilter } from "../src/ui/stack-summary.ts";

const sample = () => selectFilter("Roue 3", {
  origin: "user", manufacturer: "", model: "Essai", id: "user-test", revision: 3,
  aliases: ["Roue 3"], physicalKind: "uv-ir", processingKind: "uv-ir",
  spectrum: {
    bands: [], provenance: unknownSource(),
    curve: {
      file: "mesure.csv", unit: "fraction", provenance: unknownSource(),
      points: [[400, 0], [500, 0.9], [600, 0.9], [700, 0]],
    },
  },
});
const keys = c => profileKeys("Caméra", c.raw, c.kind, c);
const light = (filterChoice, hash = "a") => ({ hash, kind: "light", filter: "Roue 3", filterChoice });
const report = choices => {
  const lights = choices.map((c, i) => light(c, String(i)));
  const plan = compactPlan({ groups: lights.map(f => ({
    lights: [f], calibration: { flat: [], bias: [], dark: [], darkFlat: [] },
  })) });
  const loaded = JSON.parse(JSON.stringify(plan));
  assert.ok(restorePlan(loaded));
  return { preparation: { frames: lights }, plan: loaded };
};

test("même révision, spectres divergents : aucun choix implicite, même après compactage", () => {
  const a = sample(), p = emptyProject();
  for (const change of [
    d => d.spectrum.curve.points[1][1] = 0.2,
    d => d.spectrum.curve.unit = "percent",
    d => d.spectrum.curve.provenance.conditions = "f/2",
    d => d.spectrum.provenance.source = "Autre mesure",
    d => d.spectrum.bands.push({ label: "R", centerNm: 620, fwhmNm: 30, rangeNm: null }),
    d => delete d.spectrum.curve,
    d => delete d.spectrum,
  ]) {
    const b = sample();
    change(b.snapshot.definition);
    assert.ok(validFilterChoice(b));
    assert.equal(sameFilterChoice(a, b), false);
    assert.equal(sameOptics(light(a), light(b)), false);
    assert.notEqual(keys(a)[0], keys(b)[0]);
    for (const pair of [[a, b], [b, a]]) {
      const r = report(pair);
      assert.equal(reportFilterChoice(p, r), undefined);
      const c = handoffFilterChoice(p, r);
      assert.ok(validFilterChoice(c));
      assert.equal(c.kind, "unknown");
      assert.equal(c.confirmed, false);
      assert.equal(c.raw, "Roue 3");
      assert.equal(c.snapshot.status, "ambiguous");
      assert.equal(c.snapshot.definition, undefined);
    }
  }
});

test("les champs JSON peuvent changer d’ordre et des alias différents désigner la même fiche", () => {
  const a = sample(), b = sample();
  const reverse = obj => Object.fromEntries(Object.entries(obj).reverse());
  b.snapshot.definition = reverse(b.snapshot.definition);
  b.snapshot.definition.spectrum.curve = reverse(b.snapshot.definition.spectrum.curve);
  assert.equal(sameFilterChoice(a, b), true);
  assert.deepEqual(keys(a), keys(b));
  const packed = compactPlan({ groups: [{ lights: [light(a), light(b, "b")],
    calibration: { flat: [], bias: [], dark: [], darkFlat: [] } }] });
  assert.ok(packed.groups[0].lights.every(f => !f.filterChoice.snapshot.definition.spectrum));
  assert.equal(Object.keys(packed.groups[0].calibration.filterSpectra).length, 1);
  b.raw = "Filtre 3";
  assert.equal(sameOptics(light(a), light(b)), true);
  assert.deepEqual(handoffFilterChoice(emptyProject(), report([a, b])), a);
  const saved = report([a, b]);
  saved.plan.groups[1].lights[0].hash = "absente";
  assert.equal(reportFilterChoice({ filterChoices: { "1": a } }, saved), undefined);
});

test("la modification des points invalide la confirmation des flats sans effacer les liens", () => {
  const a = sample(), b = sample();
  b.snapshot.definition.spectrum.curve.points[1][1] = 0.2;
  const f = light(a), flat = { ...light(a, "b"), kind: "flat" };
  const p = { ...emptyProject(), frames: [f, flat] };
  const confirm = () => Object.assign(choice(p, f), { confirmed: true, auto: true, links: { flat: ["b"] } });
  confirm();
  assignFilter(p, [flat], b);
  assert.equal(choice(p, f).confirmed, false);
  assert.equal(sameOptics(f, flat), false);
  confirm();
  assignFilter(p, [f], b);
  assert.equal(choice(p, f).confirmed, false);
  assert.deepEqual(choice(p, f).links.flat, ["b"]);
  assert.equal(sameOptics(f, flat), true);
});

test("un profil retiré en v2 ne réapparaît pas sur une fiche archivée", () => {
  const archived = filterChoice("IDAS NBZ");
  archived.record.revision = archived.snapshot.definition.revision = 1;
  const [v3, legacy] = keys(archived);
  const [v2] = keys({ ...archived, snapshot: undefined });
  const saved = new Map([[legacy, '{"name":"ancien"}'], [v2, "null"]]);
  const storage = { getItem: key => saved.get(key) ?? null };
  assert.equal(readProfile(storage, keys(archived)), null);
  saved.set(v3, '{"name":"actuel"}');
  assert.equal(readProfile(storage, keys(archived)).name, "actuel");
});

test("le rappel d’un profil personnel exige le contenu exact et ignore une clé v2 non vérifiable", () => {
  const a = sample(), b = sample();
  b.snapshot.definition.spectrum.curve.points[1][1] = 0.2;
  const old = 'hp.color.response.v2.["caméra","roue 3","roue 3","uv-ir","user-test",3]';
  const saved = new Map([[old, '{"name":"ancien"}'], [keys(a)[0], '{"name":"A"}']]);
  const storage = { getItem: key => saved.get(key) ?? null };
  assert.equal(readProfile(storage, keys(a)).name, "A");
  assert.equal(readProfile(storage, keys(b)), null);
  assert.equal(saved.has(old), true);
  const large = sample();
  large.snapshot.definition.spectrum.curve.points = Array.from({ length: 20_000 }, (_, i) => [400 + i / 100, 0.7]);
  const [before] = keys(large);
  assert.ok(before.length < 200);
  large.snapshot.definition.spectrum.curve.points.at(-1)[1] = 0.71;
  assert.notEqual(keys(large)[0], before);
  const builtin = filterChoice("ZWO UV/IR Cut");
  const other = structuredClone(builtin);
  other.snapshot.definition.passbands = [{ lines: "R", centerNm: 620, fwhmNm: 30, toleranceNm: null, rangeNm: null }];
  assert.equal(sameOptics(light(builtin), light(other)), false);
  assert.notEqual(keys(builtin)[0], keys(other)[0]);
});
