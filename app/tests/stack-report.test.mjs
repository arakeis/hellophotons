import test from "node:test";
import assert from "node:assert/strict";
import { defaults } from "../src/ui/stack-model.ts";
import { reportActions, reportBack, reportHtml, reportPanel } from "../src/ui/stack-report.ts";

const zones = ["Centre", "Haut gauche", "Haut droit", "Bas gauche", "Bas droit"];
const jpeg = (x) => "data:image/jpeg;base64," + x;
const pair = (id) => ({ before: jpeg("BEFORE"), after: jpeg(id) });
function report(night = "2026-09-10", filter = "L") {
  const light = (i, night) => ({
    hash: String(i),
    night,
    filter,
    object: "IC 5070",
    date: night + "T21:40:00",
    camera: "ASI294",
    exposure: 120,
    path: "/obs/" + i + ".fits",
  });
  const lights = [light(1, night), light(2, night), light(3, night)];
  return {
    hash: filter.repeat(64),
    path: "/obs/bilan.hpstack.json",
    fits: "/obs/resultat.fits",
    preparation: {
      frames: lights,
      seconds: 360,
      masters: [],
      bounds: { width: 4144, height: 2822, channels: 3 },
      asides: [],
    },
    comparison: {
      ...pair("RESULT"),
      stars: zones.map((_, i) => pair("STAR" + i)),
      background: pair("SKY"),
      dispersion: [14.34, 2.1],
      trail: null,
      mask: null,
      witness: 2,
      watch: 1,
    },
    plan: { groups: [{ lights }], settings: defaults() },
    released: 1000000,
    elapsedMs: 72000,
    available: 16384,
    rejected: 1024,
    empty: 20,
  };
}
const view = (...reports) => ({ index: 0, reports, batch: [], failures: [], origin: null });
test("le bilan présente le résultat et les extraits empilés sans comparateur", () => {
  const v = view(report()),
    html = reportHtml(v);
  assert.match(html, /6 min/);
  assert.match(html, /3 poses de 120 s/);
  assert.doesNotMatch(html, /bilan:versions|bilan:trail|bilan:aside|data-split|data-zoom|BEFORE/);
  for (const [id, pic] of [
    ["full", "RESULT"],
    ["stars", "STAR0"],
    ["sky", "SKY"],
  ]) {
    assert.ok(html.includes('data-do="bilan:' + id + '"'));
    const panel = reportPanel(v, id, zones);
    assert.ok(panel.includes(jpeg(pic)));
    assert.doesNotMatch(panel, /BEFORE|14,34|type="range"/);
  }
  assert.match(reportPanel(v, "stars", zones), /Bas droit/);
  assert.match(reportPanel(v, "sky", zones), /2,1 unités du capteur/);
  const footer = reportBack() + reportActions();
  assert.equal(footer.match(/class="primary"/g).length, 1);
  assert.match(footer, /reviewReport.*export.*process/);
});
test("les barres de nuit sont proportionnelles au temps, y compris si les poses ont des durées différentes", () => {
  const r = report(),
    f = r.plan.groups[0].lights[2];
  f.exposure = 60;
  f.night = "2026-09-11";
  r.preparation.seconds = 300;
  r.preparation.asides.push({ name: "rejet.fit", reason: "Échelle incertaine." });
  const v = view(r),
    html = reportHtml(v);
  assert.match(html, /10 et 11 septembre 2026/);
  assert.match(html, /2 poses de 120 s \+ 1 de 60 s/);
  assert.match(html, /width:80%/);
  assert.match(html, /width:20%/);
  assert.match(html, /1 pose à l’écart/);
  assert.doesNotMatch(html, /rejet.fit/);
  assert.match(reportPanel(v, "aside", zones), /Échelle incertaine.*rejet.fit/s);
});
test("la zone de traînée indique la bonne pose, la carte de rejet reste facultative", () => {
  const r = report();
  r.comparison.trail = pair("TRACE");
  const v = view(r);
  assert.match(reportHtml(v), /bilan:trail/);
  assert.match(reportPanel(v, "trail", zones), /TRACE.*2.fits/s);
  assert.doesNotMatch(reportPanel(v, "trail", zones), /BEFORE|Voir les rejets/);
  r.comparison.mask = jpeg("MASK");
  assert.match(reportPanel(v, "trail", zones), /Voir les rejets.*MASK/s);
});
test("les bilans du dernier calcul conservent leurs indices, filtre, nuit, échec et lien au traitement", () => {
  const a = report(),
    b = report("2026-09-11", "Ha");
  const v = { ...view(a, b), origin: { hash: a.hash, path: a.path }, batch: [0, 1], failures: ["Nuit incomplète"] };
  assert.match(reportHtml(v), /2 images créées.*Nuit incomplète/s);
  const options = reportPanel(v, "versions", zones);
  assert.match(options, /newer:1.*Ha.*11 septembre.*newer:0.*10 septembre.*Traitement actuel/s);
  v.index = 1;
  assert.match(reportHtml(v), /Filtre Ha/);
  assert.doesNotMatch(reportHtml(v), /empilement plus récent/);
});
test("détails du FITS, mesures, masters et réglages restent disponibles", () => {
  const r = report();
  r.preparation.masters = [{ frame: { path: "/obs/Dark.fits" } }];
  r.defects = [37];
  r.plan.settings.method = "median";
  const details = reportPanel(view(r), "more", zones);
  for (const s of ["Médiane", "Dark.fits", "37", "resultat.fits", "SHA-256", "reveal", "locate", "revisit", "UTC"])
    assert.ok(details.includes(s));
});
test("un aperçu absent ou des libellés mal formés ne peuvent pas injecter du HTML", () => {
  const r = report();
  r.plan.groups[0].lights[0].object = '<img src="local">';
  r.comparison.after = "javascript:alert(1)";
  r.comparison.background.after = "";
  r.comparison.stars = [];
  r.fits = "<script>";
  r.preparation.asides = [{ name: "<svg onload>", reason: "<script>" }];
  const v = view(r);
  assert.match(reportHtml(v), /Aperçu indisponible/);
  assert.doesNotMatch(reportHtml(v), /javascript:|<img|bilan:stars|bilan:sky/);
  assert.doesNotMatch(reportPanel(v, "more", zones) + reportPanel(v, "aside", zones), /<script>|<svg onload/);
});
