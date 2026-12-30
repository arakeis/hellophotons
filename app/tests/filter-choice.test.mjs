import assert from "node:assert/strict";
import test from "node:test";
import { normalizeFilter, applyFilterChoice, classifyFilter, matchFilters, validFilterChoice, filterCatalogue } from "../src/ui/filter-model.ts";
import { FilterForm } from "../src/ui/filter-form.ts";
import { emptyProject, reportFilterChoice, rehash } from "../src/ui/stack-model.ts";

test("la reconnaissance ne confond pas modèles, raies et nom commercial incomplet", () => {
  for (const raw of [null, "", "mon filtre"]) assert.equal(classifyFilter(raw), "unknown");
  for (const raw of ["SV220", "SV220 7nm", "Antlia Tri-Band", "ALP-T 5nm", "L-eNhance"]) assert.equal(classifyFilter(raw), "multiband");
  for (const raw of ["ZWO Duo_Band", "Optolong L-eXtreme F2", "SVBONY SV220 3nm Ha OIII"]) assert.equal(classifyFilter(raw), "dual-band");
  assert.equal(classifyFilter("SVBONY SV220 7nm SII OIII"), "multiband");
  assert.equal(classifyFilter("Antlia Triband RGB Ultra II"), "light-pollution");
  assert.equal(classifyFilter("Sans filtre"), "none");
  assert.equal(classifyFilter("L-eXtreme SII"), "unknown");
  assert.equal(matchFilters("SV220").length, 3);
  assert.equal(new Set(filterCatalogue.map(r => r.id)).size, filterCatalogue.length);
  for (const r of filterCatalogue) {
    const fullName = r.manufacturer + " " + r.model;
    assert.deepEqual(matchFilters(fullName).map(model => model.id), [r.id], fullName);
    assert.equal(classifyFilter(fullName), r.processingKind, fullName);
  }
});
test("simulation Antlia #6 : l’alias incomplet laisse le choix entre les deux générations", () => {
  const names = ["Antlia Triband RGB Ultra", "Antlia Triband RGB Ultra II"];
  for (const raw of ["Antlia Tri-Band", "ANTLIA_tri band"]) {
    assert.deepEqual(matchFilters(raw).map(r => r.manufacturer + " " + r.model).sort(), names);
    assert.equal(classifyFilter(raw), "multiband");
  }
  for (const name of names) {
    assert.equal(classifyFilter(name), "light-pollution");
    const identity = { imageType: "biband" };
    applyFilterChoice(identity, { raw: "Antlia Tri-Band", name, kind: classifyFilter(name), confirmed: true });
    assert.equal(identity.imageType, "osc");
    assert.equal(identity.filterChoice.raw, "Antlia Tri-Band");
  }
  assert.equal(classifyFilter("Antlia Tri-Band perso"), "unknown");
});
test("un choix de filtre respecte le mono et ne propage pas une ancienne identification bi-bande", () => {
  const identity = {imageType:"mono"};
  const choice = {raw:"SV220", name:"ZWO Duo-Band", kind:"dual-band", confirmed:true};
  applyFilterChoice(identity, choice);
  assert.equal(identity.imageType, "mono");
  identity.imageType = "osc";
  applyFilterChoice(identity, choice);
  assert.equal(identity.imageType, "biband");
  applyFilterChoice(identity, {...choice, name:"autre", kind:"unknown"});
  assert.equal(identity.imageType, "osc");
});
test("les états du formulaire ne prétendent pas un choix humain avant sa confirmation", () => {
  const form = new FilterForm();
  form.load("p", "", {raw:"",name:"",kind:"unknown",confirmed:false}, "Image");
  assert.match(form.html(), /Filtre non renseigné/);
  form.load("p", "Antlia Tri-Band", null, "Image");
  assert.match(form.html(), /plusieurs modèles/);
  assert.match(form.html(), /data-filter-edit/);
  const c={raw:"Antlia Tri-Band",name:"Antlia Triband RGB Ultra II",kind:"light-pollution",confirmed:true};
  form.load("p", c.raw, c, "Image");
  assert.match(form.html(), /Filtre précisé pour ce projet/);
  assert.match(form.html(), /Caractéristiques du filtre/);
  assert.match(form.html(), /Antlia Tri-Band/);
  form.load("p", "SVBONY SV220 7nm SII OIII", null, "Image");
  assert.match(form.html(), /Modèle reconnu/);
  assert.match(form.html(), /<td>672<\/td>/);
  assert.doesNotMatch(form.html(), /modèle exact reste à préciser/);
  form.load("stack:a:b", "", null, "2", true);
  assert.match(form.html(), /Plusieurs valeurs/);
  assert.doesNotMatch(form.html(), /Filtre non renseigné/);
  form.load("p", '<script>"', null, "Image");
  assert.doesNotMatch(form.html(), /<script>/);
  assert.match(form.html(), /&lt;script&gt;/);
});
test("les choix par empreinte persistent sans changer les noms de regroupement", () => {
  const p=emptyProject();
  const c={raw:"SV220",name:"SVBONY SV220 3nm Ha OIII",kind:"dual-band",confirmed:true};
  p.filterChoices={a:c,b:{...c}};
  const r={preparation:{frames:[{hash:"a"},{hash:"b"}]}};
  assert.deepEqual(reportFilterChoice(JSON.parse(JSON.stringify(p)),r),c);
  delete p.filterChoices.b;
  assert.equal(reportFilterChoice(p,r),undefined);
  rehash(p,new Map([["a","new-a"]]));
  assert.deepEqual(p.filterChoices['new-a'],c);
  assert.equal(p.filterChoices.a,undefined);
  assert.ok(validFilterChoice(c));
  assert.ok(!validFilterChoice({...c,kind:"invented"}));
  assert.ok(!validFilterChoice({...c,name:"a\nheader"}));
});

test("la bibliothèque distingue les conflits, les alias répétés et les catégories réservées", async () => {
  const {validateEntry} = await import("../src/ui/filter-picker.ts");
  const fields = {model:"Jardin",manufacturer:"",physicalKind:"unknown",aliases:[]};
  const validate = (...aliases) => validateEntry({...fields,aliases});
  assert.notEqual(normalizeFilter("Jardin 3.5nm"),normalizeFilter("Jardin 35nm"));
  assert.equal(normalizeFilter("Jardin 3.5nm"),normalizeFilter("Jardin 3,5 nm"));
  assert.equal(validate("SV220").conflicts.length,1);
  assert.match(validate("SV220").conflicts[0],/SII OIII/);
  assert.match(validate("SV220").conflicts[0],/3nm/);
  assert.ok(validate("ROUE-3","roue 3").aliasError);
  assert.ok(validate("Jardin").aliasError);
  assert.ok(validate("H-O-O").aliasError);
  assert.ok(validate("sans filtre").aliasError);
  assert.ok(validateEntry({...fields,model:" "}).nameError);
  assert.deepEqual(validate("slot 2"),{nameError:"",aliasError:"",conflicts:[]});
});

test("une fiche sélectionnée conserve sa référence, sans emprunter celle d’une autre révision", async () => {
  const {selectFilter,sameFilterChoice} = await import("../src/ui/filter-model.ts");
  const a=selectFilter("Antlia Tri-Band",matchFilters("Antlia Tri-Band")[0]);
  const b={...a,record:{...a.record,revision:a.record.revision+1}};
  assert.ok(validFilterChoice(a));
  assert.ok(!validFilterChoice({...a,record:{id:"malformé",revision:0}}));
  assert.ok(!sameFilterChoice(a,b));
  const form=new FilterForm();
  form.load("p",b.raw,b,"Image");
  assert.doesNotMatch(form.html(),/Caractéristiques du filtre/);
  assert.match(form.html(),/Antlia Triband RGB Ultra/);
});
