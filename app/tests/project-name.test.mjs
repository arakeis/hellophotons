import test from "node:test";
import assert from "node:assert/strict";
import { projectName, defaultPattern, suggestedStem, validPattern } from "../src/ui/project-name.ts";

const p = (header = {}, extra = {}) => ({
  name: "ancienne.mosaique.fits", identity: {object:"NGC 6960",imageType:"biband"},
  history: [], channels:3, analysis:{header}, ...extra,
});
const name = (project, pattern = defaultPattern) => projectName(project, pattern, null);

test("nom par défaut, nuit UTC sans dépendre du fuseau de la machine", () => {
  for (const dateObs of ["2026-12-18T21:59:00Z", "2026-12-19 01:10:20", "2026-12-18"]) {
    assert.equal(name(p({dateObs,totalS:13500})), "NGC6960_2026-12-18_HOO_3h45");
  }
  assert.equal(name(p({dateObs:"2026-01-01T04:00:00"})), "NGC6960_2025-12-31_HOO");
  assert.equal(name(p({dateObs:"2026-02-31",totalS:0})), "NGC6960_HOO");
});
test("champs inconnus omis, durée et couleurs réellement choisies", () => {
  assert.equal(name(p({frames:1,exposureS:30}, {channels:1})), "NGC6960_Mono_30s");
  assert.equal(name(p({filter:"L R G B"})), "NGC6960_LRGB");
  assert.equal(name(p({}, {identity:{object:"M 31",imageType:"osc"}})), "M31_RGB");
  assert.equal(name(p({}, {history:[{step:9,action:"applied",params:{palette:"sho"}}]})), "NGC6960_SHO");
  assert.equal(name(p({}, {identity:null,analysis:null})), "ancienne.mosaique");
});
test("modèle personnalisé et nom commun de la bonne cible", () => {
  const proj = p({telescope:"Newton 200",camera:"ASI 533",frames:12});
  proj.analysis.object = {name:"Dentelles du Cygne",designation:"NGC6960"};
  assert.equal(name(proj,"{nom}_{telescope}_{camera}_{poses}"), "Dentelles_du_Cygne_Newton_200_ASI_533_12");
  proj.identity.object = "M 51";
  assert.equal(name(proj,"{date}-{objet}-{nom}-{duree}"),"M51");
  assert.equal(validPattern("{mauvais}"),false);
  assert.equal(validPattern("../{objet}"),false);
  assert.equal(name(proj,"{source}.hellophotons"),"ancienne.mosaique");
});
test("protection des noms réservés et des séparateurs sur les trois systèmes", () => {
  for (const object of ["LPT1","NuL","COM²","con.txt"]) {
    assert.equal(name(p({}, {identity:{object}}),"{objet}"), "_" + object);
  }
  assert.equal(name(p({}, {identity:{object:"../Étoile:a|b?*\\c.."}}),"{objet}"),"Étoile_a_b_c");
  assert.ok(Buffer.byteLength(name(p({}, {identity:{object:"é".repeat(300)}}))) <= 180);
});
test("le nom choisi sert aux exports, même si les paramètres de l’image changent", () => {
  for (const path of ["/Photos/Mon projet.v2.hellophotons","C:\\Photos\\Mon projet.v2.HELLOPHOTONS"]) {
    assert.equal(suggestedStem(p(),path,{hash:"0".repeat(64)}),"Mon projet.v2");
  }
  assert.equal(projectName(p(),defaultPattern,{hash:"a".repeat(64)}),"NGC6960_HOO-aaaaaaaa");
});
