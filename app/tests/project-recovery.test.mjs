import test from "node:test";
import assert from "node:assert/strict";
import { ProjectRecovery, workState } from "../src/ui/project-recovery.ts";

const project = {name: "M51", revision: 1, history: [1], identity: null, sky: null};
const view = {
  fitted: true, center: [50, 50], scale: 1, split: null, raw: false, step: 1,
  starsAmount: 100, starsSize: 100, starsV2: {brightness: 100, saturation: 100},
  stackOrigin: null, export: {jpegQuality: 90}, drafts: [],
};

test("ouvrir, zoomer, déplacer, comparer ou consulter une autre étape ne crée aucun secours", async () => {
  const clean = workState(project, view);
  const recovery = new ProjectRecovery();
  for (const change of [{}, {fitted:false,scale:2}, {center:[0,80]}, {split:0.5}, {raw:true}, {step:5}]) {
    const current = workState(project, {...view, ...change});
    assert.equal(current, clean);
    await recovery.backup(current, clean, assert.fail, assert.fail);
  }
});

test("l’historique, l’identité et les réglages non appliqués comptent indépendamment de la vue", () => {
  const clean = workState(project, view);
  for (const change of [{revision:2}, {history:[1,2]}, {identity:{name:"M51"}}, {sky:{solved:true}}]) {
    assert.notEqual(workState({...project,...change}, view), clean);
  }
  for (const change of [{drafts:[{step:3}]}, {starsSize:80}, {starsAmount:70}, {starsV2:{brightness:40}},
    {stackOrigin:{hash:"abc"}}, {export:{jpegQuality:70}}]) {
    assert.notEqual(workState(project, {...view,...change}), clean);
  }
});

test("un échec signale le dernier succès et autorise une nouvelle tentative du même état", async () => {
  const recovery = new ProjectRecovery();
  const failures = [];
  const fail = async () => { throw Error("disque plein"); };
  const report = (error, last) => failures.push([error.message, last]);
  await recovery.backup("a", "", fail, report);
  assert.deepEqual(failures, [["disque plein", undefined]]);
  await recovery.backup("a", "", async id => { assert.equal(id, null); return "A"; }, assert.fail);
  await recovery.backup("a", "", assert.fail, assert.fail);
  await recovery.backup("b", "", fail, report);
  assert.ok(failures[1][1] > 0);
  await recovery.backup("b", "", async id => { assert.equal(id, "A"); return id; }, assert.fail);
  await recovery.backup("b", "", assert.fail, assert.fail);
});

test("le nettoyage attend la dernière écriture et ne touche pas une copie différée", async () => {
  const recovery = new ProjectRecovery();
  const removed = [], remove = async id => { removed.push(id); };
  const gate = Promise.withResolvers();
  const saving = recovery.backup("a", "", () => gate.promise, assert.fail);
  await recovery.backup("b", "", assert.fail, assert.fail);
  const opening = recovery.replace(remove);
  await Promise.resolve();
  assert.deepEqual(removed, []);
  gate.resolve("A");
  await Promise.all([saving, opening]);
  assert.deepEqual(removed, ["A"]);
  await recovery.backup("a", "a", assert.fail, assert.fail);
  await recovery.backup("b", "a", async id => { assert.equal(id, null); return "B"; }, assert.fail);
  await recovery.replace(remove, {id:"C", name:"M51", modified:123});
  recovery.restored("b");
  assert.equal(recovery.title, "M51");
  assert.deepEqual(removed, ["A", "B"]);
  // La reprise reste à enregistrer, sa première échéance ne réécrit rien.
  await recovery.backup("b", "", assert.fail, assert.fail);
  await recovery.backup("c", "", async id => { assert.equal(id, "C"); return id; }, assert.fail);
  await recovery.replace(remove);
  await recovery.replace(remove);
  assert.deepEqual(removed, ["A", "B", "C"]);
});
