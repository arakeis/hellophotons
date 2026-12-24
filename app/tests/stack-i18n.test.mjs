import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import test from "node:test";

const session = new URL("../src/i18n/session.ts", import.meta.url).href;
const hook = registerHooks({
  load(url, context, next) {
    if (url !== session) return next(url, context);
    // Vite supplies DEV before session startup. Node executes the same startup in English.
    return {
      format: "module-typescript", shortCircuit: true,
      source: 'import.meta.env = { DEV: true };\n' +
        readFileSync(new URL(url), "utf8").replace("const choice = readPreference();", 'const choice = "en";'),
    };
  },
});
const { sessionLanguage } = await import("../src/i18n/session.ts");
const { stackCatalogs, stackTranslator, nightDate, reasonText } = await import("../src/i18n/stack-messages.ts");
const { stackSchema } = await import("../src/i18n/stack-schema.ts");
const { checkCatalog } = await import("../src/i18n/messages.ts");
const { candidates, darkFlatLimit, emptyProject, flatExclusion, issueKind, targetKey } = await import("../src/ui/stack-model.ts");
const { summarize } = await import("../src/ui/stack-summary.ts");
const { issueGroups } = await import("../src/ui/stack-route.ts");
const { homeHtml, tally } = await import("../src/ui/stack-home.ts");
const { Progress, caption, progressEvent } = await import("../src/ui/stack-live.ts");
hook.deregister();

test("les catalogues d’empilement valident les mêmes paramètres et variantes en FR et EN", () => {
  for (const catalog of Object.values(stackCatalogs)) checkCatalog(stackSchema, catalog);
  const fr = stackTranslator("fr").t;
  const en = stackTranslator("en").t;
  assert.equal(fr("stack.workflow.stackExposures", { count: 1 }), "▶  Empiler 1 pose");
  assert.equal(en("stack.workflow.stackExposures", { count: 1 }), "▶  Stack 1 exposure");
  assert.equal(en("stack.workflow.stackExposures", { count: 1234 }), "▶  Stack 1,234 exposures");
});

test("démarrage anglais, date de nuit civile et valeurs du moteur indépendantes de la langue", () => {
  assert.equal(sessionLanguage, "en");
  assert.match(homeHtml({ note: "<img>", extra: "", recent: "", places: "" }), /Stack your images/);
  assert.match(homeHtml({ note: "<img>", extra: "", recent: "", places: "" }), /&lt;img&gt;|&#60;img&#62;/);
  assert.equal(nightDate("2026-09-01"), "1 September 2026");
  assert.equal(nightDate("2026-02-31"), "Unknown date");
  assert.deepEqual(["2.5", "2,5", "61"].map(value => darkFlatLimit(value)), [2.5, undefined, undefined]);
  assert.equal(darkFlatLimit("2,5", "fr"), 2.5);
  assert.match(tally([1, 0, 3, 0, 0, 0, 0]), /<small>light<\/small>.*<small>flats<\/small>/);
  const light = {
    kind: "light", night: "2026-09-01", date: "2026-09-01", filter: "L", focal: 800, exposure: 60,
    bin: [1, 1], width: 10, height: 10, channels: 1, bits: 16, path: "/light.fit", hash: "light",
  };
  const clean = { ...light, kind: "flat", path: "/flat.fit", hash: "flat", filter: "", metrics: { saturation: 0, background: 10 } };
  const saturated = { ...clean, metrics: { ...clean.metrics, saturation: 0.11 }, hash: "saturated" };
  const wrongFocal = { ...clean, focal: 820, hash: "focal" };
  const second = { ...light, hash: "second", path: "/second.fit" };
  const p = { ...emptyProject(), folder: "/work", target: targetKey(light), frames: [light, second] };
  const flat = () => summarize(p).lines.find(line => line.id === "flat");
  assert.match(flat().text, /No flat found/);
  const unidentified = { ...clean, kind: "unknown", hash: "unknown" };
  p.frames.push(clean, unidentified);
  assert.ok(issueGroups(p).some(group => group.includes(unidentified)));
  assert.match(flat().more.join(" "), /Specify the filter for the flats/);
  p.frames = [light, second, saturated, wrongFocal];
  assert.match(flat().text, /saturated flat and 1 flat outside the focal length range/);
  p.frames.push(clean);
  assert.equal(flatExclusion(saturated, light), "saturated");
  assert.equal(flatExclusion(wrongFocal, light), "focalRange");
  assert.deepEqual(candidates(p, light, "flat").map(lot => lot.errors), [
    ["filter"], ["filter", "invalidFlat"], ["filter", "focal"],
  ]);
});

test("motifs hérités stricts, motif structuré prioritaire et détail original", () => {
  const legacy = reason => ({ path: "/source", reason });
  assert.equal(issueKind(legacy("Doublon identique")), "duplicate");
  assert.equal(issueKind(legacy("Hors inventaire FITS · Siril")), "nonFits");
  assert.equal(issueKind(legacy("Hors inventaire annoncé par un autre moteur")), undefined);
  const structured = { ...legacy("bizarre"), reasonMessage: { code: "stack.inventory.duplicate", args: {} } };
  assert.equal(issueKind(structured), "duplicate");
  assert.equal(reasonText(structured).detail, "bizarre");
  assert.equal(reasonText(legacy("ancien motif libre")).detail, "ancien motif libre");
});

test("le suivi privilégie le code et l’empreinte sur le texte ou un nom en double", () => {
  const p = new Progress(["same.fit", "same.fit", "later.fit"], 0, { hashes: ["a", "b", "c"] });
  p.receive({ stage: "opaque", stageCode: "project", n: 0, total: 2, free: null, message: "opaque",
    messageKind: "frame", frameName: "same.fit", frameHash: "b" }, 1000);
  assert.equal(p.stage, "project");
  assert.equal(p.now, 1);
  assert.deepEqual([...p.out], [0]);
  const event = { stage: "opaque", stageCode: "integrate", n: 3, total: 100, free: null, message: "original",
    messageKind: "channel", channel: "green", percent: 3 };
  p.receive(event, 2000);
  p.show({ look: "stack", poses: 2, grain: null });
  assert.match(caption(p)[1], /green/i);
  assert.match(progressEvent(event).text, /3\s*%/);
  assert.deepEqual(progressEvent({ stage: "Inventaire", n: 8, total: 8, free: null,
    message: "Analyse terminée\t5,1,1,0,0,1,0" }).counts, [5, 1, 1, 0, 0, 1, 0]);
});
