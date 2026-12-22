import assert from "node:assert/strict";
import test from "node:test";
import { DraftStore } from "../src/ui/draft-store.ts";
import { draftDecision } from "../src/ui/draft-navigation.ts";
import { blurOptions } from "../src/ui/optics-options.ts";
import { variantPlan } from "../src/ui/variant-plan.ts";
test("brouillons isolés par source, copies sans alias, durée de session",()=>{
 const store=new DraftStore();const value={engine:"nxt",intensity:43,nested:{protect:true}};
 store.set("imageA:6",value);value.intensity=99;
 const restored=store.get("imageA:6");assert.equal(restored.intensity,43);
 restored.nested.protect=false;assert.equal(store.get("imageA:6").nested.protect,true);
 assert.equal(store.get("imageB:6"),undefined);store.clear();assert.equal(store.get("imageA:6"),undefined);
});
test("navigation explicite, fermeture sans application",()=>{
 assert.equal(draftDecision("apply"),"apply");assert.equal(draftDecision("continue"),"continue");
 assert.equal(draftDecision(""),"cancel");assert.equal(draftDecision("yes"),"cancel");
});
test("protections actives par défaut et désactivables indépendamment",()=>{
 assert.equal(blurOptions(null).preserveBackground,true);
 const raw=blurOptions({preserveBackground:false,protectBorders:false,overlap:20,automaticPsf:false,psfDiameter:2.4});
 assert.equal(raw.preserveBackground,false);assert.equal(raw.protectBorders,false);assert.equal(raw.psfDiameter,2.4);
 assert.equal(blurOptions({overlap:999,psfDiameter:NaN}).overlap,50);
});
test("variante : dernier traitement ciblé, reprise disponible et suite annoncée",()=>{
 const h=[{step:1,action:"applied"},{step:2,action:"applied"},{step:11,action:"applied"},{step:3,action:"applied"},{step:4,action:"applied"},{step:10,action:"applied"}];
 assert.deepEqual(variantPlan(h,[1,2,3,4,5],11),{index:3,redo:[3,4,10]});
 assert.equal(variantPlan(h,[1,2,4,5],11),null);
 assert.equal(variantPlan(h,[1,2,3],6),null);
});

test("réactiver une étape passée reprend avant le saut et annonce les traitements à refaire", () => {
  const history = [{step:1,action:"applied"},{step:5,action:"applied"},{step:6,action:"skipped"}];
  assert.deepEqual(variantPlan(history,[1,2],6), {index:2,redo:[]});
  history.push({step:7,action:"applied"},{step:7,action:"applied"},{step:8,action:"skipped"},{step:9,action:"applied"});
  assert.deepEqual(variantPlan(history,[2,3,4,5,6],6), {index:2,redo:[7,9]});
  assert.equal(variantPlan(history,[3,4,5,6],6), null);
  assert.deepEqual(variantPlan(history,[3,4,5,6],8), {index:5,redo:[9]});
});
