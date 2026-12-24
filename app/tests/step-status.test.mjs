import assert from "node:assert/strict";
import test from "node:test";
import { appliedStarEngine, sameSettings, stepStatus } from "../src/ui/step-status.ts";

const initial = {
  applied: false, skipped: false, pending: true, previewRequested: false, changed: false,
  running: false, cancellable: true, canModify: false, canSkip: true, state: "reco", label: "Appliquer",
  engine: "HelloPhotons", previewReady: true, inLoupe: false, exportPreview: false,
  condition: "normal", previewWork: false, recorded: false, settings: "", historyLabel: "", recomputes: false,
};

test("un aperçu automatique laisse l’étape à faire sans ouvrir la confirmation", () => {
  const state = stepStatus(initial);
  assert.equal(state.hasDraft, false);
  assert.equal(state.right, "skip");
  assert.equal(state.message, "");
  assert.equal(state.title, "Aperçu · HelloPhotons");
  assert.equal(stepStatus({...initial, previewRequested: true}).hasDraft, true);
});

test("une étape appliquée propose Modifier, puis Annuler les modifications et une suite grise", () => {
  const applied = {...initial, applied: true, canModify: true, canSkip: false, pending: false};
  assert.equal(stepStatus(applied).right, "modify");
  assert.equal(stepStatus(applied).nextPrimary, true);
  assert.equal(stepStatus({...applied, condition: "measuring"}).title, "Résultat appliqué · HelloPhotons");
  const draft = stepStatus({...applied, changed: true, pending: true});
  assert.equal(draft.right, "discard");
  assert.equal(draft.nextPrimary, false);
  assert.match(draft.message, /dernier résultat appliqué/);
  const running = stepStatus({...applied, running: true, changed: true});
  assert.equal(running.right, "cancel");
  assert.equal(running.message, "");
  assert.equal(stepStatus({...applied, running: true, cancellable: false}).right, null);
});

test("la comparaison porte sur les valeurs, indépendamment de l’ordre des clés", () => {
  const proposed = { engine: "integrated", options: { intensity: 40, preserve: true } };
  const draft = { options: { preserve: true, intensity: 40 }, engine: "integrated" };
  assert.equal(sameSettings(proposed, draft), true);
  draft.options.intensity = 55;
  assert.equal(sameSettings(proposed, draft), false);
  draft.options.intensity = 40;
  assert.equal(sameSettings(proposed, draft), true);
});

test("l’étape étoiles retrouve le moteur du traitement enregistré", () => {
  const history = [
    {step: 8, action: "applied", params: {engine: "sxt"}},
    {step: 8, action: "applied", params: {engine: "starnet"}},
    {step: 9, action: "applied", params: {engine: "sxt"}},
  ];
  assert.equal(appliedStarEngine(history), "starnet");
});

test("l’aperçu optique automatique laisse Passer accessible", () => {
  const running = stepStatus({...initial, running: true, canSkip: true});
  assert.equal(running.right, "skip");
  assert.equal(running.hasDraft, false);
  assert.equal(running.nextPrimary, false);
});
