import assert from "node:assert/strict";
import test from "node:test";
import { EditQueue } from "../src/ui/edit-queue.ts";
import { DustForm, noticeText } from "../src/ui/dust-form.ts";
import { dustAt } from "../src/ui/dust-overlay.ts";

const zone = (id, values = {}) => ({
  id, name: String(id), kind: "dark", x: 100 * id, y: 100, radius: 40, axisRatio: 1, angle: 0, halo: null,
  power: 100, maxPower: 150, soft: 25, enabled: true, blocked: false, suggested: false, removable: false, limits: [21, 336], ...values,
});
const view = (zones, values = {}) => ({ zones, diffuse: false, changed: false, canUndo: false, ...values });

test("les réglages partent dans l’ordre et un essai dépassé n’est pas calculé", async () => {
  const done = [];
  let release;
  const gate = new Promise(resolve => { release = resolve; });
  const queue = new EditQueue(async (edit, last) => {
    if (edit === "essai 1") await gate;
    done.push([edit, last()]);
  });
  queue.push("essai 1", true);
  queue.push("essai 2", true);
  queue.push("essai 3", true);
  queue.push("gardé");
  queue.push("décoché");
  release();
  await queue.idle();
  assert.deepEqual(done, [["essai 1", false], ["gardé", false], ["décoché", true]]);
  queue.push("suite");
  await queue.idle();
  assert.equal(done.length, 4);
});

test("la liste, le bilan et les états des points", () => {
  const form = new DustForm();
  assert.equal(form.html(false, false), "");
  assert.ok(!form.empty);
  form.update(view([]));
  assert.ok(form.empty && !form.html(false, false).includes("<ul>"));
  form.update(view([zone(1), zone(2, { kind: "bright" }), zone(3, { kind: "pair", soft: null, enabled: false }), zone(4)]));
  assert.equal(form.count, 3);
  assert.equal(form.summary(false), "2 ombres · 1 halo clair · 1 ombre et halo décalé");
  assert.equal(form.summary(true), "2 ombres · 1 halo clair");
  form.select(3);
  assert.ok(!form.html(false, false).includes('id="dust-soft"'), "la douceur d’une paire ne se règle pas");
  form.select(1);
  assert.ok(form.html(false, false).includes('id="dust-soft"'));
  assert.ok(!form.html(false, false).includes("data-dust-remove"));
  form.select(1);
  assert.equal(form.selected, null);
  form.update(view([zone(2, { name: '<img src="x">' })]));
  assert.ok(!form.html(false, false).includes("<img"));
});

test("une trace suggérée attend d’être cochée et ne part jamais sans cela", () => {
  const form = new DustForm();
  const pair = { kind: "pair", soft: null };
  form.update(view([zone(1, pair), zone(2, { ...pair, enabled: false, suggested: true })]));
  assert.equal(form.summary(false), "1 ombre et halo décalé · 1 à vérifier");
  assert.equal(form.summary(true), "1 ombre et halo décalé");
  assert.deepEqual([form.count, form.found.length, form.zones.length], [1, 1, 2]);
  assert.equal(form.html(false, false).split("à vérifier").length, 2);
  assert.ok(form.html(false, false).includes("Tout décocher"), "une suggestion se coche une par une");
  form.share = { state: "offer" };
  assert.ok(!form.shareHtml(false).includes('data-dust-select="2"') && form.shareHtml(false).includes("ce point"));
  form.update(view([zone(1, pair), zone(2, pair)]));
  assert.equal(form.summary(false), "2 ombres et halos décalés");
});

test("un anneau marqué est choisi, un refus garde le pointage", () => {
  const form = new DustForm();
  form.update(view([zone(1)]));
  form.mark(true);
  form.receive({ kind: "refused", reason: "skySectors", visible: 7 });
  assert.ok(form.marking && form.message.includes("7"));
  form.update(view([zone(1), zone(2, { name: "A" })]));
  form.receive({ kind: "added", id: 2, name: "A" });
  assert.ok(!form.marking && form.selected === 2 && form.message.includes("A"));
  assert.ok(noticeText({ kind: "refused", reason: "inconnu" }).length > 10);
});

test("un réglage de place refait la mesure, l’intensité seule non", () => {
  const form = new DustForm();
  const edits = [];
  form.onEdit = edit => edits.push(edit);
  form.update(view([zone(1)]));
  form.adjust({ power: 80 }, true);
  assert.equal(edits.length, 0, "aucun point choisi");
  form.select(1);
  form.adjust({ power: 80 }, false);
  form.adjust({ radius: 55 }, true);
  assert.deepEqual(edits, [
    { type: "adjust", id: 1, power: 80, soft: 25, keep: false },
    { type: "adjust", id: 1, power: 80, soft: 25, keep: true, x: 100, y: 100, radius: 55 },
  ]);
});

test("le pointeur distingue le bord, le centre et l’anneau", () => {
  const zones = [zone(1), zone(2, { x: 120, radius: 200 })];
  assert.equal(dustAt(zones, null, { x: 100, y: 100 }, 5).zone.id, 1, "le plus petit anneau d’abord");
  assert.equal(dustAt(zones, 1, { x: 141, y: 100 }, 5).part, "radius");
  assert.equal(dustAt(zones, 1, { x: 101, y: 100 }, 5).part, "centre");
  assert.equal(dustAt(zones, 1, { x: 250, y: 100 }, 5).zone.id, 2);
  assert.equal(dustAt(zones, 1, { x: 900, y: 900 }, 5), null);
});

test("un point gêné par un autre ne bloque pas « Tout décocher »", () => {
  const form = new DustForm();
  form.update(view([zone(1), zone(2, { enabled: false, blocked: true })]));
  assert.ok(form.html(false, false).includes("Tout décocher"));
  form.update(view([zone(1), zone(2, { enabled: false })]));
  assert.ok(form.html(false, false).includes("Tout cocher"));
});

const lot = { kind: "ready", model: "v4", version: "4.2", host: "exemple.org", bytes: 7_940_000,
  points: [{ id: 1, decision: "validated", area: [10, 20, 300, 200] }, { id: 2, decision: "invalidated", area: [0, 0, 90, 90] }] };
const offered = () => {
  const form = new DustForm();
  const actions = [];
  form.onShare = action => actions.push(action);
  form.update(view([zone(1), zone(2, { enabled: false })]));
  form.answer({ kind: "offer" });
  return { form, actions };
};

test("le partage montre son contenu avant l’accord", () => {
  const { form, actions } = offered();
  assert.ok(form.shareHtml(false).includes("ces 2 points") && form.html(false, true).includes("data-dust-enable"));
  assert.deepEqual(form.cutouts, []);
  form.shareClick("send");
  assert.deepEqual(actions, [], "aucun envoi depuis la question");
  form.shareClick("open");
  assert.match(form.shareHtml(false), /data-dust-share="open"[^>]*disabled/);
  form.answer(lot);
  const html = form.shareHtml(false);
  for (const text of ["Validé", "Invalidé", "7,9", "exemple.org", "Modèle V4 · ByeByeDonut 4.2", "Partager les 2 points"]) assert.ok(html.includes(text), text);
  assert.equal(form.html(false, true), "", "une seule liste à l’écran");
  assert.equal(form.cutouts.length, 2);
  form.shareClick("send");
  assert.ok(form.shareHtml(false).includes("Envoi en cours") && !form.shareHtml(false).includes("data-dust-share"));
  assert.deepEqual(actions, ["prepare", "send"]);
  form.answer({ kind: "received", already: false });
  assert.ok(form.shareHtml(false).includes("Merci") && form.html(false, true).includes("data-dust-enable"));
});

test("un échec se réessaie et annonce le nouveau poids", () => {
  const { form } = offered();
  form.answer(lot);
  form.answer({ kind: "unavailable", reason: "status", status: 503 });
  assert.ok(form.shareHtml(false).includes("HTTP 503") && form.shareHtml(false).includes("Réessayer") && form.shareHtml(false).includes("7,9"));
  form.answer({ kind: "unavailable", reason: "recipe", bytes: 20_500_000 });
  assert.ok(form.shareHtml(false).includes("20,5") && form.cutouts.length === 2);
});

test("sans serveur rien n’est proposé, et un nouveau réglage retire la demande", () => {
  const { form } = offered();
  form.answer({ kind: "off" });
  assert.equal(form.shareHtml(false), "");
  form.answer({ kind: "unavailable", reason: "config" });
  assert.ok(form.shareHtml(false).includes("Partage indisponible") && !form.shareHtml(false).includes("<button"));
  form.answer({ kind: "offer" });
  form.answer(lot);
  form.foldShare(true);
  assert.deepEqual(form.share, { state: "offer" });
  form.foldShare(false);
  assert.equal(form.share, null);
  form.answer({ kind: "unshareable", reason: "count", maximum: 200 });
  assert.ok(form.shareHtml(false).includes("200"));
  form.reset();
  assert.equal(form.share, null);
});
