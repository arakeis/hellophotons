import assert from "node:assert/strict";
import test from "node:test";
import { OperationProgress } from "../src/ui/operation-progress.ts";

test("l’aperçu sans mesure reste indéterminé, puis accepte une progression réelle", () => {
  const progress = new OperationProgress();
  const job = progress.start("preview");
  assert.equal(progress.kind, "preview");
  assert.equal(progress.value, null);
  progress.report(0.43, job);
  assert.equal(progress.value, 0.43);
});

test("les valeurs réelles sont bornées et ne reculent pas", () => {
  const progress = new OperationProgress();
  progress.start("apply");
  assert.equal(progress.value, null);
  for (const value of [0.6, 0.1, NaN, Infinity, -2]) progress.report(value);
  assert.equal(progress.value, 0.6);
  progress.report(2);
  assert.equal(progress.value, 1);
});

test("un ancien aperçu ne peut ni modifier ni arrêter le traitement suivant", () => {
  const progress = new OperationProgress();
  const old = progress.start("preview");
  const current = progress.start("apply");
  progress.report(0.2, current);
  progress.report(1, old);
  progress.finish(old);
  assert.equal(progress.kind, "apply");
  assert.equal(progress.value, 0.2);
  progress.finish(current);
  progress.report(1, current);
  assert.equal(progress.kind, null);
  assert.equal(progress.value, null);
});

test("le passage du téléchargement mesuré à ASTAP réinitialise la mesure", () => {
  const progress = new OperationProgress();
  const job = progress.start("apply");
  progress.report(1, job);
  progress.report(null, job);
  assert.equal(progress.value, null);
  const next = progress.start("preview");
  progress.report(0.35, next);
  progress.report(null, job);
  assert.equal(progress.value, 0.35);
});
