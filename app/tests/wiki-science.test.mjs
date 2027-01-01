import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import katex from "katex";
import { stepArticles } from "../src/wiki/content.ts";
import { scienceArticles, scienceButton, scienceFor, scienceTopics } from "../src/wiki/science/topics.ts";

const file = name => new URL("../src/wiki/science/" + name, import.meta.url);
const read = name => readFileSync(file(name), "utf8");
const json = name => JSON.parse(read(name + ".json"));

test("Σ ouvre une fiche pour chacune des sept étapes et des trois opérations d’empilement", () => {
  const steps = ["gradient", "couleurs", "deconvolution", "debruitage", "etirement", "etoiles", "finition"];
  assert.deepEqual(scienceTopics, ["calibration", "empilement", "drizzle", ...steps]);
  steps.forEach((topic, i) => assert.equal(scienceFor(stepArticles[i + 3]), topic));
  for (const topic of scienceTopics) {
    assert.equal(scienceFor(scienceArticles[topic]), topic);
    const button = scienceButton(topic);
    assert.ok(button.includes('data-science="' + topic + '"'));
    assert.match(button, /aria-haspopup="dialog"/);
    assert.match(button, /aria-label="[^"]+"/);
  }
  assert.equal(scienceFor("flat"), "calibration");
  assert.equal(scienceFor("fwhm"), "deconvolution");
  for (const n of [1, 2, 10, 11, 12]) assert.equal(scienceButton(scienceFor(stepArticles[n])), "");
});

test("les 34 chapitres présentent les mêmes expériences et réglages en français et en anglais", () => {
  const fr = json("fr/lessons"), en = json("en/lessons");
  let count = 0;
  for (const topic of scienceTopics) {
    if (topic === "gradient" || topic === "deconvolution") {
      for (const lang of ["fr", "en"]) {
        const { chapters, questions } = json(lang + "/" + topic);
        assert.equal(chapters.length, 5);
        assert.equal(questions.length, chapters.length);
        assert.ok([...chapters, ...questions].every(Boolean));
      }
      count += 5;
    } else {
      const recipe = ({ mode, min, max, start, param, a, b }) =>
        [mode, min, max, start, Array.isArray(param) ? param.length : typeof param, a, b];
      assert.deepEqual(fr[topic].steps.map(recipe), en[topic].steps.map(recipe), topic);
      assert.equal(fr[topic].steps.length, 3);
      count += fr[topic].steps.length;
    }
  }
  assert.equal(count, 34);
});

test("chaque fiche contient un principe, des formules lisibles, les choix du moteur et les mêmes publications", () => {
  for (const topic of scienceTopics) {
    const sources = ["fr", "en"].map(lang => {
      const sections = read(lang + "/" + topic + ".md").split(/^---$/m);
      assert.equal(sections.length, 4, topic);
      for (const section of sections) assert.match(section, /^### .+/m, topic);
      const formulas = [...sections[1].matchAll(/^\x60{3}math\n(.+)\n\x60{3}$/gm)];
      assert.ok(formulas.length, topic);
      for (const [, formula] of formulas) katex.renderToString(formula, { displayMode: true, throwOnError: true });
      const links = [...sections[3].matchAll(/\]\(([^)]+)\)/g)].map(([, href]) => new URL(href));
      assert.ok(links.length >= 2 && links.every(link => link.protocol === "https:"), topic);
      return links.map(link => link.href);
    });
    assert.deepEqual(sources[0], sources[1], topic);
  }
});

test("les données embarquées couvrent les positions du cercle et les deux mesures du ciel", () => {
  const { grid, points } = json("assets/sky");
  assert.equal(readFileSync(file("assets/gradient.bin")).length, 400 * 260 * 3);
  assert.equal(points.length, 147);
  for (const x of [0.14575, 0.812375]) assert.ok(points.some(([u, v]) => u === x && v > .46 && v < .48));
  const zones = new Set(grid.map(([x, y]) => y * 80 + x));
  // Le déplacement libre saute les zones sans mesure. Les positions fixes et le trajet
  // automatique du ciel au filament doivent en revanche tous disposer d’une mesure.
  for (const [x, y] of [[14, 9], [17, 40], [70, 35]]) assert.ok(zones.has(y * 80 + x));
  for (let x = 42; x <= 60; x++) {
    for (const y of [8, 9]) assert.ok(zones.has(y * 80 + x), [x, y].join(", "));
  }
});
