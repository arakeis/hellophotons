import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readPreference, resolveLanguage } from "../src/i18n/language.ts";
import { installLanguageSetting } from "../src/ui/language-setting.ts";

globalThis.document = { createElement: () => ({}) };
const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const markup = html.match(/<section id="language-setting"[\s\S]*?<\/section>/)[0];

function setup(system, saved = null) {
  const select = Object.assign(new EventTarget(), { replaceChildren(...options) { select.options = options; } });
  const controls = new Map([...markup.matchAll(/ id="([^"]+)"/g)].map(([, id]) => ["#" + id, {}]));
  controls.set("label", {});
  controls.set("select", select);
  const notice = controls.get("#language-notice");
  notice.classList = { toggle(name, on) { notice[name] = on; } };
  const group = {
    hidden: true,
    querySelector: selector => controls.get(selector),
  };
  const storage = {
    getItem: key => key === "hp.language" ? saved : null,
    setItem(key, value) { assert.equal(key, "hp.language"); saved = value; },
    removeItem(key) { assert.equal(key, "hp.language"); saved = null; },
  };
  const choice = readPreference(storage);
  const language = resolveLanguage(choice, system);
  installLanguageSetting(group, { choice, language, system }, storage);
  assert.equal(group.hidden, false);
  assert.equal(group.lang, language);
  assert.equal(controls.get("label").textContent, language === "fr" ? "Langue de l’application" : "App language");
  function choose(value) {
    select.value = value;
    select.dispatchEvent(new Event("change"));
  }
  const selected = () => select.value;
  return { language, group, select, notice, hint: controls.get("#language-hint"), choose, selected, storage };
}

test("Réglages : liste native masquée par défaut, noms dans leur langue et avis accessible", () => {
  assert.ok(html.indexOf(markup) > html.indexOf('<dialog id="external-tools"'));
  assert.ok(html.indexOf(markup) < html.indexOf('id="project-naming"'));
  assert.match(markup, /class="settings-reading" hidden>/);
  assert.match(markup, /<label for="language-choice"><\/label>/);
  assert.match(markup, /<select id="language-choice" aria-describedby="language-hint language-notice">/);
  const options = setup("fr").select.options.map(option => [option.value, option.textContent, option.lang]);
  assert.deepEqual(options, [["auto", "Suivre la langue du système", "fr"], ["fr", "Français", "fr"], ["en", "English", "en"]]);
  assert.match(markup, /id="language-notice" role="status" aria-live="polite"/);
});

test("Suivi du système : avis uniquement si le prochain démarrage change la langue", () => {
  const { language, group, notice, hint, choose, selected, storage } = setup("fr-CA");
  assert.equal(language, "fr");
  assert.equal(selected(), "auto");
  assert.match(hint.textContent, /système/);
  assert.equal(notice.textContent, "");
  choose("fr");
  assert.equal(hint.textContent, "");
  assert.equal(notice.textContent, "");
  assert.equal(storage.getItem("hp.language"), "fr");
  choose("en");
  assert.equal(group.lang, "fr");
  assert.match(notice.textContent, /prochain démarrage de HelloPhotons/);
  assert.equal(setup("fr-CA", storage.getItem("hp.language")).language, "en");
  choose("auto");
  assert.equal(storage.getItem("hp.language"), null);
  assert.equal(notice.textContent, "");
  assert.equal(selected(), "auto");
});

test("Choix explicite anglais : échec de suppression ou d’écriture, restauration et reprise", () => {
  const { notice, hint, group, choose, selected, storage } = setup("fr", "en");
  assert.equal(group.lang, "en");
  const deny = () => { throw Error("Storage unavailable"); };
  const remove = storage.removeItem;
  storage.removeItem = storage.setItem = deny;
  for (const value of ["auto", "fr"]) {
    choose(value);
    assert.equal(selected(), "en");
    assert.equal(hint.textContent, "");
    assert.equal(notice.error, true);
    assert.equal(notice.textContent, "Could not save your language preference. Your previous choice has been kept.");
  }
  storage.removeItem = remove;
  choose("auto");
  assert.equal(notice.error, false);
  assert.match(notice.textContent, /next time you open HelloPhotons/);
  choose("en");
  assert.equal(selected(), "auto");
  assert.match(hint.textContent, /system language/);
  assert.doesNotMatch(notice.textContent, /next time/);
});
