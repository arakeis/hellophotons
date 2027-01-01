import test from "node:test";
import assert from "node:assert/strict";
import { captureCorrections, correctedTicks, offsetSeconds, offsetTicks, sampleIndices, utc } from "../src/ui/planetary/model.ts";

test("SER · dates de Jupiter en ticks, sans arrondi avant le changement d’époque", () => {
  assert.equal(utc(638713702242561773n), "2025-01-01 23:17:04.256 UTC");
  assert.equal(utc(638713702242747106n), "2025-01-01 23:17:04.274 UTC");
  assert.equal(utc(638713702442388342n), "2025-01-01 23:17:24.238 UTC");
  assert.equal(utc(621355967999999999n), "1969-12-31 23:59:59.999 UTC");
});

test("SER · corrections exactes et motivées, sans modifier les valeurs source", () => {
  const raw = 638713702242561773n;
  const corrections = captureCorrections("ASI174MM", {
    camera: " ASI174MM-Cool ", filter: " R ", offset: "-0,0000001", reason: " Journal de capture ",
  });
  assert.deepEqual(corrections, [
    {field: "camera", original: "ASI174MM", value: "ASI174MM-Cool", reason: "Journal de capture"},
    {field: "filter", original: null, value: "R", reason: "Journal de capture"},
    {field: "utcOffsetTicks", original: "0", value: "-1", reason: "Journal de capture"},
  ]);
  assert.equal(correctedTicks(raw, corrections), raw - 1n);
  assert.equal(correctedTicks(null, corrections), null);
  assert.equal(correctedTicks(raw, []), raw);
  assert.deepEqual(captureCorrections("ASI174MM", {camera: "ASI174MM", filter: "", offset: "0", reason: ""}), []);
  assert.throws(() => captureCorrections("", {camera: "", filter: "R", offset: "0", reason: " "}), /missingReason/);
});

test("SER · les décalages refusent arrondis, débordements et dates impossibles", () => {
  assert.equal(offsetTicks("+3600.1234567"), 36001234567n);
  assert.equal(offsetTicks("-0"), 0n);
  for (const value of ["", "NaN", "Infinity", "1e3", "0.00000001", "1.2.3", "315537897600", "9".repeat(100)]) {
    assert.throws(() => offsetTicks(value), /invalidOffset/);
  }
  const correction = value => [{field: "utcOffsetTicks", original: "0", value, reason: "test"}];
  assert.throws(() => correctedTicks(1n, correction("-1")), /invalidOffset/);
  assert.throws(() => correctedTicks(3155378975999999999n, correction("1")), /invalidOffset/);
  assert.equal(correctedTicks(1n, []), 1n);
});

test("SER · les vignettes gardent la première et la dernière position sans doublon", () => {
  assert.deepEqual(sampleIndices(1200), [0, 299, 599, 899, 1199]);
  for(const size of [1, 2, 3, 5, 7, 100000]) {
    const indices = sampleIndices(size);
    assert.equal(indices[0],0);
    assert.equal(indices.at(-1),size-1);
    assert.equal(new Set(indices).size,indices.length);
    assert.ok(indices.length<=5);
  }
});

test("SER · le formulaire applique, refuse et rétablit les renseignements de l’inspection", async () => {
  const { readFileSync } = await import("node:fs");
  const { stripTypeScriptTypes } = await import("node:module");
  const { runInNewContext } = await import("node:vm");
  const { translator } = await import("../src/i18n/index.ts");
  const source = readFileSync(new URL("../src/ui/planetary/controller.ts", import.meta.url), "utf8");
  const implementation = stripTypeScriptTypes(source.slice(source.indexOf("export class Planetary")).replace("export class", "class"));
  for (const language of ["fr", "en"]) {
    const { t } = translator(language);
    const Controller = runInNewContext(implementation + "\nPlanetary", {
      t, captureCorrections, correctedTicks, offsetSeconds, utc, Error,
      FormData: class { constructor(form) { this.values = form.values; } get(key) { return this.values[key]; } },
    });
    const nodes = new Map();
    const node = selector => {
      if (!nodes.has(selector)) nodes.set(selector, {textContent: "", dataset: {}});
      return nodes.get(selector);
    };
    const inspector = Object.create(Controller.prototype);
    inspector.content = {querySelector: node};
    inspector.corrections = [];
    const raw = "638713702242561773";
    node("[data-photo]").dataset.ticks = raw;
    const last = "638713702442388342";
    inspector.metadata({description: {camera: "ASI174MM", timeTable: "ordered", frameUtcBounds: [raw, last]}});
    const form = node("[data-metadata]");
    form.values = {camera: "Corrected camera", filter: "R", offset: "3600", reason: "Capture log"};
    form.onsubmit({preventDefault() {}});
    assert.equal(node("[data-camera]").textContent, "Corrected camera");
    assert.equal(node("[data-filter]").textContent, "R");
    assert.equal(node("[data-utc]").textContent, "2025-01-02 00:17:04.256 UTC");
    assert.ok(node("[data-raw-time]").textContent.includes(raw));
    assert.ok(node("[data-provenance]").textContent.includes("Capture log"));
    assert.ok(node("[data-provenance]").textContent.includes("→ 3600 ·"));
    for (const [current, offset] of [[raw, "251666527375.7438226"], [last, "-63871370224.2561773"]]) {
      node("[data-photo]").dataset.ticks = current;
      form.values.offset = offset;
      form.onsubmit({preventDefault() {}});
      assert.equal(node("[data-metadata-error]").textContent, t("ui.planetary.invalidOffset"));
      assert.ok(node("[data-provenance]").textContent.includes("→ 3600 ·"));
    }
    form.values.reason = "";
    form.onsubmit({preventDefault() {}});
    assert.equal(node("[data-metadata-error]").textContent, t("ui.planetary.missingReason"));
    assert.equal(node("[data-camera]").textContent, "Corrected camera");
    node("[data-photo]").dataset.ticks = "0";
    inspector.renderTime();
    assert.equal(node("[data-utc]").textContent, t("ui.planetary.noTime"));
    node("[data-photo]").dataset.ticks = raw;
    form.onreset();
    assert.equal(node("[data-utc]").textContent, utc(BigInt(raw)));
    assert.equal(node("[data-camera]").textContent, "ASI174MM");
    assert.equal(node("[data-filter]").textContent, t("ui.planetary.unknown"));
    assert.equal(node("[data-provenance]").textContent, "");
  }
});

import { balance, rates } from "../src/ui/planetary/balance.ts";

test("P2 · le compromis est un essai mesuré et tient compte du moins bon critère", () => {
  const rows = rates.map((rate,i) => ({rate, detail: [100,99.9,99.6,99.3,99,98.7][i], grain: [100,71,44,33,27,23][i]}));
  const {samples,pick} = balance(rows);
  assert.equal(pick.rate,25);
  assert.equal(pick.sharpness,99.6);
  assert.ok(Math.abs(pick.reduction-56)<1e-9);
  assert.equal(samples[0].reduction,0);
  assert.equal(balance(rows.map(s=>({...s,detail:1}))).pick.rate,100);
  assert.equal(balance(rows.map(s=>({...s,grain:1}))).pick.rate,5);
  assert.equal(balance(rows.map(s=>({...s,grain:0}))),null);
  assert.equal(balance(rows.slice(1)),null);
  assert.equal(balance(rows.map(s=>({...s,detail:NaN}))),null);
});

import { applyProfile, neutral, preset, profile, shifted, strength, tinted } from "../src/ui/planetary/finish-model.ts";

test("P3 · les quatre échelles respectent la couleur et le recalage de la prise", () => {
  const r = neutral();
  r.alignment.blue.dy = -1.25;
  r.gains[0] = 1.4;
  assert.ok(shifted(r.alignment) && tinted(r));
  for (let i=0;i<4;i++) {
    const next = preset(r,i);
    assert.equal(strength(next),i);
    assert.deepEqual(preset(next,0),r);
    const reopened = {...next, details: next.details.map(Math.fround)};
    assert.equal(strength(reopened),i);
    reopened.details[1] += .2;
    assert.equal(strength(reopened),-1);
  }
  assert.deepEqual(r.details,[0,0,0,0]);
});

test("P3 · la finition douce reprend l’ancien niveau fort et les niveaux suivants renforcent les détails", () => {
  const previous = {...neutral(), details:[1.98,3.96,2.2275,0.528], denoise:0.65, contrast:0.198};
  const [soft,medium,strong] = [1,2,3].map(i=>preset(neutral(),i));
  assert.deepEqual(soft, previous);
  assert.equal(strength(previous), 1);
  for(const [a,b] of [[soft,medium],[medium,strong]]){
    assert.ok(b.details.every((value,i)=>value>a.details[i]));
    assert.ok(b.details[2] - a.details[2] > b.details[0] - a.details[0]);
    assert.equal(b.version,"2");
    assert.ok(b.denoise < a.denoise && b.contrast > a.contrast);
  }
  const old = {version:"1",details:[1.2,2.4,1.35,0.32],denoise:0.65,contrast:0.12};
  assert.deepEqual(profile(applyProfile(neutral(),old)), old);
});

test("P3 · un profil ne peut importer les décalages, gains ou valeurs invalides", () => {
  const stored = profile(preset(neutral(),2));
  const result = applyProfile(neutral(),{...stored,gains:[1.5,1.8,1],alignment:null});
  assert.deepEqual(result,preset(neutral(),2));
  result.details[0] = 7;
  assert.equal(stored.details[0],preset(neutral(),2).details[0]);
  for (const patch of [{details:[1,2]}, {version:"3"}, {version:"1"}, {details:[0,33,0,0]}, {details:[0,0,17,0]}, {details:[0,-1,2,0]}, {contrast:NaN}, {denoise:1.1}])
    assert.throws(()=>applyProfile(neutral(),{...stored,...patch}));
});

import { conflict, groupRows, ticks, timeline } from "../src/ui/planetary/series-model.ts";

const seriesCapture = (id, filter, start) => ({
  id, sourceSha256: String(id), group:{object:"Mars",setup:"C8",filter,camera:"ASI",channels:1,width:352,height:352},
  radius:62, dates:start === null ? null : Object.fromEntries(["first","mean","last"].map((key,i)=>
    [key,"2026-01-02T03:04:05."+String(start+i).padStart(7,"0")+"Z"]))
});

test("Séries · UTC à 100 ns et chronologie proportionnelle, y compris au changement de jour",()=>{
  assert.equal(ticks("2026-01-01T00:00:00.0000000Z")-ticks("2025-12-31T23:59:59.9999999Z"),1n);
  const a=seriesCapture(1,"R",0), b=seriesCapture(2,"R",8);
  const line=timeline([a,b]);
  assert.equal(line.seconds,0.000001);
  assert.deepEqual(line.bars,[{start:0,point:10,end:20},{start:80,point:90,end:100}]);
  assert.equal(timeline([seriesCapture(3,"R",null)]),null);
  const instant={...a,dates:{...a.dates,first:a.dates.mean,last:a.dates.mean}};
  assert.equal(timeline([instant]).bars[0].point,50);
});

test("Séries · séparer les filtres et contrôler les doublons, les recouvrements et la géométrie",()=>{
  const a=seriesCapture(1,"R",0), b=seriesCapture(2,"R",3), c=seriesCapture(3,"G",0), d=seriesCapture(4,"R",null);
  assert.deepEqual(groupRows([b,d,c,a]),[[a,b,d],[c]]);
  assert.equal(conflict([a,b]),null);
  assert.equal(conflict([a,d]),"missingSeriesTime");
  assert.equal(conflict([a,a]),"duplicateCapture");
  assert.equal(conflict([a,seriesCapture(5,"R",2)]),"overlappingCaptures");
  assert.equal(conflict([a,{...b,radius:90}]),"invalidSeriesGeometry");
});

import { Sharpness } from "../src/ui/planetary/trace.ts";

test("Le tracé suit la meilleure mesure, ignore les lots périmés et laisse les rejets vides", () => {
  const trace = new Sharpness(5);
  assert.ok(trace.append(0, [null, 2, 2]));
  assert.equal(trace.best, 1);
  assert.equal(trace.y(2), 50);
  assert.equal(trace.append(0, [5]), false);
  assert.equal(trace.append(4, [5]), false);
  assert.equal(trace.append(3, [5, 6, 8]), false);
  assert.ok(trace.append(3, [null, 5]));
  assert.equal(trace.best, 4);
  assert.equal(trace.high, 5);
  assert.equal(trace.low, 2);
  assert.equal(trace.path().match(/M/g).length, 2);
  assert.equal(trace.x(4), 100);
});

test("Le tracé garde le pic isolé d’un long SER avec une taille bornée", () => {
  const trace = new Sharpness(200000);
  const scores = Array(200000).fill(1);
  scores[101] = 8;
  trace.append(0, scores);
  assert.equal(trace.best,101);
  assert.match(trace.path(), /18\.00/);
  assert.ok(trace.path().length<40000);
  assert.equal(new Sharpness(1).x(0),50);
});

test("Finition · seul le chemin confirmé par le système autorise le remplacement", async () => {
  const { readFileSync } = await import("node:fs");
  const { stripTypeScriptTypes } = await import("node:module");
  const { runInNewContext } = await import("node:vm");
  const source = readFileSync(new URL("../src/ui/planetary/finish.ts", import.meta.url), "utf8");
  const start = source.indexOf('    button.onclick=()=>void run("",async()=>{', source.indexOf('function filename'));
  const end = source.indexOf('\n  }\n  sync();', start);
  const handler = stripTypeScriptTypes(source.slice(start, end).replace('()=>void run', '()=>run'));
  for (const kind of ["raw", "export", "tiff", "png", "save"]) {
    const extension = kind === "save" ? "hellophotons" : kind === "tiff" ? "tif" : kind === "png" ? "png" : "fits";
    for (const scenario of ["confirmed", "injected", "changed-extension", "cancelled"]) {
      const path = scenario === "cancelled" ? null : scenario === "changed-extension" ? "/Mars" : `/Mars.${extension}`;
      const button = {dataset: {write: kind}, textContent: "Export"};
      const actions = [];
      runInNewContext(handler, {
        button, files: scenario === "injected" ? {destination: async () => path} : {},
        run: async (_message, action) => action(), save: async () => path,
        filename: () => ({extension, name: `Mars.${extension}`}),
        recipe: {}, passes: 0, notify() {}, t: () => "", fingerprint: () => "recipe",
        request: async ({action}) => {actions.push(action); return {path: action.path};},
        showFiles() {}, navigate() {}, summary: {}, requestAnimationFrame() {}, project: null, exported: null,
      });
      await button.onclick();
      assert.equal(actions.length, scenario === "cancelled" ? 0 : 1);
      if (actions.length) {
        assert.equal(actions[0].replace, scenario === "confirmed");
        assert.equal(actions[0].path, `/Mars.${extension}`);
      }
    }
  }
});
