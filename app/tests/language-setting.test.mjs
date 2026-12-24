import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readPreference, resolveLanguage } from "../src/i18n/language.ts";
import { installLanguageSetting } from "../src/ui/language-setting.ts";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const markup = html.match(/<fieldset id="language-setting"[\s\S]*?<\/fieldset>/)[0];

function setup(system, saved = null) {
  const radios = [...markup.matchAll(/type="radio" name="language" value="(\w+)"/g)]
    .map(([, value]) => Object.assign(new EventTarget(), { value, focus() { group.focus = value; } }));
  const controls = new Map([...markup.matchAll(/ id="([^"]+)"/g)].map(([, id]) => ["#" + id, {}]));
  controls.set("legend", {});
  const notice = controls.get("#language-notice");
  notice.classList = { toggle(name, on) { notice[name] = on; } };
  const group = {
    hidden: true,
    querySelector: selector => controls.get(selector),
    querySelectorAll: selector => selector === "input[type=radio]" ? radios : [],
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
  assert.equal(controls.get("legend").textContent, language === "fr" ? "Langue de l’application" : "App language");
  function choose(value) {
    for (const radio of radios) radio.checked = radio.value === value;
    radios.find(radio => radio.checked).dispatchEvent(new Event("change"));
  }
  const selected = () => radios.filter(radio => radio.checked).map(radio => radio.value);
  return { language, group, notice, hint: controls.get("#language-hint"), choose, selected, storage };
}

test("Réglages : groupe natif masqué par défaut, noms dans leur langue et avis accessible", () => {
  assert.ok(html.indexOf(markup) > html.indexOf('<dialog id="external-tools"'));
  assert.ok(html.indexOf(markup) < html.indexOf('id="project-naming"'));
  assert.match(markup, /hidden aria-describedby="language-hint language-notice"/);
  assert.match(markup, /<legend>/);
  assert.match(markup, /<label><input type="radio" name="language" value="fr"><span lang="fr">Français<\/span><\/label>/);
  assert.match(markup, /<label><input type="radio" name="language" value="en"><span lang="en">English<\/span><\/label>/);
  assert.match(markup, /id="language-notice" role="status" aria-live="polite"/);
});

test("Suivi du système : avis uniquement si le prochain démarrage change la langue", () => {
  const { language, group, notice, hint, choose, selected, storage } = setup("fr-CA");
  assert.equal(language, "fr");
  assert.deepEqual(selected(), ["auto"]);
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
  assert.deepEqual(selected(), ["auto"]);
});

test("Choix explicite anglais : échec de suppression ou d’écriture, restauration et reprise", () => {
  const { group, notice, hint, choose, selected, storage } = setup("fr", "en");
  assert.equal(group.lang, "en");
  const deny = () => { throw Error("Storage unavailable"); };
  const remove = storage.removeItem;
  storage.removeItem = storage.setItem = deny;
  for (const value of ["auto", "fr"]) {
    choose(value);
    assert.deepEqual(selected(), ["en"]);
    assert.equal(group.focus, "en");
    assert.equal(hint.textContent, "");
    assert.equal(notice.error, true);
    assert.equal(notice.textContent, "Could not save your language preference. Your previous choice has been kept.");
  }
  storage.removeItem = remove;
  choose("auto");
  assert.equal(notice.error, false);
  assert.match(notice.textContent, /next time you open HelloPhotons/);
  choose("en");
  assert.deepEqual(selected(), ["auto"]);
  assert.equal(group.focus, "auto");
  assert.match(hint.textContent, /system language/);
  assert.doesNotMatch(notice.textContent, /next time/);
});
