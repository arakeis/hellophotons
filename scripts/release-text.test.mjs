import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { releaseNotes, releasePage } from "./stage-release.mjs";

test("les notes FR/EN sélectionnent la version exacte sans mélanger les langues", () => {
  const roadmap = [
    "## Notes de version", "", "### 0.1.1", "", "- Version française.", "",
    "### 0.1.0", "", "- Ancienne version.", "", "## Release notes", "",
    "### 0.1.1", "", "- English release.", "", "### 0.1.0", "", "- Older release.",
  ].join("\r\n");
  assert.equal(releaseNotes(roadmap, "0.1.1", "Notes de version"), "- Version française.");
  assert.equal(releaseNotes(roadmap, "0.1.1", "Release notes"), "- English release.");
  assert.throws(() => releaseNotes(roadmap, "0.1.2", "Release notes"), /ne contient pas/);
  assert.throws(() => releaseNotes("## Notes de version\n\n### 0.1.1\n\n- FR.", "0.1.1", "Release notes"), /Release notes/);
});

test("les deux pages exposent les mêmes artefacts et leurs instructions propres", () => {
  const root = new URL("https://example.test/download/0.1.1/");
  const fr = releasePage(root, "0.1.1", "- Notes françaises.", "fr");
  const en = releasePage(root, "0.1.1", "- English notes.", "en");
  const links = page => [...page.matchAll(/\]\((https:[^)]+)\)/g)].map(([, url]) => url);
  assert.deepEqual(links(en), links(fr));
  assert.equal(links(en).length, 6);
  assert.match(fr, /## Télécharger HelloPhotons/);
  assert.match(en, /## Download HelloPhotons/);
  assert.match(en, /M1 and later/);
  assert.match(en, /For a DEB installation, use your package manager/);
  assert.match(en, /AppImage notices and licence texts/);
  assert.match(en, /## Release notes\n\n- English notes\./);
  assert.ok(!en.includes("Notes françaises"));
});

test("la version déclarée dispose de notes françaises et anglaises", async () => {
  const config = JSON.parse(await readFile(new URL("../app/src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  const roadmap = await readFile(new URL("../docs/ROADMAP.md", import.meta.url), "utf8");
  for (const heading of ["Notes de version", "Release notes"]) {
    assert.ok(releaseNotes(roadmap, config.version, heading));
  }
});
