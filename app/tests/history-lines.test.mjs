import assert from "node:assert/strict";
import test from "node:test";
import { groupHistory } from "../src/ui/history-lines.ts";

const line = (step, label, params = {}) => ({step, label, params, action: "applied", at: 0, durationMs: 0});

test("l’étirement et le vert appliqués ensemble forment une seule ligne", () => {
  const groups = groupHistory([
    line(4, "Couleurs"), line(7, "Image étirée"), line(7, "Excès de vert réduit (35 %)", {intensity: 35, withStretch: true}), line(9, "Objet sublimé"),
  ]);
  assert.deepEqual(groups.map(g => [g.label, g.end]), [["Couleurs", 1], ["Image étirée · vert réduit (35 %)", 3], ["Objet sublimé", 4]]);
  assert.equal(groups[1].entries.length, 2);
});

test("un vert appliqué seul garde sa ligne", () => {
  const groups = groupHistory([line(7, "Image étirée"), line(7, "Excès de vert réduit (35 %)", {intensity: 35})]);
  assert.deepEqual(groups.map(g => g.end), [1, 2]);
});
