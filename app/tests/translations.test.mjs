import assert from "node:assert/strict";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { inspect, translatedLanguages } from "../scripts/translations.mjs";

const app = fileURLToPath(new URL("../", import.meta.url));
function folder(context, files) {
  const root = mkdtempSync(join(tmpdir(), "hp-traductions-"));
  context.after(() => rmSync(root, { recursive: true }));
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), typeof content === "string" ? content : JSON.stringify(content));
  }
  return root;
}
const english = path => readFileSync(app + path, "utf8");

test("les traductions du dépôt respectent toutes le contrôle", () => {
  for (const language of translatedLanguages()) assert.deepEqual(inspect(language).errors, [], language);
});

test("une traduction incomplète mais correcte passe, avec son avancement", context => {
  const root = folder(context, {
    "src/i18n/es/common.json": { "common.close": "Cerrar", "common.unavailable": "" },
    "src/i18n/es/wiki.json": { "wiki.count_one": "{count} ficha", "wiki.count_many": "{count} de fichas", "wiki.count_other": "{count} fichas" },
    "wiki-es/objets/m1-crabe.md": english("wiki-en/objets/m1-crabe.md").replace("titre: Crab Nebula", "titre: Nebulosa del Cangrejo").replace("about 6,500 light-years", "unos 6500 años luz"),
    "src/wiki/relief/es.json": { m24: { question: "¿Por qué?" } },
  });
  const { errors, domains } = inspect("es", root);
  assert.deepEqual(errors, []);
  const done = Object.fromEntries(domains.map(item => [item.name, item.done]));
  assert.deepEqual([done.common, done.wiki, done.articles, done.ui], [1, 1, 1, 0]);
});

test("le français, relu comme une traduction de l’anglais, passe en entier", context => {
  const root = folder(context, {});
  for (const [from, to] of [["src/i18n/fr", "src/i18n/fr"], ["wiki", "wiki-fr"], ["../docs/fiches", "wiki-fr/traitements"],
    ["src/wiki/science/fr", "src/wiki/science/fr"], ["src/wiki/relief/fr.json", "src/wiki/relief/fr.json"]]) {
    cpSync(app + from, join(root, to), { recursive: true });
  }
  for (const data of ["constellations", "catalogue-constellations"]) rmSync(join(root, `wiki-fr/${data}.json`));
  const { errors, domains } = inspect("fr", root);
  assert.deepEqual(errors, []);
  for (const { name, done, total } of domains) assert.equal(done, total, name);
});

const crab = english("wiki-en/objets/m1-crabe.md"), alignment = english("wiki-en/dictionnaire/alignement.md");
for (const [name, path, content, reason] of [
  ["clé inconnue", "src/i18n/es/common.json", { "common.clos": "x" }, /unknown key/],
  ["clé en double", "src/i18n/es/common.json", '{"common.close":"a","common.close":"b"}', /unique/],
  ["fichier inconnu", "src/i18n/es/autre.json", {}, /unknown file/],
  ["paramètre perdu", "src/i18n/es/common.json", { "common.percent": "%" }, /missing parameter \{value\}/],
  ["paramètre inventé", "src/i18n/es/common.json", { "common.percent": "{value} {valor}" }, /unknown parameter \{valor\}/],
  ["lien interne modifié", "src/i18n/es/steps.json", { "steps.exportForm.fitsFormat": "[[FITS|fites]] 32 bits" }, /changed link/],
  ["lien interne retiré", "src/i18n/es/steps.json", { "steps.exportForm.fitsFormat": "FITS 32 bits" }, /changed link/],
  ["forme de pluriel absente de la langue", "src/i18n/es/wiki.json", { "wiki.count_few": "{count}" }, /plural form/],
  ["balise ajoutée", "src/i18n/es/common.json", { "common.close": "<img src=x onerror=alert(1)>" }, /HTML tags/],
  ["fiche inconnue", "wiki-es/objets/nouvelle.md", crab, /unknown article/],
  ["rubrique traduite", "wiki-es/objets/m1-crabe.md", crab.replace("rubrique: Objets", "rubrique: Objetos"), /header/],
  ["adresse modifiée", "wiki-es/objets/m1-crabe.md", crab.replace(/source: https:\/\/\S+/, "source: https://example.org"), /header/],
  ["lien de fiche traduit", "wiki-es/objets/m1-crabe.md", crab.replace("[[remnant|remanent]]", "[[remanente|remanente]]"), /links/],
  ["titre de section perdu", "wiki-es/dictionnaire/alignement.md", alignment.replace("## The maths", "La matemática"), /headings/],
  ["formule abîmée", "wiki-es/dictionnaire/alignement.md", alignment.replace("\\cos\\theta", "\\coseno\\theta"), /formula/],
  ["bloc de code retiré", "wiki-es/dictionnaire/alignement.md", alignment.replace("```math", ""), /code fences|formulas/],
  ["script dans une fiche", "wiki-es/dictionnaire/alignement.md", alignment + "\n<script>x</script>\n", /HTML tags/],
  ["identifiant de figure traduit", "src/wiki/science/es/lessons.json", { calibration: { steps: [{ mode: "oscuro" }] } }, /must stay/],
]) {
  test("traduction refusée : " + name, context => {
    const { errors } = inspect("es", folder(context, { [path]: content }));
    assert.equal(errors.length, 1, errors.join("\n"));
    assert.match(errors[0], reason);
    assert.ok(errors[0].startsWith(path));
  });
}

test("code de langue non standard refusé", context => {
  assert.match(inspect("pt_BR", folder(context, {})).errors[0], /standard language code/);
});
