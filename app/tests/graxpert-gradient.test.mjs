import test from "node:test";
import assert from "node:assert/strict";
import { flatCoverage } from "../src/ui/stack-model.ts";
import { cornerChart, correctionHint, graxpertAdvice, suggestDivision } from "../src/ui/graxpert-gradient.ts";

const report = (...hashes) => ({
  plan: { groups: [
    { lights: [{ hash: "a" }, { hash: "b" }], calibration: { flat: [] } },
    { lights: [{ hash: "c" }], calibration: { flat: [{ hash: "f" }] } },
  ] },
  preparation: { frames: hashes.map(hash => ({ hash })) },
});
const vignette = { possibleVignetting: true, degree: 1 };

test("seules les poses qui contribuent au résultat comptent pour les flats", () => {
  assert.equal(flatCoverage(report("b", "a")), "none");
  assert.equal(flatCoverage(report("a", "c")), "mixed");
  assert.equal(flatCoverage(report("c")), "all");
  assert.equal(flatCoverage(report()), undefined);
  assert.equal(flatCoverage(report("b", "z")), undefined);
  const old = report("a");
  delete old.plan.groups[0].calibration;
  assert.equal(flatCoverage(old), undefined);
  const ambiguous = report("a");
  ambiguous.plan.groups[1].lights.push({ hash: "a" });
  assert.equal(flatCoverage(ambiguous), undefined);
});

test("division proposée uniquement avec coins sombres et absence confirmée de flats", () => {
  for (const coverage of [undefined, "mixed", "all", "none"]) {
    assert.equal(suggestDivision(coverage), false);
    assert.equal(suggestDivision(coverage, { possibleVignetting: false, degree: 1 }), false);
    for (const degree of [null, 1]) {
      const sky = { ...vignette, degree };
      assert.equal(suggestDivision(coverage, sky), coverage === "none");
      const advice = graxpertAdvice(coverage, sky);
      assert.match(advice.title, /vignettage possible/i);
      assert.equal(advice.title.includes("Pente"), degree === 1);
      assert.equal(advice.sentence.includes("Aucun flat"), coverage === "none");
    }
  }
  assert.doesNotMatch(graxpertAdvice(undefined, vignette).sentence, /flat/);
  assert.match(correctionHint(true), /perte de lumière/);
  assert.match(correctionHint(false), /pollution lumineuse/);
});

test("le graphique ne présente que les mesures disponibles, à échelle commune", () => {
  const values = {before: 16, division: 2, subtraction: null};
  const one = cornerChart(values, true, false);
  assert.match(one, /du vert/);
  assert.match(one, /12.5%/);
  assert.doesNotMatch(one, /Soustraction/);
  const both = cornerChart({...values, subtraction: 0}, false, true);
  assert.match(both, /mono/);
  assert.match(both, /selected"><span>Soustraction/);
  assert.match(both, /0,0 %/);
  assert.equal(cornerChart({...values, before: null}, true, false), "");
  assert.equal(cornerChart({...values, division: null}, false, false), "");
  assert.equal(cornerChart(null, true, false), "");
});
