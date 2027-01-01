import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";
import { invoke } from "../src/i18n/ipc.ts";

const script = readFileSync(new URL("../src-tauri/src/diagnostics.js", import.meta.url), "utf8");

test("le relais de démarrage transmet la catégorie et la position sans les données de l’utilisateur", async () => {
  const calls = [], listeners = {};
  const window = {
    addEventListener(type, cb) { listeners[type] = cb; },
    __TAURI_INTERNALS__: {
      async invoke(command, args) {
        calls.push([command, args]);
        throw Error("IPC indisponible");
      },
    },
  };
  runInNewContext(script, { window, Error });
  const failure = new TypeError("/private/secret.fits?token=secret");
  listeners.error({ error: failure, message: failure.message, filename: "secret", lineno: 2, colno: 15 });
  listeners.unhandledrejection({ reason: { path: "secret" } });
  failure.name = "secret";
  listeners.unhandledrejection({ reason: failure });
  delete window.__TAURI_INTERNALS__;
  assert.doesNotThrow(() => listeners.error({}));
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(JSON.parse(JSON.stringify(calls)), [
    ["diagnostic_event", { issue: {kind: "error", class: "TypeError", line: 2, column: 15} }],
    ["diagnostic_event", { issue: {kind: "rejection", class: "Other"} }],
    ["diagnostic_event", { issue: {kind: "rejection", class: "Other"} }],
  ]);
});

test("un refus IPC garde le rejet original et reste journalisé sans récursion", async t => {
  const calls = [], failure = Error("/private/secret.fits");
  globalThis.window = { __TAURI_INTERNALS__: {
    async invoke(command, args, options) {
      calls.push({ command, args, options });
      throw failure;
    },
  } };
  t.after(() => { delete globalThis.window; });
  const options = { headers: { "x-hp-native-messages": "1" } };
  await assert.rejects(invoke("stack_task", { path: "secret" }, options), error => error === failure);
  assert.equal(calls[0].options, options);
  assert.deepEqual(calls[1].args, { issue: { kind: "refused", command: "stack_task" } });
  await assert.rejects(invoke("diagnostic_event", {}), error => error === failure);
  assert.deepEqual(calls.map(c => c.command), ["stack_task", "diagnostic_event", "diagnostic_event"]);
});
