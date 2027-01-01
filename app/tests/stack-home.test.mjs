import assert from "node:assert/strict";
import test from "node:test";
import {
  day,
  dropLabel,
  dropped,
  homeHtml,
  placesHtml,
  recentHtml,
  recents,
  remembered,
  tally,
  unreadHtml,
  within,
} from "../src/ui/stack-home.ts";

const card = (extra = {}) => ({
  object: "NGC 7023",
  filter: "L",
  poses: 148,
  seconds: 26640,
  nights: 1,
  stacked: true,
  results: ["a"],
  image: "",
  modified: Date.now(),
  ...extra,
});
test("un projet enregistré remplace ses bilans dans la liste, sans décaler les positions", () => {
  const paths = ["/b/bilan.hpstack.json", "/p/Iris.hpstack", "/c/bilan.hpstack.json"];
  const cards = new Map([
    [paths[0], card()],
    [paths[1], card({ results: ["a", "z"] })],
    [paths[2], card({ results: ["c"] })],
  ]);
  assert.deepEqual(recents(paths, cards).map((r) => r.index), [1, 2]);
  // Avant lecture, ou disque débranché, rien ne disparaît.
  assert.equal(recents(paths, new Map()).length, 3);
  assert.equal(recents(paths, new Map([[paths[0], card()], [paths[1], null]])).length, 3);
});
test("une carte dit ce qu’elle contient, ou pourquoi elle ne s’ouvre pas", () => {
  const html = (c) => recentHtml([{ path: "/x/Iris.hpstack", index: 4, card: c }]);
  assert.match(html(card()), /NGC 7023 · L.*148 poses · 7 h 24 · bilan prêt.*aujourd’hui/s);
  assert.match(html(card()), /data-do="recent:4"/);
  assert.match(html(card({ nights: 2, stacked: false })), /2 nuits · à empiler/);
  assert.match(html(card({ poses: 0, object: "" })), /Iris\.hpstack.*sans brute retenue/s);
  assert.match(html(null), /Iris\.hpstack.*Introuvable/s);
  assert.match(html(undefined), /Lecture/);
  assert.doesNotMatch(html(card({ object: "<img src=x>", image: 'x" onerror="' })), /<img/);
  assert.equal(recentHtml([]), "");
  const many = [0, 1, 2, 3, 4].map((index) => ({ path: "/" + index, index, card: card() }));
  assert.match(recentHtml(many), /Plus anciens · 2/);
});
test("les dates récentes se lisent sans calcul", () => {
  const now = new Date(2026, 11, 22, 0, 30).getTime();
  assert.equal(day(new Date(2026, 11, 22, 0, 5).getTime(), now), "aujourd’hui");
  assert.equal(day(new Date(2026, 11, 21, 23, 55).getTime(), now), "hier");
  assert.equal(day(new Date(2026, 11, 20, 1).getTime(), now), "20 décembre");
  assert.equal(day(new Date(2025, 11, 21).getTime(), now), "21 décembre 2025");
  assert.equal(day(new Date(2026, 11, 1).getTime(), now), "1er décembre");
  assert.equal(day(new Date(2025, 10, 11).getTime(), now), "11 novembre 2025");
});
test("la lecture compte les brutes et les seuls types rencontrés", () => {
  assert.match(tally("112,1,0,0,0,0,0"), /<b>112<\/b><small>brutes<.*<b>1<\/b><small>dark</s);
  assert.doesNotMatch(tally("112,1,0,0,0,0,0"), /flat/);
  assert.match(tally(""), /<b>0<\/b><small>brute</);
  assert.doesNotMatch(tally("0,30,0,0,0,0,0", "dark"), /brute/);
});
test("l’accueil garde une seule action principale", () => {
  const html = homeHtml({ note: "", extra: "", recent: "", places: "" });
  assert.equal(html.match(/class="primary"/g).length, 1);
  assert.equal(dropLabel(["/nuits/2026-09-12"]), "Lâche pour importer « 2026-09-12 »");
  assert.equal(dropLabel(["/a", "/b"]), "Lâche pour importer 2 éléments");
});
test("le dossier et la bibliothèque disent leur état", () => {
  const p = { folder: "", free: "", reachable: true, library: [], unavailable: new Set(), known: 0, open: false };
  assert.match(placesHtml(p), /à choisir plus tard.*vide.*Ajouter…/s);
  const full = { ...p, folder: "/Volumes/SD/Astro/Empilements", free: "130 Go", library: ["/d", "/f"], known: 30, open: true };
  assert.match(placesHtml(full), /Astro\/Empilements<.*130 Go libres.*2 dossiers.*forget:1.*Vérifier 30 calibrations/s);
  assert.doesNotMatch(placesHtml({ ...full, free: "" }), /libres/);
  assert.match(placesHtml({ ...full, reachable: false }), /inaccessible/);
});
test("la bibliothèque distingue un disque débranché d’un NAS accessible sans perdre les chemins", () => {
  const drive = "/Volumes/<USB>/Masters", nas = "/Volumes/astronomie/Dark";
  const p = { folder: "", free: "", reachable: true, library: [drive, nas], unavailable: new Set([drive]), known: 50, open: false };
  const closed = placesHtml(p);
  assert.match(closed, /Bibliothèque de calibrations · 1 dossier inaccessible sur 2/);
  assert.doesNotMatch(closed, /Masters|checkLibrary/);
  const opened = placesHtml({ ...p, open: true });
  assert.match(opened, /Masters<\/span><strong class="warn">Inaccessible<\/strong>.*forget:0/);
  assert.match(opened, /Dark<\/span><button.*forget:1/);
  assert.doesNotMatch(opened, /<USB>/);
  assert.match(opened, /checkLibrary.*Vérifier à nouveau.*Vérifier 50 calibrations/s);
  assert.match(placesHtml({ ...p, library: [drive] }), /Bibliothèque de calibrations · Inaccessible/);
  assert.match(placesHtml({ ...p, unavailable: new Set(p.library) }), /2 dossiers inaccessibles sur 2/);
  const reconnected = placesHtml({ ...p, open: true, unavailable: new Set() });
  assert.match(reconnected, /Bibliothèque de calibrations · 2 dossiers/);
  assert.doesNotMatch(reconnected, /inaccessible|checkLibrary/i);
  assert.doesNotMatch(placesHtml({ ...p, library: [nas] }), /inaccessible/i);
});
test("un dossier sans image compatible dit quels fichiers n’ont pas été lus", () => {
  assert.equal(unreadHtml([]), "");
  assert.equal(unreadHtml([{ path: "/a.fits", reason: "Doublon identique" }]), "");
  const issues = Array.from({ length: 14 }, (_, i) => ({ path: `/nuit/${i}.tiff`, reason: "Hors inventaire FITS · Siril" }));
  assert.match(unreadHtml(issues), /14 éléments non lus.*0\.tiff · format non pris en charge.*Et 2 autres/s);
});
test("un fichier de métadonnées déposé avec les images ne bloque pas l’import", () => {
  assert.deepEqual(dropped(["/a.fits", "/meta.json", "/b.fits"]), { add: ["/a.fits", "/b.fits"] });
  assert.deepEqual(dropped(["/n/Iris.hpstack"]), { open: "/n/Iris.hpstack", add: [] });
  assert.deepEqual(dropped(["/a.hpstack", "/b.hpstack"]), { add: [] });
  assert.equal(dropLabel(["/n/Iris.hpstack"]), "Lâche pour ouvrir « Iris.hpstack »");
});
test("une série de nuits ne chasse pas les projets de la liste", () => {
  const old = ["/1.hpstack", "/2.hpstack", "/3.hpstack"];
  const reports = Array.from({ length: 8 }, (_, i) => `/n${i}/bilan.hpstack.json`);
  const list = reports.reduce((all, path) => remembered(path, all), old);
  assert.equal(list.length, 9);
  assert.equal(list[0], reports[7]);
  assert.ok(old.every((path) => list.includes(path)));
  assert.equal(recents(list, new Map()).length, 9);
  // Le projet enregistré contient ses bilans.
  assert.deepEqual(remembered("/s.hpstack", list, reports), ["/s.hpstack", ...old]);
  assert.deepEqual(remembered("/2.hpstack", old), ["/2.hpstack", "/1.hpstack", "/3.hpstack"]);
});
test("un dossier voisin au nom proche n’est pas dans la bibliothèque", () => {
  assert.ok(within("/d/Darks/a.fits", "/d/Darks/"));
  assert.ok(within("C:\\Darks\\a.fits", "C:\\Darks"));
  assert.ok(!within("/d/Darks2/a.fits", "/d/Darks"));
});

test("l’accueil d’empilement accepte les XISF dans une sélection mixte", () => {
  const files = ["/n/light.fit", "/n/masterDark.XISF", "/n/masterFlat.xisf"];
  assert.deepEqual(dropped(files), { add: files });
  assert.match(homeHtml({ note: "", extra: "", recent: "", places: "" }), /choisir des fichiers FITS ou XISF/);
});
