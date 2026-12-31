import assert from 'node:assert/strict';
import test from 'node:test';
import { readVersions, ProjectVersions } from '../src/ui/project-versions.ts';
import { resumeChoice, hasFollowingResults } from '../src/ui/recorded-resume.ts';

const original = '/tmp/original.hellophotons';
const variant = '/tmp/variante.hellophotons';
const family = {id:'family',current:'root',members:[{id:'root',name:'Original',path:original},{id:'v1',name:'Variante 1',path:variant}]};

test('les résultats suivants imposent la reprise même si le débruitage sait recalculer la suite',()=>{
  const history=[1,2,5,6,7,10].map(step=>({step,action:'applied'}));
  assert.equal(hasFollowingResults(history,6),true);
  assert.equal(hasFollowingResults(history,5),true);
  assert.equal(hasFollowingResults(history,7),false);
  assert.equal(hasFollowingResults(history,9),false);
  assert.equal(hasFollowingResults([...history,{step:5,action:'applied'}],5),false);
  assert.equal(hasFollowingResults([{step:5,action:'applied'},{step:6,action:'skipped'}],5),false);
});

test('la fermeture de la reprise équivaut à annuler', () => {
  for(const value of ['', 'cancel', 'escape', 'close', 'other']) assert.equal(resumeChoice(value),'cancel');
  assert.equal(resumeChoice('variant'),'variant');
  assert.equal(resumeChoice('resume'),'resume');
});
test('une famille appartient au projet ouvert et ses chemins restent distincts', () => {
  assert.deepEqual(readVersions(family, original), family);
  for(const value of [null, {}, {...family,current:'missing'}, {...family,members:[family.members[0],family.members[0]]}, {...family,members:[{id:'root',name:'Root',path:'/etc/passwd'}]}]) assert.equal(readVersions(value,original),null);
  assert.equal(readVersions(family,variant),null);
  assert.deepEqual(readVersions(family,null), family);
  assert.equal(readVersions({...family,current:'missing'},null),null);
  const clone=readVersions(family,original);clone.members[0].name='Changed';assert.equal(family.members[0].name,'Original');
});
test('sélecteur masqué sans variante, liens récents retrouvés depuis un projet plus ancien', () => {
  class Element {
    children=[];hidden=false;open=false;
    append(...children){this.children.push(...children)}
    replaceChildren(...children){this.children=children}
    addEventListener(){}
    setAttribute(name,value){this[name]=value}
  }
  const previousDocument=globalThis.document;
  const previousStorage=Object.getOwnPropertyDescriptor(globalThis,'localStorage');
  const storage=new Map();
  globalThis.document={addEventListener(){},createElement(){return new Element()}};
  Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{getItem:key=>storage.get(key)??null,setItem:(key,value)=>storage.set(key,value)}});
  try {
    const root=new Element(),versions=new ProjectVersions(root,()=>{});
    versions.load(null,original);assert.equal(root.hidden,true);
    versions.load({...family,members:[family.members[0]]},original);assert.equal(root.hidden,true);
    versions.load(family,original);assert.equal(root.hidden,false);
    versions.family.current='v1';versions.remember();
    const old={...family,members:[family.members[0]]};
    versions.load(old,original);
    assert.equal(root.hidden,false);assert.equal(versions.family.current,'root');assert.equal(versions.family.members.length,2);
    assert.equal(root.children[1].children.length,2);
  } finally {
    globalThis.document=previousDocument;
    if(previousStorage)Object.defineProperty(globalThis,'localStorage',previousStorage);else delete globalThis.localStorage;
  }
});
