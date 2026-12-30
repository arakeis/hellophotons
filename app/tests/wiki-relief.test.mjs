import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { objects, isRelief } from "../src/wiki/relief/objects.ts";
import { createModel } from "../src/wiki/relief/model.ts";

const ids = ["m104-sombrero", "tete-de-cheval", "m24", "m46", "m57", "ngc6888", "ngc2359", "ngc6302"];
const read = path => readFileSync(new URL(path, import.meta.url));

test("les huit schémas ont une fiche, des textes bilingues et une photo locale créditée", () => {
  assert.deepEqual(Object.keys(objects).sort(), [...ids].sort());
  assert.equal(isRelief("m31"), false);
  assert.equal(isRelief("constructor"), false);
  for (const [lang, root] of [["fr", "wiki"], ["en", "wiki-en"]]) {
    const labels = JSON.parse(read(`../src/wiki/relief/${lang}.json`));
    for (const id of ids) {
      assert.ok(isRelief(id));
      assert.match(read(`../${root}/objets/${id}.md`).toString(), /rubrique: Objets/);
      for (const key of ["question", "first", "second", "start", "end", "caption"]) {
        assert.ok(labels[id][key].trim(), id);
      }
      const rootPhoto = id === "m104-sombrero" || id === "tete-de-cheval" ? "public/welcome" : "src/wiki/relief";
      assert.equal(read(`../${rootPhoto}/${id}.jpg`).readUInt16BE(), 0xffd8);
      assert.ok(objects[id].credit && objects[id].url.startsWith("https://"));
    }
  }
});

test("chaque projection bouge et revient aux mêmes coordonnées sans dérive", t => {
  globalThis.devicePixelRatio = 1;
  t.after(() => { delete globalThis.devicePixelRatio; });
  for (const id of ids) {
    let count, sum;
    const noop = () => {};
    const ctx = {
      setTransform: noop, beginPath: noop, ellipse: noop, stroke: noop, moveTo: noop,
      lineTo: noop, setLineDash: noop, createRadialGradient: () => ({ addColorStop: noop }),
      fillRect(x, y) { sum += ++count * (x + 3 * y); },
    };
    const draw = createModel({ clientWidth: 340, clientHeight: 220, getContext: () => ctx }, id);
    function sample(phase) {
      count = sum = 0;
      draw(phase);
      assert.ok(Number.isFinite(sum) && count > 100, id);
      return sum;
    }
    const start = sample(0);
    assert.notEqual(sample(1), start, id);
    assert.equal(sample(0), start, id);
  }
});
