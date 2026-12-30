import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { runInNewContext } from "node:vm";
import test from "node:test";
import { translator } from "../src/i18n/index.ts";

const source = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
const start = source.indexOf("async function saveVariant(");
const end = source.indexOf("async function restoreStarPreview", start);
assert.ok(start >= 0 && end > start);
const implementation = stripTypeScriptTypes(source.slice(start, end));

test("l'échec de la copie de sécurité ne prétend pas qu'une sauvegarde existe", async () => {
  for (const language of ["fr", "en"]) {
    for (const failedCall of [1, 2]) {
      const { t: translate } = translator(language);
      const messages = [], recent = [], calls = [];
      const context = {
        busy: false, current: 3, workspace: () => ({}),
        async invoke(command, args) {
          calls.push({ command, args });
          if (calls.length === failedCall) throw new Error("Disk full");
        },
        addRecent: path => recent.push(path),
        t: (key, args) => { messages.push(key); return translate(key, args); },
        setNote: () => {}, errorText: error => error.message,
      };
      const save = runInNewContext(implementation + "\nsaveVariant", context);
      assert.equal(await save(3, "variant.hellophotons", "backup.hellophotons", true), false);
      assert.equal(context.busy, false);
      assert.deepEqual(messages, [failedCall === 1 ? "ui.app.variantBackupFailed" : "ui.app.variantBackup"]);
      assert.deepEqual(recent, failedCall === 1 ? [] : ["backup.hellophotons"]);
      assert.equal(calls.length, failedCall);
    }
  }
});

test("la variante sans rejeu annonce que les étapes attendent encore un traitement", () => {
  const { t } = translator("en");
  assert.match(t("ui.app.variantConfirmation", { outcome: t("ui.app.doneAgain"), steps: "Crop" }), /will need to be redone/);
  assert.match(t("ui.app.variantConfirmation", { outcome: t("ui.app.recalculated"), steps: "Crop" }), /will be recalculated/);
});

test("changer de filtre après traitement passe par la variante sans rejeu et respecte l’annulation", async () => {
  const { sameFilterChoice } = await import("../src/ui/filter-model.ts");
  const { variantPlan } = await import("../src/ui/variant-plan.ts");
  const body = source.slice(source.indexOf("async function confirmIdentity("), source.indexOf("async function skipStep("));
  const history = [1, 1, 2, 4].map(step => ({ step, action: "applied" }));
  const original = { name: "Ancien", raw: "Roue", confirmed: true, kind: "broadband" };
  const draft = { filterChoice: { ...original, name: "Nouveau" } };
  const calls = [];
  let proceed = false;
  const context = {
    project: { identity: { filterChoice: original }, history, restorable: [1, 2, 3] },
    panel: { startCalculation() {} }, busy: false, sameFilterChoice, variantPlan, t: key => key,
    async createVariant(step, replay = false) { calls.push([step, replay]); return proceed; },
    async invoke(command) { calls.push(command); },
    setProject() {}, async completeStep() {},
  };
  const confirm = runInNewContext(stripTypeScriptTypes(body) + "\nconfirmIdentity", context);
  assert.deepEqual(variantPlan(history, [1, 2, 3], 1), { index: 2, redo: [2, 4] });
  await confirm(draft);
  assert.deepEqual(calls, [[1, false]]);
  proceed = true;
  await confirm(draft);
  assert.deepEqual(calls.splice(1), [[1, false], "confirm_identification"]);
  context.project.restorable = [];
  await confirm(draft);
  assert.equal(context.panel.error, "steps.filter.noVariant");
  assert.equal(calls.length, 1);
  await confirm(context.project.identity);
  assert.equal(calls.at(-1), "confirm_identification");
});
