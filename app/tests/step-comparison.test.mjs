import assert from "node:assert/strict";
import test from "node:test";
import { comparisonPresentation } from "../src/ui/step-comparison.ts";

const initial = {title: "Retirer le gradient", state: "todo", appliedAvailable: false, previewEngine: null};

test("une étape sans aperçu demande d’attendre sa propre image", () => {
  assert.deepEqual(comparisonPresentation(initial), {
    labels: null, reason: "Disponible après l’aperçu", badge: null,
  });
  assert.equal(comparisonPresentation({...initial, appliedAvailable: true}).labels, null);
});

test("l’aperçu nomme le moteur et le résultat nomme l’étape", () => {
  const preview = comparisonPresentation({...initial, previewEngine: "GraXpert"});
  assert.deepEqual(preview.labels, ["Avant · Retirer le gradient", "Aperçu · GraXpert"]);
  assert.equal(preview.badge, "Aperçu · GraXpert");
  const applied = comparisonPresentation({...initial, state: "done", appliedAvailable: true});
  assert.deepEqual(applied.labels, ["Avant · Retirer le gradient", "Après · Retirer le gradient"]);
  assert.equal(applied.badge, null);
});

test("la comparaison personnalisée conserve l’étirement automatique comme référence", () => {
  assert.deepEqual(comparisonPresentation({
    ...initial, title: "Étirer", state: "done", appliedAvailable: true, stretchCustom: true,
  }).labels, ["Étirement automatique", "Étirement personnalisé"]);
});

test("la loupe et les vues de diagnostic peuvent expliquer une indisponibilité", () => {
  const state = comparisonPresentation({...initial, previewEngine: "HelloPhotons", unavailable: "Reviens à la vue Image pour comparer"});
  assert.equal(state.labels, null);
  assert.match(state.reason, /vue Image/);
});
