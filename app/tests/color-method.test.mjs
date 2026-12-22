import assert from "node:assert/strict";
import test from "node:test";
import { appliedColor, colorLabels } from "../src/ui/color-method.ts";

test("Gaia reste sélectionné après application et seule l’ancienne méthode propose le blanc solaire", () => {
  const history = [{step: 4, action: "applied", params: {method: "gaia"}}];
  assert.equal(appliedColor(history), "legacy-gaia");
  assert.match(colorLabels(appliedColor(history), false)[1], /Gaia/);
  assert.match(colorLabels(appliedColor(history), true)[1], /Aperçu de l’équilibrage/);
  for (const extra of [{gaiaSolar: {slope: 0.53}}, {responseProfile: {name: "Caméra"}}]) {
    const next = {step: 4, action: "applied", params: {method: "gaia", ...extra}};
    assert.equal(appliedColor([...history, next]), "gaia");
  }
  history.push({step: 4, action: "applied", params: {method: "stars"}});
  assert.equal(appliedColor(history), "integrated");
  assert.match(colorLabels(appliedColor(history), false)[1], /Après l’équilibrage/);
  assert.equal(appliedColor([...history, {step: 4, action: "skipped"}]), null);
});
