import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { adjacentDifference, boostDetails, boostExample, chapterAt, duration, quietPatch, region, sampleSize, sky, stills, zones } from "../src/wiki/noise/geometry.ts";
import { observeNoisePreview, publishNoisePreview } from "../src/wiki/noise/preview.ts";

test("le cadre de ciel retrouve exactement la mesure et reste sur la photo aux bords", () => {
  const size = { width: 864, height: 576 };
  assert.deepEqual(region(size, sky), {x: 53, y: 54, width: 80, height: 52});
  assert.deepEqual(region(size, {x: -50, y: 700}), {x: 0, y: 524, width: 80, height: 52});
  assert.deepEqual(region({width: 53, height: 7}, sky), {x: 0, y: 0, width: 53, height: 7});
  for (const point of Object.values(zones)) {
    const {x,y,width,height} = region(size, point);
    assert.deepEqual([x + width/2, y + height/2], [point.x, point.y]);
  }
});

test("l'affichage ×3 conserve la différence de niveau entre les deux extraits et leur alpha", () => {
  const before = new Uint8ClampedArray([10,10,10,255,30,30,30,120]);
  const after = new Uint8ClampedArray([20,20,20,255,30,30,30,120]);
  const reference = before.slice(), sameAfter = after.slice();
  boostDetails(before, after);
  boostDetails(new Uint8ClampedArray([15,15,15,255,31,31,31,120]), sameAfter, reference);
  assert.deepEqual(sameAfter, after);
  assert.deepEqual([...before], [75,75,75,255,135,135,135,120]);
  assert.deepEqual([...after], [105,105,105,255,135,135,135,120]);
});

test("une fiche suit les aperçus valides et se désabonne dès qu'on la quitte", () => {
  const controller = new AbortController();
  const updates = [], pair = {before: {}, after: {}};
  publishNoisePreview(pair);
  observeNoisePreview(controller.signal, value => updates.push(value));
  publishNoisePreview(null);
  controller.abort();
  publishNoisePreview(pair);
  observeNoisePreview(controller.signal, value => updates.push(value));
  publishNoisePreview(null);
  assert.deepEqual(updates, [pair, null]);
});

test("les trois vues fixes correspondent aux chapitres et au même extrait NGC 6960", () => {
  assert.deepEqual(stills.map(chapterAt), [0,1,2]);
  assert.deepEqual([0,5.6,11.8,duration].map(chapterAt), [0,1,2,2]);
  const asset = file => readFileSync(new URL("../src/wiki/noise/" + file, import.meta.url));
  const {bands, relief} = JSON.parse(asset("scales.json"));
  assert.equal(bands.length, 5);
  for (const values of bands) assert.equal(Buffer.from(values, "base64").length, 288 * 192);
  assert.deepEqual(relief.map(({level}) => level), [0,35,75]);
  for (const {level, heights} of relief) {
    assert.equal(Buffer.from(heights, "base64").length, 80 * 52);
    const png = asset(level ? "v" + level + ".png" : "avant.png");
    assert.deepEqual([png.readUInt32BE(16),png.readUInt32BE(20)], [864,576]);
  }
});

function grey(width, height, brightness) {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < width * height; i++) {
    const v = brightness(i % width, Math.floor(i / width));
    data.set([v, v, v, 255], i * 4);
  }
  return { width, height, data };
}

test("les loupes de l’exemple utilisent la même courbe quel que soit le réglage de gauche", () => {
  const before = grey(7, 1, x => [38,39,40,40,41,42,255][x]).data;
  const soft = grey(7, 1, x => 41 + x).data;
  const strong = grey(7, 1, x => 39 + x).data;
  const raw = before.slice(), original = before.slice(), comparison = strong.slice();
  boostExample(raw, strong, raw);
  boostExample(soft, comparison, before);
  assert.deepEqual(comparison, strong);
  assert.deepEqual(before, original);
  assert.equal(raw[8], 105);
  assert.equal(raw[16] - raw[8], 10);
  assert.equal(raw[3], 255);
  const first = original.slice(), second = original.slice();
  boostExample(first, second, first);
  assert.deepEqual(first, second);
});

test("la zone de la loupe évite les étoiles sans consulter le résultat traité", () => {
  const source = grey(144, 64, (x, y) => x > 60 && x < 84 ? 255 : 50 + (x * 3 + y) % 13);
  const original = source.data.slice();
  const patch = quietPatch(source);
  assert.ok(patch);
  const box = region(source, patch.center, sampleSize);
  assert.ok(box.x + box.width <= 61 || box.x >= 84);
  assert.deepEqual([box.width, box.height], [48, 32]);
  assert.ok(patch.gain > 3 && patch.gain <= 20);
  assert.deepEqual(source.data, original);
  for (const value of [0, 40, 255]) assert.equal(quietPatch(grey(96, 70, () => value)), null);
  assert.equal(quietPatch(grey(47, 32, x => x)), null);
});

test("l'indice local est mesuré sans le contraste et ne compare pas les fins de ligne", () => {
  const a = grey(48, 32, (x,y) => 62 + ((x + y) % 2) * 4);
  const b = grey(48, 32, (x,y) => 63 + ((x + y) % 2) * 2);
  assert.equal(Math.round(100 * (adjacentDifference(b) / adjacentDifference(a) - 1)), -50);
  assert.equal(adjacentDifference(grey(5, 1, x => x * 2)), 2);
  assert.equal(adjacentDifference(grey(1, 1, () => 55)), 0);
  const same = a.data.slice();
  boostDetails(a.data, same, a.data, 12);
  assert.deepEqual(a.data, same);
  assert.equal(a.data[4] - a.data[0], 48);
});
