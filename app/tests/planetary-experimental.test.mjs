import test from "node:test";
import assert from "node:assert/strict";
import { multizoneEnabled, multizoneSetting, multizoneKey } from "../src/ui/planetary/experimental-setting.ts";

function setup(initial, locked=false) {
  const values=new Map(initial===undefined?[]:[[multizoneKey,initial]]);
  globalThis.localStorage={getItem:k=>values.get(k)??null,setItem:(k,v)=>{if(locked)throw Error("unavailable");values.set(k,v)}};
  const input={checked:true},status={textContent:""};
  const root={querySelector:s=>s==="#planetary-multizone"?input:status};
  multizoneSetting(root);
  return {input,status,values,root};
}
test("multizone · seul un opt-in explicite active les essais, y compris après réouverture",()=>{
  for(const initial of [undefined,"","off","true","1","ON"]){
    const {input}=setup(initial);
    assert.equal(multizoneEnabled(),false);assert.equal(input.checked,false);
  }
  const {input,root,values}=setup();
  input.checked=true;input.onchange();
  assert.equal(values.get(multizoneKey),"on");assert.equal(multizoneEnabled(),true);
  input.checked=false;multizoneSetting(root);assert.equal(input.checked,true);
  input.checked=false;input.onchange();assert.equal(multizoneEnabled(),false);
});
test("multizone · un refus d’écriture conserve la préférence et affiche l’échec",()=>{
  for(const initial of [undefined,"on"]){
    const {input,status}=setup(initial,true);const previous=input.checked;
    input.checked=!previous;input.onchange();
    assert.equal(input.checked,previous);assert.equal(multizoneEnabled(),previous);
    assert.match(status.textContent,/Impossible|Could not/);
  }
  globalThis.localStorage={getItem:()=>{throw Error("denied")}};
  assert.equal(multizoneEnabled(),false);
});
