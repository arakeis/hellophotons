import assert from 'node:assert/strict';
import test from 'node:test';
import { versionNotice } from '../src/ui/version-notice.ts';

const available = { kind:'available',version:'0.4.0',channel:'alpha',pageUrl:'https://www.hellophotons.org/#alpha',remind:true };
function setup(options={}) {
  const saved=new Map();let now=1000000000;let calls=0;let opens=[];let reply=available;
  const storage={getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v)};
  const deps={storage,now:()=>now,render:()=>{},check:async dismissed=>{calls++;return {...reply,remind:reply.version!==dismissed}},open:async url=>{opens.push(url)},...options};
  const control=versionNotice(deps);
  return {control,deps,saved,storage,calls:()=>calls,opens,reply:v=>reply=v,advance:n=>now+=n};
}
test('une recherche commune, quotidienne en automatique et immédiate à la demande',async()=>{
  const x=setup();await x.control.check(true);assert.equal(x.calls(),1);
  await x.control.check(true);assert.equal(x.calls(),1);
  await x.control.check();assert.equal(x.calls(),2);
  x.advance(86400000);await x.control.check(true);assert.equal(x.calls(),3);
  const restarted=versionNotice(x.deps);await restarted.check(true);assert.equal(x.calls(),3);
});
test('démarrage et clic manuel partagent la requête en cours',async()=>{
  let resolve,calls=0;
  const x=setup({check:()=>{calls++;return new Promise(r=>resolve=r)}});
  const first=x.control.check(true);const second=x.control.check();
  await Promise.resolve();assert.equal(calls,1);assert.equal(first,second);
  resolve(available);await first;assert.equal(x.control.state.checking,false);
});
test('Plus tard persiste, la consultation manuelle conserve la version sans rappel',async()=>{
  const x=setup();await x.control.check();x.control.dismiss();
  const restarted=versionNotice(x.deps);await restarted.check();
  assert.equal(restarted.state.result.version,'0.4.0');assert.equal(restarted.state.result.remind,false);
  await restarted.open();assert.deepEqual(x.opens,[available.pageUrl]);
  x.reply({...available,version:'0.5.0'});await restarted.check();assert.equal(restarted.state.result.remind,true);
});
test('fermer un rappel pendant sa revérification ne le fait pas revenir',async()=>{
  let resolve;
  const x=setup();await x.control.check();
  x.deps.check=()=>new Promise(r=>resolve=r);
  const pending=x.control.check();await Promise.resolve();x.control.dismiss();resolve(available);await pending;
  assert.equal(x.control.state.result.remind,false);
});
test('un échec reste distinct de à jour et ne détruit pas une annonce déjà reçue',async()=>{
  const x=setup();x.reply({kind:'unavailable'});await x.control.check(true);
  assert.equal(x.control.state.result.kind,'unavailable');assert.equal(x.control.state.failed,true);
  await x.control.check(true);assert.equal(x.calls(),1);
  x.reply(available);await x.control.check();x.reply({kind:'unavailable'});await x.control.check();
  assert.equal(x.control.state.result.kind,'available');assert.equal(x.control.state.failed,true);
});
test('stockage absent, endommagé ou daté dans le futur ne bloque jamais la recherche',async()=>{
  for(const text of ['null','[]','{','{"lastAutomatic":9999999999999999}','{"lastAutomatic":"today"}']) {
    let calls=0;
    const x=setup({storage:{getItem:()=>text,setItem:()=>{throw Error('quota')}},check:async()=>{calls++;return {kind:'current'}}});
    await x.control.check(true);assert.equal(calls,1);
  }
  const x=setup({storage:{getItem:()=>{throw Error('denied')},setItem:()=>{throw Error('denied')}}});
  await x.control.check();assert.equal(x.control.state.result.kind,'available');
});
test('une erreur IPC ou une ouverture refusée produit un état récupérable',async()=>{
  const x=setup({check:async()=>{throw Error('IPC')}});await x.control.check();
  assert.equal(x.control.state.checking,false);assert.equal(x.control.state.result.kind,'unavailable');
  const y=setup({open:async()=>{throw Error('browser')}});await y.control.check();await y.control.open();
  assert.equal(y.control.state.openingFailed,true);assert.equal(y.control.state.result.kind,'available');
});
