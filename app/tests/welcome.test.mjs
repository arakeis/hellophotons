import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { installWelcome } from "../src/ui/welcome.ts";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");

function welcome(t, actions) {
  const doc = new EventTarget();
  const elements = new Map();
  doc.querySelector = selector => {
    const attribute = selector.startsWith("#") ? "id" : "class";
    assert.ok(html.includes(attribute + '="' + selector.slice(1) + '"'), selector);
    if (!elements.has(selector)) elements.set(selector, {
      focus() { doc.activeElement = this; },
      setAttribute(key, value) { this[key] = value; },
      contains(target) { return this === target; },
    });
    return elements.get(selector);
  };
  doc.getElementById = id => doc.querySelector("#" + id);
  const previous = globalThis.document;
  globalThis.document = doc;
  t.after(() => {
    if (previous === undefined) delete globalThis.document;
    else globalThis.document = previous;
  });
  installWelcome({ available: () => true, error: assert.fail, ...actions });
  return doc;
}

test("le menu FITS rend le focus au chevron et ne lance que la sélection de fichiers", async t => {
  const calls = [];
  const doc = welcome(t, { files: () => calls.push("files"), folder: () => calls.push("folder") });
  const more = doc.querySelector(".home-more");
  const files = doc.getElementById("home-files");
  more.onkeydown({ key: "ArrowDown", preventDefault() {} });
  assert.equal(doc.activeElement, files);
  assert.equal(more["aria-expanded"], "true");
  doc.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape" }));
  assert.equal(doc.activeElement, more);
  assert.equal(more["aria-expanded"], "false");
  assert.deepEqual(calls, []);
  more.onclick();
  await files.onclick();
  assert.equal(doc.getElementById("home-alternate").hidden, true);
  assert.deepEqual(calls, ["files"]);
});

test("une seule ouverture à la fois, puis reprise possible après une erreur du sélecteur", async t => {
  const calls = [];
  let reject;
  const doc = welcome(t, {
    image: () => new Promise((_, fail) => { reject = fail; }),
    project: () => calls.push("project"),
    error: error => calls.push(error.message),
  });
  const opening = doc.getElementById("home-image").onclick();
  await doc.getElementById("home-project").onclick();
  assert.deepEqual(calls, []);
  reject(new Error("sélection impossible"));
  await opening;
  await doc.getElementById("home-project").onclick();
  assert.deepEqual(calls, ["sélection impossible", "project"]);
});

test("la carte planétaire ouvre son parcours sans toucher au traitement du ciel profond", async t => {
  const calls = [];
  const doc = welcome(t, { planetary: () => calls.push("planetary"), image: () => calls.push("image") });
  await doc.getElementById("home-planetary").onclick();
  assert.deepEqual(calls, ["planetary"]);
});
