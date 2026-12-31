import { t } from "../../i18n/session.ts";
import type { Controls } from "./series.ts";
import type { SeriesRow } from "./series-model.ts";

interface Measurement {
  id:number;
  projectSha256:string;
  meanUtc:string;
  geometry:{x:number;y:number;equatorialPx:number};
}
type Mode="field"|"globe"|"rgb";
const title=(r:SeriesRow)=>[r.group.filter,r.dates!.mean.replace("T"," ").replace("Z"," UTC"),r.name].join(" · ");

export function comparison(dialog:HTMLDialogElement,path:string,chosen:SeriesRow[],available:SeriesRow[],controls:Controls){
  const {run,request,notify}=controls;
  const parent=dialog.querySelector<HTMLElement>(".ps-main")!;
  const group=dialog.querySelector<HTMLSelectElement>("[data-group]")!;
  const g=chosen[0].group;
  const jupiter=g.object.toLowerCase()==="jupiter";
  const mono=available.filter(({group:r})=>r.channels===1&&r.object===g.object&&r.setup===g.setup&&r.camera===g.camera);
  const canRgb=new Set(mono.map(r=>r.group.filter.toLowerCase())).size>=3;
  const canGlobe=jupiter&&chosen.length>=2;
  const form=document.createElement("form");
  form.className="ps-compare";
  form.innerHTML=`
    <div class="pc-line"><button class="tb" type="button" data-back>← ${t("ui.rotation.back")}</button>
      <h3></h3></div>
    <div class="pc-line">
      <button class="tb" type="button" data-mode="field">${t("ui.rotation.field")}</button>
      <button class="tb" type="button" data-mode="globe">${t("ui.rotation.globe")}</button>
      <button class="tb" type="button" data-mode="rgb">${t("ui.rotation.rgb")}</button>
    </div>
    <p data-help></p>
    <div data-result hidden>
      <div class="pc-pair">
        <div><h4></h4><div><img alt=""></div></div>
        <div><h4></h4><div><img alt=""></div></div>
      </div>
      <div class="pc-line">
        <button class="tb" type="button" data-view="whole">${t("ui.rotation.whole")}</button>
        <button class="tb" type="button" data-view="centre">${t("ui.rotation.centre")}</button>
        <button class="tb" type="button" data-view="edge">${t("ui.rotation.edge")}</button>
        <button class="btn reco" type="button" data-fits>${t("ui.rotation.save")}</button>
      </div>
      <p class="ps-alert" data-edge></p>
    </div>
    <details open><summary>${t("ui.rotation.measure")}</summary>
      <div data-filters class="pc-line"></div>
      <label data-rgb-time><input type="checkbox" name="align">${t("ui.rotation.rgbGlobe")}</label>
      <label>${t("ui.rotation.ref")}<select name="reference"></select></label>
      <p>${t("ui.rotation.manual")}</p><p data-eph>${t("ui.rotation.eph")}</p>
      <div data-fields></div>
      <label>${t("ui.rotation.source")}<input name="source" required maxlength="160" pattern=".*\\S.*"></label>
      <label><input type="checkbox" name="checked" required>${t("ui.rotation.compatible")}</label>
      <label data-stable><input type="checkbox" name="stable">${t("ui.rotation.stable")}</label>
      <button class="btn reco" data-calculate>${t("ui.rotation.calculate")}</button>
      <p>${t("ui.rotation.hint")}</p>
      <p data-limits>${t("ui.rotation.ineligible")}</p>
    </details>`;
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>form.querySelector<T>(s)!;
  const input=(name:string)=>get<HTMLInputElement>(`[name="${name}"]`);
  const result=get("[data-result]"),fields=get("[data-fields]"),filters=get("[data-filters]");
  const ref=get<HTMLSelectElement>("[name=reference]");
  const calculate=get<HTMLButtonElement>("[data-calculate]");
  const details=get<HTMLDetailsElement>("details");
  const checks=input("checked"),stable=input("stable"),align=input("align");
  const modes=[...form.querySelectorAll<HTMLButtonElement>("[data-mode]")];
  const views=[...form.querySelectorAll<HTMLButtonElement>("[data-view]")];
  const measurements=new Map<number,Measurement>();
  const panels=new Map<number,HTMLElement>();
  let rows:SeriesRow[]=[],mode:Mode=canGlobe?"globe":canRgb?"rgb":"field";
  let verified:object|undefined;
  const globe=()=>mode==="globe"||(mode==="rgb"&&jupiter&&align.checked);
  const hideResult=()=>{
    verified=undefined;
    result.hidden=true;
    delete get("[data-fits]").dataset.path;
    notify("");
  };
  function reset(){
    hideResult();checks.checked=stable.checked=false;
    details.open=true;
  }
  function panel(m:Measurement){
    const row=document.createElement("fieldset");
    const legend=document.createElement("legend");
    row.append(legend);
    const add=(name:string,text:string,initial?:number,min?:number,max?:number)=>{
      const label=document.createElement("label"),box=document.createElement("input");
      box.type="number";box.name=name;box.step="any";box.required=true;
      if(initial!==undefined)box.value=String(initial);
      if(min!==undefined)box.min=String(min);
      if(max!==undefined)box.max=String(max);
      label.append(text,box);row.append(label);
    };
    add("x","X (px)",m.geometry.x,0);add("y","Y (px)",m.geometry.y,0);
    add("radius",t("ui.rotation.radius"),m.geometry.equatorialPx,1);
    add("north",t("ui.rotation.north"),undefined,-180,180);
    add("west",t("ui.rotation.west"),undefined,0,359.99999999);
    add("latitude",t("ui.rotation.latitude"),undefined,-90,90);
    return row;
  }
  function showAngles(){
    get("[data-eph]").hidden=get("[data-stable]").hidden=!globe();
    stable.required=globe();
    for(const box of fields.querySelectorAll<HTMLInputElement>("[name=west],[name=latitude]")){
      box.disabled=box.parentElement!.hidden=!globe();
    }
  }
  async function load(){
    reset();
    const previous=ref.value;
    ref.replaceChildren();fields.replaceChildren();
    calculate.disabled=true;
    rows=mode==="rgb"?channels.flatMap(el=>mono.filter(r=>String(r.id)===el.value)):chosen;
    if(mode==="rgb"&&(rows.length!==3||new Set(rows.map(r=>r.group.filter.toLowerCase())).size!==3)){
      notify(t("ui.rotation.different"));return;
    }
    const ids=rows.map(r=>r.id).filter(id=>!measurements.has(id));
    if(ids.length){
      const items=await request<Measurement[]>({kind:"measure",path,ids});
      for(const m of items)measurements.set(m.id,m);
    }
    for(const row of rows){
      const key=row.id;
      const item=panels.get(key)??panel(measurements.get(key)!);
      panels.set(key,item);
      item.querySelector("legend")!.textContent=title(row);
      ref.add(new Option(title(row),String(key)));
      fields.append(item);
    }
    if(rows.some(r=>String(r.id)===previous))ref.value=previous;
    showAngles();calculate.disabled=false;
  }
  const channels=(["red","green","blue"] as const).map((colour,i)=>{
    const label=document.createElement("label"),el=document.createElement("select");
    el.add(new Option(t(`ui.rotation.${colour}` as const)+" · "+t("ui.rotation.select"),""));
    for(const row of mono)el.add(new Option(title(row),String(row.id)));
    const guess=mono.filter(r=>[["r","red","rouge"],["v","g","vert","green"],["b","blue","bleu"]][i].includes(r.group.filter.toLowerCase()));
    if(guess.length===1)el.value=String(guess[0].id);
    label.append(t(`ui.rotation.${colour}` as const),el);filters.append(label);
    el.onchange=()=>void run(t("ui.planetary.loading"),load);
    return el;
  });
  function choose(next:Mode){
    mode=next;
    for(const b of modes)b.setAttribute("aria-pressed",String(b.dataset.mode===mode));
    filters.hidden=mode!=="rgb";get("[data-rgb-time]").hidden=mode!=="rgb"||!jupiter;
    get("[data-help]").textContent=t(`ui.rotation.${mode}Help` as const);
    showAngles();
    void run(t("ui.planetary.loading"),load);
  }
  modes[1].disabled=!canGlobe;modes[2].disabled=!canRgb;
  get("[data-limits]").hidden=canGlobe&&canRgb;
  modes.forEach(b=>b.onclick=()=>choose(b.dataset.mode as Mode));
  function zoom(which:string){
    result.dataset.zoom=which;
    for(const b of views)b.setAttribute("aria-pressed",String(b.dataset.view===which));
    get("[data-edge]").hidden=!globe();
    get("[data-edge]").textContent=t("ui.rotation.edgeHelp");
  }
  views.forEach(b=>b.onclick=()=>zoom(b.dataset.view!));
  form.oninput=e=>{
    if(e.target===checks||e.target===stable)hideResult();
    else reset();
  };
  align.onchange=()=>showAngles();
  function recipe(before:boolean){
    const frames=rows.map(r=>{
      const m=measurements.get(r.id)!;
      const val=(name:string)=>panels.get(r.id)!.querySelector<HTMLInputElement>(`[name=${name}]`)!.valueAsNumber;
      return {...m,geometry:{x:val("x"),y:val("y"),equatorialPx:val("radius"),
        northDeg:before&&!globe()?0:val("north"),
        jupiter:!before&&globe()?{westDeg:val("west"),latitudeDeg:val("latitude")}:null}};
    });
    return {frames,rgb:mode==="rgb",referenceId:Number(ref.value),timesVerified:checks.checked,
      geometryVerified:checks.checked,resolutionVerified:checks.checked,stableDisk:stable.checked,
      calibration:input("source").value.trim()};
  }
  form.onsubmit=e=>{
    e.preventDefault();
    if(calculate.disabled)return;
    hideResult();
    void run(t("ui.series.processing"),async()=>{
      const after=recipe(false);
      const labels=[globe()?(mode==="rgb"?t("ui.rotation.colours"):t("ui.rotation.aligned")):t("ui.rotation.raw"),
        globe()?t("ui.rotation.corrected"):t("ui.rotation.aligned")];
      const imgs=form.querySelectorAll<HTMLImageElement>("img");
      for(let i=0;i<2;i++){
        const frame=await request<{preview:string}>({kind:"compose",path,recipe:i?after:recipe(true)},i,2);
        form.querySelectorAll("h4")[i].textContent=imgs[i].alt=labels[i];
        imgs[i].src="data:image/png;base64,"+frame.preview;
        await imgs[i].decode();
      }
      verified=after;zoom("whole");details.open=false;result.hidden=false;dialog.scrollTop=0;
    },views[0]);
  };
  get("[data-fits]").onclick=()=>void run(t("ui.series.saving"),async()=>{
    if(!verified)return;
    const dest=await controls.fits();
    if(!dest)return;
    const destination=dest.endsWith(".fits")?dest:dest+".fits";
    await request({kind:"compose",path,recipe:verified,destination});
    get("[data-fits]").dataset.path=destination;
    notify(t("ui.pfinish.saved",{path:destination}));
  });
  get("h3").textContent=g.object+" · "+t("ui.rotation.open");
  group.hidden=true;
  const saved=document.createDocumentFragment();
  saved.append(...parent.childNodes);parent.append(form);dialog.scrollTop=0;
  get("[data-back]").onclick=()=>{
    parent.replaceChildren(saved);group.hidden=false;notify("");
    parent.querySelector<HTMLButtonElement>("[data-compare]")!.focus();
  };
  get("[data-back]").focus({preventScroll:true});
  choose(mode);
}
