import assert from "node:assert/strict";
import test from "node:test";
import { translator } from "../src/i18n/index.ts";
import { nativeTranslator } from "../src/i18n/native.ts";
import { constellationArticles, constellationSection } from "../src/wiki/constellations.ts";

test("la confirmation distingue un original FITS des originaux et décompte les écritures réussies", () => {
  const fr = translator("fr").t, en = translator("en").t;
  assert.match(fr("stack.workflow.updateTheHeadersOfOriginalFitsFiles", { count: 1 }), /l’en-tête du fichier FITS original/);
  assert.match(en("stack.workflow.updateTheHeadersOfOriginalFitsFiles", { count: 1 }), /header of the original FITS file/);
  assert.match(fr("stack.workflow.updateTheHeadersOfOriginalFitsFiles", { count: 2 }), /2 FITS originaux/);
  assert.match(en("stack.workflow.updateTheHeadersOfOriginalFitsFiles", { count: 2 }), /2 original FITS files/);
  assert.equal(en("stack.workflow.headersCorrected", { count: 0, failure: "Disk full" }), "No FITS files updated. Disk full");
  assert.equal(fr("stack.workflow.headersCorrected", { count: 1, failure: "" }).trim(), "1 fichier FITS corrigé.");
  assert.equal(en("stack.workflow.headersCorrected", { count: 1, failure: "" }).trim(), "1 FITS file updated.");
  assert.equal(en("stack.workflow.headersCorrected", { count: 2, failure: "" }).trim(), "2 FITS files updated.");
});

test("les compteurs singuliers et le zéro gardent leurs paramètres numériques", () => {
  const fr = translator("fr").t, en = translator("en").t;
  assert.equal(en("stack.workflow.readFiles", { count: 1, total: 12 }), "Files read · 1 of 12");
  assert.equal(fr("steps.identify.framesOfS", { count: 1, seconds: "30" }), "1 image de 30 s");
  assert.equal(en("steps.identify.framesOfS", { count: 1, seconds: "30" }), "1 frame of 30 s");
  assert.equal(fr("steps.cropForm.croppedRows", { count: 0 }), "0 lignes");
  assert.equal(fr("steps.cropForm.croppedRows", { count: 1 }), "1 ligne");
  assert.equal(fr("steps.cropForm.croppedRows", { count: 2 }), "2 lignes");
  assert.equal(fr("stack.workflow.measurementsForImages", { count: 1 }), "Mesures de 1 image");
  assert.equal(en("stack.workflow.allSetsGroupsSelectFilesOrA", { groups: 1 }), "All sets · 1 group · select files or a range");
  for (const [language, zero, one] of [["fr", "Aucune étoile fiable.", "Seulement 1 étoile fiable."], ["en", "No reliable stars.", "Only 1 reliable star."]]) {
    const native = nativeTranslator(language);
    assert.equal(native.message({ code: "error.stack.align.tooFewFrameStars", args: { count: 0 } }).text, zero);
    assert.equal(native.message({ code: "error.stack.align.tooFewFrameStars", args: { count: 1 } }).text, one);
  }
});

test("l’aide astronomique adapte les décimales sans modifier les coordonnées ni la hauteur", () => {
  const fr = constellationSection("constellation-ori", "48.5", "fr");
  const en = constellationSection("constellation-ori", "48.5", "en");
  assert.match(fr, /\+48,5°/);
  assert.match(en, /\+48\.5°/);
  const french = constellationArticles("fr"), english = constellationArticles("en");
  for (let i = 0; i < french.length; i++) {
    const values = text => [...text.matchAll(/[+-]?\d+[.,]\d+/g)].map(m => Number(m[0].replace(",", ".")));
    assert.deepEqual(values(french[i].summary), values(english[i].summary));
  }
});

test("l’historique conserve l’intensité pour les deux versions de la déconvolution", () => {
  const en = nativeTranslator("en");
  for (const process of ["sharp.deconvolution", "sharp.deconvolution.v2"]) {
    const entry = { step: 5, action: "applied", process, params: { strength: 81 }, label: "Netteté améliorée" };
    assert.equal(en.history(entry).text, "Image sharpened (deconvolution, 81%)");
  }
});
