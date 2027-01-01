import { multizoneEnabled } from "./experimental-setting.ts";
import { renderExperimental, type ExperimentalComparison } from "./experimental-comparison.ts";
import { Channel } from "@tauri-apps/api/core";
import { invoke } from "../../i18n/ipc.ts";
import { display, displayPercent as pct, t } from "../../i18n/session.ts";
import { open } from "@tauri-apps/plugin-dialog";
import { type Inspection, type CaptureCorrection } from "./model.ts";
import { balance, rates, type Balance, type Trial } from "./balance.ts";
import { buttons, chartMarkup, drawChart, zoomView } from "./curves.ts";
import { openFinish,type FinishFiles } from "./finish.ts";
import { photoPair, tick, viewer as pairViewer } from "./finish-view.ts";
import "./workflow.css";
import { drawTrace, frameId, liveSort, timeLabel, traceMarkup, type Scan } from "./live.ts";
import { Sharpness } from "./trace.ts";

interface Measurement { index: number; score: number; disk: {x:number; y:number; previewHalf:number}; shift:{dx:number;dy:number} }
interface Analysis { analysisId:string; usable:number; rejected:number }
interface Progress { sessionId:string; requestId:string; fraction:number; scan?:Scan }
interface Stack { stackId:string; reference:number; frames:number; partialPixels:number }
type Rejection="unreadable"|"noDisk"|"clipped"|"saturated"|"unaligned";
const num = (n:number) => display.number(n);
const zoom = () => `<button type="button" class="tb" data-zoom aria-pressed="false">${t("ui.planetary.zoom")}</button>`;
const viewer = (button=true) => `<div class="pv-view"><canvas width="1" height="1" role="img"></canvas>${button?zoom():""}</div>`;
const photo = () => `<figure>${viewer()}<figcaption><strong data-label></strong><span data-count></span></figcaption></figure>`;

function failure(error:unknown) {
  switch(error) {
    case "cancelled": return "";
    case "storageFull": return t("ui.planetary.storageFull");
    case "sessionWrite": return t("ui.planetary.writeError");
    case "invalidSession": return t("ui.planetary.sessionError");
    case "missingReason": return t("ui.planetary.missingReason");
    case "sourceChanged": return t("ui.planetary.changed");
    case "noUsableFrames": return t("ui.planetary.noPlanet");
    case "sizeOverflow": return t("ui.planetary.budget");
    case "invalidSelection": return t("ui.planetary.uncertain");
    default: return t("ui.planetary.failed");
  }
}

export function planetaryWorkflow(parent:HTMLElement, info:Inspection, recover:boolean, corrections:()=>CaptureCorrection[],
    inspect:()=>void, chooseDirectory=()=>open({directory:true,multiple:false,title:t("ui.planetary.saveSession")}), files?:FinishFiles) {
  const {sessionId,description:d} = info;
  const original = parent.querySelector<HTMLElement>(".pv-grid")!;
  const swap = original.querySelector<HTMLInputElement>("[data-swap]");
  const start = document.createElement("button");
  start.className="btn reco";
  start.dataset.analyze="";
  start.textContent=t("ui.planetary.sort");
  original.querySelector("aside")!.append(start);
  const status=document.createElement("div");
  status.className="pv-progress";
  status.innerHTML=`<span id="pv-status" role="status"></span><progress aria-labelledby="pv-status" max="1" hidden></progress><button class="tb" hidden>${t("ui.planetary.stop")}</button>`;
  const text=status.querySelector("span")!, bar=status.querySelector("progress")!, stop=status.querySelector("button")!;
  const panel=document.createElement("div");
  panel.className="pv-grid pv-work";
  panel.hidden=true;
  parent.append(status,panel);
  const get=<T extends Element=HTMLElement>(s:string)=>panel.querySelector<T>(s)!;
  let analysis:Analysis, ranked:Measurement[]=[], result:Balance|null=null;
  let rank=0, rate=25, busy=false, reverse=false, disposed=false;
  const excluded=new Set<number>();
  const rejected=new Map<Rejection,number[]>();
  let local=false,weighted=false;
  let pinned:{full:Stack;rate:number;local:boolean;weighted:boolean;manifest?:string}|undefined;
  const unchanged=()=>pinned && pinned.rate===rate && pinned.local===local && pinned.weighted===weighted;
  let byteReason=info.resumed?.corrections.find(c=>c.field==="byteOrder")?.reason??"";
  let resume=info.resumed;
  const countAt=(percent:number)=>{
    const limit=Math.ceil(ranked.length*percent/100);
    return excluded.size ? ranked.slice(0,limit).reduce((n,m)=>n+Number(!excluded.has(m.index)),0) : limit;
  };
  let observer:ResizeObserver|undefined;
  let live:ReturnType<typeof liveSort>|undefined;
  let chronological=true;
  const alive=()=>!disposed && parent.isConnected && !!parent.closest("dialog[open]");
  let closePair:(()=>void)|undefined;
  const clear=()=>{observer?.disconnect();closePair?.();closePair=undefined;panel.replaceChildren();panel.classList.remove("pf-grid")};
  function show(markup:string, sorting=false) {
    panel.classList.toggle("pv-sorted",sorting);
    clear();
    original.hidden=true;
    panel.hidden=false;
    panel.innerHTML=markup;
    parent.closest("dialog")!.scrollTop=0;
  }
  async function run(work:()=>Promise<void>) {
    if(busy || !alive())return;
    busy=true;
    original.inert=panel.inert=true;
    text.textContent="";
    try { await work(); }
    catch(error) { if(alive())text.textContent=failure(error); }
    finally {
      busy=false;
      original.inert=panel.inert=false;
      if(live){
        live.dispose();live=undefined;
        if(alive() && panel.hidden){ original.hidden=false;inspect() }
      }
      bar.hidden=stop.hidden=true;
      stop.onclick=null;
      if(alive() && !panel.hidden)get<HTMLElement>("h3")?.focus({preventScroll:true});
    }
  }
  async function task<T>(operation:object,label:string) {
    const requestId=crypto.randomUUID();
    const progress=new Channel<Progress>();
    let active=true, cancelled=false;
    bar.value=0;
    text.textContent=live?"":label;
    bar.hidden=stop.hidden=!!live;
    stop.disabled=false;
    const cancel=()=>invoke("planetary_cancel",{sessionId,requestId});
    stop.onclick=()=>{cancelled=true;stop.disabled=true;void cancel()};
    live?.connect(requestId,()=>stop.click());
    progress.onmessage=event=>{
      if(!active || !alive() || event.requestId!==requestId || event.sessionId!==sessionId)return;
      if(cancelled && bar.value===0)void cancel();
      bar.value=event.fraction;
      if(!cancelled)live?.update(event.scan);
    };
    try {
      const value=await invoke<T>("planetary_task",{sessionId,requestId,task:operation,progress});
      if(!alive() || cancelled)throw "cancelled";
      return value;
    } finally {active=false;text.textContent="";stop.hidden=bar.hidden=true}
  }

  // Une seule demande d'image par vue. Un déplacement rapide remplace la demande en attente.
  function preview(canvas:HTMLCanvasElement,reference?:Measurement) {
    let desired:(Measurement|{stackId:string;crop:boolean})|undefined;
    let loading=false;
    async function pump() {
      if(loading)return;
      loading=true;
      try {
        while(desired && alive() && canvas.isConnected) {
          const item=desired;
          desired=undefined;
          const frame="index" in item;
          const bytes=frame
            ? await invoke<ArrayBuffer>("planetary_frame",{sessionId,index:item.index,side:1600,track:!!reference,swap:reverse,recover})
            : await invoke<ArrayBuffer>("planetary_stack_preview",{sessionId,stackId:item.stackId});
          if(desired || !canvas.isConnected)continue;
          const bitmap=await createImageBitmap(new Blob([new Uint8Array(bytes,frame?(reference?16:8):0)],{type:"image/png"}));
          try {
            if(desired || !alive() || !canvas.isConnected)continue;
            const first=reference??(frame?ranked[0]:ranked.find(m=>!excluded.has(m.index))!);
            const ctx=canvas.getContext("2d")!;
            const tracked=frame && reference && Number.isFinite(new DataView(bytes).getFloat32(8,true));
            if(!tracked && (frame || item.crop)) {
              const sx=bitmap.width/d.width,sy=bitmap.height/d.height;
              const x=Math.round(first.disk.x)+(frame?item.shift.dx-first.shift.dx:0);
              const y=Math.round(first.disk.y)+(frame?item.shift.dy-first.shift.dy:0);
              const r=(reference??ranked[0]).disk.previewHalf;
              canvas.width=canvas.height=r*2;
              ctx.drawImage(bitmap,(x-r)*sx,(y-r)*sy,2*r*sx,2*r*sy,0,0,r*2,r*2);
            } else {
              canvas.width=bitmap.width;canvas.height=bitmap.height;
              ctx.drawImage(bitmap,0,0);
            }
            if(panel.classList.contains("pv-sorted")){
              const tag=get(".pv-tag"),time=get("time");
              tag.hidden=time.hidden=!frame;
              if(frame){
                const place=rank===0?t("ui.planetary.first"):t("ui.planetary.place",{index:num(rank+1)});
                tag.textContent=frameId(item.index)+" · "+place;
                tag.classList.toggle("pv-winner",rank===0);
                time.textContent=timeLabel(new DataView(bytes).getBigUint64(0,true).toString(),corrections());
              }
            }
            canvas.dataset.image=frame?String(item.index):item.stackId;
            canvas.style.visibility="";
          } finally {bitmap.close()}
        }
      } catch(error) {
        if(alive() && canvas.isConnected)text.textContent=failure(error);
      } finally {loading=false;if(desired && canvas.isConnected && alive())void pump()}
    }
    return (item:NonNullable<typeof desired>, label:string)=>{
      desired=item;
      canvas.setAttribute("aria-label",label);
      canvas.style.visibility="hidden";
      if(panel.classList.contains("pv-sorted"))get(".pv-tag").hidden=get("time").hidden=true;
      void pump();
    };
  }
  function controls(update:()=>void,root:HTMLElement=panel) {
    const items=[...root.querySelectorAll<HTMLButtonElement>("[data-rate]")];
    items.forEach((b,i)=>{
      b.onclick=()=>{rate=rates[i];update()};
      b.onkeydown=e=>{
        if(e.key!=="ArrowLeft" && e.key!=="ArrowRight")return;
        e.preventDefault();
        const next=items[i+(e.key==="ArrowRight"?1:-1)];
        next?.focus();next?.click();
      };
    });
    return ()=>items.forEach(b=>b.setAttribute("aria-pressed",String(Number(b.dataset.rate)===rate)));
  }
  function watch(draw:()=>void) {
    const adjust=zoomView(get("figure"));
    observer=new ResizeObserver(()=>{draw();adjust()});
    observer.observe(panel);
  }
  function finalOptions() {
    return `<details data-options><summary>${t("ui.planetary.processing")}</summary>
      <p>${t("ui.planetary.estimates")}</p>
      <label><input type="checkbox" data-align ${local?"checked":""}> ${t("ui.planetary.useLocal")}</label>
      <label><input type="checkbox" data-priority ${weighted?"checked":""}> ${t("ui.planetary.useWeights")}</label>
    </details>`;
  }
  function bindOptions(reset:()=>void) {
    get("[data-options]").onchange=()=>{
      local=get<HTMLInputElement>("[data-align]").checked;
      weighted=get<HTMLInputElement>("[data-priority]").checked;
      reset();
    };
  }
  async function buildStack(){
    if(!unchanged()){
      const full=await stack(rate,local,weighted,true);
      pinned={full,rate,local,weighted};
    }
    completed();
  }
  function completed() {
    const state=pinned!;
    const {full}=state;
    ({rate,local,weighted}=state);
    const ref=ranked.find(m=>m.index===full.reference)!;
    const count=t("ui.planetary.trialCount",{count:num(full.frames),total:num(d.readable)});
    const caption=t("ui.pfinish.stack");
    show(`${photoPair(caption)}
      <aside data-result>
        <div class="pf-content">
          <strong class="pf-ok">${tick} ${t("ui.pfinish.stackDone")}</strong>
          <h3 tabindex="-1">${count} · ${pct(rate)}</h3>
          <p>${t("ui.pfinish.combined")}</p>
          <section><strong>${t("ui.pfinish.soft")}</strong>
            <p>${d.format.startsWith("mono")?t("ui.pfinish.nextMono"):t("ui.pfinish.next")}</p></section>
          ${full.partialPixels?`<details><summary>${t("ui.pfinish.coverage")}</summary>
            <p>${t("ui.pfinish.edges",{count:num(full.partialPixels)})}</p></details>`:""}
          <button class="pf-link" data-review>${result?t("ui.pfinish.trials"):t("ui.planetary.backRank")}</button>
          ${reverse?`<label>${t("ui.planetary.swapReason")}<input type="text" maxlength="500" data-byte-reason></label>`:""}
        </div>
        <div class="pf-actions">
          <button class="btn reco" data-finish>${t("ui.pfinish.start")}</button>
          <button class="tb" data-save>${t("ui.planetary.saveSession")}</button>
          <p data-saved aria-live="polite"></p>
        </div>
      </aside>`);
    panel.classList.add("pf-grid");
    const pair=pairViewer(panel);
    closePair=pair.close;
    pair.show("after");
    get("[data-left]").textContent=frameId(ref.index);
    get("[data-right]").textContent=count;
    preview(get("canvas"),ref)({stackId:full.stackId,crop:true},caption);
    preview(get(".pf-layer canvas"),ref)(ref,frameId(ref.index));
    const actions=get("[data-result]");
    const reason=get<HTMLInputElement>("[data-byte-reason]");
    if(reason){
      reason.value=byteReason;
      reason.oninput=()=>{byteReason=reason.value};
    }
    get("[data-review]").onclick=()=>{
      text.textContent="";
      if(result)compare(result);else sort();
      get("h3").focus({preventScroll:true});
    };
    function savedAt(path:string){
      state.manifest=path;
      get("[data-saved]").dataset.manifest=path;
      get("[data-saved]").textContent=t("ui.planetary.savedSession",{path});
    }
    if(state.manifest)savedAt(state.manifest);
    function provenance() {
      byteReason=reason?.value.trim()??"";
      if(reverse && !byteReason)throw "missingReason";
      const byteOrder=reverse?[{field:"byteOrder",original:d.endianFlag?"big":"little",value:d.endianFlag?"little":"big",reason:byteReason}]:[];
      return [...corrections(),...byteOrder];
    }
    actions.querySelector<HTMLButtonElement>("[data-finish]")!.onclick=()=>void run(async()=>{
      const data=result;
      const review:FinishFiles["review"]=data?(host,back,replace)=>compare(data,{host,back,replace}):undefined;
      await openFinish({kind:"stack",sessionId,stackId:full.stackId,corrections:provenance()},{...files,review});
    });
    actions.querySelector<HTMLButtonElement>("[data-save]")!.onclick=()=>void run(async()=>{
      const metadata=provenance();
      const directory=await chooseDirectory();
      if(!directory || !alive())return;
      const saved=await task<{raw:string;manifest:string}>({operation:"save",save:{directory,stackId:full.stackId,
        corrections:metadata}},t("ui.planetary.saveSession"));
      savedAt(saved.manifest);
    });
  }
  function sort() {
    const n=ranked.length;
    show(`${photo()}<aside><div data-phase>${t("ui.planetary.done",{count:num(n)})}</div>
      <h3 tabindex="-1">${t("ui.planetary.sortTitle")}</h3>
      <p>${t("ui.planetary.compareEdge")}</p>
      <button class="tb" data-peer ${n<2?"hidden":""}></button>
      <div class="pv-seek"><button data-minus aria-label="${t("ui.planetary.previous")}">‹</button><output></output>
        <button data-plus aria-label="${t("ui.planetary.next")}">›</button></div>
      <button class="tb" data-back>${t("ui.planetary.back")}</button></aside>
      <section class="pv-trace">
        <div class="pv-read"><strong>${t("ui.planetary.estimate")}</strong>
          <div class="pv-order"><button class="tb" data-time>${t("ui.planetary.byTime")}</button>
          <button class="tb" data-score>${t("ui.planetary.byScore")}</button></div></div>
        <div class="pv-quality">${traceMarkup}<input data-rank type="range" min="1" max="${n}" aria-label="${t("ui.planetary.sort")}"></div>
        <div class="pv-scale"><span data-left></span><span data-right></span></div>
        <div class="pv-trace-help">
          <p>${t("ui.planetary.explore")}</p>
          <details><summary>${t("ui.planetary.detailsRank")}</summary><p>${t("ui.planetary.rankingHelp")}</p>
            <p>${t("ui.planetary.technical",{count:num(analysis.rejected)})}</p>
            ${[...rejected].map(([key,indices])=>`<p>${t(`ui.planetary.${key}`)} · ${num(indices.length)} (${indices.slice(0,10).map(i=>num(i+1)).join(", ")}${indices.length>10?"…":""})</p>`).join("")}</details>
        </div>
      </section>
      <section class="pv-choices">
        <strong data-selection></strong>
        <div class="pv-manual"><button class="tb" data-exclude></button><button class="tb" data-reset-exclude hidden></button></div>
        ${buttons()}<p data-hint></p>
        <div class="pv-stack-actions">
          <button class="btn reco" data-direct></button>
          <button class="btn ghost" data-compare ${n<21?"hidden":""}>${t("ui.planetary.compare")}</button>
        </div>
        ${finalOptions()}
      </section>`,true);
    get(".pv-view").insertAdjacentHTML("beforeend",'<span class="pv-tag" hidden></span><time hidden></time>');
    const plot=get(".pv-quality"), input=get<HTMLInputElement>("[data-rank]");
    // La sélection et les exclusions sont toujours exprimées en rangs de netteté.
    const sequence=ranked.map((_,i)=>i).sort((a,b)=>ranked[a].index-ranked[b].index);
    const position=new Uint32Array(n);
    sequence.forEach((r,i)=>position[r]=i);
    const at=(i:number)=>chronological?sequence[i]:i;
    const cursor=()=>chronological?position[rank]:rank;
    const timeline=new Sharpness(d.readable), sorted=new Sharpness(n);
    const originalScores=Array<number|null>(d.readable).fill(null);
    for(const m of ranked)originalScores[m.index]=m.score;
    timeline.append(0,originalScores);
    sorted.append(0,ranked.map(m=>m.score));
    const series=()=>chronological?timeline:sorted;
    function draw() {
      get("[data-time]").setAttribute("aria-pressed",String(chronological));
      get("[data-score]").setAttribute("aria-pressed",String(!chronological));
      get("[data-left]").textContent=chronological?frameId(0):t("ui.planetary.sharpest");
      get("[data-right]").textContent=chronological?frameId(d.readable-1):t("ui.planetary.softest");
      drawTrace(plot,series(),chronological?ranked[0].index:0,ranked[0].index);
    }
    draw();
    const load=preview(get("canvas"));
    let shown=-1;
    const mark=controls(refresh);
    function refresh() {
      mark();
      const count=Math.ceil(n*rate/100);
      const used=countAt(rate);
      const manual=excluded.has(ranked[rank].index);
      get("[data-exclude]").textContent=manual?t("ui.planetary.restore"):t("ui.planetary.exclude");
      get("[data-reset-exclude]").hidden=!excluded.size;
      get("[data-reset-exclude]").textContent=t("ui.planetary.clearExcluded",{count:num(excluded.size)});
      get<HTMLButtonElement>("[data-direct]").disabled=!used;
      get<HTMLButtonElement>("[data-compare]").disabled=n<21 || !used;
      get(".pv-quality rect").setAttribute("width",String(chronological?0:count===n?100:sorted.x(count-.5)));
      get("[data-direct]").textContent=unchanged()?t("ui.pfinish.revisit"):t("ui.planetary.stack",{count:num(used)});
      get("[data-selection]").textContent=t("ui.planetary.selection",{count:num(used)});
      get("[data-hint]").textContent=!used?t("ui.planetary.emptySelection"):n<21?t("ui.planetary.short"):rate<=25?t("ui.planetary.few"):t("ui.planetary.many");
      get("[data-count]").textContent=manual?t("ui.planetary.manual"):rank<count?t("ui.planetary.kept"):t("ui.planetary.excluded");
      get("[data-count]").classList.toggle("pv-sharp",!manual && rank<count);
      plot.style.setProperty("--x",series().x(chronological?ranked[rank].index:rank)+"%");
      plot.style.setProperty("--y",series().y(ranked[rank].score)+"%");
      input.value=String(cursor()+1);
      if(n>1)get("[data-peer]").textContent=rank===0
        ? t("ui.planetary.runnerUp",{index:num(ranked[1].index+1)})
        : t("ui.planetary.returnBest",{index:num(ranked[0].index+1)});
      const position=t("ui.planetary.rank",{index:num(rank+1),total:num(n)});
      input.setAttribute("aria-valuetext",frameId(ranked[rank].index)+" · "+position);
      get("output").textContent=position;
      get<HTMLButtonElement>("[data-minus]").disabled=!cursor();
      get<HTMLButtonElement>("[data-plus]").disabled=cursor()===n-1;
      if(shown!==rank) {
        const label=t("ui.planetary.frame",{index:num(ranked[rank].index+1),total:num(d.readable)});
        get("[data-label]").textContent=label;
        load(ranked[rank],label);
        shown=rank;
      }
    }
    get("[data-time]").onclick=()=>{chronological=true;draw();refresh()};
    get("[data-score]").onclick=()=>{chronological=false;draw();refresh()};
    get("[data-peer]").onclick=()=>{if(n>1){rank=rank===0?1:0;refresh()}};
    get("[data-minus]").onclick=()=>{rank=at(cursor()-1);refresh()};
    get("[data-plus]").onclick=()=>{rank=at(cursor()+1);refresh()};
    input.oninput=()=>{rank=at(input.valueAsNumber-1);refresh()};
    function point(e:PointerEvent) {
      const box=input.getBoundingClientRect();
      const f=Math.max(0,Math.min(1,(e.clientX-box.left)/box.width));
      if(!chronological)rank=Math.round(f*(n-1));
      else {
        const target=f*(d.readable-1);
        let lo=0,hi=n-1;
        while(lo<hi){
          const mid=(lo+hi)>>1;
          if(ranked[sequence[mid]].index<target)lo=mid+1;else hi=mid;
        }
        if(lo>0 && target-ranked[sequence[lo-1]].index<ranked[sequence[lo]].index-target)lo--;
        rank=sequence[lo];
      }
      refresh();
    }
    input.onpointerdown=e=>{
      if(!e.isPrimary || e.button!==0)return;
      e.preventDefault();input.focus();input.setPointerCapture(e.pointerId);point(e);
    };
    input.onpointermove=e=>{if(input.hasPointerCapture(e.pointerId))point(e)};
    get("[data-back]").onclick=()=>{clear();panel.hidden=true;original.hidden=false;text.textContent="";inspect()};
    function changed(){
      result=null;pinned=undefined;
      text.textContent="";
      refresh();
    }
    get("[data-exclude]").onclick=()=>{
      const index=ranked[rank].index;
      if(!excluded.delete(index))excluded.add(index);
      changed();
    };
    get("[data-reset-exclude]").onclick=()=>{excluded.clear();changed()};
    bindOptions(refresh);
    get("[data-direct]").onclick=()=>void run(buildStack);
    get("[data-compare]").onclick=()=>void run(async()=>{
      if(!result) {
        try {
          const {samples}=await task<{samples:Trial[]}>({operation:"compare",analysisId:analysis.analysisId,exclude:[...excluded]},t("ui.planetary.comparing"));
          result=balance(samples);
        } catch(error) {
          if(error!=="invalidSelection")throw error;
        }
      }
      if(result)compare(result);
      else {
        text.textContent=t("ui.planetary.uncertain");
      }
    });
    watch(()=>{});
    refresh();
  }

  function stack(percent:number, local=false, weighted=false, pin=false) {
    return task<Stack>({operation:"stack",analysisId:analysis.analysisId,pin,options:{selection:{percent,exclude:[...excluded]},local,weighted}},
      t("ui.planetary.stack",{count:num(countAt(percent))}));
  }
  function compare(data:Balance,review?:{host:HTMLElement;back:()=>void;replace:(start:()=>void)=>Promise<void>}) {
    const {samples,pick}=data;
    const root=review?.host??panel;
    const get=<T extends Element=HTMLElement>(s:string)=>root.querySelector<T>(s)!;
    const markup=`${photo()}<aside>${chartMarkup(data)}${review?"":finalOptions()}
      <button class="btn reco" data-stack></button>
      <button class="tb" data-cancel-trial hidden>${t("ui.pfinish.backSummary")}</button>
      ${review?"":`<button class="tb" data-sort>${t("ui.planetary.backRank")}</button>`}</aside>`;
    if(review){
      root.className="pv-grid pv-work";
      root.innerHTML=markup;
    }else show(`${markup}<details class="pv-extra"><summary>${t("ui.planetary.advanced")}</summary>
        <div class="pv-seek"><button class="tb" data-local>${t("ui.planetary.alignment")}</button>
          <button class="tb" data-weight>${t("ui.planetary.weighting")}</button>${multizoneEnabled()?`<button class="tb" data-multizone>${t("settings.multizone.compare")}</button>`:""}${zoom()}</div>
        <p></p><div class="pv-pair" hidden>${[0,1].map(()=>`<figure><figcaption></figcaption>${viewer(false)}</figure>`).join("")}</div>
      </details>`);
    const chart=get<SVGSVGElement>(".pv-chart");
    const load=preview(get("canvas"));
    const mark=controls(select,root);
    const stackButton=get<HTMLButtonElement>("[data-stack]");
    const suggested=get<HTMLButtonElement>("[data-suggest]");
    const best=get<HTMLButtonElement>(`[data-rate="${pick.rate}"]`);
    best.classList.add("pv-pick");
    get("h3").tabIndex=-1;
    if(!review)bindOptions(select);
    function select() {
      const current=samples.find(s=>s.rate===rate)!;
      const label=t("ui.planetary.trial",{rate:pct(rate)});
      get("[data-label]").textContent=label;
      get("[data-count]").textContent=t("ui.planetary.trialCount",{count:num(current.frames),total:num(analysis.usable)});
      get("[data-sharp]").textContent=pct(current.sharpness,1);
      get("[data-clean]").textContent=pct(current.reduction,1);
      suggested.hidden=rate===pick.rate;
      stackButton.textContent=unchanged()?t("ui.pfinish.revisit"):t("ui.planetary.stack",{count:num(current.frames)});
      get("[data-cancel-trial]").hidden=!pinned||!!unchanged();
      mark();
      drawChart(chart,data,rate);
      load({stackId:current.stackId,crop:false},label);
    }
    suggested.onclick=()=>{best.click();best.focus({preventScroll:true})};
    chart.onclick=e=>{
      const box=chart.getBoundingClientRect();
      const i=Math.floor((e.clientX-box.left)*rates.length/box.width);
      rate=rates[Math.max(0,Math.min(rates.length-1,i))];
      select();
    };
    get("[data-cancel-trial]").onclick=()=>{if(review)review.back();else void run(async()=>completed())};
    if(review){
      const initial=rate;
      stackButton.onclick=()=>{
        if(unchanged()){review.back();return}
        const selected=rate;
        void review.replace(()=>{
          rate=selected;
          compare(data);
          void run(buildStack);
        });
      };
      const adjust=zoomView(get("figure"));
      const resize=new ResizeObserver(()=>{drawChart(chart,data,rate);adjust()});
      resize.observe(root);
      select();
      get("h3").focus();
      return ()=>{resize.disconnect();rate=initial};
    }
    stackButton.onclick=()=>void run(buildStack);
    get("[data-sort]").onclick=()=>{text.textContent="";sort();get("[data-rank]").focus({preventScroll:true})};
    const extra=get(".pv-extra");
    const pair=get(".pv-pair");
    const adjust=zoomView(extra);
    const advanced=(weighted:boolean)=>void run(async()=>{
      pair.querySelectorAll(".pv-zones,.pv-zone-label,.pv-zone-sizes").forEach(e=>e.remove());
      const left=await stack(25,weighted);
      const right=await stack(25,true,weighted);
      pair.hidden=false;
      extra.querySelector("p")!.textContent=weighted?t("ui.planetary.weightHint"):t("ui.planetary.localHint");
      const labels=weighted?[t("ui.planetary.equal"),t("ui.planetary.weighted")]:[t("ui.planetary.global"),t("ui.planetary.local")];
      pair.querySelectorAll("figure").forEach((figure,i)=>{
        figure.querySelector("figcaption")!.textContent=labels[i];
        preview(figure.querySelector("canvas")!)({stackId:(i?right:left).stackId,crop:true},labels[i]);
      });
      adjust();
    });
    get("[data-local]").onclick=()=>advanced(false);
    get("[data-weight]").onclick=()=>advanced(true);
    const multizone=get<HTMLButtonElement>("[data-multizone]");
    if(multizone) multizone.onclick=()=>{
      if(!multizoneEnabled())return;
      void run(async()=>{
        const selectedRate=rate;
        const result=await task<ExperimentalComparison>({operation:"experimentalCompare",analysisId:analysis.analysisId,
          percent:selectedRate,exclude:[...excluded]},t("settings.multizone.working"));
        if(!alive())return;
        pair.querySelectorAll(".pv-zones,.pv-zone-label,.pv-zone-sizes").forEach(e=>e.remove());
        pair.hidden=false;
        extra.querySelector("p")!.textContent=t("settings.multizone.note",{rate:pct(selectedRate)});
        await renderExperimental(pair,result,alive);
        adjust();
      });
    };
    watch(()=>drawChart(chart,data,rate));
    select();
    return ()=>observer?.disconnect();
  }
  start.onclick=()=>void run(async()=>{
    if(!analysis || reverse!==!!swap?.checked || ranked.length!==analysis.usable) {
      reverse=!!swap?.checked;
      ranked=[];rank=0;result=null;pinned=undefined;
      excluded.clear();
      rejected.clear();
      if(resume && resume.swap===reverse){
        analysis=resume;
        rate=resume.selection.percent;
        for(const i of resume.selection.exclude)excluded.add(i);
        local=resume.local;
        weighted=resume.weighted;
      }else {
        original.hidden=true;
        live=liveSort(parent,info,recover,reverse,corrections(),alive);
        await live.inspect();
        analysis=await task<Analysis>({operation:"analyze",swap:reverse,recover,live:true},t("ui.planetary.sort"));
      }
      resume=undefined;
      for(let offset=0;offset<Math.max(analysis.usable,analysis.rejected);offset+=256) {
        const page=await invoke<{ranked:Measurement[];rejected:[number,Rejection][]}>("planetary_ranking",{sessionId,analysisId:analysis.analysisId,offset});
        if(!alive())return;
        if(offset<analysis.usable && !page.ranked.length)throw Error("ranking");
        for(const [index,cause] of page.rejected){
          if(!rejected.has(cause))rejected.set(cause,[]);
          rejected.get(cause)!.push(index);
        }
        ranked.push(...page.ranked);
      }
    }
    sort();
  });
  start.click();
  return ()=>{disposed=true;live?.dispose();clear()};
}
