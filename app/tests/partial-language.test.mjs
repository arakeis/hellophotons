import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import test from "node:test";

// Langue fictive, présente seulement dans ce test : virgule décimale et traduction très incomplète.
const code = "qaa";
const wiki = new URL("../wiki-en/", import.meta.url);
const article = file => readFileSync(new URL(file, wiki), "utf8");
globalThis.__HP_TEST_LANG__ = code;
globalThis.__HP_TEST_TRANSLATIONS__ = {
  languages: { [code]: { name: "Qaa", locale: "de-DE", published: true } },
  files: {
    [`./${code}/common.json`]: { "common.close": "QAA-close", "common.unavailable": "" },
    [`./${code}/native.json`]: { "operation.cancelled": "QAA-cancelled" },
    [`./${code}/wiki.json`]: { "wiki.count_one": "{count} qaa", "wiki.count_other": "{count} qaas", "wiki.close": "  " },
    [`../../wiki-${code}/constellation-text.json`]: { "constellations.stars": "### QAA" },
    [`../../wiki-${code}/catalogue-object-names.json`]: { "Nébuleuse du Crabe": "QAA-crab" },
  },
};
const { catalogs, completion, schema, translator } = await import("../src/i18n/index.ts");
const { locales, resolveLanguage } = await import("../src/i18n/language.ts");
const { formatters, parseDecimal } = await import("../src/i18n/format.ts");
const { createTranslator } = await import("../src/i18n/messages.ts");
const { nativeTranslator } = await import("../src/i18n/native.ts");
const { overlay } = await import("../src/i18n/translations.ts");
const { errorText, native, sessionLanguage, t } = await import("../src/i18n/session.ts");
const { buildCatalogue } = await import("../src/wiki/manifest.ts");
const { searchArticles, termId, termPattern } = await import("../src/wiki/content.ts");
const { constellationArticles, constellationSection } = await import("../src/wiki/constellations.ts");
const { catalogueObjectLabel } = await import("../src/wiki/sky-names.ts");

test("chaque texte absent vient de l’anglais, jamais du français", () => {
  assert.equal(sessionLanguage, code);
  const english = createTranslator(code, schema, { en: catalogs.en }).t;
  const translated = new Set(["common.close", "operation.cancelled", "wiki.count"]);
  let checked = 0;
  for (const [key, fields] of Object.entries(schema)) {
    for (const count of [0, 1, 2, 21]) {
      const args = Object.fromEntries(Object.entries(fields).map(([name, type]) => [name, type === "text" ? name : count]));
      const shown = t(key, args);
      if (!translated.has(key)) assert.equal(shown, english(key, args), key);
      checked++;
    }
  }
  assert.equal(checked, 4 * Object.keys(schema).length);
  assert.equal(t("common.close"), "QAA-close");
  assert.equal(t("wiki.close"), catalogs.en["wiki.close"]);
  assert.deepEqual([0, 1, 2].map(count => t("wiki.count", { count })), ["0 qaas", "1 qaa", "2 qaas"]);
  assert.equal(errorText("annulé"), "QAA-cancelled");
  const entry = { step: 7, action: "applied", process: "stretch.ghs", label: "Étirement" };
  assert.equal(native.history(entry).text, nativeTranslator("en").history(entry).text);
});

test("les textes manquants ne remplissent pas la console", context => {
  const warn = context.mock.method(console, "warn", () => {});
  const { t: text } = translator(code);
  text("recipe.open");
  text("recipe.title");
  assert.equal(warn.mock.callCount(), 0);
});

test("une traduction abîmée laisse la place à l’anglais", context => {
  const warn = context.mock.method(console, "warn", () => {});
  const { t: text } = createTranslator(code, schema, { en: catalogs.en, [code]: { "recipe.option": "{step} {inconnu}" } });
  assert.equal(text("recipe.option", { step: "3", label: "x" }), translator("en").t("recipe.option", { step: "3", label: "x" }));
  assert.equal(warn.mock.callCount(), 1);
});

test("virgule décimale affichée et acceptée à la saisie", () => {
  assert.equal(formatters(code).number(1234.5), "1.234,5");
  assert.equal(parseDecimal("0,5", code), 0.5);
  assert.equal(parseDecimal("0.5", code), 0.5);
});

test("la langue se choisit par son code et l’avancement n’arrondit jamais à 100", () => {
  assert.equal(resolveLanguage(code, "fr"), code);
  assert.equal(resolveLanguage(null, "qaa-FR"), code);
  assert.equal(completion("fr"), 100);
  assert.equal(completion("en"), 100);
  assert.equal(completion(code), 0);
});

test("formes du polonais et du japonais, avec repli si une forme manque", () => {
  const rules = { frames: { count: "count" } };
  const en = { frames_one: "{count} frame", frames_other: "{count} frames" };
  const saved = locales[code];
  try {
    locales[code] = "pl-PL";
    const polish = { frames_one: "{count} klatka", frames_few: "{count} klatki", frames_many: "{count} klatek" };
    const text = createTranslator(code, rules, { en, [code]: polish }).t;
    assert.deepEqual([1, 2, 5, 21, 22].map(count => text("frames", { count })), ["1 klatka", "2 klatki", "5 klatek", "21 klatek", "22 klatki"]);
    delete polish.frames_many;
    assert.equal(text("frames", { count: 5 }), "5 frames");
    locales[code] = "ja-JP";
    const japanese = createTranslator(code, rules, { en, [code]: { frames_other: "{count} 枚" } }).t;
    assert.deepEqual([0, 1, 5].map(count => japanese("frames", { count })), ["0 枚", "1 枚", "5 枚"]);
  } finally { locales[code] = saved; }
});

test("mini-wiki : trois fiches traduites, toutes les autres en anglais, aucun lien cassé", context => {
  const warn = context.mock.method(console, "warn", () => {});
  const english = Object.fromEntries(readdirSync(wiki, { recursive: true }).map(file => file.replaceAll("\\", "/")).filter(file => file.endsWith(".md")).map(file => ["../../wiki-en/" + file, article(file)]));
  const translate = (file, title) => article(file).replace(/^titre: .*$/m, "titre: " + title)
    .replaceAll("## The idea", "## QAA idea").replaceAll("## The maths", "## QAA maths").replaceAll("## Exercise", "## QAA exercise")
    // Une valeur fixe traduite par erreur ne doit pas casser la fiche.
    .replace("rubrique: Objets", "rubrique: QAA").replace("rubrique: Dictionnaire", "rubrique: QAA");
  const files = { "objets/m1-crabe.md": "QAA crab", "dictionnaire/alignement.md": "QAA alignment", "traitements/03-etirement-ghs.md": "QAA stretch" };
  const translations = Object.fromEntries(Object.entries(files).map(([file, title]) => [`../../wiki-${code}/${file}`, translate(file, title)]));
  translations[`../../wiki-${code}/objets/m51.md`] = "sans en-tête";
  const reference = buildCatalogue(english, "en");
  const mixed = buildCatalogue(english, code, translations);
  assert.equal(warn.mock.callCount(), 1);
  assert.equal(mixed.articles.length, 569);
  assert.deepEqual([...mixed.articlesById.keys()].sort(), [...reference.articlesById.keys()].sort());
  assert.deepEqual([...mixed.articlesByCatalog.keys()].sort(), [...reference.articlesByCatalog.keys()].sort());
  for (const [file, title] of Object.entries(files)) {
    const id = file.split("/").pop().slice(0, -3), shown = mixed.articlesById.get(id), source = reference.articlesById.get(id);
    assert.equal(shown.title, title);
    assert.equal(shown.untranslated, undefined);
    assert.equal(shown.category, source.category);
    assert.deepEqual(Object.keys(shown.sections), Object.keys(source.sections));
    assert.deepEqual(shown.image, source.image);
  }
  assert.equal(mixed.articlesById.get("m51").title, reference.articlesById.get("m51").title);
  assert.equal(mixed.articles.filter(item => item.untranslated).length, 481 - 3);
  for (const item of mixed.articles) for (const section of Object.values(item.sections)) {
    for (const match of section.matchAll(termPattern)) assert.ok(mixed.articlesById.has(termId(match[1], match[2])), match[0]);
  }
  assert.ok(searchArticles(mixed.articles, "QAA crab").some(item => item.id === "m1-crabe"));
  assert.ok(searchArticles(mixed.articles, "registration").some(item => item.id === "alignement"));
});

test("les 88 constellations et les noms d’objets suivent la même règle", () => {
  const shown = constellationArticles(code), english = constellationArticles("en");
  assert.equal(shown.length, 88);
  assert.deepEqual(shown.map(item => item.title), english.map(item => item.title));
  const section = constellationSection(shown[0].id, "48,8", code);
  assert.match(section, /### QAA/);
  assert.match(section, /### Notable objects/);
  assert.equal(catalogueObjectLabel("Nébuleuse du Crabe", code), "QAA-crab");
  assert.equal(catalogueObjectLabel("Amas du Papillon", code), "Butterfly Cluster");
});

test("contenus structurés complétés texte par texte, identifiants protégés", () => {
  const english = { mode: "dark", name: "Sky", steps: ["One", "Two"], start: 3 };
  assert.deepEqual(overlay(english, { mode: "x", name: "QAA", steps: ["Uno", ""], start: 9, extra: 1 }, ["mode"]),
    { mode: "dark", name: "QAA", steps: ["Uno", "Two"], start: 3 });
  assert.deepEqual(overlay(english, undefined), english);
});

test("Réglages : une langue incomplète montre son avancement et annonce l’anglais", async () => {
  const { installLanguageSetting } = await import("../src/ui/language-setting.ts");
  globalThis.document = { createElement: () => ({}) };
  const select = Object.assign(new EventTarget(), { replaceChildren(...options) { select.options = options; } });
  const parts = { select, label: {}, "#language-hint": {}, "#language-notice": { classList: { toggle() {} } } };
  const saved = new Map();
  const storage = { getItem: key => saved.get(key) ?? null, setItem: (key, value) => saved.set(key, value), removeItem: key => saved.delete(key) };
  installLanguageSetting({ querySelector: name => parts[name] }, { choice: null, system: "en", language: "en" }, storage);
  assert.deepEqual(select.options.map(option => option.textContent), ["Use system language", "Français", "English", "Qaa · 0%"]);
  assert.doesNotMatch(parts["#language-hint"].textContent, /in progress/);
  select.value = code;
  select.dispatchEvent(new Event("change"));
  assert.equal(saved.get("hp.language"), code);
  assert.match(parts["#language-hint"].textContent, /^Translation in progress/);
  assert.match(parts["#language-notice"].textContent, /next time/);
  select.value = "en";
  select.dispatchEvent(new Event("change"));
  assert.equal(parts["#language-hint"].textContent, "");
  delete globalThis.document;
});
