import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";
import { parseArticle, termId, termPattern } from "../src/wiki/content.ts";

const root = new URL("../wiki-en/dictionnaire/", import.meta.url);
const files = readdirSync(root).filter(file => file.endsWith(".md"));
const english = files.map(file => parseArticle(file, readFileSync(new URL(file, root), "utf8")));

test("les onze objets anglais conservent les désignations, images, crédits et liens", () => {
  const enRoot = new URL("../wiki-en/objets/", import.meta.url);
  const frRoot = new URL("../wiki/objets/", import.meta.url);
  const objects = readdirSync(enRoot).filter(file => file.endsWith(".md"));
  assert.equal(objects.length, 11);
  assert.deepEqual([...objects].sort(), readdirSync(frRoot).filter(file => file.endsWith(".md")).sort());
  const ids = new Set([...english.map(article => article.id), ...objects.map(file => file.replace(/\.md$/, ""))]);
  for (const file of objects) {
    const raw = readFileSync(new URL(file, enRoot), "utf8");
    const en = parseArticle(file, raw);
    const fr = parseArticle(file, readFileSync(new URL(file, frRoot), "utf8"));
    assert.equal(en.id, fr.id);
    assert.equal(en.catalog, fr.catalog);
    if (fr.image) {
      for (const key of ["file", "catalog", "kind", "sky", "dec", "agency", "credit", "licenseUrl", "source"]) {
        assert.equal(en.image[key], fr.image[key], `${file}: ${key}`);
      }
    }
    for (const match of raw.matchAll(termPattern)) {
      assert.ok(match[2], `${file}: explicit link required`);
      assert.ok(ids.has(termId(match[1], match[2])), `${file}: ${match[0]}`);
    }
  }
});

test("les 45 définitions anglaises gardent les identifiants du dictionnaire français", () => {
  const french = readdirSync(new URL("../wiki/dictionnaire/", import.meta.url)).filter(file => file.endsWith(".md"));
  assert.equal(english.length, 45);
  assert.deepEqual([...files].sort(), french.sort());
  assert.equal(new Set(english.map(article => article.id)).size, 45);
  for (const article of english) {
    assert.ok(article.title && article.summary.length < 200);
    assert.equal(article.category, "Dictionnaire");
    for (const match of Object.values(article.sections).join("\n").matchAll(termPattern)) {
      assert.ok(match[2], `Explicit target required: ${article.id} ${match[0]}`);
      assert.ok(english.some(entry => entry.id === termId(match[1], match[2])), `${article.id} ${match[0]}`);
    }
  }
});

test("les onglets anglais séparent intuition, maths et exercice sans toucher aux formules", () => {
  const alignment = english.find(article => article.id === "alignement");
  assert.match(alignment.sections.idea, /meridian flip/);
  assert.match(alignment.sections.maths, /x' &= s/);
  assert.ok(!alignment.sections.idea.includes("x' &= s"));
  const stacking = english.find(article => article.id === "empilement");
  assert.match(stacking.sections.maths, /1\.4826/);
  assert.match(stacking.sections.exercise, /27,600 seconds/);
  const source = readFileSync(new URL("../wiki/dictionnaire/alignement.md", import.meta.url), "utf8");
  const translated = readFileSync(new URL("alignement.md", root), "utf8");
  const formula = text => text.match(/```math\n([\s\S]*?)\n```/)[1];
  assert.equal(formula(translated), formula(source));
});
