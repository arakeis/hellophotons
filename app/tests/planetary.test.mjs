import test from "node:test";
import assert from "node:assert/strict";
import { sampleIndices, utc } from "../src/ui/planetary/model.ts";

test("SER · dates de Jupiter en ticks, sans arrondi avant le changement d’époque", () => {
  assert.equal(utc(638713702242561773n), "2025-01-01 23:17:04.256 UTC");
  assert.equal(utc(638713702242747106n), "2025-01-01 23:17:04.274 UTC");
  assert.equal(utc(638713702442388342n), "2025-01-01 23:17:24.238 UTC");
  assert.equal(utc(621355967999999999n), "1969-12-31 23:59:59.999 UTC");
});

test("SER · les vignettes gardent la première et la dernière position sans doublon", () => {
  assert.deepEqual(sampleIndices(1200), [0, 299, 599, 899, 1199]);
  for(const size of [1, 2, 3, 5, 7, 100000]) {
    const indices = sampleIndices(size);
    assert.equal(indices[0],0);
    assert.equal(indices.at(-1),size-1);
    assert.equal(new Set(indices).size,indices.length);
    assert.ok(indices.length<=5);
  }
});
