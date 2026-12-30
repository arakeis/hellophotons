import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import test from "node:test";
import { catalogArticles, catalogKey, parseArticle, searchArticles, stepArticles, termId, termPattern } from "../src/wiki/content.ts";
import { constellationArticles, constellationSection } from "../src/wiki/constellations.ts";

const markdownFiles = root => readdirSync(root, { recursive: true })
  .filter(file => file.endsWith(".md"))
  .map(file => new URL(file, root));
const files = [
  ...markdownFiles(new URL("../wiki/", import.meta.url)),
  ...markdownFiles(new URL("../../docs/fiches/", import.meta.url)),
];
const articles = files.map(file => parseArticle(file.pathname, readFileSync(file, "utf8")));
const get = id => articles.find(article => article.id === id);

test("les fiches ont des identifiants uniques, un résumé court et les rubriques attendues", () => {
  assert.equal(new Set(articles.map(article => article.id)).size, articles.length);
  for (const article of articles) {
    assert.match(article.id, /^[a-z0-9-]+$/);
    assert.ok(Array.from(article.summary).length < 200, article.id);
  }
  assert.equal(articles.filter(article => article.category === "Traitements").length, 10);
  assert.equal(articles.filter(article => article.category === "Objets").length, 383);
  assert.deepEqual(Object.keys(get("02-reconnaitre-le-type-d-image").sections), ["idea", "maths", "exercise"]);
  assert.match(get("02-reconnaitre-le-type-d-image").sections.maths, /\x60{3}math\r?\n.*\\frac/s);
  assert.deepEqual(Object.keys(stepArticles).map(Number), Array.from({ length: 12 }, (_, i) => i + 1));
  for (const id of Object.values(stepArticles)) assert.ok(get(id), id);
  assert.equal(get(stepArticles[12]).title, "Retirer les poussières");
  assert.equal(get(stepArticles[11]).title, "Corriger les aberrations");
  for (const { image } of articles.filter(article => article.image)) {
    assert.ok(readFileSync(new URL(`../public/welcome/${image.file}`, import.meta.url)).length);
    assert.match(image.source, /^https:\/\//);
    assert.match(image.licenseUrl, /^https:\/\//);
    assert.ok(image.credit && image.license);
  }
});

test("les désignations sur l’image ouvrent la fiche du même objet", () => {
  const index = catalogArticles(articles);
  for (const name of ["M 8", "M8", "NGC6523"]) assert.equal(index.get(catalogKey(name)), get("m8-lagune"));
  assert.equal(index.get(catalogKey("M 51")), get("m51"));
  assert.equal(index.get(catalogKey("NGC 7293")), get("helice"));
  assert.equal(index.get(catalogKey("M 20")), get("m20"));
});

test("tous les liens wiki des textes de l’application et des fiches se résolvent", () => {
  const sources = new URL("../src/", import.meta.url);
  const tsFiles = readdirSync(sources, { recursive: true })
    .filter(file => file.endsWith(".ts"))
    .map(file => new URL(file, sources));
  const process = new URL("../../crates/hp-process/src/", import.meta.url);
  const rustFiles = readdirSync(process).filter(file => file.endsWith(".rs")).map(file => new URL(file, process));
  let links = 0;
  for (const file of [...files, ...tsFiles, ...rustFiles]) {
    const text = readFileSync(file, "utf8");
    const source = file.pathname.endsWith(".rs") ? [...text.matchAll(/"(?:[^"\\]|\\.)*"/g)].map(match => match[0]).join("\n") : text;
    for (const match of source.matchAll(termPattern)) {
      const id = termId(match[1], match[2]);
      assert.ok(get(id), `${file.pathname}: ${match[0]}`);
      links++;
    }
  }
  assert.ok(links > 40);
});

test("la recherche utilise le titre, le résumé, les mots-clés et l’abréviation", () => {
  assert.ok(searchArticles(articles, "ETIREMENT", "Traitements").includes(get("03-etirement-ghs")));
  assert.ok(searchArticles(articles, "grain", "Parcours").includes(get("reduire-le-bruit")));
  assert.ok(searchArticles(articles, "FWHM", "Dictionnaire").includes(get("fwhm")));
  assert.ok(searchArticles(articles, "M51", "Objets").includes(get("m51")));
  assert.deepEqual(searchArticles(articles, "grain", "Objets"), []);
});

test("les 88 constellations présentent leurs étoiles et objets et couvrent le catalogue Messier", () => {
  const data = JSON.parse(readFileSync(new URL("../wiki/constellations.json", import.meta.url), "utf8"));
  const constellations = constellationArticles("fr");
  assert.equal(constellations.length, 88);
  assert.equal(new Set(constellations.map(item => item.id)).size, 88);
  assert.deepEqual(data.flatMap(item => item.objects.map(name => Number(name.slice(2)))).sort((a, b) => a - b),
    Array.from({ length: 110 }, (_, index) => index + 1));
  for (const item of data) {
    assert.equal(item.stars.length, 3, item.key);
    assert.ok(item.deepSky.length >= 1, item.key);
    assert.ok(item.stars.every((star, i) => !i || star.mag >= item.stars[i - 1].mag), item.key);
    assert.equal(new Set(item.stars.map(star => star.name)).size, 3, item.key);
  }
  assert.deepEqual(data.find(item => item.key === "Ser").objects, ["M 5", "M 16"]);
  const canisMajor = constellationSection("constellation-cma", "48.85");
  assert.match(canisMajor, /Sirius · magnitude −?[-\d,]+/);
  assert.match(canisMajor, /Objets remarquables/);
  assert.match(canisMajor, /latitude.*culmine/);
  assert.ok(searchArticles(constellations, "Sirius").some(item => item.id === "constellation-cma"));
});
