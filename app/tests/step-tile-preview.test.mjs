import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';
import test from 'node:test';
import { translator } from '../src/i18n/index.ts';
const source=readFileSync(new URL('../src/ui/step-tile.ts',import.meta.url),'utf8').replace(/^import .*;\n/gm,'').replace('export class','class').replace('customElements.define("hp-step-tile", StepTile);','');
function tile(language){const {t}=translator(language);class HTMLElement{classList={toggle(){}};setAttribute(){};addEventListener(){}};const Tile=runInNewContext(stripTypeScriptTypes(source)+'\nStepTile',{HTMLElement,t,escapeHtml:v=>String(v).replaceAll('"','&quot;'),SPINNER:'spinner',icon:()=>'<svg>check</svg>',picto:()=>'<svg>icon</svg>',stepNumber:n=>String(n),stepName:s=>s.name});return new Tile()}
const step={number:5,name:'Netteté',state:'done',optional:true,key:'sharp',previewSd:{dataUrl:'data:image/jpeg;base64,abcd'}};
test('la tuile conserve le vrai JPEG entier et l’icône du parcours actif',()=>{for(const language of ['fr','en']){const el=tile(language);el.step=step;el.active=false;assert.match(el.innerHTML,/<img src="data:image\/jpeg;base64,abcd"/);el.current=true;assert.match(el.innerHTML,/step-photo/);el.active=true;assert.doesNotMatch(el.innerHTML,/step-photo/);assert.match(el.innerHTML,/<svg>icon/);}});
test('aucune fausse image pour une étape passée, à faire ou un ancien projet sans JPEG',()=>{for(const value of [{...step,state:'todo'},{...step,state:'skipped'},{...step,previewSd:null},{...step,previewSd:{dataUrl:'https://example.com/image.jpg'}}]){const el=tile('fr');el.step=value;assert.doesNotMatch(el.innerHTML,/<img/);}});
