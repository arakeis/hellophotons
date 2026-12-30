import assert from 'node:assert/strict';
import test from 'node:test';
import { signedUpdate } from '../src/ui/signed-update.ts';

function setup(overrides={}) {
  const calls=[];
  const update={version:'0.4.0',download:async()=>calls.push('download'),install:async()=>calls.push('install'),close:async()=>calls.push('close')};
  const deps={button:{disabled:false},status:{textContent:''},check:async()=>update,confirm:async()=>true,busy:()=>false,save:async()=>true,installing:value=>calls.push(`busy:${value}`),...overrides};
  return {calls,update,deps,run:signedUpdate(deps)};
}
test('le parcours signé reste explicite et respecte refus, calcul et sauvegarde',async()=>{
  for(const [overrides,expected] of [
    [{confirm:async()=>false},['close']],
    [{busy:()=>true},['download','close']],
    [{save:async()=>false},['download','close']],
    [{},['download','busy:true','install','busy:false','close']],
  ]) {
    const x=setup(overrides);assert.deepEqual(x.calls,[]);await x.run();assert.deepEqual(x.calls,expected);assert.equal(x.deps.button.disabled,false);
  }
});
test('une reprise de calcul pendant la sauvegarde empêche l’installation',async()=>{
  let busy=false;const x=setup({busy:()=>busy,save:async()=>{busy=true;return true}});await x.run();
  assert.deepEqual(x.calls,['download','close']);
});
test('une installation en échec ferme sa ressource et libère busy',async()=>{
  const x=setup();x.update.install=async()=>{throw Error('install')};await x.run();
  assert.deepEqual(x.calls,['download','busy:true','busy:false','close']);assert.equal(x.deps.button.disabled,false);
});
