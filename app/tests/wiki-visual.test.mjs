import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { stepArticles } from "../src/wiki/content.ts";
import { cropReading, examples, visualGuide } from "../src/wiki/visual/guides.ts";

const read = file => readFileSync(new URL(file, import.meta.url), "utf8");
const data = name => JSON.parse(read("../src/wiki/visual/" + name + ".json"));

test("les cinq fiches visuelles remplacent les schémas en caractères en français et en anglais", () => {
  for (const [step, guide] of [[1,"channels"],[2,"crop"],[3,"gradient"],[7,"stretch"],[9,"boost"]]) {
    const id = stepArticles[step];
    assert.equal(visualGuide(id), guide);
    for (const folder of ["../../docs/fiches", "../wiki-en/traitements"]) {
      assert.doesNotMatch(read(folder + "/" + id + ".md"), /[┌└│╱█▆─]/u);
    }
  }
  assert.equal(visualGuide(stepArticles[6]), "noise");
  assert.equal(visualGuide("reduire-le-bruit"), "noise");
  assert.equal(visualGuide(stepArticles[4]), undefined);
});

test("la coupe tient compte de la marge et du centre réel de l’étoile", () => {
  const profiles = data("profiles");
  examples.forEach((example, i) => {
    const profile = profiles[i];
    assert.equal(profile.length, 320);
    const transition = profile.findIndex(v => v > 0 && v <= 1.5);
    assert.equal(transition + 2, example.proposed);
    const edge = 320 - example.proposed;
    assert.deepEqual(cropReading(example, edge), {cut: example.proposed, distance: i ? 18 : 19, state:"safe"});
    assert.equal(cropReading(example, edge+1).state,"safety");
    assert.equal(cropReading(example, 320).state,"gray");
    assert.equal(cropReading(example, example.starX+1).state,"halo");
    assert.equal(cropReading(example, example.starX).state,"lost");
  });
});

test("les trois histogrammes couvrent les mêmes 840 × 420 pixels avant encodage", () => {
  const peaks = ["linear","soft","ghs"].map(name => {
    const hist = data(name);
    assert.equal(hist.length, 128);
    assert.equal(hist.reduce((a,b) => a+b, 0), 840*420);
    return hist.indexOf(Math.max(...hist));
  });
  assert.ok(peaks[0] < peaks[1] && peaks[1] < peaks[2]);
});
