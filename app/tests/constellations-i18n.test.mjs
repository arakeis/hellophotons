import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { constellationArticles, constellationSection } from "../src/wiki/constellations.ts";
import { constellationCatalogs, constellationSchema } from "../src/wiki/constellation-text.ts";
import { checkCatalog } from "../src/i18n/messages.ts";

test("les catalogues des 88 constellations sont complets et les identifiants restent stables", () => {
  for (const catalog of Object.values(constellationCatalogs)) checkCatalog(constellationSchema, catalog);
  const fr = constellationArticles("fr"), en = constellationArticles("en");
  assert.equal(en.length, 88);
  assert.deepEqual(en.map(article => article.id), fr.map(article => article.id));
  assert.deepEqual(en.map(article => article.related), fr.map(article => article.related));
  assert.match(fr[0].summary, /Déclinaison de/);
  assert.match(en[0].summary, /Declination from/);
  assert.ok(en.every(article => article.summary.length < 200));
});

test("la langue ne change pas la hauteur calculée, les étoiles ou les objets", () => {
  const data = JSON.parse(readFileSync(new URL("../wiki/constellations.json", import.meta.url), "utf8"));
  for (const latitude of ["48.85", "-33.9", "0", "90", "-90"]) {
    for (const item of data) {
      const id = `constellation-${item.key.toLowerCase()}`;
      const fr = constellationSection(id, latitude, "fr");
      const en = constellationSection(id, latitude, "en");
      assert.equal(en.match(/\*\*(-?\d+)°\*\*/)?.[1], fr.match(/\*\*(-?\d+)°\*\*/)?.[1], id);
      assert.match(en, /### Main stars/);
      assert.match(en, /### Notable objects/);
      for (const name of [...item.stars, ...item.deepSky].map(object => object.name)) assert.ok(en.includes(name), name);
      for (const name of item.objects) assert.ok(en.includes(name), name);
    }
  }
  assert.match(constellationSection("constellation-ori", null, "en"), /Enter your latitude in \*\*Help and preferences\*\*/);
  assert.match(constellationSection("constellation-ori", "91", "en"), /Enter your latitude/);
  assert.equal(constellationSection("unknown", "0", "en"), undefined);
});
