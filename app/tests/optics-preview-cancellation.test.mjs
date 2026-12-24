import test from "node:test";
import assert from "node:assert/strict";
import { OpticsPreviewCancellation } from "../src/ui/optics-preview-cancellation.ts";

test("une sortie immédiate attend que le moteur ait enregistré le calcul", async () => {
  let sent = 0;
  let reply;
  const cancellation = new OpticsPreviewCancellation(() => {
    sent++;
    return new Promise(resolve => { reply = resolve; });
  });
  cancellation.stop();
  assert.equal(sent, 0);
  assert.equal(cancellation.stopping, true);
  cancellation.started();
  cancellation.started();
  cancellation.stop();
  assert.equal(sent, 1);
  let drained = false;
  const done = cancellation.finished().then(() => { drained = true; });
  await Promise.resolve();
  assert.equal(drained, false);
  reply(true);
  await done;
  assert.equal(drained, true);
});

test("une sortie après la fin du calcul ne cible pas le travail suivant", async () => {
  let sent = 0;
  const cancellation = new OpticsPreviewCancellation(async () => { sent++; return true; });
  cancellation.started();
  await cancellation.finished();
  cancellation.stop();
  assert.equal(sent, 0);
});

test("un calcul refusé avant le premier retour n’envoie aucune annulation", async () => {
  let sent = 0;
  const cancellation = new OpticsPreviewCancellation(async () => { sent++; return true; });
  cancellation.stop();
  await cancellation.finished();
  cancellation.started();
  assert.equal(sent, 0);
});
