import assert from "node:assert/strict";
import test from "node:test";
import { completedTransition, nextPendingStep, stepNumber } from "../src/ui/step-navigation.ts";

const step = (number, state = "todo", level = "available") => ({
  number, state, advice: {level}, name: `Étape ${number}`,
});

test("L’étape ByeByeDonut est proposée entre le recadrage et les aberrations, sans changer les identifiants", () => {
  const steps = [step(2, "skipped"), step(3), step(11), step(12)];
  assert.equal(completedTransition(steps, 2).next.number, 12);
  assert.equal(stepNumber(12), "2 bis");
  assert.equal(stepNumber(11), "2 ter");
  for (const state of ["done", "skipped"]) {
    steps[3].state = state;
    assert.equal(completedTransition(steps, 12).next.number, 11);
    assert.equal(completedTransition(steps, 12).automatic, state === "skipped");
  }
  steps[3] = step(12, "todo", "unavailable");
  assert.equal(nextPendingStep(steps, 2).number, 11);
});

test("la transition suit l’ordre du parcours, y compris les aberrations après le recadrage", () => {
  const steps = [step(1, "done"), step(2, "done"), step(3), step(11)];
  assert.equal(completedTransition(steps, 2).next.number, 11);
  steps[3].state = "done";
  assert.equal(completedTransition(steps, 11).next.number, 3);
});

test("les traitements réussis et réappliqués restent visibles avec une suite disponible", () => {
  for (const number of [1, 2, 3, 4, 5, 6, 7, 8, 9, 11]) {
    const steps = [step(number, "done"), step(10)];
    assert.equal(completedTransition(steps, number).next.number, 10);
    assert.equal(completedTransition(steps, number).completed.state, "done");
    assert.equal(completedTransition(steps, number).automatic, number === 1);
  }
});

test("les étapes terminées, passées et indisponibles ne sont pas proposées", () => {
  const steps = [step(4, "done"), step(5, "skipped"), step(6, "todo", "unavailable"), step(7, "done"), step(9)];
  assert.equal(completedTransition(steps, 4).next.number, 9);
  assert.equal(nextPendingStep(steps, 4).number, 9);
});

test("Passer l’étirement ouvre la séparation ou la finition si aucun moteur n’est disponible", () => {
  for (const [level, next] of [["available", 8], ["unavailable", 9]]) {
    const steps = [step(7, "skipped"), step(8, "todo", level), step(9), step(10)];
    const transition = completedTransition(steps, 7);
    assert.equal(transition.automatic, true);
    assert.equal(transition.next.number, next);
    assert.equal(nextPendingStep(steps, 7).number, next);
    steps[1].state = "skipped";
    assert.equal(nextPendingStep(steps, 8).number, 9);
  }
});

test("aucune transition après un aperçu, un échec ou la dernière étape", () => {
  assert.equal(completedTransition([step(3, "todo"), step(4)], 3), null);
  assert.equal(completedTransition([step(10, "done")], 10), null);
  assert.equal(completedTransition([step(9, "done"), step(10, "todo", "unavailable")], 9), null);
  assert.equal(completedTransition([step(4)], 3), null);
});

test("l’identification et Passer avancent seules en conservant leur état propre", () => {
  assert.equal(completedTransition([step(1, "done"), step(2)], 1).automatic, true);
  const skipped = completedTransition([step(5, "skipped"), step(6)], 5);
  assert.equal(skipped.automatic, true);
  assert.equal(skipped.completed.state, "skipped");
});
