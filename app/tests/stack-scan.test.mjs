import assert from "node:assert/strict";
import test from "node:test";
import { ScanProgress, scanHtml } from "../src/ui/stack-scan.ts";
import { filePile } from "../src/ui/stack-pile.ts";
import { stackTranslator } from "../src/i18n/stack-messages.ts";

const event = (n, total, fileName = "dark.fit") => ({
  stage: "Inventaire", stageCode: "inventory", n, total, free: null, message: "legacy",
  messageKind: "inventory", fileName, counts: [9, 0, 0, 0, 0, 0, 0],
});

test("zéro et un fichier gardent un libellé correct dans les deux langues", () => {
  const fr = stackTranslator("fr").t, en = stackTranslator("en").t;
  assert.equal(fr("stack.scan.checked", { count: 0 }), "0 parcourus");
  assert.equal(fr("stack.scan.checked", { count: 1 }), "1 parcouru");
  assert.equal(fr("stack.scan.count", { count: 1, total: 10 }), "1 fichier parcouru sur 10");
  assert.equal(en("stack.scan.count", { count: 1, total: 1 }), "1 file checked out of 1");
});

test("l’analyse compte les fichiers parcourus, y compris les fichiers écartés, sans inventer leur lecture", () => {
  const p = new ScanProgress(0);
  assert.equal(p.percent, undefined);
  assert.equal(p.left(5000), undefined);
  p.receive(event(0, 230), 1000);
  assert.equal(p.n, 0);
  assert.equal(p.remaining, 230);
  assert.equal(p.left(5000), undefined);
  p.receive(event(112, 230), 247000);
  assert.equal(p.percent, 49);
  assert.equal(p.remaining, 118); // Le dark en cours n'est pas encore compté.
  assert.equal(p.file, "dark.fit");
  assert.equal(p.left(247000), 246000 * 118 / 112);
  assert.equal(p.quiet(266999), undefined);
  assert.equal(p.quiet(267000), 20000);
  p.left(300000);
  assert.equal(p.n, 112); // Une attente ne fait pas progresser la barre.
  p.receive(event(230, 230, null), 400000);
  assert.equal(p.remaining, 0);
  assert.equal(p.file, "");
  assert.equal(p.left(400000), 0);
});

test("recherche sans total, dossier vide et protocole historique restent lisibles", () => {
  const p = new ScanProgress(0);
  p.receive({ stage: "Dossiers", n: 0, total: 0, message: "/NAS/Dark", free: null }, 2000);
  assert.equal(p.stage, "folders");
  assert.equal(p.folder, "/NAS/Dark");
  assert.equal(p.percent, undefined);
  p.receive({ stage: "Inventaire", n: 1, total: 2, message: "light.fit\t1,0,0,0,0,0,0", free: null }, 3000);
  assert.equal(p.file, "light.fit");
  assert.equal(p.remaining, 1);
  const empty = new ScanProgress(0);
  empty.receive(event(0, 0, null), 1000);
  assert.equal(empty.file, "");
  assert.equal(empty.percent, undefined);
  assert.equal(empty.left(1000), undefined);
});

test("les temps du disque local ne sont pas projetés sur les darks du NAS", () => {
  const p = new ScanProgress(0);
  // La WebView reçoit le lot d’événements en une seule fois.
  const send = (n, source, elapsedMs) => p.receive({ ...event(n, 639), source, elapsedMs }, 60000);
  send(0, 1, 0);
  send(438, 1, 8760);
  assert.equal(p.left(60000), 4020);
  send(439, 2, 8780);
  assert.equal(p.left(60000), undefined);
  send(440, 2, 10780);
  send(441, 2, 12780);
  assert.equal(p.left(60000), 396000);
  assert.equal(p.left(61000), 395000);
  assert.equal(p.left(68000), undefined);
  for (let n = 442; n <= 453; n++) send(n, 2, 12780 + (n - 441) * 50);
  assert.equal(p.left(60000), 9300);
  send(454, 3, 13400);
  assert.equal(p.left(60000), undefined);
  send(639, 3, 14000);
  assert.equal(p.left(60000), 0);
});

test("une pause du NAS n’est pas projetée sur tout le lot, un ralentissement durable est pris en compte", () => {
  const p = new ScanProgress(0);
  let ms = 0;
  for (const [i, elapsed] of [0, 30, 32, 626, 38, 33].entries()) {
    ms += elapsed;
    p.receive({ ...event(489 + i, 639), source: 2, elapsedMs: ms }, ms);
  }
  assert.ok(p.left(ms) > 4000 && p.left(ms) < 6000);
  for (let n = 495; n <= 506; n++) {
    ms += 600;
    p.receive({ ...event(n, 639), source: 2, elapsedMs: ms }, ms);
  }
  assert.equal(p.left(ms), 600 * (639 - 506));
});

test("les piles restent bornées et seul un véritable aperçu JPEG peut être affiché", () => {
  const p = new ScanProgress(0);
  p.show({ fileName: "evil.fit", image: 'x);background:url(https://example.com)' });
  assert.equal(p.preview, undefined);
  const image = "data:image/jpeg;base64,YQ==";
  p.show({ fileName: "light.fit", image });
  assert.equal(p.preview.image, image);
  assert.equal((filePile(100000, image).match(/background-image:/g) ?? []).length, 1);
  assert.equal((filePile(100000, image).match(/--n:/g) ?? []).length, 16);
  assert.doesNotMatch(filePile(0, image), /background-image/);
  assert.doesNotMatch(filePile(2, 'x" onerror="'), /background-image/);
});

test("l’écran distingue la bibliothèque, protège les noms et ne simule aucun battement", () => {
  const options = { caption: '<img src=x onerror="bad">', libraryOnly: false, hasLibrary: true };
  const page = scanHtml(options);
  assert.match(page, /Fichier en cours d’analyse|Recherche des fichiers/);
  assert.match(page, /bibliothèque de calibration/);
  assert.match(page, /Ensuite : examiner les brutes/);
  assert.match(page, /&#60;img|&lt;img/);
  assert.doesNotMatch(page, /class="ring"|class="spin"|class="beat"|<img src=x/);
  assert.match(page, /<progress hidden/);
  assert.match(scanHtml({ ...options, libraryOnly: true }), /Ensuite : vérifier les calibrations/);
  assert.match(page, /data-do="stop"/);
});
