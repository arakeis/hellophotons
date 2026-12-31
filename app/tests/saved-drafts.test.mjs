import assert from 'node:assert/strict';
import test from 'node:test';
import { validSavedDraft } from '../src/ui/saved-drafts.ts';
const draft=()=>({step:5,bxt:{engine:'bxt',stars:50,details:50},noiseDrafts:[],dustEdits:[],opticsOptions:{},colorVariants:{},graxpertSettings:{engine:'graxpert',smoothing:10},params:{strength:37,protectStars:true}});
test('les brouillons enregistrés gardent les nombres, les moteurs et les noms de profils',()=>{const value=draft();value.params.responseProfile={id:'personal-profile',name:'Profil RVB'};value.params.camera=`Caméra d'Arnaud "RVB"`;assert.equal(validSavedDraft(value),true)});
test('les nombres et moteurs des brouillons importés ne deviennent pas du HTML',()=>{for(const key of ['strength','radius','x','black']){const value=draft();value.params[key]='"><img src=x onerror=alert(1)>';assert.equal(validSavedDraft(value),false)}for(const value of [null,{}, {...draft(),bxt:{engine:'bxt',stars:'50',details:50}}, {...draft(),params:{engine:'remote'}}, {...draft(),dustView:{zones:[{id:'"><img onerror=alert(1)>'}]}}, {...draft(),params:{strength:Infinity}}, JSON.parse('{"__proto__":{"x":1}}')])assert.equal(validSavedDraft(value),false)});
