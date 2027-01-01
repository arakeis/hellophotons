import assert from "node:assert/strict";
import test from "node:test";
import { choice, emptyProject, retained, targetKey } from "../src/ui/stack-model.ts";
import { answer, sharpOnly, shots, suggest } from "../src/ui/stack-summary.ts";
import { gain, sampled, summaryHtml, wanted } from "../src/ui/stack-pile.ts";
import { band, caption, liveHtml, Progress } from "../src/ui/stack-live.ts";

const good = { stars: 200, width: 3, round: 0.9, background: 130, gradient: 4, noise: 2, saturation: 0, invalid: 0, trail: null };
let id = 0;
const frame = (extra = {}) => ({
  path: `/ciel/${++id}.fits`, hash: "h" + id, kind: "light", object: "IC 5070", filter: "L", night: "2026-09-10",
  date: `2026-09-10T22:${String(id % 60).padStart(2, "0")}:00`, camera: "ASI294", exposure: 120, temp: -10, gain: 121, offset: 30,
  focal: 800, bin: [1, 1], bayer: "RGGB", channels: 1, bits: 16, bytes: 1, width: 4144, height: 2822, master: false, library: false,
  creator: "", metrics: good, ...extra,
});
const many = (n, extra) => Array.from({ length: n }, () => frame(extra));
const dark = (n, extra = {}) => many(n, { kind: "dark", object: "", filter: "", ...extra });
const flat = (n, extra = {}) => many(n, { kind: "flat", object: "", exposure: 2, ...extra });
const darkFlat = (n) => many(n, { kind: "darkFlat", object: "", filter: "", exposure: 2 });
function project(...sets) {
  const p = emptyProject();
  p.frames = sets.flat();
  p.folder = "/travail";
  p.target = targetKey(p.frames.find((f) => f.kind === "light"));
  suggest(p);
  return p;
}
const folder = { id: "folder", state: "ok", title: "Résultat dans « travail »", text: "/travail", more: [], action: ["folder", "Changer…"] };
const html = (p, extra = {}) => summaryHtml(p, { folder, targets: "", open: "", tiles: new Map(), subtitle: "IC 5070", ...extra });
const count = (text, pattern) => text.match(pattern)?.length ?? 0;
/** Portion d’écran d’un élément de l’équation. */
const part = (text, name) => text.split(`class="sk-part ${name}"`)[1].split("</section>")[0];
const cards = (text, name) => count(part(text, name), /data-tile=/g);

test("l’alerte de bibliothèque explique une calibration absente sans masquer le lot compatible", () => {
  const p = project(many(9), dark(50, { library: true }));
  const libraryWarning = "Bibliothèque de calibrations · 1 dossier inaccessible sur 2";
  for (const open of ["settings", "flat"]) assert.match(html(p, { open, libraryWarning }), /1 dossier inaccessible/);
  assert.doesNotMatch(html(p, { open: "dark", libraryWarning }), /1 dossier inaccessible/);
  assert.match(html(project(many(9)), { open: "dark", libraryWarning }), /1 dossier inaccessible/);
});

test("l’équation montre les poses, les darks, les flats et le résultat", () => {
  const p = project(many(9), dark(12), flat(15), darkFlat(15));
  const page = html(p);
  assert.deepEqual([cards(page, "poses"), cards(page, "dark"), cards(page, "flat"), cards(page, "result")], [9, 12, 15, 1]);
  assert.match(page, /<h1>IC 5070<\/h1>/);
  assert.match(part(page, "result"), /FITS · RVB/);
  assert.doesNotMatch(page, /class="miss|class="chips"|Changer…/);
  assert.match(part(page,"poses"), /data-do="step:2"/);
  assert.match(part(page,"result"), /data-do="line:folder"/);
  assert.match(html(p,{open:"folder"}), /Changer…/);
});
test("la durée de chaque pose accompagne leur nombre, même quand elle varie", () => {
  const long = many(4, { exposure: 300 }), short = many(12, { exposure: 60 });
  assert.equal(shots(long), "4 poses de 300 s");
  assert.equal(shots(long.slice(1, 2)), "1 pose de 300 s");
  assert.equal(shots([...short, ...long]), "4 poses de 300 s + 12 de 60 s");
  assert.equal(shots([...long, ...many(2, { exposure: 0 })]), "4 poses de 300 s + 2 sans durée");
  assert.equal(shots(many(2, { exposure: 0 })), "2 poses");
  assert.equal(shots([0.5, 30, 60, 300].flatMap((exposure) => many(3, { exposure }))), "12 poses de 0,5 à 300 s");
  const page = html(project(long, short, dark(12, { exposure: 300 }), dark(12, { exposure: 60 })));
  assert.match(part(page, "poses"), /4 poses de 300 s \+ 12 de 60 s/);
});
test("une calibration absente laisse un cadre vide, un bias remplace le dark", () => {
  assert.match(part(html(project(many(8))), "dark"), /miss none/);
  const p = project(many(8), many(20, { kind: "bias", object: "", filter: "", exposure: 0.001 }));
  const page = html(p);
  assert.ok(choice(p, retained(p)[0]).links.bias.length);
  assert.equal(cards(page, "dark"), 20);
  assert.match(part(page, "dark"), /Sans dark, avec un bias/);
});
test("la question sur les flats se pose à leur place, les autres au-dessus de la pile", () => {
  const p = project(many(8), dark(12), flat(15, { night: "2026-08-01", date: "2026-08-01T22:00:00" }), darkFlat(15));
  const page = html(p);
  assert.match(part(page, "flat"), /miss ask/);
  assert.match(page.split('class="sk-part flat"')[1].split('class="sk-part result"')[0], /answer:flats\/0/);
  answer(p, "flats", "yes");
  assert.equal(cards(html(p), "flat"), 15);
  const two = html(project(many(8), many(6, { night: "2026-09-12", date: "2026-09-12T22:00:00" })));
  assert.ok(two.indexOf("answer:nights/0") < two.indexOf("sk-eq"));
});
test("plusieurs nuits se séparent dans la pile et donnent une image chacune", () => {
  const p = project(many(8), many(6, { night: "2026-09-12", date: "2026-09-12T22:00:00" }));
  answer(p, "nights", "separate");
  const page = html(p);
  assert.match(html(p, {open:"settings"}), /10 septembre · 8 poses.*12 septembre · 6 poses/s);
  // Un vide de trois cartes entre les deux nuits.
  assert.match(part(page, "poses"), /--n:7;.*--n:11;/s);
  assert.equal(cards(page, "result"), 2);
  assert.match(part(page, "result"), /Tes 2 images.*Une par nuit/s);
});
test("les poses moins nettes sont marquées dans la pile, puis posées à côté", () => {
  const p = project(many(10), many(8, { metrics: { ...good, width: 4.5 } }));
  p.frames.forEach((f, i) => (f.date = `2026-09-10T22:${String(i).padStart(2, "0")}:00`));
  suggest(p);
  assert.equal(count(part(html(p), "poses"), /class="soft/g), 8);
  assert.match(html(p), /data-do="sharpOnly"/);
  sharpOnly(p, true);
  const page = html(p);
  assert.equal(count(part(page, "poses"), /class="soft/g), 0);
  assert.match(page, /8 poses à l’écart.*data-do="line:sharp"/s);
  assert.match(page, /data-do="softBack"/);
  assert.match(html(p, { open: "sharp" }), /sk-sheet.*<div class="sk-sum" inert>/s);
});
test("une longue série reste une pile courte, de la première à la dernière pose", () => {
  assert.deepEqual([sampled(3), sampled(300).length, sampled(300)[0], sampled(300).at(-1)], [[0, 1, 2], 50, 0, 299]);
  assert.equal(new Set(sampled(51)).size, 50);
  const p = project(many(300), dark(100));
  assert.deepEqual([cards(html(p), "poses"), cards(html(p), "dark")], [50, 24]);
  assert.ok(wanted(p).length <= 55);
  assert.equal(wanted(p)[0], retained(p).at(-1));
  assert.deepEqual([gain(2), gain(49)], ["1,4", "7"]);
});
test("les noms de fichiers et les vignettes douteuses ne passent pas dans la page", () => {
  const p = project(many(6, { object: "<b>" }), dark(12, { path: '/x/"><img src=x>.fits' }));
  const tiles = new Map(p.frames.map((f) => [f.hash, 'data:image/jpeg;base64,AA");background:url(http://x']));
  const page = html(p, { tiles, open: "dark", subtitle: "<img src=x>" });
  assert.doesNotMatch(page, /<img|http:/);
});

const names = ["a.fit", "b.fit", "c.fit", "d.fit", "e.fit", "f.fit"];
const event = (stage, n, total, message = "") => ({ stage, n, total, message, free: null });
const view = (look, poses, grain = null) => ({ look, poses, image: "", size: [10, 8], stars: [[0.1, 0.2]], grain });
test("la pile suit l’alignement et range les poses mises de côté", () => {
  const p = new Progress(names, 0);
  p.receive(event("Mesures", 2, 6, "c.fit"), 100);
  assert.deepEqual([p.step, p.now, p.title, p.count], [0, 2, "Je repère tes étoiles", "3 / 6"]);
  p.receive(event("Alignement", 6, 6, "Références contrôlées"), 200);
  assert.equal(p.aligned, 5);
  p.receive(event("Projection", 0, 4, "a.fit"), 300);
  p.receive(event("Projection", 1, 4, "c.fit"), 400);
  assert.deepEqual([p.joined, [...p.out], p.now], [2, [1], 2]);
  p.receive(event("Projection", 2, 4, "d.fit"), 500);
  p.receive(event("Projection", 3, 4, "e.fit"), 600);
  p.receive(event("Projection", 4, 4, "Toutes les brutes sont alignées"), 700);
  assert.deepEqual([[...p.out], p.kept, p.now], [[1, 5], 4, -1]);
});
test("le debayering a son nom, sans fausser le compteur ni la pile", () => {
  const p = new Progress(names, 0);
  const seen = [];
  ["a.fit", "c.fit", "d.fit", "e.fit"].forEach((name, i) => {
    p.receive(event("Debayering", i, 4, name), 1000 * i);
    seen.push([p.part, p.now, p.count]);
    p.receive(event("Projection", i, 4, name), 1000 * i + 100);
    seen.push([p.part, p.now, p.count]);
  });
  assert.deepEqual(seen.slice(2, 4), [["debayer", 2, "2 / 4"], ["align", 2, "2 / 4"]]);
  assert.deepEqual([p.title, p.step, p.joined, [...p.out]], ["Ton image se forme", 1, 4, [1]]);
  assert.deepEqual(p.entries.slice(0, 2).map((x) => [x.name, x.count]), [["Debayering", "1/4"], ["Alignement · application", "1/4"]]);
  assert.equal(p.left(3100), "reste ≈ 1 s pour cette opération");
  p.receive(event("Projection", 4, 4, "4 poses alignées"), 5000);
  assert.deepEqual([p.part, [...p.out], p.now], ["", [1, 5], -1]);
  // Une caméra monochrome ou une pose reprise n’en a pas.
  const mono = new Progress(names, 0);
  mono.receive(event("Projection", 0, 6, "a.fit"), 0);
  mono.receive(event("Projection", 1, 6, "b.fit"), 0);
  assert.deepEqual([mono.part, mono.joined], ["", 1]);
});
test("des noms identiques d’une nuit à l’autre suivent l’ordre des poses", () => {
  const p = new Progress(["1.fit", "2.fit", "1.fit", "2.fit"], 0);
  ["1.fit", "2.fit", "1.fit"].forEach((name, i) => p.receive(event("Projection", i, 4, name), i));
  assert.deepEqual([p.joined, p.out.size], [2, 0]);
});
test("chaque étape avance sans reculer, même quand des opérations sont sautées", () => {
  const p = new Progress(names, 0);
  let last = 0;
  const step = (stage, total) => {
    for (let n = 0; n <= total; ++n) {
      const before = p.step;
      p.receive(event(stage, n, total), 0);
      if (p.step === before) assert.ok(p.fraction >= last, stage);
      assert.ok(p.fraction <= 1 + 1e-9);
      last = p.fraction;
    }
  };
  step("Mesures", 6);
  assert.ok(Math.abs(p.fraction - 1) < 1e-9);
  step("Alignement", 6);
  step("Alignement", 6);
  step("Projection", 6);
  assert.ok(Math.abs(p.fraction - 1) < 1e-9);
  step("Intégration", 9);
  step("Bilan", 1);
  assert.equal(p.step, 3);
});
test("le journal emploie les termes usuels et ne garde pas ceux du moteur", () => {
  const p = new Progress(names, 0);
  for (const stage of ["Mesures", "Alignement", "Reprise", "Projection", "Intégration"]) p.receive(event(stage, 0, 10), 0);
  assert.deepEqual(p.entries.map((x) => x.name), ["Détection des étoiles", "Alignement · calcul", "Fichiers de travail", "Alignement · application", "Empilement"]);
  assert.deepEqual([p.entries[0].count, p.entries[4].count], ["1/10", "0 %"]);
  const page = liveHtml({ hashes: ["h1", "h2"], tiles: new Map(), subtitle: "<i>", steps: 4, term: (x) => x });
  assert.match(page, /Calibration.*Alignement.*Empilement.*Vérification/s);
  assert.doesNotMatch(page, /Projection|Recalage|Intégration|<p><i>/);
  assert.equal(count(page, /style="--n:[01];;--x/g) + count(page, /style="--n:[01];--x/g), 2);
});
test("un long silence est signalé, une opération habituelle non", () => {
  const p = new Progress(names, 0);
  p.receive(event("Projection", 0, 6, "a.fit"), 1000);
  assert.equal(p.quiet(7000), 0);
  assert.equal(p.quiet(11000), 10000);
  p.receive(event("Projection", 1, 6, "b.fit"), 11000);
  assert.equal(p.quiet(26000), 0);
  assert.equal(p.quiet(32000), 21000);
});
test("la légende suit l’aperçu et la bande suit le canal", () => {
  const p = new Progress(names, 0, { rejecting: false });
  assert.match(caption(p)[0], /arrive/);
  p.receive(event("Mesures", 0, 6), 0);
  p.show(view("pose", 1));
  assert.deepEqual(caption(p), ["Une seule pose", "Les cercles montrent les étoiles repérées"]);
  p.receive(event("Projection", 2, 6, "c.fit"), 0);
  p.show(view("stack", 3, 1.7));
  assert.equal(caption(p)[0], "Aperçu provisoire · 3 poses");
  assert.deepEqual(p.curve, [[3, 1.7]]);
  p.receive(event("Intégration", 5, 10, "Canal vert · 50 %"), 0);
  assert.deepEqual([p.title, caption(p)[1], band(p, 3)], ["J’empile tes poses", "Canal vert", { channel: 1, top: 0.5 }]);
  p.receive(event("Vérification", 0, 3), 0);
  p.show(view("result", 6));
  assert.deepEqual([caption(p)[0], band(p, 3)], ["6 poses réunies", undefined]);
});

test("une alerte se lit sous la calibration qu’elle concerne, sans coche verte", () => {
  const p = project(many(8), dark(12, { temp: -2 }));
  const c = choice(p, retained(p)[0]);
  c.auto = false;
  c.links.dark = p.frames.filter((f) => f.kind === "dark").map((f) => f.hash);
  const page = html(p);
  assert.match(part(page, "dark"), /sk-ic none.*8 °C d’écart/s);
  assert.doesNotMatch(part(page, "flat"), /écart/);
});
test("le détail montre les poses de sa propre ligne et une pose habituelle déjà chargée", () => {
  const p = project(many(60), many(8, { metrics: { ...good, width: 4.5 } }), many(80));
  p.frames.forEach((f, i) => {
    f.date = `2026-09-10T${20 + Math.floor(i / 60)}:${String(i % 60).padStart(2, "0")}:00`;
    f.metrics = { ...f.metrics, stars: 200 + (i % 37) };
  });
  const weakest = p.frames[100];
  weakest.metrics = { ...good, stars: 20 };
  p.triage = { [p.target]: { auto: true, hashes: [weakest.hash], soft: p.frames.slice(60, 68).map((f) => f.hash) } };
  p.excluded = [weakest.hash, ...p.triage[p.target].soft];
  const needed = new Set(wanted(p).map((f) => f.hash));
  for (const [open, own] of [["triage", [weakest]], ["sharp", p.frames.slice(60, 63)]]) {
    const page = html(p, { open });
    assert.match(page, /sk-sheet/, open);
    const shown = [...page.split("sk-sum")[0].matchAll(/data-tile="(\w+)"/g)].map((x) => x[1]);
    assert.deepEqual(shown.slice(0, -1), own.map((f) => f.hash));
    assert.ok(shown.every((x) => needed.has(x)), open);
  }
});
test("la baisse de netteté passe avant la pile, et chaque ligne prête s’ouvre au clavier", () => {
  const p = project(many(10), many(8, { metrics: { ...good, width: 4.5 } }));
  p.frames.forEach((f, i) => (f.date = `2026-09-10T22:${String(i).padStart(2, "0")}:00`));
  suggest(p);
  const page = html(p);
  assert.ok(page.indexOf('data-do="sharpOnly"') < page.indexOf("sk-eq"));
  assert.match(page, /sk-sum tight/);
  assert.match(html(p,{open:"settings"}), /line:folder.*line:safe/s);
  assert.match(html(p, { open: "safe" }), /sk-sheet.*mises de côté et listées au bilan/s);
});
test("un master et des darks à combiner restent distincts, une nuit d’une pose n’annonce aucun gain", () => {
  const p = project(many(8), many(8, { exposure: 300 }), dark(1, { master: true }), dark(20, { exposure: 300 }));
  const block = part(html(p), "dark");
  assert.match(block, /1 master et 20 darks associés/);
  assert.deepEqual([count(block, /class="dark master"/g), count(block, /class="dark"/g)], [1, 20]);
  const q = project(many(8), many(1, { night: "2026-09-12", date: "2026-09-12T22:00:00" }));
  answer(q, "nights", "separate");
  assert.match(part(html(q), "result"), /au moins deux poses par nuit/);
  assert.doesNotMatch(part(html(q), "result"), /moins de grain/);
});
test("le temps restant repart du rang où l’opération a repris", () => {
  const p = new Progress(Array.from({ length: 200 }, (_, i) => `${i}.fit`), 0);
  for (let i = 0; i < 100; ++i) p.receive(event("Mesures", i, 200), i * 3000);
  p.receive(event("Masters", 0, 1), 300000);
  assert.ok(p.fraction < 0.6);
  for (let i = 100; i < 110; ++i) p.receive(event("Mesures", i, 200), 300000 + (i - 100) * 3000);
  assert.equal(p.left(327000), "reste ≈ 4 min 33 pour cette opération");
  assert.ok(p.fraction < 0.65, String(p.fraction));
  // Une seconde passe sous le même nom recommence son décompte.
  const q = new Progress(names, 0);
  for (let i = 0; i <= 15; ++i) q.receive(event("Pixels défectueux", i, 15), i * 1000);
  for (let i = 0; i < 5; ++i) q.receive(event("Pixels défectueux", i, 15), 16000 + i * 1000);
  assert.equal(q.left(20000), "reste ≈ 11 s pour cette opération");
});
test("les titres ne promettent que ce que le moteur fait", () => {
  const p = new Progress(names, 0);
  p.receive(event("Projection", 0, 4, "a.fit"), 0);
  p.receive(event("Projection", 4, 4, "4 poses alignées"), 0);
  p.out = new Set([1, 5]);
  p.receive(event("Intégration", 1, 9, "Canal rouge · 11 %"), 0);
  assert.equal(p.title, "J’empile tes poses");
  p.show(view("result", 4));
  p.receive(event("Écriture", 0, 2), 0);
  assert.equal(caption(p)[1], "Enregistrement de l’image");
  p.receive(event("Vérification", 0, 2), 0);
  assert.equal(caption(p)[1], "Contrôle des fichiers enregistrés");
  const only = new Progress(names, 0, { partial: true });
  only.receive(event("Alignement", 6, 6), 0);
  assert.ok(Math.abs(only.fraction - 1) < 1e-9);
});

test("un dark changé de type se corrige sous les darks, sans accuser les poses", () => {
  const p = project(many(8), dark(20));
  choice(p, retained(p)[0]).auto = false;
  p.frames.find((f) => f.kind === "dark").kind = "unknown";
  const page = html(p);
  assert.match(part(page, "dark"), /sk-ic ask.*type d’image.*Reprendre la proposition/s);
  assert.doesNotMatch(page, /ne peuvent pas être empilées/);
});

test("les masters à vérifier se trouvent sur leur carte et les poses déjà calibrées sont identifiées", () => {
  const xisf = { master: true, bits: -32, gain: null, creator: "PixInsight" };
  const page = html(project(many(4, { filter: "" }), dark(1, xisf), flat(1, { ...xisf, filter: "NoFilter" })));
  assert.match(part(page, "dark"), /data-do="reviewMaster:dark:0".*Vérifier le master dark/);
  assert.match(part(page, "flat"), /data-do="reviewFlatFilter:0:.*Vérifier le filtre du master flat/);
  const calibrated = html(project(many(4, { applied: ["dark", "flat"] }), dark(1, xisf), flat(1, xisf)));
  assert.match(part(calibrated, "dark"), /Niveau noir déjà corrigé/);
  assert.match(part(calibrated, "flat"), /Flat déjà appliqué/);
  assert.doesNotMatch(calibrated, /reviewMaster:|reviewFlatFilter:/);
});
