import assert from "node:assert/strict";
import test from "node:test";
import { bindStarControls } from "../src/ui/star-controls.ts";

function form() {
  const amount = new EventTarget();
  const size = new EventTarget();
  const outputs = { amount: { textContent: "100 %" }, size: { textContent: "100 %" } };
  const fields = { "#stars-amount": amount, "#stars-size": size,
    "output[for=stars-amount]": outputs.amount, "output[for=stars-size]": outputs.size };
  return { amount, size, outputs, root: { querySelector: selector => fields[selector] ?? null } };
}

test("quantité et taille déclenchent un aperçu avec les réglages réellement choisis", () => {
  const { root, amount, size, outputs } = form();
  const settings = { starsAmount: 100, starsSize: 100 };
  const previews = [];
  bindStarControls(root, settings, () => previews.push({ ...settings }));
  amount.valueAsNumber = 63;
  amount.dispatchEvent(new Event("input"));
  size.valueAsNumber = 66;
  size.dispatchEvent(new Event("input"));
  assert.deepEqual(previews, [{ starsAmount: 63, starsSize: 100 }, { starsAmount: 63, starsSize: 66 }]);
  assert.equal(outputs.amount.textContent, "63 %");
  assert.equal(outputs.size.textContent, "66 %");
});

test("sans séparation, les curseurs absents ne demandent aucun aperçu", () => {
  let requested = false;
  bindStarControls({ querySelector: () => null }, { starsAmount: 100, starsSize: 100 }, () => requested = true);
  assert.equal(requested, false);
});

test("la luminosité et la saturation partagent la recette des deux vues", () => {
  const settings = { starsAmount: 50, starsSize: 85, starsV2: null };
  const previews = [];
  for (const [key, value] of [["brightness", 115], ["saturation", 78]]) {
    const input = new EventTarget();
    bindStarControls({querySelector: selector => selector === "#stars-" + key ? input : null},
      settings, () => previews.push({...settings}));
    input.valueAsNumber = value;
    input.dispatchEvent(new Event("input"));
  }
  assert.deepEqual(previews[0].starsV2, {brightness:115, saturation:100});
  assert.deepEqual(previews[1], {starsAmount:50, starsSize:85, starsV2:{brightness:115,saturation:78}});
});
