import { closeButton } from "./dialog.ts";
import { Channel } from "@tauri-apps/api/core";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { invoke } from "../../i18n/ipc.ts";
import { t, displayPercent } from "../../i18n/session.ts";
import { applyProfile, neutral, preset, profile, shifted, strength, tinted, type Alignment, type Recipe } from "./finish-model.ts";
import { controls, markup, number, viewer, type Disk, type Half } from "./finish-view.ts";
import { stageName,type Stage } from "./finish-import.ts";
import "./finish.css";

interface Psf {name:string;setup:string;sha256:string;imageScale:number;psfScale:number}
type Source = {kind:"external";path:string;stage:Stage;provenance:string}|{kind:"stack";sessionId:string;stackId:string;corrections:object[]} | {kind:"session"|"project";path:string};
interface Root {
  finishId:string; name:string; count:number; percent:number; channels:number;
  external?:{stage:Stage;provenance:string;format:string}; psf:Psf|null; passes:number;
  width:number; height:number; disk?:Disk; raw:string; recipe:Recipe;
  alignment:Alignment|null; gains:Recipe["gains"]|null;
}
type Write = "png"|"tiff"|"save"|"raw"|"export";
export interface FinishFiles {
  video?:string;
  review?:(host:HTMLElement,back:()=>void,replace:(start:()=>void)=>Promise<void>)=>()=>void;
  psf?:string;
  destination?:(kind:Write)=>Promise<string|null>;
}

function failure(error:unknown) {
  switch(error){
    case "cancelled":return "";
    case "psfSetup":case "psfCenter":case "psfSaturated":case "psfSampling":case "badPsf":case "unsupportedStack":
      return t(`ui.pfinish.${error}` as const);
    case "sourceChanged":return t("ui.planetary.wrongSource");
    case "storageFull": return t("ui.planetary.storageFull");
    case "finishExists":return t("ui.pfinish.exists");
    case "finishDenied":return t("ui.pfinish.denied");
    case "finishWrite":return t("ui.pfinish.write");
    case "invalidFinishProject":case "invalidSession":return t("ui.pfinish.bad");
    case "missingReason":return t("ui.planetary.missingReason");
    default:return t("ui.pfinish.error");
  }
}

function profiles(editor:HTMLElement, current:()=>Recipe, apply:(r:Recipe)=>void, notify:(s:string)=>void) {
  const name=editor.querySelector<HTMLInputElement>("[data-name]")!;
  const list=editor.querySelector<HTMLSelectElement>("[data-list]")!;
  const key="hp.planetary.sharpness.v1";
  function read():Map<string,unknown>{
    return new Map(JSON.parse(localStorage.getItem(key)??"[]"));
  }
  const action=(work:()=>void)=>{try { work() } catch {notify(t("ui.pfinish.storage"))}};
  function refresh(values:Map<string,unknown>) {
    list.replaceChildren(...Array.from(values.keys(),n=>new Option(n,n)));
    list.parentElement!.hidden=!list.length;
  }
  function store(values:Map<string,unknown>) {
    localStorage.setItem(key,JSON.stringify([...values]));
    refresh(values);
    notify("");
  }
  action(()=>refresh(read()));
  editor.querySelector<HTMLElement>("[data-store]")!.onclick=()=>action(()=>{
    const n=name.value.trim(), values=read();
    if(!n || values.has(n)){notify(t("ui.pfinish.duplicate"));return}
    values.set(n,profile(current()));store(values);list.value=n;name.value="";
  });
  editor.querySelector<HTMLElement>("[data-delete]")!.onclick=()=>action(()=>{
    const values=read();values.delete(list.value);store(values);
  });
  editor.querySelector<HTMLElement>("[data-apply]")!.onclick=()=>action(()=>apply(applyProfile(current(),read().get(list.value))));
}

export async function openFinish(source:Source,files:FinishFiles={}) {
  if(document.querySelector(".pf-dialog[open]"))return;
  const dialog=document.createElement("dialog");
  dialog.className="external-dialog pv-dialog pf-dialog";
  dialog.setAttribute("aria-labelledby","pf-title");
  dialog.innerHTML=`<header><h2 id="pf-title">${t("ui.pfinish.title")}</h2><span data-info></span>
    ${closeButton()}</header>
    <div class="pv-progress"><span id="pf-status" role="status"></span><progress aria-labelledby="pf-status" max="1" hidden></progress>
      <button class="tb" data-stop hidden>${t("ui.planetary.stop")}</button></div><div class="pf-main"></div>`;
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>dialog.querySelector<T>(s)!;
  const body=get(".pf-main"),status=get("[role=status]"),progress=get<HTMLProgressElement>("progress"),stop=get<HTMLButtonElement>("[data-stop]");
  const close=get<HTMLButtonElement>("[data-close]");
  const notify=(s:string)=>{status.textContent=s};
  document.body.append(dialog);dialog.showModal();
  let active="",locked=false,root:Root|undefined,dirty=false,dispose=()=>{};
  let timer:number|undefined;
  async function request<T>(args:{source:Source}|{action:object},cancellable=false):Promise<T>{
    const requestId=crypto.randomUUID(), channel=new Channel<number>();
    active=requestId;
    channel.onmessage=value=>{if(active===requestId)progress.value=value};
    const opening="source" in args;
    progress.value=0;
    progress.hidden=stop.hidden=!cancellable;
    stop.disabled=false;
    stop.onclick=()=>{stop.disabled=true;void invoke("planetary_finish_cancel",{requestId})};
    try {
      return await invoke<T>(opening?"planetary_finish_open":"planetary_finish",{
        ...args,...(opening?{}:{finishId:root!.finishId}),requestId,progress:channel
      });
    } finally {active="";progress.hidden=stop.hidden=true;stop.onclick=null}
  }
  async function leave(){
    if(locked || active || close.disabled)return;
    if(dirty && !await ask(t("ui.pfinish.discard"),{kind:"warning"}))return;
    if(locked || active)return;
    window.clearTimeout(timer);
    locked=true;
    dispose();
    try {if(root)await request({action:{kind:"close"}})}
    finally {dialog.close();dialog.remove()}
    return true;
  }
  close.onclick=()=>void leave();
  dialog.oncancel=e=>{e.preventDefault();if(!stop.hidden)stop.click();else void leave()};
  async function run(label:string,work:()=>Promise<void>){
    if(locked || active)return;
    locked=true;close.disabled=body.inert=true;notify(label);
    try {await work();if(status.textContent===label)notify("")}
    catch(error){notify(failure(error))}
    finally {
      close.disabled=body.inert=locked=false;
      if(!get("[data-groups]")?.hidden)get("[data-groups] h3")?.focus({preventScroll:true});
    }
  }
  await run(t("ui.planetary.loading"),async()=>{
    root=await request<Root>({source},true);
    const origin=root.external?root.external.format:t("ui.pfinish.count",{count:number(root.count),rate:displayPercent(root.percent)});
    get("[data-info]").textContent=`${root.name} · ${origin} · ${root.width} × ${root.height} px`;
    body.innerHTML=markup(root.channels===3);
  });
  if(!root)return;
  const info=root;
  const view=viewer(body,info.disk?.previewHalf);
  dispose=view.close;
  const editor=get("[data-editor]"),groups=get("[data-groups]");
  const summary=get("[data-summary-panel]"),formats=get("[data-formats-panel]");
  const nextButton=get<HTMLButtonElement>("[data-summary]");
  function navigate(page:HTMLElement){
    for(const pane of [editor,groups,summary,formats])pane.hidden=pane!==page;
    get("#pf-title").textContent=page===editor||page===groups?t("ui.pfinish.title"):t("ui.pfinish.summary");
    dialog.scrollTop=0;
    page.querySelector("h3")!.focus({preventScroll:true});
  }
  get("[data-origin]").textContent=info.external?info.name:t("ui.pfinish.count",{count:number(info.count),rate:displayPercent(info.percent)});
  const box=(s:string)=>get<HTMLInputElement>(s);
  const align=box("[data-align]"),tint=box("[data-tint]"),raw=box("[data-raw]");
  const levels=[t("ui.pfinish.base"),t("ui.pfinish.gentle"),t("ui.pfinish.medium"),t("ui.pfinish.strong")];
  const hints=[t("ui.pfinish.tip0"),t("ui.pfinish.tip1"),t("ui.pfinish.tip2"),t("ui.pfinish.tip3")];
  let recipe=info.recipe;
  const offsets=info.alignment;
  const estimated={gains:info.gains??neutral().gains,saturation:info.gains?1.15:1};
  let lastOffset=shifted(recipe.alignment)?recipe.alignment:offsets;
  let lastColor=tinted(recipe)?{gains:recipe.gains,saturation:recipe.saturation}:estimated;
  if(source.kind!=="project" && !info.external){
    recipe=preset({...recipe,alignment:offsets??recipe.alignment,...estimated},2);
  }
  let psf=info.psf, passes=info.passes;
  const fingerprint=(r:Recipe)=>JSON.stringify([r,passes,passes?psf:null]);
  const initial=fingerprint(recipe);
  let project=source.kind==="project"?{key:initial,path:source.path}:undefined;
  let exported:{key:string;path:string;details:string}|undefined;
  function showFiles(){
    const key=fingerprint(recipe);
    const saved=project?.key===key, written=exported?.key===key;
    dirty=key!==(project?.key??initial);
    dialog.toggleAttribute("data-dirty",dirty);
    for(const item of [get("[data-edits]"),get("[data-project]")]){
      item.className=saved?"pf-ok":"pf-note";
      item.textContent=saved?t("ui.pfinish.projectSaved"):item.hasAttribute("data-edits")?t("ui.pfinish.unsaved"):t("ui.pfinish.noProject");
    }
    get("[data-project-hint]").textContent=saved?t("ui.pfinish.kept"):t("ui.pfinish.keep");
    get("[data-project-path]").textContent=saved?project!.path:"";
    get("[data-exported]").textContent=written?t("ui.pfinish.exported")+exported!.details:"";
    get("[data-export-path]").textContent=written?exported!.path:"";
    const saveButton=get("[data-write=save]");
    saveButton.textContent=saved?t("ui.pfinish.saveAs"):t("ui.pfinish.save");
    saveButton.className=saved?"tb":"btn reco";
    get("[data-formats]").className=saved?"btn reco":"tb";
  }
  const length=(offset:Alignment["red"])=>number(Math.hypot(offset.dx,offset.dy));
  get("[data-offset]").textContent=offsets?t("ui.pfinish.offset",{red:length(offsets.red),blue:length(offsets.blue)}):t("ui.pfinish.uncertain");
  get("[data-color]").textContent=info.gains?t("ui.pfinish.tintHint"):t("ui.pfinish.noTint");
  const check=get<HTMLButtonElement>("[data-check]");
  const psfForm=get<HTMLFormElement>("[data-psf]");
  if(info.external){
    const origin=get("[data-provenance]");
    origin.hidden=false;
    origin.textContent=info.external.provenance+" · "+stageName(info.external.stage);
    get("[data-compare-label]").textContent=t("ui.pfinish.inputCompare");
    get("[data-write=raw]").textContent=t("ui.pfinish.exportInput");
    check.hidden=true;
    psfForm.hidden=info.external.stage!=="raw";
    get("[data-psf-off]").hidden=!psfForm.hidden;
  }

  let lastBase="",baseImage="",applied="",output="";
  let revision=0,rendering=false;
  async function preview(next:Recipe,iterations=0) {
    if(!iterations && JSON.stringify(next)===JSON.stringify(neutral()))return info.raw;
    return (await request<{preview:string}>({action:{kind:"preview",recipe:next,passes:iterations}},iterations>0)).preview;
  }
  function sync(){
    const level=strength(recipe);
    controls(editor,recipe,level);
    align.checked=shifted(recipe.alignment);tint.checked=tinted(recipe);
    if(align.checked)lastOffset=recipe.alignment;
    if(tint.checked)lastColor={gains:recipe.gains,saturation:recipe.saturation};
    align.disabled=!lastOffset;
    tint.disabled=!info.gains && !tinted({...neutral(),...lastColor});
    get("[data-tip]").textContent=hints[level]??hints[3];
    get("[data-baseline]").textContent=raw.checked?(info.external?t("ui.pfinish.inputHint"):t("ui.pfinish.original")):t("ui.pfinish.same");
    get("[data-measured]").hidden=!psf;
    if(psf)get("[data-measurement]").textContent=`${psf.name} · ${psf.setup} · ${psf.imageScale} / ${psf.psfScale} ″/px`;
    get("[data-active]").textContent=passes?" · ×"+passes:"";
    box("[data-passes]").value=String(passes);
    get("[data-passes]+output").textContent=String(passes);
    showFiles();
  }
  function writable(ready:boolean){
    nextButton.disabled=!ready;
    check.disabled=!ready||info.count<2;
    get<HTMLButtonElement>("[data-import-psf]").disabled=rendering || !!active;
    for(const b of body.querySelectorAll<HTMLButtonElement>("[data-write]"))b.disabled=!ready;
    close.disabled=rendering;
    dialog.dataset.ready=String(ready);
  }
  async function render(toSummary=false){
    if(rendering || !dialog.open)return;
    rendering=true;writable(false);
    body.setAttribute("aria-busy","true");
    notify("");
    let ok=false;
    try {
      for(;;){
        const id=revision,next=recipe;
        const base=raw.checked?neutral():preset(next,0);
        const key=JSON.stringify(base);
        if(lastBase!==key){baseImage=await preview(base);lastBase=key}
        if(id!==revision)continue;
        const target=fingerprint(next);
        if(applied!==target){
          try {
            output=!passes && JSON.stringify(next)===key?baseImage:await preview(next,passes);
            applied=target;
          } catch(error) {
            if(error!=="cancelled")throw error;
            // Conserver les autres réglages et recalculer la vue sans déconvolution.
            if(id===revision){passes=0;sync()}
            continue;
          }
        }
        if(id!==revision)continue;
        const level=strength(next);
        const label=passes && level===0?"PSF ×"+passes:
          (levels[level]??t("ui.pfinish.manual"))+(passes?" · PSF ×"+passes:"");
        const before=info.external?t("ui.pfinish.input"):t("ui.pfinish.stack");
        await view.pair({preview:toSummary?info.raw:baseImage,disk:info.disk},{preview:output,disk:info.disk},
          toSummary?[before,t("ui.pfinish.finished")]:[raw.checked?before:levels[0],label],toSummary?"summary":"edit");
        get("[data-treatment]").textContent=t("ui.pfinish.applied",{level:label});
        get("[data-colours]").textContent=[shifted(next.alignment)?t("ui.pfinish.aligned"):"",
          tinted(next)?t("ui.pfinish.tinted"):""].filter(Boolean).join(" ");
        if(id===revision)break;
      }
      if(toSummary)navigate(summary);
      else if(editor.hidden)navigate(editor);
      notify("");ok=true;
    } catch(error){notify(failure(error))}
    finally {body.setAttribute("aria-busy","false");rendering=false;writable(ok)}
  }
  function update(next:Recipe,delay=0){
    recipe=next;sync();revision++;
    writable(false);window.clearTimeout(timer);
    if(!rendering)timer=window.setTimeout(()=>void render(),delay);
  }
  for(const button of editor.querySelectorAll<HTMLButtonElement>("[data-level]")){
    button.onclick=()=>{view.compare();update(preset(recipe,+button.dataset.level!))};
  }
  get("[data-reset]").onclick=()=>{passes=0;view.compare();raw.checked=false;lastOffset=offsets;lastColor=estimated;update(neutral())};
  raw.onchange=()=>{view.compare();update(recipe)};
  align.onchange=()=>update({...recipe,alignment:align.checked && lastOffset?lastOffset:neutral().alignment});
  tint.onchange=()=>update({...recipe,...(tint.checked?lastColor:{gains:neutral().gains,saturation:1})});
  for(const input of editor.querySelectorAll<HTMLInputElement>("[data-scale],[data-channel],[data-gain]")){
    const change=()=>{
      const next=structuredClone(recipe);
      const {scale,channel,axis,gain}=input.dataset;
      const n=input.valueAsNumber;
      if(!Number.isFinite(n)||n<+input.min || n>+input.max){sync();return}
      if(channel)next.alignment[channel as "red"|"blue"][axis as "dx"|"dy"]=n;
      else if(gain!==undefined)next.gains[+gain]=n;
      else if(scale==="contrast"||scale==="denoise"||scale==="saturation")next[scale]=n;
      else {
        next.version="2";
        next.details[Number(scale)]=n;
      }
      update(next,80);
    };
    if(input.type==="range")input.oninput=change;
    else input.onchange=change;
  }
  box("[data-passes]").oninput=()=>{passes=box("[data-passes]").valueAsNumber;update(recipe,120)};
  psfForm.onsubmit=e=>{
    e.preventDefault();
    void run("",async()=>{
      const data=new FormData(psfForm);
      const path=files.psf??await open({title:t("ui.pfinish.usePsf"),multiple:false,
        filters:[{name:"FITS / TIFF",extensions:["fit","fits","fts","tif","tiff"]}]});
      if(!path)return;
      const measurement={path,setup:String(data.get("setup")).trim(),imageScale:Number(data.get("imageScale")),
        psfScale:Number(data.get("psfScale")),compatible:data.has("compatible")};
      psf=await request<Psf>({action:{kind:"psf",measurement}});
      passes=2;
      psfForm.reset();
      view.compare();update(recipe);
    });
  };
  profiles(editor,()=>recipe,update,notify);
  let video=files.video;
  check.onclick=()=>void run(t("ui.pfinish.checking"),async()=>{
    const path=video??await open({title:t("ui.planetary.resume"),multiple:false,filters:[{name:"SER",extensions:["ser","SER"]}]});
    if(!path)return;
    try{
      const {halves:[a,b]}=await request<{halves:[Half,Half]}>({action:{kind:"check",recipe,passes,path}},true);
      video=path;
      await view.pair(a,b,[t("ui.pfinish.group",{group:"A",count:number(a.count)}),t("ui.pfinish.group",{group:"B",count:number(b.count)})],"groups");
      navigate(groups);
    }catch(error){if(error==="sourceChanged")video=undefined;throw error}
  });
  get("[data-back]").onclick=()=>void render();
  nextButton.onclick=()=>void render(true);
  get("[data-edit]").onclick=()=>void render();
  get("[data-return]").onclick=()=>{notify("");navigate(summary)};
  const trials=get("[data-trials]");
  if(files.review){
    trials.hidden=false;
    trials.onclick=()=>{
      const host=document.createElement("div");
      body.hidden=true;
      dialog.append(host);
      get("#pf-title").textContent=t("ui.planetary.title");
      notify("");
      const back=()=>{
        cleanup();host.remove();body.hidden=false;dispose=view.close;
        navigate(summary);
      };
      const cleanup=files.review!(host,back,async start=>{if(await leave())start()});
      dispose=()=>{cleanup();view.close()};
    };
  }
  function filename(kind:Write){
    const extension=kind==="save"?"hellophotons":kind==="tiff"?"tif":kind==="png"?"png":"fits";
    const base=info.name.replace(/\.[^.]+$/,"");
    const suffix=kind==="raw"?"-stack":kind==="save"?"":kind==="png"?"-social":"-finish";
    return {extension,name:base+suffix+"."+extension};
  }
  function format(){
    const kind=box("[name=format]:checked").value as Write;
    const png=kind==="png";
    const side=png && info.disk ? 2*info.disk.previewHalf : 0;
    get("[data-output]").dataset.write=kind;
    get("[data-file-hint]").textContent=png?(side?t("ui.pfinish.socialCrop"):t("ui.pfinish.socialFull")):t("ui.pfinish.fileHint");
    get("[data-format-hint]").textContent=png?t("ui.pfinish.socialSize"):kind==="tiff"?t("ui.pfinish.tiffHint"):"";
    get("[data-filename]").textContent=filename(kind).name;
    get("[data-size]").textContent=`${side||info.width} × ${side||info.height} px`;
  }
  formats.onchange=()=>{notify("");format()};
  get("[data-formats]").onclick=()=>{notify("");format();navigate(formats)};
  for(const button of body.querySelectorAll<HTMLButtonElement>("[data-write]")){
    button.onclick=()=>void run("",async()=>{
      const kind=button.dataset.write as Write;
      delete button.dataset.path;
      const {extension,name}=filename(kind);
      const path=files.destination?await files.destination(kind):await save({
        title:button.textContent!,defaultPath:name,
        filters:[{name:kind==="save"?"HelloPhotons":kind==="tiff"?"TIFF":kind==="png"?"PNG":"FITS",extensions:[extension]}]
      });
      if(!path)return;
      const target=path.endsWith("."+extension)||(kind==="tiff"&&path.endsWith(".tiff"))?path:path+"."+extension;
      notify(t("ui.pfinish.saving"));
      // L’accord système ne vaut que pour le chemin choisi, sans extension ajoutée ici.
      const replace=!files.destination && target===path;
      const action=kind==="raw"?{kind,path:target,replace}:{kind:kind==="save"?"save":"export",path:target,recipe,passes,replace};
      const written=await request<{path:string;bytes?:number;width?:number;height?:number}>({action},action.kind==="export"&&(passes>0||kind==="png"));
      if(kind==="save")project={key:fingerprint(recipe),path:written.path};
      if(action.kind==="export"){
        const details=written.bytes?` · ${written.width} × ${written.height} px · ${t("ui.pfinish.bytes",{count:number(written.bytes)})}`:"";
        exported={key:fingerprint(recipe),path:written.path,details};
      }
      showFiles();
      button.dataset.path=written.path;
      if(kind==="raw")notify(t("ui.pfinish.saved",{path:target}));
      else {
        notify("");
        navigate(summary);
        requestAnimationFrame(()=>get("[data-origin]")?.focus({preventScroll:true}));
      }
    });
  }
  sync();
  await render();
}
