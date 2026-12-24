import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";

const root = new URL("../app/src-tauri/", import.meta.url);
const config = JSON.parse(readFileSync(new URL("tauri.conf.json", root), "utf8"));

test("les langues des paquets conservent les associations et le repli anglais", () => {
  const association = config.bundle.fileAssociations[0];
  assert.equal(config.identifier, "fr.boostedminds.hellophotons");
  assert.equal(association.name, "HelloPhotons.Project");
  assert.equal(association.exportedType.identifier, "fr.boostedminds.hellophotons.project");
  assert.deepEqual(association.ext, ["hellophotons"]);
  assert.equal(association.mimeType, "application/x-hellophotons");
  assert.equal(association.description, "HelloPhotons project");
  assert.deepEqual(config.bundle.windows.nsis.languages, ["English", "French"]);
  assert.equal(config.bundle.windows.nsis.displayLanguageSelector, true);
  const linux = readFileSync(new URL("linux/hellophotons.xml", root), "utf8");
  assert.match(linux, /<comment>HelloPhotons project<\/comment>/);
  assert.match(linux, /<comment xml:lang="fr">Projet HelloPhotons<\/comment>/);
});

test("les ressources macOS sont valides et fournissent les deux descriptions", {skip: process.platform !== "darwin"}, () => {
  const plist = path => JSON.parse(execFileSync("plutil", ["-convert", "json", "-o", "-", new URL(path, root).pathname], {encoding: "utf8"}));
  const info = plist("Info.plist");
  assert.equal(info.CFBundleDevelopmentRegion, "en");
  assert.deepEqual(info.CFBundleLocalizations, ["en", "fr"]);
  for (const [language, description] of [["en", "HelloPhotons project"], ["fr", "Projet HelloPhotons"]]) {
    const source = config.bundle.macOS.files[`Resources/${language}.lproj/InfoPlist.strings`];
    const strings = plist(source);
    assert.equal(strings[config.bundle.fileAssociations[0].name], description);
    assert.equal(strings[config.bundle.fileAssociations[0].description], description);
  }
});
