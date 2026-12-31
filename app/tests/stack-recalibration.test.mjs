import assert from "node:assert/strict";
import test from "node:test";
import { addCalibrationFrames, calibrationGroups, declareFlatFilter, recalibrationOptions, recalibrationReview, reportCalibrationProject, selectRecalibration } from "../src/ui/stack-recalibration.ts";
import { calibrationEditor, calibrationPath } from "../src/ui/stack-calibration-view.ts";
import { bindFrameFilters, choice, defaults } from "../src/ui/stack-model.ts";
const metrics = {stars:100,width:3,round:0.9,noise:0.01,background:0.1,saturation:0};
const frame=(i,extra={})=>({hash:String(i),path:`/shots/${i}.fits`,bytes:100,kind:"light",master:false,object:"IC 5070",filter:"L",camera:"ASI294",night:i<3?"2026-09-10":"2026-09-11",date:`2026-09-${i<3?'10':'11'}T22:00:00`,exposure:120,temp:-10,gain:100,offset:10,bin:[1,1],width:100,height:100,channels:1,bayer:"RGGB",bits:16,creator:"",library:false,metrics,...extra});
const cal=()=>({dark:[],flat:[],bias:[],darkFlat:[],confirmSetup:true});
function fixture(){
 const lights=[1,2,3,4].map(i=>frame(i));
 const r={plan:{groups:[{lights:lights.slice(0,2),calibration:cal()},{lights:lights.slice(2),calibration:cal()}],folder:"/workspace",reference:lights[0].hash,settings:defaults(),confirmedFilter:true,economic:true},preparation:{frames:lights.map(f=>({hash:f.hash})),masters:[]},comparison:{before:"data:image/jpeg;base64,YQ==",after:"data:image/jpeg;base64,Yg=="},path:"/old/report.json",hash:"old",fits:"/old/image.fits"};
 const p=reportCalibrationProject(r);p.reports=[r];return {p,r,lights};
}
const add=(p,id,kind="dark",extra={})=>addCalibrationFrames(p,[frame(id,{kind,...extra})],[],kind,false);
const option=(p,role,scope,hash)=>recalibrationOptions(p,role,scope).findIndex(o=>o.frames.some(f=>f.hash===String(hash)));

test("l'import incrémental conserve sélection, exclusions, réglages et ancien bilan sans invalider les pixels",()=>{
 const {p,r}=fixture();p.excluded=["unused"];const before=JSON.stringify([p.scope,p.excluded,p.recipes,p.reports]);add(p,10);
 assert.equal(JSON.stringify([p.scope,p.excluded,p.recipes,p.reports]),before);
 const review=recalibrationReview(p,r);assert.equal(review.affected,0);assert.equal(review.plans.length,0);
});
test("un choix de dark reprend seulement les groupes visés et la somme commune",()=>{
 const {p,r}=fixture(),old=JSON.stringify(r);add(p,10);
 assert(selectRecalibration(p,"dark",0,option(p,"dark",0,10)));
 const review=recalibrationReview(p,r);assert.equal(review.affected,2);assert.equal(review.plans.length,1);assert.equal(review.plans[0].groups.length,2);
 assert.deepEqual(choice(p,calibrationGroups(p)[1][0]).links.dark,[]);assert.equal(JSON.stringify(r),old);
});
test("un dark d'une autre durée reste visible et ne peut pas être associé",()=>{
 const {p,r}=fixture();add(p,10,"dark",{exposure:180});const i=option(p,"dark",-1,10);
 assert(i>=0);assert(recalibrationOptions(p,"dark",-1)[i].errors.includes("duration"));
 assert.equal(selectRecalibration(p,"dark",-1,i),false);assert.equal(recalibrationReview(p,r).affected,0);
 assert.match(calibrationEditor(p,r,0,new Map(),-1),/Incompatible/);
});
test("un nouveau flat exige la confirmation du montage avant le lancement",()=>{
 const {p,r}=fixture();add(p,12,"flat");selectRecalibration(p,"flat",-1,option(p,"flat",-1,12));
 assert.equal(recalibrationReview(p,r).plans.length,0);
 for(const g of calibrationGroups(p))choice(p,g[0]).confirmed=true;
 assert.equal(recalibrationReview(p,r).plans.length,1);
});
test("le double retrait dark et bias est bloqué sans effacer l'association précédente",()=>{
 const {p,r}=fixture();add(p,10);add(p,11,"bias");
 selectRecalibration(p,"dark",-1,option(p,"dark",-1,10));selectRecalibration(p,"bias",-1,option(p,"bias",-1,11));
 assert(recalibrationReview(p,r).errors.length);assert.equal(recalibrationReview(p,r).plans.length,0);
 selectRecalibration(p,"bias",-1,-1);assert.equal(recalibrationReview(p,r).plans.length,1);
});
test("un master existant et un lot brut restent deux imports distincts ; les lights sont ignorées",()=>{
 const {p}=fixture();const original=p.frames.map(f=>f.hash);const f=frame(10,{kind:"dark",master:true});
 const result=addCalibrationFrames(p,[frame(20),f],[],"dark",true);assert.equal(result.added.length,1);assert.equal(result.ignored.length,1);
 assert.deepEqual(p.frames.slice(0,4).map(f=>f.hash),original);
 assert.equal(addCalibrationFrames(p,[f],[],"dark",true).added.length,0);
 assert.equal(addCalibrationFrames(p,[f],[],"dark",false).accepted.length,0);
});
test("l'ancien master flat n'est plus présenté comme valable quand sa correction change",()=>{
 const {p,r}=fixture();const flat=frame(12,{kind:"flat"});p.frames.push(flat);
 for(const g of calibrationGroups(p)){choice(p,g[0]).links.flat=[flat.hash];}
 for(const g of r.plan.groups)g.calibration.flat=[flat];
 const master=frame(30,{kind:"flat",master:true});r.preparation.masters=[{frame:master,sources:[flat.hash],correction:null}];
 assert.match(calibrationPath(p,r,new Map(),-1,false),/data-tile="30"/);
 add(p,11,"bias");selectRecalibration(p,"bias",-1,option(p,"bias",-1,11));
 assert.doesNotMatch(calibrationPath(p,r,new Map(),-1,false),/data-tile="30"/);
});
test("les noms importés ne deviennent pas du HTML et aucun master fictif n'est montré",()=>{
 const {p,r}=fixture();add(p,10,"dark",{path:'/<img src=x onerror=alert(1)>.fits'});
 const page=calibrationEditor(p,r,0,new Map(),-1);
 assert(!page.includes('<img src=x'));assert.match(page,/(?:&lt;|&#60;)img/);assert.match(page,/sc-empty/);assert.doesNotMatch(page,/onclick=|onerror="/);
});

test("la déclaration explicite d’un filtre absent reste locale et respecte l’interprétation des lights",()=>{
 const {p,r}=fixture();bindFrameFilters(p,new Set(p.frames.map(f=>f.hash)));
 const flat=frame(18,{kind:"flat",filter:""});addCalibrationFrames(p,[flat],[],"flat",false);bindFrameFilters(p,new Set([flat.hash]));
 assert(recalibrationOptions(p,"flat",-1).every(o=>o.errors.length));
 assert(declareFlatFilter(p,-1,0));assert.equal(flat.filter,"L");assert.equal(p.originals[flat.hash].filter,"");
 const index=option(p,"flat",-1,18);assert.equal(recalibrationOptions(p,"flat",-1)[index].errors.length,0);
 selectRecalibration(p,"flat",-1,index);for(const g of calibrationGroups(p))choice(p,g[0]).confirmed=true;
 assert.equal(recalibrationReview(p,r).plans.length,1);
});
