import test from "node:test";
import assert from "node:assert/strict";
import { setupDecision, setupText } from "../src/ui/optical-setup.ts";
import { translator } from "../src/i18n/index.ts";

const frame = { channels: 3, identity: { imageType: "osc" }, sky: {}, stretched: false };
const rgb = { name: "L", transmissionSource: "rgb", filterInRgb: true, rows: [] };
const csv = { ...rgb, transmissionSource: "csvColumn", filterInRgb: false };
const verdict = (profile) => setupDecision(frame, "broadband", profile);

test("Une seule transmission déclarée pour un nouveau profil spectral", () => {
  assert.equal(verdict(rgb).primary, "use");
  assert.equal(verdict(csv).primary, "use");
  assert.equal(verdict({ ...csv, filterInRgb: true }).reason, "doubleReason");
  assert.equal(verdict({ ...rgb, filterInRgb: false }).reason, "missingReason");
  for (const profile of [csv, rgb]) {
    assert.equal(verdict({ ...profile, filterInRgb: undefined }).primary, "useSolar");
    assert.equal(verdict({ ...profile, transmissionSource: undefined }).reason, "legacy");
  }
  assert.equal(verdict(null).primary, "useSolar");
});

test("Luc doit préciser la génération et le blanc solaire reste estimé", () => {
  const luc = (kind) => ({
    ...frame,
    identity: { imageType: "osc", filterChoice: { kind, raw: "Antlia Tri-Band" } },
  });
  assert.equal(setupDecision(luc("multiband"), "multiband", rgb).reason, "antlia");
  assert.equal(setupDecision(luc("multiband"), "broadband", rgb).primary, "filter");
  const estimate = setupDecision(luc("light-pollution"), "light-pollution", rgb);
  assert.equal(estimate.primary, "useSolar");
  assert.equal(estimate.title, "estimate");
  assert.equal(setupDecision(frame, "unknown").primary, "filter");
  const personal = { kind: "uv-ir", snapshot: { definition: { spectrum: { curve: {} } } } };
  assert.equal(
    setupDecision({ ...frame, identity: { ...frame.identity, filterChoice: personal } }, "uv-ir").reason,
    "curve",
  );
});

test("Un CSV ne contourne ni la résolution du champ ni le type de l’image", () => {
  for (const filter of ["dual-band", "hoo", "sho"]) {
    assert.equal(setupDecision(frame, filter, rgb).reason, "narrow");
  }
  for (const extra of [{ channels: 1 }, { stretched: true }, { identity: { imageType: "mono" } }, { sky: null }]) {
    assert.equal(setupDecision({ ...frame, ...extra }, "broadband", rgb).title, "blocked");
  }
});

test("Les décisions sont lisibles dans les deux langues", () => {
  const en = translator("en").t;
  for (const profile of [null, rgb, csv, { ...csv, filterInRgb: true }, { ...rgb, filterInRgb: false }, {}]) {
    const d = verdict(profile);
    for (const key of [d.title, d.reason, d.primary, d.alt, d.scope].filter(Boolean)) {
      const message = en("steps.setup." + key);
      assert.ok(message && setupText(key) && message !== setupText(key));
    }
  }
});
