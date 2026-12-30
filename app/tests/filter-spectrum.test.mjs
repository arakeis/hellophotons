import assert from "node:assert/strict";
import test from "node:test";
import {
  gapLimit,
  maxBands,
  maxBytes,
  maxPoints,
  nearest,
  parseCurve,
  readBand,
  transmission,
  unknownSource,
  validSpectrum,
} from "../src/ui/filter-spectrum.ts";
import { selectFilter, validFilterChoice } from "../src/ui/filter-model.ts";
import { compactProject, restoreSpectra, restorePlan } from "../src/ui/stack-spectra.ts";
import { spectrumSummary } from "../src/ui/spectrum-editor.ts";

const band = (fields) => readBand({ label: "", center: "", width: "", low: "", high: "", ...fields });
const provenance = { ...unknownSource(), source: "Test & <source>", quality: "nominal", conditions: "f/4" };
const partial = band({ label: "Hα et [S II]", low: "650", high: "675" });
const curve = {
  points: [
    [400, 0],
    [500, 0.2],
    [500.02, 0.93],
    [510, 0],
  ],
  unit: "fraction",
  file: "exemple.csv",
  provenance: unknownSource(),
};
const spectrum = { bands: [partial, band({ label: "[O III]" })], provenance, curve };
const entry = {
  id: "user-9",
  revision: 3,
  model: "Essai",
  manufacturer: "",
  origin: "user",
  aliases: ["Roue 3"],
  physicalKind: "unknown",
  processingKind: "unknown",
  spectrum,
};

test("une fenêtre peut transmettre deux raies, avec bornes connues et FWHM inconnue", () => {
  assert.deepEqual(partial, { label: "Hα et [S II]", centerNm: null, fwhmNm: null, rangeNm: [650, 675] });
  assert.deepEqual(band({ center: "656,3", width: "3.5" }), { label: "", centerNm: 656.3, fwhmNm: 3.5, rangeNm: null });
  assert.equal(validSpectrum(spectrum), true);
  assert.equal(validSpectrum({ ...spectrum, bands: Array(maxBands + 1).fill(partial) }), false);
  assert.match(spectrumSummary(spectrum), /Test &amp; &lt;source&gt;/);
  for (const bad of [
    {},
    { low: "2" },
    { low: "2", high: "1" },
    { low: "2", high: "3", center: "4" },
    { center: "0" },
    { width: "-1" },
    { width: "NaN" },
    { center: "1", width: "2" },
    { center: "1e400" },
  ])
    assert.ok(band(bad).field);
});

test("CSV local, unité explicite et décimales indépendantes de la langue", () => {
  const csv = '\uFEFF"nm";"transmission"\r\n500,01;0,2\r\n500,02;0,9312';
  assert.deepEqual(parseCurve(csv, "fraction"), [
    [500.01, 0.2],
    [500.02, 0.9312],
  ]);
  assert.deepEqual(parseCurve(csv, "percent"), [
    [500.01, 0.2],
    [500.02, 0.9312],
  ]);
  assert.deepEqual(parseCurve("nm\ttransmission\n500,2\t100\n501\t1e-2", "percent"), [
    [500.2, 100],
    [501, 0.01],
  ]);
  assert.throws(() => parseCurve(csv, ""));
  assert.equal(transmission(curve, 1), 20);
  assert.equal(nearest(curve.points, 500.019), 2);
  assert.equal(
    gapLimit([
      [1, 0],
      [2, 1],
      [50, 1],
      [51, 0],
    ]),
    5,
  );
});

test("ordre, valeurs, doublons et colonnes en erreur à la ligne d’origine", () => {
  for (const r of [
    "500,1",
    "499,0",
    "501,NaN",
    "501,Infinity",
    "501,-1",
    "0,0",
    "501,1.1",
    "1e309,1",
    "501,",
    "501,0,1",
    "501,0x1",
  ])
    assert.throws(() => parseCurve("nm,transmission\n500,0\n\n" + r, "fraction"), /4 ·/);
  assert.throws(() => parseCurve("nm,r,g,b\n500,0,0,1\n501,0,1,1", "fraction"), /1 ·/);
  assert.throws(() => parseCurve("nm,transmission\n500,0\n501,101", "percent"), /3 ·/);
  assert.throws(() => parseCurve("nm,transmission\n500,0", "fraction"));
});

test("le pic le plus étroit reste au point d’origine même à la limite du fichier", () => {
  const text =
    "nm,transmission\n" +
    Array.from({ length: maxPoints }, (_, i) => 400 + i / 1000 + "," + (i === 9001 ? 1 : 0)).join("\n");
  const pts = parseCurve(text, "fraction");
  assert.equal(pts.length, maxPoints);
  assert.deepEqual(pts[9001], [409.001, 1]);
  assert.throws(() => parseCurve(text + "\n500,0", "fraction"));
  assert.throws(() => parseCurve(text + " ".repeat(maxBytes), "fraction"));
});

test("spectres gelés, sans copie des points par brute ni dépendance envers la bibliothèque", () => {
  const c = selectFilter("Roue 3", entry);
  const other = selectFilter("Roue 3", { ...entry, revision: 4, spectrum: { bands: spectrum.bands, provenance } });
  const frames = Array.from({ length: 200 }, (_, i) => ({ hash: String(i), filterChoice: c }));
  const p = {
    filterChoices: { ...Object.fromEntries(frames.map((f) => [f.hash, c])), other },
    reports: [
      { plan: { groups: [{ lights: frames, calibration: { flat: [frames[0]], bias: [], dark: [], darkFlat: [] } }] } },
    ],
  };
  const packed = JSON.stringify(compactProject(p));
  assert.equal(packed.match(/exemple.csv/g).length, 2);
  assert.deepEqual(c.snapshot.definition.spectrum, spectrum);
  const saved = JSON.parse(packed);
  assert.ok(restoreSpectra(saved, Object.values(saved.filterChoices)));
  const plan = saved.reports[0].plan;
  plan.groups[0].lights.shift();
  assert.ok(restorePlan(plan));
  assert.deepEqual(plan.groups[0].lights[100].filterChoice, c);
  assert.deepEqual(plan.groups[0].calibration.flat[0].filterChoice, c);
  assert.deepEqual(saved.filterChoices.other, other);
  assert.ok(validFilterChoice(saved.filterChoices[0]));
  saved.filterChoices[0].snapshot.definition.spectrum.curve.points[1][1] = 1.01;
  assert.equal(validFilterChoice(saved.filterChoices[0]), false);
  assert.equal(validFilterChoice(c), true);
  assert.equal(
    restoreSpectra({ filterSpectra: { "user-9:3": { ...spectrum, curve: { ...curve, points: [] } } } }, [c]),
    false,
  );
});

test("des fiches copiées peuvent diverger malgré le même identifiant et la même révision", () => {
  const withCurve = selectFilter("A", entry);
  const other = selectFilter("B", { ...entry, spectrum: { ...spectrum, curve: { ...curve, file: "autre.csv" } } });
  const blank = selectFilter("C", entry);
  delete blank.snapshot.definition.spectrum;
  for (const choices of [{ withCurve, other }, { blank, withCurve }, { withCurve, blank }]) {
    const saved = JSON.parse(JSON.stringify(compactProject({ filterChoices: choices, reports: [] })));
    assert.ok(restoreSpectra(saved, Object.values(saved.filterChoices)));
    assert.deepEqual(saved.filterChoices, choices);
  }
});
