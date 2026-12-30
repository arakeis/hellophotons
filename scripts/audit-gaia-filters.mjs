// Diagnostic en mémoire du ticket #12. Aucune écriture dans les projets ni dans la bibliothèque.
import assert from "node:assert/strict";
import { filterCatalogue, filterChoice, selectFilter, validFilterChoice } from "../app/src/ui/filter-model.ts";
import { profileKeys } from "../app/src/ui/filter-profile.ts";
import { unknownSource } from "../app/src/ui/filter-spectrum.ts";
import { reportFilterChoice } from "../app/src/ui/stack-model.ts";

const counts = new Map();
for (const record of filterCatalogue) {
  const { kind } = selectFilter(record.model, record);
  counts.set(kind, (counts.get(kind) ?? 0) + 1);
}
console.log("Catégories de traitement", Object.fromEntries(counts));
console.log("Courbes intégrées", filterCatalogue.filter(r => r.transmissionCurve != null).length);
const luc = filterChoice("Antlia Tri-Band");
console.log("Nom brut", luc.snapshot.status, luc.kind);
for (const r of filterCatalogue.filter(r => r.id.startsWith("antlia-triband-"))) {
  console.log(r.id, selectFilter(luc.raw, r).kind, r.passbands.map(b => b.fwhmNm));
}

// Deux copies d'une même fiche ont évolué indépendamment sur deux machines.
const sample = peak => selectFilter("Roue 3", {
  origin: "user", manufacturer: "", model: "Audit", id: "user-audit", revision: 3,
  aliases: ["Roue 3"], physicalKind: "uv-ir", processingKind: "uv-ir",
  spectrum: {
    bands: [], provenance: unknownSource(),
    curve: {
      file: "audit.csv", unit: "fraction", provenance: unknownSource(),
      points: [[400, 0], [500, peak], [600, 0.9], [700, 0]],
    },
  },
});
const a = sample(0.9), b = sample(0.2);
assert.ok(validFilterChoice(a) && validFilterChoice(b));
assert.notDeepEqual(a.snapshot.definition.spectrum, b.snapshot.definition.spectrum);
const key = c => profileKeys("Caméra", c.raw, c.kind, c)[0];
assert.ok(key(a) && key(b));
console.log("Même clé de rappel du profil", key(a) === key(b));
for (const pair of [[a, a], [a, b], [b, a]]) {
  const lights = pair.map((filterChoice, hash) => ({ hash: String(hash), filterChoice }));
  const report = { preparation: { frames: lights }, plan: { groups: [{ lights }] } };
  const proposal = reportFilterChoice({}, report);
  const peak = c => c?.snapshot.definition.spectrum.curve.points[1][1];
  console.log("Transmissions à 500 nm", pair.map(peak), "proposition du bilan", peak(proposal) ?? "aucune");
}
