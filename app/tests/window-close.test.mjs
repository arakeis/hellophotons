import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { Window } from "@tauri-apps/api/window";

const capabilities = JSON.parse(readFileSync(new URL("../src-tauri/capabilities/default.json", import.meta.url)));
const source = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
const handlerBody = source.match(/onCloseRequested\(async event => \{([\s\S]*?)\n\}\)/)[1];
const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;

// Exécute le gestionnaire de l’application et celui du SDK réellement installé.
// Le pont IPC refuse les commandes absentes des droits de la fenêtre principale.
for (const scenario of ["discard", "save", "cancel", "save-cancelled", "clean", "stack-cancelled", "planetary-finish", "planetary-series"]) {
  test(`fermeture native : ${scenario}`, async () => {
    let listener;
    let destroyed = 0, finishClosed = 0;
    const finish = new EventTarget();
    finish.addEventListener("cancel", () => { finishClosed++; });
    const document = { querySelector: selector =>
      (selector === ".pf-dialog[open]" && scenario === "planetary-finish") ||
      (selector === ".ps-dialog[open]" && scenario === "planetary-series") ? finish : null };
    const state = { allowClose: false };
    const nativeWindow = {
      label: "main",
      listen: async (_event, callback) => { listener = callback; return () => {}; },
      destroy: Window.prototype.destroy,
      close: async () => listener({event: "tauri://close-requested", id: 1}),
    };
    globalThis.window = { __TAURI_INTERNALS__: { invoke: async command => {
      assert.equal(command, "plugin:window|destroy");
      assert.ok(capabilities.windows.includes(nativeWindow.label));
      assert.ok(capabilities.permissions.includes("core:window:allow-destroy"), "Tauri doit pouvoir terminer la fermeture");
      destroyed++;
    } } };
    const handler = new AsyncFunction("document", "event", "state", "stack", "project", "savedProjectState", "projectFingerprint", "confirmProjectReplacement", "getCurrentWindow",
      handlerBody.replaceAll("allowClose", "state.allowClose"));
    await Window.prototype.onCloseRequested.call(nativeWindow, event => handler(
      document, event, state, {pending: false, canQuit: async () => scenario !== "stack-cancelled"}, {},
      scenario === "clean" ? "current" : "saved", () => "current",
      async () => ["discard", "save"].includes(scenario), () => nativeWindow,
    ));
    await nativeWindow.close();
    assert.equal(destroyed, ["discard", "save", "clean"].includes(scenario) ? 1 : 0);
    assert.equal(finishClosed, scenario.startsWith("planetary-") ? 1 : 0);
    delete globalThis.window;
  });
}
