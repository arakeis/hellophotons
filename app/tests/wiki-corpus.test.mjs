import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import test from "node:test";
import { catalogKey, searchArticles, stepArticles, termId, termPattern } from "../src/wiki/content.ts";
import { buildCatalogue } from "../src/wiki/manifest.ts";
import { catalogueObjectLabel, constellationLabel } from "../src/wiki/sky-names.ts";
import { translator } from "../src/i18n/index.ts";

function documents(directory) {
  const root = new URL(directory, import.meta.url);
  return Object.fromEntries(readdirSync(root, { recursive: true }).filter(file => file.endsWith(".md"))
    .map(file => [new URL(file, root).pathname, readFileSync(new URL(file, root), "utf8")]));
}
const french = { ...documents("../wiki/"), ...documents("../../docs/fiches/") };
const english = documents("../wiki-en/");
const fr = buildCatalogue(french, "fr"), en = buildCatalogue(english, "en");
const ids = catalogue => [...catalogue.articlesById.keys()].sort();
const links = raw => [...raw.matchAll(termPattern)].map(match => termId(match[1], match[2])).sort();
const matches = (raw, match) => raw.match(match) ?? [];

test("77 articles et 88 constellations par langue, mêmes destinations et contenu pédagogique structuré", () => {
  assert.deepEqual(ids(en), ids(fr));
  assert.equal(en.articles.length, 165);
  assert.throws(() => buildCatalogue({ ...french, ...english }, "en"), /Duplicate/);
  const frenchRaw = new Map(Object.entries(french).map(([file, raw]) => [file.split("/").pop(), raw]));
  for (const [file, raw] of Object.entries(english)) {
    const base = file.split("/").pop(), id = base.slice(0, -3);
    const original = frenchRaw.get(base);
    const article = en.articlesById.get(id);
    assert.deepEqual(Object.keys(article.sections), Object.keys(fr.articlesById.get(id).sections), id);
    assert.equal(article.category, fr.articlesById.get(id).category);
    assert.ok([...raw.matchAll(termPattern)].every(m => m[2] && en.articlesById.has(m[2])), file);
    assert.deepEqual(links(raw), links(original), id);
    for (const pattern of [/\]\(([^ )]+)\)/g, /^```[^\n]*$/gm, /<details>/g]) {
      assert.deepEqual(matches(raw, pattern).sort(), matches(original, pattern).sort(), file);
    }
  }
});

test("les synonymes anglais de la relecture retrouvent les six définitions", () => {
  for (const [query, id] of [
    ["speed of light", "annee-lumiere"],
    ["statistics", "mad"],
    ["deconvolution", "fwhm"],
    ["contrast", "etirement"],
    ["coordinates", "declinaison"],
    ["Bayer", "osc"],
  ]) {
    assert.ok(searchArticles(en.articles, query, "Dictionnaire").some(article => article.id === id), query);
  }
});

test("recherche anglaise, variantes des désignations et liens des douze étapes", () => {
  for (const [query, category, expected] of [
    ["sharpen", "Parcours", "nettete"], ["grain", "Parcours", "reduire-le-bruit"],
    ["M 51", "Objets", "m51"], ["NGC6523", "Objets", "m8-lagune"], ["Sirius", "Objets", "constellation-cma"],
  ]) assert.ok(searchArticles(en.articles, query, category).some(a => a.id === expected), query);
  for (const id of Object.values(stepArticles)) assert.ok(en.articlesById.get(id).sections.idea.trim(), id);
  assert.equal(en.articlesById.get(stepArticles[11]).title, "Correct aberrations");
  assert.equal(en.articlesById.get(stepArticles[12]).title, "Remove dust spots");
  assert.deepEqual([...en.articlesByCatalog.keys()].sort(), [...fr.articlesByCatalog.keys()].sort());
  assert.equal(en.articlesByCatalog.get(catalogKey("NGC 7293")).title, "Helix Nebula");
});

test("les dix photos conservent leurs données sources et leurs crédits", () => {
  const photos = en.articles.filter(a => a.image);
  assert.equal(photos.length, 10);
  for (const { id, image, title, summary } of photos) {
    const other = fr.articlesById.get(id);
    for (const key of ["file", "catalog", "kind", "sky", "dec", "agency", "credit", "licenseUrl", "source"]) {
      assert.equal(image[key], other.image[key], `${id} ${key}`);
    }
    assert.ok(summary !== other.summary && title && readFileSync(new URL("../public/welcome/" + image.file, import.meta.url)).length);
    assert.equal(image.telescope, other.image.telescope.replaceAll(" et ", " and "));
    assert.equal(image.license, other.image.license === "Conditions NASA" ? "NASA terms" : other.image.license);
  }
  for (const [language, zero, one, many] of [
    ["fr", "Aucune fiche trouvée", "1 fiche", "2 fiches"], ["en", "No articles found", "1 article", "2 articles"],
  ]) {
    const { t } = translator(language);
    assert.deepEqual([0, 1, 2].map(count => t("wiki.count", { count })), [zero, one, many]);
  }
});

test("les noms de présentation du catalogue gardent les identifiants, les inconnus et le français", () => {
  assert.equal(constellationLabel("Chiens de chasse", "en"), "Canes Venatici");
  assert.equal(constellationLabel("Écu de Sobieski", "en"), "Scutum");
  assert.equal(constellationLabel("Grande Ourse", "fr"), "Grande Ourse");
  assert.equal(constellationLabel("Oph", "en"), "Ophiuchus");
  assert.equal(catalogueObjectLabel("Galaxie du Tourbillon", "en"), "Whirlpool Galaxy");
  assert.equal(catalogueObjectLabel("Grand Nuage de Magellan", "en"), "Large Magellanic Cloud");
  assert.equal(catalogueObjectLabel("X-123", "en"), "X-123");
});
