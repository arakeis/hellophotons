import assert from "node:assert/strict";
import test from "node:test";
import { nativeTranslator } from "../src/i18n/native.ts";

test("l'historique traduit les noms connus du catalogue sans modifier la recette", () => {
  const params = Object.freeze({ object: "Grand Nuage de Magellan", objectKind: "galaxy", imageType: "osc" });
  const entry = { step: 1, action: "applied", process: "identify", label: "Identification · Grand Nuage de Magellan", params };
  const english = nativeTranslator("en").history(entry);
  assert.match(english.text, /Large Magellanic Cloud/);
  assert.ok(!english.text.includes("Grand Nuage"));
  assert.equal(english.detail, entry.label);
  assert.equal(nativeTranslator("fr").history(entry).text, entry.label);
  assert.equal(params.object, "Grand Nuage de Magellan");
  const custom = nativeTranslator("en").history({ ...entry, params: { ...params, object: "My own target" } });
  assert.match(custom.text, /My own target/);
});
