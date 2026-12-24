import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import test from "node:test";
import { parse } from "yaml";
import { catalogs, schema, translator } from "../src/i18n/index.ts";
import { nativeSchema } from "../src/i18n/native-schema.ts";
import { checkCatalog, createTranslator } from "../src/i18n/messages.ts";
import { formatters, parseDecimal } from "../src/i18n/format.ts";
import { locales, readPreference, resolveLanguage, savePreference, startupLanguage } from "../src/i18n/language.ts";

test("catalogues embarqués complets, clés uniques par domaine, paramètres conformes", () => {
  const standalone = {};
  for (const language of Object.keys(locales)) {
    const directory = new URL(`../src/i18n/${language}/`, import.meta.url);
    const all = {};
    for (const file of readdirSync(directory).filter(name => name.endsWith(".json"))) {
      const raw = readFileSync(new URL(file, directory), "utf8");
      // JSON.parse seul écraserait silencieusement les doublons.
      const domain = parse(raw, { schema: "json", uniqueKeys: true });
      assert.deepEqual(domain, JSON.parse(raw));
      // Le catalogue Qt est partagé sur disque avant son éventuel raccordement au registre TS.
      const qtOnly = file === "dust.json" && !Object.keys(domain).some(key => Object.hasOwn(schema, key));
      if (qtOnly) standalone[language] = domain;
      for (const [key, value] of Object.entries(domain)) {
        // Les messages du moteur gardent leurs codes métier, dont l’identifiant numérique d’étape.
        const native = Object.hasOwn(nativeSchema, key);
        assert.match(key, native && /^step\.\d/.test(key)
          ? /^step\.[1-9]\d*\.[a-z][A-Za-z0-9]*$/
          : /^[a-z][A-Za-z0-9]*(\.[a-z][A-Za-z0-9]*)+$/);
        assert.equal(file, native ? "native.json" : key.split(".")[0] + ".json");
        assert.ok(!Object.hasOwn(all, key));
        if (!qtOnly) all[key] = value;
      }
    }
    assert.deepEqual(all, catalogs[language]);
    checkCatalog(schema, all);
  }
  if (Object.keys(standalone).length) {
    // Pour le domaine autonome, vérifier les noms et pluriels EN contre la référence FR.
    const contracts = {};
    for (const [key, entry] of Object.entries(standalone.fr)) {
      const text = typeof entry === "string" ? entry : entry.forms.other;
      contracts[key] = Object.fromEntries([...text.matchAll(/\{(\w+)\}/g)]
        .map(([, name]) => [name, name === entry.countBy ? "count" : "text"]));
    }
    for (const language of Object.keys(locales)) checkCatalog(contracts, standalone[language]);
  }
  for (const text of ["{index}", "{index} {typo}", "{index} {total} {extra}", "{index} {total.x}", ""]) {
    assert.throws(() => checkCatalog(schema, { ...catalogs.fr, "recipe.displayCaption": text }));
  }
  const { "recipe.title": omitted, ...missing } = catalogs.en;
  assert.ok(omitted);
  assert.throws(() => checkCatalog(schema, missing));
  assert.throws(() => checkCatalog(schema, { ...catalogs.fr, typo: "x" }));
});

test("langue au lancement, préférence prioritaire et retour au suivi du système", () => {
  for (const system of ["fr", "fr-CA", "FR_fr", "fr-CH"]) assert.equal(resolveLanguage(null, system), "fr");
  for (const system of ["en", "en-GB", "ja-JP", null, undefined, "", "fr-???"]) assert.equal(resolveLanguage(null, system), "en");
  assert.equal(resolveLanguage("en", "fr"), "en");
  assert.equal(resolveLanguage("fr", "de"), "fr");
  assert.equal(resolveLanguage("invalid", "fr"), "fr");
  const values = new Map([["hp.signature", "Arnaud"]]);
  const storage = {
    getItem: key => values.get(key) ?? null,
    setItem: (key, value) => values.set(key, value),
    removeItem: key => values.delete(key),
  };
  assert.equal(startupLanguage(storage, "fr"), "fr");
  assert.equal(startupLanguage(storage, "en"), "en");
  assert.equal(values.size, 1);
  assert.equal(savePreference("en", storage), true);
  assert.equal(values.get("hp.language"), "en");
  assert.equal(startupLanguage(storage, "fr"), "en");
  assert.equal(savePreference("unknown", storage), false);
  assert.equal(readPreference(storage), "en");
  assert.equal(savePreference(null, storage), true);
  assert.equal(startupLanguage(storage, "fr"), "fr");
  assert.deepEqual([...values], [["hp.signature", "Arnaud"]]);
  const denied = () => { throw Error("Storage unavailable"); };
  const locked = { getItem: denied, setItem: denied, removeItem: denied };
  assert.equal(startupLanguage(locked, "fr"), "fr");
  assert.equal(savePreference("en", locked), false);
  assert.equal(savePreference(null, locked), false);
});

test("mesures, fractions, dates civiles et instants gardent leur sens", () => {
  const fr = formatters("fr"), en = formatters("en");
  assert.equal(fr.number(4267.5), "4\u202f267,5");
  assert.equal(en.number(4267.5), "4,267.5");
  assert.equal(fr.number(0.0004, {maximumFractionDigits: 4}), "0,0004");
  assert.equal(fr.percent(0.42), "42\u00a0%");
  assert.equal(en.percent(0.42), "42%");
  assert.equal(fr.percent(0), "0\u00a0%");
  assert.equal(fr.number(null), "—");
  assert.equal(en.number(NaN), "—");
  assert.equal(fr.civilDate("2026-09-01"), "1er septembre 2026");
  assert.equal(en.civilDate("2026-09-01"), "1 September 2026");
  assert.equal(fr.civilDate("2026-02-29"), "—");
  assert.equal(en.time(Date.UTC(2026, 8, 1, 23, 7, 12), { timeZone: "UTC" }), "23:07:12");
  assert.equal(fr.time(NaN), "—");
});

test("saisie décimale stricte, sans changement des valeurs stockées", () => {
  assert.equal(parseDecimal("−1,25", "fr"), -1.25);
  assert.equal(parseDecimal(" 1.25 ", "fr"), 1.25);
  assert.equal(parseDecimal("0", "en"), 0);
  assert.equal(parseDecimal("0.025", "en"), 0.025);
  assert.equal(parseDecimal("1,234", "en"), undefined);
  for (const language of ["fr", "en"]) {
    for (const invalid of ["", " ", "3.", "2,3.4", "1.2.3", "12,3,4", "2 px", "1 000", "Infinity", "0x12", "9".repeat(400)]) {
      assert.equal(parseDecimal(invalid, language), undefined);
    }
  }
});

test("pluriel exact puis règles cardinales, zéro, un, plusieurs et grands nombres", () => {
  const rules = { frames: { count: "count" } };
  const fr = { frames: { countBy: "count", forms: { one: "{count} pose", other: "{count} poses" } } };
  const en = { frames: { countBy: "count", forms: { one: "{count} exposure", other: "{count} exposures" } } };
  const counts = [0, 1, 2, 1000000];
  const format = language => counts.map(count => createTranslator(language, rules, { fr, en }).t("frames", { count }));
  checkCatalog(rules, fr);
  checkCatalog(rules, en);
  assert.deepEqual(format("fr"), ["0 pose", "1 pose", "2 poses", "1\u202f000\u202f000 poses"]);
  assert.deepEqual(format("en"), ["0 exposures", "1 exposure", "2 exposures", "1,000,000 exposures"]);
  fr.frames.forms["=0"] = "Aucune pose";
  checkCatalog(rules, fr);
  assert.equal(format("fr")[0], "Aucune pose");
  assert.throws(() => checkCatalog(rules, {frames: {countBy: "wrong", forms: fr.frames.forms}}));
  assert.throws(() => checkCatalog(rules, {frames: {countBy: "count", forms: {one: "{count}"}}}));
  assert.throws(() => checkCatalog(rules, {frames: "{count}"}));
});

test("repli local unique, sans exposer les données ni accepter un argument invalide", t => {
  const warn = t.mock.method(console, "warn", () => {});
  const en = { ...catalogs.en };
  delete en["recipe.open"];
  const { t: translate } = createTranslator("en", schema, { fr: catalogs.fr, en });
  assert.equal(translate("recipe.open"), "Ouvrir une recette…");
  assert.equal(translate("recipe.open"), "Ouvrir une recette…");
  assert.equal(warn.mock.callCount(), 1);
  const fallback = catalogs.en["common.unavailable"];
  for (const invalid of [null, [], {}, {index: 1}, {index: 1, total: NaN}, {index: "secret", total: 3}, {index: 1, total: 2, extra: 3}]) {
    assert.equal(translate("recipe.displayCaption", invalid), fallback);
  }
  assert.equal(translate("constructor"), fallback);
  assert.equal(translate("secret"), fallback);
  en["recipe.option"] = "{step} {unregistered}";
  assert.equal(translate("recipe.option", {step: "3", label: "secret"}), fallback);
  assert.ok(!JSON.stringify(warn.mock.calls.map(c => c.arguments)).includes("secret"));
});

test("seuls les liens du modèle produisent un nœud, même avec des données hostiles", t => {
  const attack = '<img src=x onerror="x"> [[nom|autre]] {label} $&';
  const catalog = { help: "{label} · [[GHS|ghs]]" };
  const fields = { help: { label: "text" } };
  checkCatalog(fields, catalog);
  assert.throws(() => checkCatalog(fields, { help: "{label} [[nom|{label}]]" }));
  const { t: text, rich } = createTranslator("fr", fields, { fr: catalog, en: catalog });
  assert.equal(text("help", { label: attack }), attack + " · GHS");
  const output = [];
  globalThis.document = { createDocumentFragment: () => ({ append: value => output.push(value) }) };
  t.after(() => { delete globalThis.document; });
  rich((id, label) => ({ id, label }), "help", { label: attack });
  assert.deepEqual(output.filter(item => typeof item !== "string"), [{id: "ghs", label: "GHS"}]);
  assert.equal(output.filter(item => typeof item === "string").join(""), attack + " · ");
  assert.equal(translator("fr").t("recipe.option", { step: "2 bis", label: attack }), "2 bis · " + attack);
});
