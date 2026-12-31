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

test("481 articles et 88 constellations par langue, mêmes destinations et contenu pédagogique structuré", () => {
  assert.deepEqual(ids(en), ids(fr));
  assert.equal(en.articles.length, 569);
  assert.ok(en.articlesById.has("finition-planetaire"));
  assert.ok(en.articlesById.has("series-planetaires"));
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

test("les notions de capture, d’empilement et de couleur se retrouvent dans les deux langues", () => {
  for (const [id, frenchQuery, englishQuery] of [
    ["dark-flat", "dark-flat", "flat dark"],
    ["dithering", "décalage entre les poses", "dithering during capture"],
    ["rejet", "satellite", "sigma"],
    ["point-noir", "écrêtage", "black point"],
    ["bande-passante", "FWHM", "passband"],
    ["profil-spectral", "profil spectral", "colour response"],
  ]) {
    for (const [catalogue, query] of [[fr, frenchQuery], [en, englishQuery]]) {
      const entry = catalogue.articlesById.get(id);
      assert.ok(searchArticles(catalogue.articles, query, "Dictionnaire").includes(entry), query);
      assert.ok(entry.sections.idea.includes("[["), id);
    }
  }
});

test("chaque entrée Messier, Caldwell et NGC/IC des constellations ouvre une fiche dans les deux langues", () => {
  const sky = JSON.parse(readFileSync(new URL("../wiki/constellations.json", import.meta.url), "utf8"));
  const names = [
    ...sky.flatMap(item => [...item.objects, ...item.deepSky.map(object => object.name)]),
    ...Array.from({ length: 109 }, (_, i) => "C " + (i + 1)),
  ];
  for (const name of names) {
    const key = catalogKey(name);
    const article = fr.articlesByCatalog.get(key);
    assert.ok(article?.sections.idea.trim(), name);
    assert.equal(en.articlesByCatalog.get(key)?.id, article.id, name);
  }
  for (const [first, second] of [["M31", "NGC 224"], ["C14", "NGC 884"], ["B59", "Barnard 59"], ["Sh2-240", "Simeis 147"]]) {
    const article = fr.articlesByCatalog.get(catalogKey(first));
    assert.ok(article, first);
    assert.equal(article, fr.articlesByCatalog.get(catalogKey(second)));
  }
  assert.notEqual(fr.articlesByCatalog.get("c49"), fr.articlesByCatalog.get("c50"));
});

test("les repères scientifiques distinguent une nébuleuse, son amas et les objets de premier plan", () => {
  for (const catalogue of [fr, en]) {
    const article = name => catalogue.articlesByCatalog.get(catalogKey(name));
    assert.match(article("Sh2-155").sections.idea, /22 h 57 min/);
    assert.equal(article("C9"), article("Sh2-155"));
    assert.equal(article("NGC 7234"), article("NGC 7235"));
    assert.notEqual(article("NGC 6611"), article("IC 4703"));
    assert.match(article("IC 1396").sections.idea, /IC 1396A/);
    assert.match(article("NGC 3132").sections.idea, /compagne|companion/);
    assert.match(article("M13").sections.idea, /1[,.]69′/);
    for (const entry of new Set(catalogue.articlesByCatalog.values())) {
      const match = entry.sections.idea.match(/J2000\) · (\d+) h (\d+) min · ([-−\d.,]+)°/);
      if (!match) continue;
      assert.ok(+match[1] < 24 && +match[2] < 60, entry.id);
      assert.ok(Math.abs(Number(match[3].replace(",", ".").replace("−", "-"))) <= 90, entry.id);
    }
  }
});
