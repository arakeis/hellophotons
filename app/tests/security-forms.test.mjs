import assert from "node:assert/strict";
import test from "node:test";
import { build } from "esbuild";
import { readFile, mkdtemp, writeFile, rm } from "node:fs/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { tmpdir } from "node:os";
import { join } from "node:path";

// Compiler les vrais formulaires comme Vite, y compris les imports sans suffixe.
// Seule la présentation du mini-wiki est remplacée, sans modifier les formulaires.
globalThis.HTMLElement ??= class { classList = {toggle(){}}; addEventListener() {} };
globalThis.customElements ??= { define() {} };
globalThis.document ??= { createDocumentFragment: () => ({ append() {} }) };
Object.defineProperty(globalThis, "localStorage", {configurable:true,value:{getItem(){return null;}}});
const bundle = await build({
  stdin: { contents: `export {CropForm} from './src/ui/crop-form.ts';
    export {GradientForm} from './src/ui/gradient-form.ts';
    export {NoiseForm} from './src/ui/noise-form.ts';
    export {StretchForm} from './src/ui/stretch-form.ts';
    export {StepPanel} from './src/ui/step-panel.ts';
    export {darkHtml} from './src/ui/stack-steps.ts';
    export {stackCheck as securityCheck} from './src/ui/stack-controls.ts';`,
    resolveDir: fileURLToPath(new URL("../", import.meta.url)), loader: "ts" },
  bundle: true, format: "esm", platform: "node", write: false,
  banner: {js:`import {createRequire} from 'node:module'; const require=createRequire(${JSON.stringify(fileURLToPath(new URL('../package.json',import.meta.url)))});`},
  plugins: [{ name: "wiki-display", setup(b) {
    b.onLoad({filter: /[/\\]wiki[/\\]catalogue\.ts$/}, () => ({contents:"export const articles=[]; export const articlesById=new Map();",loader:"js"}));
    b.onLoad({filter: /\.css$/}, () => ({contents:"",loader:"js"}));
    b.onLoad({ filter: /[/\\]wiki-text\.ts$/ }, () => ({contents:
      'export const wikiHtml=()=>""; export const wikiTerm=()=>()=>null;', loader:"js"}));
  } }],
});
const folder = await mkdtemp(join(tmpdir(),"hp-security-forms-"));
const compiled = join(folder,"forms.mjs");
await writeFile(compiled,bundle.outputFiles[0].text);
const {CropForm, GradientForm, NoiseForm, StretchForm, StepPanel, darkHtml, securityCheck} =
  await import(pathToFileURL(compiled).href).finally(()=>rm(folder,{recursive:true,force:true}));
const attacks = ['"><img src=x onerror=window.__hpSecurityInjection=1>', '" autofocus onfocus="window.__hpSecurityInjection=1'];
const safe = html => {
  assert.doesNotMatch(html, /<img|<script|["']\s+(?:onerror|onfocus|autofocus)\b/i);
};
const frame = {x:0,y:0,width:90,height:60};

test("recadrage : angle et détails des côtés restent inertes", () => {
  for (const attack of attacks) {
    const form = new CropForm();
    form.load({frame,auto:frame,ratio:"free",rotate:attack,mirror:false,
      sides:[{side:attack,reason:attack,lines:attack,noiseRatio:attack}]}, true);
    safe(form.primaryHtml(false) + form.html(false));
  }
});
test("gradient et bruit : les attributs numériques refusent le HTML", () => {
  for (const attack of attacks) {
    const gradient = new GradientForm();
    gradient.load({intensity:attack,mode:"automatic",fineness:"normal",points:[],boxes:[],protected:[]});
    safe(gradient.primaryHtml(false) + gradient.html(false));
    const noise = new NoiseForm();
    noise.load({engine:"integrated",intensity:attack,protection:attack});
    safe(noise.primaryHtml(false) + noise.advancedHtml(false));
  }
});
test("étirement : tous les réglages de canal et de courbe restent inertes", async () => {
  for (const attack of attacks) {
    const form = new StretchForm();
    form.load({linked:true,b:attack,lp:attack,hp:attack,
      channels:[{black:attack,sp:attack,stretch:attack}],extra:[],target:.14,sky:{reference:.14,level:attack}},3,false);
    safe(form.html(false) + form.html(false,true));
    form.unload();
    await form.initialPreview;
  }
});
test("netteté : le vrai contrôle de force ne crée pas d’attribut injecté", () => {
  for (const attack of attacks) {
    const panel = new StepPanel();
    panel.render = () => {};
    const step = {number:5,state:"todo",advice:{level:"available"}};
    panel.show(null,step,{strength:attack,protectStars:true},false);
    panel.sharp = {reliable:true};
    safe(panel.primaryControls(step));
  }
});
test("empilement : gain et offset sont échappés même sans validation native", () => {
  for (const attack of attacks) {
    const f = {hash:"a".repeat(64),path:"/offline/light.fits",object:"M51",exposure:120,temp:-10,
      camera:"cam",gain:attack,offset:attack,metrics:{background:10},kind:"unknown",night:"2026-12-18",date:"2026-12-18T21:00:00",filter:"L",width:90,height:60,bin:[1,1]};
    safe(darkHtml({frames:[f],reference:{...f,kind:"light"}},new Set()));
  }
});
test("empilement : l’identifiant d’une case ne peut pas créer d’attribut", () => {
  for (const attack of attacks) safe(securityCheck("pick:"+attack,"pose",true));
});
test("la CSP de production interdit scripts en ligne et connexions distantes", async () => {
  const config = JSON.parse(await readFile(new URL("../src-tauri/tauri.conf.json",import.meta.url),"utf8"));
  const csp = config.app.security.csp;
  assert.equal(csp["script-src-attr"],"'none'");
  assert.doesNotMatch(csp["script-src"],/unsafe-inline|unsafe-eval|data:|blob:|https?:/);
  assert.doesNotMatch(csp["connect-src"],/https:|\*/);
  assert.equal(csp["object-src"],"'none'");
});
