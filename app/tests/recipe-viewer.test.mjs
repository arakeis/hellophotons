import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { installRecipeViewer } from "../src/ui/recipe-viewer.ts";
import { catalogs } from "../src/i18n/index.ts";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const dialog = html.match(/<dialog id="sd-viewer"[\s\S]*?<\/dialog>/)[0];
const attack = '<img src=x onerror="x"> [[nom|autre]] {label}';
const entries = [
  { step: 12, label: attack, previewSd: { dataUrl: "data:image/jpeg;base64,QQ==", screenStretch: true } },
  { step: 3, label: "Sans aperçu" },
  { step: 4, label: "Externe", previewSd: { dataUrl: "https://example.invalid/image.jpg" } },
  { step: 11, label: "Correction optique", previewSd: { dataUrl: "data:image/jpeg;base64,Qg==", screenStretch: false } },
];

// Exécuter les gestionnaires du dialogue sur les identifiants présents dans le HTML.
function setup(t, language, recipe) {
  class Control extends EventTarget {
    options = [];
    attributes = {};
    click() { if (!this.disabled) this.dispatchEvent(new Event("click")); }
    setAttribute(key, value) { this.attributes[key] = value; }
    hasAttribute(key) { return Object.hasOwn(this, key); }
    removeAttribute(key) { delete this[key]; delete this.attributes[key]; }
    replaceChildren() { this.options = []; }
    add(option) { this.options.push(option); }
    showModal() { this.open = true; }
    set innerHTML(_) { assert.fail("Le lecteur utilise uniquement du texte"); }
  }
  const controls = new Map([...dialog.matchAll(/ id="([^"]+)"/g)].map(([, id]) => ["#" + id, new Control()]));
  const viewer = controls.get("#sd-viewer");
  const button = new Control();
  assert.ok(html.includes('id="recipe-sd"'));
  const commands = [];
  viewer.querySelector = selector => controls.get(selector);
  globalThis.document = { querySelector: selector => selector === "#recipe-sd" ? button : controls.get(selector) };
  globalThis.Option = class { constructor(text) { this.text = text; } };
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async command => {
    commands.push(command);
    return JSON.stringify(recipe);
  } } };
  t.after(() => {
    delete globalThis.window;
    delete globalThis.document;
    delete globalThis.Option;
  });
  installRecipeViewer(() => !!recipe, language);
  return { viewer, button, commands, get: id => controls.get("#sd-" + id) };
}

test("lecteur SD EN · libellé de traitement stable et détail original", async t => {
  const frame = {
    ...entries[0], step: 2, action: "applied", process: "crop",
    params: { frame: { width: 1200, height: 900 } },
  };
  const { button, get } = setup(t, "en", { entries: [frame] });
  button.click();
  await rendered();
  assert.equal(get("image").src, frame.previewSd.dataUrl);
  assert.equal(get("image").alt, "Image cropped to 1,200 × 900 px");
  assert.equal(get("image").attributes.title, attack);
  assert.equal(get("list").options[0].text, "2 · Image cropped to 1,200 × 900 px");
});

const rendered = () => new Promise(resolve => setImmediate(resolve));

for (const language of ["fr", "en"]) {
  const messages = catalogs[language];
  test(`lecteur SD ${language} · projet courant, données opaques et navigation`, async t => {
    const { viewer, button, commands, get } = setup(t, language === "fr" ? undefined : language, { recipe: { source: attack, entries } });
    assert.equal(viewer.lang, language);
    assert.equal(get("title").textContent, language === "fr" ? "Aperçus SD de la recette" : messages["recipe.title"]);
    assert.equal(get("open").textContent, language === "fr" ? "Ouvrir une recette…" : messages["recipe.open"]);
    assert.equal(get("close").textContent, language === "fr" ? "Fermer" : "Close");
    assert.equal(get("next").attributes["aria-label"], messages["recipe.next"]);
    assert.equal(get("prev").attributes["aria-label"], messages["recipe.previous"]);
    assert.equal(get("list").attributes["aria-label"], messages["recipe.stepResult"]);
    button.click();
    assert.ok(viewer.open);
    assert.equal(get("source").textContent, messages["recipe.currentProject"]);
    assert.equal(get("empty").textContent, messages["recipe.loading"]);
    await rendered();
    assert.equal(get("source").textContent, attack);
    assert.equal(get("image").alt, attack);
    assert.equal(get("image").src, entries[0].previewSd.dataUrl);
    assert.deepEqual(get("list").options.map(option => option.text), ["2 bis · " + attack, "2 ter · Correction optique"]);
    assert.equal(get("caption").textContent, language === "fr"
      ? "1 / 2 · Affichage éclairci · Touches ← et →" : messages["recipe.displayCaption"].replace("{index}", 1).replace("{total}", 2));
    assert.ok(get("prev").disabled);
    const arrow = Object.assign(new Event("keydown", {cancelable: true}), {key: "ArrowRight"});
    viewer.dispatchEvent(arrow);
    assert.ok(arrow.defaultPrevented);
    assert.equal(get("image").src, entries[3].previewSd.dataUrl);
    assert.equal(get("caption").textContent, language === "fr"
      ? "2 / 2 · Rendu du traitement · Touches ← et →" : messages["recipe.resultCaption"].replace("{index}", 2).replace("{total}", 2));
    assert.ok(get("next").disabled);
    get("image").dispatchEvent(new Event("error"));
    assert.equal(get("empty").textContent, messages["recipe.previewError"]);
    get("prev").click();
    assert.equal(get("image").hidden, false);
    viewer.dispatchEvent(new Event("close"));
    assert.equal(get("list").options.length, 0);
    assert.equal(get("source").textContent, "");
    assert.equal(get("image").hasAttribute("src"), false);
    assert.deepEqual(commands, ["recipe_json"]);
  });

  test(`lecteur SD ${language} · fichier, erreurs et fermeture pendant la lecture`, async t => {
    const { viewer, button, commands, get } = setup(t, language);
    button.click();
    assert.equal(get("empty").textContent, messages["recipe.prompt"]);
    const load = text => {
      get("file").files = [{ name: attack, text: () => Promise.resolve(text) }];
      get("file").dispatchEvent(new Event("change"));
    };
    load("{");
    await rendered();
    assert.equal(get("empty").textContent, messages["recipe.readError"]);
    load('{"entries":[]}');
    await rendered();
    assert.equal(get("empty").textContent, messages["recipe.empty"]);
    load(JSON.stringify({ entries }));
    await rendered();
    assert.equal(get("source").textContent, attack);
    assert.equal(get("list").options.length, 2);
    load(JSON.stringify({ entries }));
    viewer.dispatchEvent(new Event("close"));
    await rendered();
    assert.equal(get("list").options.length, 0);
    assert.deepEqual(commands, []);
  });
}
