import { invoke } from "../../i18n/ipc.ts";
import { display, displayPercent, t, escapeHtml } from "../../i18n/session.ts";
import { correctedTicks, sampleIndices, utc, type CaptureCorrection, type Inspection } from "./model.ts";
import { Sharpness } from "./trace.ts";
import "./live.css";

export interface Scan {
  from:number;
  scores:(number|null)[];
  frame?:{index:number; ticks:string|null; png:string}|null;
}
export const frameId=(index:number)=>t("ui.planetary.frameId",{index:display.number(index+1)});
export const traceMarkup=`<svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
  <rect fill="#20486c" height="100" width="0"/><path fill="none" stroke="#90caff" stroke-width="1.7" stroke-linecap="round" vector-effect="non-scaling-stroke"/>
  </svg><span class="pv-peak" hidden></span>`;

export function drawTrace(plot:HTMLElement,line:Sharpness,best:number,frame:number) {
  plot.querySelector("path")!.setAttribute("d",line.path());
  const marker=plot.querySelector<HTMLElement>(".pv-peak")!;
  marker.hidden=best<0;
  if(best<0)return;
  marker.textContent=frameId(frame);
  marker.style.left=line.x(best)+"%";
  marker.style.top=line.y(line.scores[best]!)+"%";
  marker.classList.toggle("pv-at-end",line.x(best)>60);
}

export function timeLabel(raw:string|null,corrections:CaptureCorrection[]) {
  try {
    const ticks=correctedTicks(raw?BigInt(raw)||null:null,corrections);
    return ticks===null?t("ui.planetary.noTime"):utc(ticks);
  } catch {return t("ui.planetary.invalidOffset")}
}

export function liveSort(parent:HTMLElement, info:Inspection, recover:boolean, swap:boolean,
    corrections:CaptureCorrection[], alive:()=>boolean) {
  const {description:d,sessionId}=info;
  const samples=sampleIndices(d.readable);
  const el=document.createElement("section");
  el.className="pv-grid pv-live";
  el.innerHTML=`<figure><div class="pv-view"><img hidden alt=""><span class="pv-tag" hidden></span><time></time></div></figure>
  <aside><div class="pv-source">${escapeHtml(info.name)} · ${d.width} × ${d.height}</div>
    <div data-phase>${t("ui.planetary.inspection")}</div>
    <h3 aria-live="polite" aria-atomic="true">${t("ui.planetary.locating")}</h3>
    <p data-explain>${t("ui.planetary.trackHelp")}</p>
    <div class="pv-read"><span>${t("ui.planetary.readCount")}</span><b>0 / ${samples.length}</b></div>
    <progress max="1" value="0" aria-label="${t("ui.planetary.inspection")}"></progress>
    <button class="tb" data-skip>${t("ui.planetary.skip")}</button>
    <button class="tb" data-pause hidden>${t("ui.planetary.pause")}</button>
    <button class="tb" data-inspect>${t("ui.planetary.inspect")}</button>
  </aside>
  <section class="pv-trace">
    <div class="pv-read"><strong>${t("ui.planetary.drift")}</strong><span data-best></span></div>
    <div class="pv-quality">${traceMarkup}</div>
    <div class="pv-scale"><span>${frameId(0)}</span><span>${frameId(d.readable-1)}</span></div>
    <p data-key>${t("ui.planetary.distance")} ${t("ui.planetary.auto")}</p>
  </section>`;
  parent.append(el);
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>el.querySelector<T>(s)!;
  const img=get<HTMLImageElement>("img"),tag=get(".pv-tag"),heading=get("h3");
  const bar=get<HTMLProgressElement>("progress"),chart=get(".pv-quality");
  const skip=get<HTMLButtonElement>("[data-skip]"),stop=get<HTMLButtonElement>("[data-inspect]");
  const pause=get<HTMLButtonElement>("[data-pause]");
  const motion=matchMedia("(prefers-reduced-motion: reduce)");
  const trace=new Sharpness(d.readable);
  let stopped=false, skipped=false, paused=false, scanning=false;
  let cancel:(()=>void)|undefined;
  let heartbeat=0, generation=0, queueTimer=0;
  const active=()=>alive() && !stopped && el.isConnected;
  const queue:{index:number;bytes:ArrayBuffer}[]=[];
  const dots:{index:number;distance:number}[]=[];
  let origin:{x:number;y:number}|undefined;
  const urlPool=new Set<string>();
  function announce(message:string){
    if(heading.textContent!==message)heading.textContent=message;
  }
  function beat(){
    clearTimeout(heartbeat);
    if(!paused)heartbeat=window.setTimeout(()=>{if(active())heading.textContent=t("ui.planetary.waiting")},5000);
  }
  function show(index:number,raw:string|null,src:string) {
    if(motion.matches && !img.hidden)return;
    const version=++generation;
    const check=new Image();
    check.src=src;
    void check.decode().then(()=>{
      if(!active() || generation!==version)return;
      img.src=src;img.hidden=false;
      tag.hidden=false;
      const best=index===trace.best;
      tag.textContent=frameId(index)+(best?" · "+t("ui.planetary.best"):"");
      tag.classList.toggle("pv-winner",best);
      img.alt=tag.textContent;
      get("time").textContent=timeLabel(raw,corrections);
      img.dataset.image=String(index);
    }).catch(()=>{}); // Le calcul continue si WebKit ne décode pas un aperçu.
  }
  function nextPreview() {
    const sample=queue.shift();
    queueTimer=0;
    if(!sample || !active() || scanning)return;
    const src=URL.createObjectURL(new Blob([new Uint8Array(sample.bytes,16)],{type:"image/png"}));
    urlPool.add(src);
    show(sample.index,new DataView(sample.bytes).getBigUint64(0,true).toString(),src);
    queueTimer=window.setTimeout(nextPreview,190);
  }
  function drift(index:number,x:number,y:number) {
    if(!Number.isFinite(x)||!Number.isFinite(y)) {
      get("[data-key]").textContent=t("ui.planetary.notLocated");
      return;
    }
    origin??={x,y};
    dots.push({index,distance:Math.hypot(x-origin.x,y-origin.y)});
    const max=Math.max(1,...dots.map(p=>p.distance));
    chart.querySelector("path")!.setAttribute("d",dots.map((p,i)=>{
      const x=trace.x(p.index),y=88-59*p.distance/max;
      let dot=chart.querySelector<HTMLElement>('[data-dot="'+i+'"]');
      if(!dot){dot=document.createElement("span");dot.dataset.dot=String(i);chart.append(dot)}
      dot.style.left=x+"%";dot.style.top=y+"%";
      dot.textContent=display.number(Math.round(p.distance))+" px";
      return (i?"L":"M")+x+" "+y;
    }).join(""));
  }
  skip.onclick=()=>{skipped=true;skip.disabled=true;stop.focus({preventScroll:true})};
  stop.onclick=()=>{stopped=true;stop.disabled=true;cancel?.()};
  parent.closest("dialog")!.scrollTop=0;
  stop.focus({preventScroll:true});
  beat();
  return {
    async inspect() {
      for(const [i,index] of samples.entries()) {
        if(skipped || !active())break;
        try {
          const bytes=await invoke<ArrayBuffer>("planetary_frame",{sessionId,index,side:640,swap,recover,track:true});
          if(!active())break;
          const header=new DataView(bytes);
          drift(index,header.getFloat32(8,true),header.getFloat32(12,true));
          queue.push({index,bytes});
          if(!queueTimer)nextPreview();
          get(".pv-read b").textContent=(i+1)+" / "+samples.length;
          bar.value=(i+1)/samples.length;
          beat();
        } catch(error) {
          if(error==="sourceChanged")throw error;
          get("[data-key]").textContent=t("ui.planetary.notLocated");
        }
      }
      if(!active())throw "cancelled";
      skip.hidden=true;
      stop.textContent=t("ui.planetary.stop");
      announce(t("ui.planetary.checking"));
      get("[data-explain]").textContent=t("ui.planetary.checkHelp");
      get(".pv-read span").textContent=t("ui.planetary.checking");
      bar.setAttribute("aria-label",t("ui.planetary.checking"));
      bar.value=0;get(".pv-read b").textContent=displayPercent(0);
    },
    connect(requestId:string,onCancel:()=>void) {
      cancel=onCancel;
      pause.onclick=async()=>{
        pause.disabled=true;
        const accepted=await invoke<boolean>("planetary_pause",{sessionId,requestId,paused:!paused}).catch(()=>false);
        if(!active())return;
        if(accepted){
          paused=!paused;
          heading.textContent=paused?t("ui.planetary.paused"):t("ui.planetary.measure");
          pause.textContent=paused?t("ui.planetary.continueScan"):t("ui.planetary.pause");
          beat();
        }
        pause.disabled=false;
      };
    },
    update(fraction:number,scan?:Scan) {
      if(!active())return;
      beat();
      if(!scan){
        if(!scanning){
          bar.value=Math.min(1,fraction/.15);
          get(".pv-read b").textContent=displayPercent(100*bar.value);
          announce(t("ui.planetary.checking"));
        }
        return;
      }
      if(!trace.append(scan.from,scan.scores))return;
      if(!scanning){
        scanning=true;
        clearTimeout(queueTimer);
        chart.querySelectorAll("[data-dot]").forEach(e=>e.remove());
        get("[data-phase]").textContent=t("ui.planetary.scan");
        get("[data-explain]").textContent=t("ui.planetary.measureHelp");
        get(".pv-trace strong").textContent=t("ui.planetary.estimate");
        get("[data-key]").textContent=t("ui.planetary.higher");
        get(".pv-read span").textContent=t("ui.planetary.measured");
        bar.setAttribute("aria-label",t("ui.planetary.measure"));
        pause.hidden=false;
      }
      if(!paused)announce(t("ui.planetary.measure"));
      const count=trace.scores.length;
      el.dataset.measured=String(count);
      bar.value=count/d.readable;
      get(".pv-read b").textContent=display.number(count)+" / "+display.number(d.readable);
      get("[data-best]").textContent=trace.best<0?t("ui.planetary.noMeasure"):t("ui.planetary.best")+" · "+frameId(trace.best);
      drawTrace(chart,trace,trace.best,trace.best);
      if(scan.frame)show(scan.frame.index,scan.frame.ticks,"data:image/png;base64,"+scan.frame.png);
    },
    dispose(){
      stopped=true;
      clearTimeout(queueTimer);clearTimeout(heartbeat);
      for(const url of urlPool)URL.revokeObjectURL(url);
      el.remove();
    }
  };
}
