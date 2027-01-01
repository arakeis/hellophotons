import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { Window } from "@tauri-apps/api/window";
import { confirmChanges, dismissPlanetary, guardClose, SaveRequests, whenIdle } from "../src/ui/project-commands.ts";

const capabilities = JSON.parse(readFileSync(new URL("../src-tauri/capabilities/default.json", import.meta.url)));

// Le gestionnaire du SDK réellement installé détruit automatiquement la fenêtre
// si le gestionnaire de l’application ne bloque pas la demande native.
for (const scenario of ["discard", "save", "cancel", "save-cancelled", "clean", "stack-cancelled", "save-error", "planetary-finish", "planetary-series"]) {
  test(`fermeture native : ${scenario}`, async t => {
    let listener;
    let destroyed = 0;
    let attempts = 0;
    const errors = [];
    let dismissed = 0;
    const dialog = new EventTarget();
    dialog.addEventListener("cancel", () => { dismissed++; });
    const selector = { "planetary-finish": ".pf-dialog[open]", "planetary-series": ".ps-dialog[open]" }[scenario];
    globalThis.document = { querySelector: query => selector && query.includes(selector) ? dialog : null };
    const nativeWindow = {
      label: "main",
      listen: async (_event, callback) => { listener = callback; return () => {}; },
      destroy: Window.prototype.destroy,
      close: async () => listener({event: "tauri://close-requested", id: 1}),
    };
    globalThis.window = { __TAURI_INTERNALS__: { invoke: async command => {
      assert.equal(command, "plugin:window|destroy");
      assert.ok(capabilities.windows.includes(nativeWindow.label));
      assert.ok(capabilities.permissions.includes("core:window:allow-destroy"));
      destroyed++;
    } } };
    t.after(() => { delete globalThis.window; delete globalThis.document; });
    const close = guardClose(async () => {
      if (dismissPlanetary()) return false;
      if (scenario === "stack-cancelled") return false;
      if (scenario === "clean") return true;
      return confirmChanges(async () => scenario.split("-")[0], async () => {
        attempts++;
        if (scenario === "save-error") throw Error("disque plein");
        return scenario !== "save-cancelled";
      });
    }, () => nativeWindow.destroy(), error => errors.push(error.message));
    await Window.prototype.onCloseRequested.call(nativeWindow, close);
    await nativeWindow.close();
    assert.equal(destroyed, ["discard", "save", "clean"].includes(scenario) ? 1 : 0);
    assert.equal(attempts, Number(scenario.startsWith("save")));
    assert.deepEqual(errors, scenario === "save-error" ? ["disque plein"] : []);
    assert.equal(dismissed, Number(scenario.startsWith("planetary-")));
  });
}

test("menu et fenêtre partagent la confirmation, une annulation permet de réessayer", async () => {
  let answer;
  let asked = 0, destroyed = 0, prevented = 0;
  const close = guardClose(() => new Promise(resolve => { answer = resolve; asked++; }),
    async () => { destroyed++; }, assert.fail);
  const event = { preventDefault: () => { prevented++; } };
  const first = close(event);
  await close();
  await close(event);
  assert.equal(asked, 1);
  assert.equal(prevented, 2);
  assert.equal(destroyed, 0);
  answer(false);
  await first;
  const next = close();
  answer(true);
  await next;
  await close(event);
  assert.equal(asked, 2);
  assert.equal(destroyed, 1);
});

test("enregistrer pendant le calcul prend le résultat final, une seule fois, sous le nom demandé", async () => {
  let busy = true, notices = 0, history = 8;
  const writes = [];
  const saves = new SaveRequests(() => busy, async asNew => {
    writes.push({history, asNew});
    return true;
  }, () => notices++);
  const first = saves.request();
  assert.equal(first, saves.request(true));
  assert.equal(first, saves.request());
  assert.equal(saves.current, first);
  assert.equal(notices, 1);
  assert.deepEqual(writes, []);
  history++;
  busy = false;
  assert.equal(await first, true);
  assert.equal(saves.current, undefined);
  assert.deepEqual(writes, [{history: 9, asNew: true}]);
  await saves.request();
  assert.deepEqual(writes.at(-1), {history: 9, asNew: false});
  assert.equal(notices, 1);
});

test("une écriture en attente échouée empêche la sortie et peut être relancée", async () => {
  let busy = true, ok = false, closed = false;
  const saves = new SaveRequests(() => busy, async () => ok, () => {});
  const close = guardClose(() => saves.current, async () => { closed = true; }, assert.fail);
  saves.request();
  const first = close();
  busy = false;
  await first;
  assert.equal(closed, false);
  ok = true;
  saves.request();
  await close();
  assert.equal(closed, true);
});

test("demander l’arrêt ne suffit pas pour quitter tant que le moteur travaille", async () => {
  let working = true;
  const events = [];
  const close = guardClose(async () => {
    events.push("annulation");
    await whenIdle(() => working);
    return true;
  }, async () => events.push("fermeture"), assert.fail);
  const done = close();
  await Promise.resolve();
  assert.deepEqual(events, ["annulation"]);
  events.push("nettoyage");
  working = false;
  await done;
  assert.deepEqual(events, ["annulation", "nettoyage", "fermeture"]);
});

test("menu Windows et Linux pendant un calcul, Ctrl+Q et les deux sauvegardes restent accessibles", async t => {
  const { installAppMenu } = await import("../src/ui/app-menu.ts");
  const commands = new Map(), enabled = new Map(), calls = [];
  let rid = 0;
  globalThis.window = { __TAURI_INTERNALS__: {
    transformCallback: () => ++rid,
    invoke: async (command, args) => {
      if (command === "plugin:menu|new") {
        const { options, handler } = args;
        const id = ++rid;
        if (options.id) commands.set(options.id, { ...options, handler, rid: id });
        for (const item of options.items ?? []) if (item.id) commands.set(item.id, item);
        return [id, options.id ?? String(id)];
      }
      if (command === "plugin:menu|set_enabled") enabled.set(args.rid, args.enabled);
    },
  } };
  t.after(() => { delete globalThis.window; });
  const menu = await installAppMenu({
    available: () => false,
    quit: () => calls.push("quit"),
    saveProject: asNew => calls.push(asNew ? "saveAs" : "save"),
  });
  await menu.update({ hasProject: false, canSave: true, canRedo: false, recentProjects: [] });
  assert.equal(enabled.get(commands.get("save-project").rid), true);
  assert.equal(enabled.get(commands.get("save-image").rid), false);
  assert.equal(commands.get("quit").accelerator, "CmdOrCtrl+Q");
  assert.notEqual(commands.get("copy-diagnostic").enabled, false);
  assert.match(commands.get("copy-diagnostic").text, /diagnostic/i);
  for (const id of ["save-project", "save-project-as", "quit"]) commands.get(id).handler.onmessage(id);
  assert.deepEqual(calls, ["save", "saveAs", "quit"]);
});
