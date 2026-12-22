import assert from "node:assert/strict";
import test from "node:test";
import { opticsWarningHtml, savedOpticsWarning } from "../src/ui/optics-warning.ts";

test("l’alerte est informative, sans dialogue, bouton obligatoire ou contrôle désactivé", () => {
  const html = opticsWarningHtml(true);
  assert.match(html, /role="status"/);
  assert.match(html, /tu peux appliquer le résultat et continuer/);
  assert.doesNotMatch(html, /dialog|disabled|<button|aria-modal/);
  assert.equal(opticsWarningHtml(false), "");
});
test("la dernière application conserve son alerte et une application saine l’efface", () => {
  const history = [{ step: 11, params: { backgroundWarning: true } }];
  assert.equal(savedOpticsWarning(history, 11), true);
  assert.equal(savedOpticsWarning(history, 5), false);
  history.push({ step: 11, params: { backgroundWarning: false } });
  assert.equal(savedOpticsWarning(history, 11), false);
});
