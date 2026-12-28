import test from "node:test";
import assert from "node:assert/strict";
import { adjustStretch } from "../src/ui/stretch-adjustment.ts";

const initial = {
  linked: true, b: 3.5, lp: 0, hp: 1, extra: [], target: .22,
  channels: [.001037, 0, .000722].map(black => ({ black, sp: .000237, stretch: 6.376 })),
};

test("GHS · un canal au noir retrouve sa valeur après un aller-retour, même après navigation", () => {
  const draft = structuredClone(initial);
  adjustStretch(draft, initial, "black", .0009, 0, .02, .0001);
  assert.ok(Math.abs(draft.channels[0].black - .000937) < 1e-14);
  assert.equal(draft.channels[1].black, 0);
  assert.ok(Math.abs(draft.channels[2].black - .000622) < 1e-14);
  const resumed = structuredClone({ draft, initial });
  adjustStretch(resumed.draft, resumed.initial, "black", .001, 0, .02, .0001);
  assert.deepEqual(resumed.draft, initial);
});

test("GHS · le seuil haut ne fait pas dériver les autres canaux", () => {
  const origin = structuredClone(initial);
  origin.channels[2].black = .98999;
  const draft = structuredClone(origin);
  adjustStretch(draft, origin, "black", .0011, 0, .02, .0001);
  assert.equal(draft.channels[2].black, .99);
  adjustStretch(draft, origin, "black", .001, 0, .02, .0001);
  assert.deepEqual(draft, origin);
});

test("GHS · pas entiers sans perte des décimales du moteur sur les six réglages", () => {
  for (const [key, min, max, step, start, next] of [
    ["stretch", 0, 12, .05, 6.4, 6.45], ["sp", 0, .02, .0001, .0002, .0003],
    ["black", 0, .02, .0001, .001, .0011], ["b", -3, 15, .5, 3.5, 3],
    ["lp", 0, .02, .0001, 0, .0001], ["hp", 0, 1, .01, 1, .99],
  ]) {
    const draft = structuredClone(initial);
    const value = p => p[key] ?? p.channels[0][key];
    adjustStretch(draft, initial, key, next, min, max, step);
    assert.ok(Math.abs(value(draft) - value(initial) - (next - start)) < 1e-14, key);
    adjustStretch(draft, initial, key, start, min, max, step);
    assert.deepEqual(draft, initial, key);
  }
});
