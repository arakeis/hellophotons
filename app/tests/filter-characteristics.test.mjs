import assert from "node:assert/strict";
import test from "node:test";
import { candidateDiagram, characteristics } from "../src/ui/filter-characteristics.ts";
import { filterCatalogue, filterChoice } from "../src/ui/filter-model.ts";

const record = (id) => filterCatalogue.find((r) => r.id === id);
const sheet = (id) => characteristics(record(id), true);

test("chaque fiche décrit ses sources, sa révision et les données manquantes", () => {
  for (const r of filterCatalogue) {
    const html = characteristics(r, true);
    assert.match(html, /Courbe non fournie/);
    assert.match(html, new RegExp("Fiche rév. " + r.revision));
    assert.match(html, /décembre 2026/);
    assert.doesNotMatch(html, /<canvas|<path|undefined|NaN/);
    assert.equal(html.match(/data-filter-source=/g)?.length, r.sourceUrls.length);
    if (r.sourceUrls.length > 1) {
      assert.equal(r.sourceLabels.length, r.sourceUrls.length);
      for (const lang of ["fr", "en"]) {
        const labels = r.sourceLabels.map((label) => label[lang]);
        assert.ok(labels.every(Boolean));
        assert.equal(new Set(labels).size, labels.length);
      }
    }
    for (const url of r.sourceUrls) assert.equal(new URL(url).protocol, "https:");
  }
});

test("une borne, un centre ou une raie ne donnent aucune ordonnée de transmission", () => {
  const ranges = sheet("astronomik-cls-ccd");
  assert.equal(ranges.match(/class="fc-interval"/g).length, 2);
  assert.match(ranges, /450 – 520/);
  assert.match(ranges, /640 – 690/);
  assert.doesNotMatch(ranges, /data-mode|fc-widths|<table/);
  const d1 = sheet("askar-super-d1");
  assert.match(d1, /656,6 nm/);
  assert.match(d1, /656,3 nm/);
  assert.match(d1, /data-mode="width"/);
  assert.match(d1, /Écart de 0,3 nm/);
  assert.doesNotMatch(d1, /fc-interval/);
  assert.match(sheet("zwo-duo-band"), /Raies visées/);
  assert.match(sheet("zwo-duo-band"), /Largeur \(nm\)/);
  assert.doesNotMatch(sheet("zwo-duo-band"), /FWHM \(nm\)/);
  assert.match(sheet("optolong-l-extreme"), /Raies visées/);
});

test("les limites de la documentation restent visibles et les générations distinctes", () => {
  const original = record("antlia-triband-rgb-ultra");
  assert.match(characteristics(original), /Essai indépendant/);
  assert.doesNotMatch(candidateDiagram(original), /Hβ/);
  assert.match(candidateDiagram(record(original.id + "-ii")), /Hβ/);
  assert.doesNotMatch(sheet("idas-nbz"), /fc-ruler/);
  assert.equal(sheet("idas-nbz").match(/class="fc-missing"/g).length, 2);
  assert.doesNotMatch(sheet("optolong-l-enhance"), /fc-widths|fc-ruler/);
  const formats = filterChoice("SV240");
  assert.equal(formats.snapshot.candidates.length, 2);
  for (const sku of ["w9191a", "w9191b"]) {
    const html = sheet("svbony-sv240-" + sku);
    assert.equal(html.match(/class="fc-rim"/g).length, 2);
    assert.doesNotMatch(html, /fc-ruler|fc-widths/);
  }
});

test("une copie historique reste autonome et tout libellé externe est échappé", () => {
  const r = structuredClone(record("idas-nbz"));
  r.revision = 1;
  r.notes.fr = '<img src="x">';
  r.sourceUrls = ["https://example.org/a", "file:///tmp/absent"];
  r.sourceLabels[0].fr = "<script>alert(1)</script>";
  delete r.reviewedAt;
  const before = structuredClone(r);
  const html = characteristics(r);
  assert.match(html, /data-revision="latest"/);
  assert.match(html, /&lt;img/);
  assert.match(html, /&lt;script/);
  assert.doesNotMatch(html, /<img|<script|file:|data-version="latest"/);
  assert.deepEqual(r, before);
});
