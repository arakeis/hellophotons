import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { Window } from "@tauri-apps/api/window";
import { translator } from "../src/i18n/index.ts";

const capabilities = JSON.parse(readFileSync(new URL("../src-tauri/capabilities/default.json", import.meta.url)));
const source = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8");
const handlerBody = source.match(/onCloseRequested\(async event => \{([\s\S]*?)\n\}\)/)[1];
const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;

// Exécute le gestionnaire de l’application et celui du SDK réellement installé.
// Le pont IPC refuse les commandes absentes des droits de la fenêtre principale.
for (const scenario of ["discard", "save", "cancel", "save-cancelled", "clean", "stack-cancelled", "dust-open"]) {
  test(`fermeture native : ${scenario}`, async () => {
    let listener;
    let destroyed = 0;
    let note = "";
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
    const handler = new AsyncFunction("event", "state", "stack", "project", "savedProjectState", "projectFingerprint", "confirmProjectReplacement", "getCurrentWindow",
      "current", "busy", "setNote", "t",
      handlerBody.replaceAll("allowClose", "state.allowClose"));
    await Window.prototype.onCloseRequested.call(nativeWindow, event => handler(
      event, state, {pending: false, canQuit: async () => scenario !== "stack-cancelled"}, {},
      scenario === "clean" ? "current" : "saved", () => "current",
      async () => ["discard", "save"].includes(scenario), () => nativeWindow,
      scenario === "dust-open" ? 12 : 7, scenario === "dust-open", text => { note = text; }, translator("fr").t,
    ));
    await nativeWindow.close();
    assert.equal(destroyed, ["discard", "save", "clean"].includes(scenario) ? 1 : 0);
    assert.equal(note.includes("ByeByeDonut"), scenario === "dust-open");
    delete globalThis.window;
  });
}
