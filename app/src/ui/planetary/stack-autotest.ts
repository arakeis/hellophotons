import { Channel } from "@tauri-apps/api/core";
import { invoke } from "../../i18n/ipc.ts";
import type { Inspection } from "./model.ts";

interface Progress { sessionId: string; requestId: string; fraction: number }
interface Analysis { analysisId: string; usable: number; rejected: number }
interface Result { stackId: string; frames: number; reference: number; partialPixels: number; fallbackNodes: number }

/** Contrat P2 sur les extraits P0 de 1 200 images, sans modifier le projet ouvert. */
export async function checkStack(path: string) {
  const { sessionId } = await invoke<Inspection>("planetary_inspect", { path });
  const task = async <T>(requestId: string, operation: object, cancel = false) => {
    const progress = new Channel<Progress>();
    let last = 0;
    let invalid = false;
    progress.onmessage = event => {
      if (event.sessionId !== sessionId || event.requestId !== requestId ||
          event.fraction <= last || event.fraction > 1) invalid = true;
      if (cancel && !last) void invoke("planetary_cancel", { sessionId, requestId });
      last = event.fraction;
    };
    const result = await invoke<T & Omit<Progress, "fraction">>("planetary_task", { sessionId, requestId, task: operation, progress });
    if (invalid || !last || result.requestId !== requestId || result.sessionId !== sessionId) throw Error("progress");
    return result;
  };
  const preview = async (stackId: string) => {
    const bytes = await invoke<ArrayBuffer>("planetary_stack_preview", { sessionId, stackId });
    const bitmap = await createImageBitmap(new Blob([bytes], {type: "image/png"}));
    if (!bitmap.width || !bitmap.height) throw Error("preview");
    bitmap.close();
    return new Uint8Array(bytes);
  };
  try {
    const analysis = await task<Analysis>("analysis", { operation: "analyze", swap: false, recover: false });
    const { analysisId, usable } = analysis;
    const ranked: {index: number; score: number}[] = [];
    for (let offset = 0; offset < usable; offset += 256) {
      const page = await invoke<{ranked: typeof ranked}>("planetary_ranking", {sessionId, analysisId, offset});
      ranked.push(...page.ranked);
    }
    if (!usable || ranked.length !== usable || new Set(ranked.map(m => m.index)).size !== usable ||
        ranked.some((m,i) => i && m.score > ranked[i-1].score)) throw Error("ranking");
    const request = (percent: number, local: boolean) => ({ operation: "stack", analysisId,
      options: {selection: {percent}, local, weighted: false} });
    const global = await task<Result>("global", request(10, false));
    const before = await preview(global.stackId);
    try {
      await task<Result>("stop", request(100, true), true);
      throw Error("cancel not received");
    } catch (e) { if (e !== "cancelled") throw e; }
    const local = await task<Result>("local", request(25, true));
    const after = await preview(global.stackId);
    await preview(local.stackId);
    if (global.frames !== Math.ceil(usable / 10) || local.frames !== Math.ceil(usable / 4) ||
        local.reference !== ranked[0].index || before.length !== after.length ||
        !before.every((v,i) => v === after[i])) throw Error("stack cache");
    return { passed: true, analysis, global, local, cancelled: true };
  } finally { await invoke("planetary_close", {sessionId}); }
}

/** HP_UI_CONTRACT=planetary-balance · parcours visible, avec les pixels de la vidéo. */
export async function checkBalance(inspector: import("./controller.ts").Planetary, path:string, folder:string) {
  await inspector.show(path,undefined,async()=>folder);
  const dialog=document.querySelector<HTMLDialogElement>(".pv-dialog[open]")!;
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>dialog.querySelector<T>(s)!;
  const click=(s:string)=>get(s).click();
  async function until(label:string, ready:()=>boolean) {
    const start=performance.now();
    while(!ready()) {
      const error=get(".pv-progress span")?.textContent;
      if(error && get(".pv-progress progress")?.hidden)throw Error(label+" "+error);
      if(performance.now()-start>120000)throw Error(label+" timeout");
      await new Promise(resolve=>setTimeout(resolve,30));
    }
  }
  const form=get<HTMLFormElement>("[data-metadata]");
  get<HTMLInputElement>("[name=filter]").value="R";
  get<HTMLInputElement>("[name=reason]").value="Test P2";
  form.requestSubmit();
  await until("ranking",()=>!!get(".pv-work canvas")?.dataset.image);
  const range=get<HTMLInputElement>("[data-rank]");
  click("[data-score]");
  const first=get(".pv-work canvas").dataset.image;
  const crop=get<HTMLCanvasElement>(".pv-work canvas").width;
  const manual=path.includes("jupiter");
  if(manual)click("[data-exclude]");
  const testRank=String(Math.min(301,Number(range.max)));
  range.value=testRank;
  range.dispatchEvent(new Event("input"));
  await until("rank301",()=>get(".pv-work canvas").dataset.image!==first && !!get(".pv-work canvas").dataset.image);
  click("[data-rate='50']");
  const direct=get<HTMLButtonElement>("[data-direct]");
  if(!direct.offsetWidth || direct.disabled || !direct.classList.contains("reco") ||
     get("[data-compare]").classList.contains("reco"))throw Error("direct stack action");
  const directLabel=direct.textContent;
  click("[data-direct]");
  await until("direct stack",()=>!!get("[data-result]") && !!get(".pv-work canvas").dataset.image);
  const directResult=get("[data-result] h3").textContent;
  click("[data-review]");
  await until("back to selection",()=>!!get("[data-rank]") && !!get(".pv-work canvas").dataset.image);
  if(get(".pv-rates [aria-pressed=true]").dataset.rate!=="50")throw Error("lost direct rate");
  click("[data-compare]");
  await until("compare",()=>!!get(".pv-chart") && !!get(".pv-work canvas").dataset.image);
  if(get(".pv-rates [aria-pressed=true]").dataset.rate!=="50")throw Error("changed rate during comparison");
  const chart=dialog.querySelector<SVGSVGElement>(".pv-chart")!;
  const box=chart.getBoundingClientRect();
  if(!box.width || box.height<90 || chart.querySelectorAll("polyline").length!==2 ||
     chart.querySelectorAll("circle").length!==6 || chart.querySelectorAll("g rect").length!==6 ||
     dialog.scrollWidth>dialog.clientWidth+1 || box.bottom>dialog.getBoundingClientRect().bottom+1)throw Error("chart layout "+JSON.stringify(box));
  const suggested=get("[data-suggest]").dataset.suggest;
  const canvas=get<HTMLCanvasElement>(".pv-work canvas");
  const samples=[];
  click(".pv-work > figure [data-zoom]");
  for(const [i,rate] of [5,10,25,50,75,100].entries()){
    const last=canvas.dataset.image;
    chart.dispatchEvent(new MouseEvent("click",{clientX:box.left+box.width*(i+.5)/6,bubbles:true}));
    await until("trial "+rate,()=>canvas.dataset.image!==last);
    if(canvas.style.visibility==="hidden" || canvas.width<16 ||
       get(".pv-rates [aria-pressed=true]").dataset.rate!==String(rate) ||
       get(".pv-work > figure [data-zoom]").getAttribute("aria-pressed")!=="true")throw Error("trial view");
    samples.push({rate,sharpness:get("[data-sharp]").textContent,reduction:get("[data-clean]").textContent});
  }
  click(".pv-work > figure [data-zoom]");
  if(canvas.width!==crop)throw Error("crop changed");
  if(!get("[data-suggest]").hidden)click("[data-suggest]");
  if(get(".pv-rates [aria-pressed=true]").dataset.rate!==suggested)throw Error("suggestion");
  await until("pick",()=>canvas.style.visibility!=="hidden");
  const trial=canvas.dataset.image;
  // Experimental opt-in is tested through the visible setting and real IPC.
  // The balance contract gets a fresh native WebKit profile (see lib.rs).
  const preference=document.querySelector<HTMLInputElement>("#planetary-multizone")!;
  if(preference.checked || get("[data-multizone]"))throw Error("multizone enabled by default");
  preference.checked=true;preference.dispatchEvent(new Event("change"));
  click("[data-sort]");click("[data-compare]");
  await until("experimental option",()=>!!get("[data-multizone]") && !get(".pv-work").inert);
  click(".pv-extra summary");click("[data-multizone]");
  await until("multizone pixels",()=>!!get(".pv-zones rect") && !get(".pv-work").inert);
  const zones=[...dialog.querySelectorAll<SVGRectElement>(".pv-zones rect")];
  const zone=zones[Math.floor(zones.length/2)];
  zone.dispatchEvent(new KeyboardEvent("keydown",{key:"Enter",bubbles:true}));
  if(zone.getAttribute("aria-pressed")!=="true" || zone!==get(".pv-zones").lastElementChild ||
    !get(".pv-zone-label").textContent || dialog.querySelectorAll(".pv-zones rect[aria-pressed=true]").length!==1)
    throw Error("multizone region selection");
  const right=get<HTMLCanvasElement>(".pv-pair figure:nth-child(2) canvas");
  if(right.width!==Number(get(".pv-zones").getAttribute("viewBox")!.split(" ")[2]))throw Error("multizone dimensions");
  const experimental={zones:zones.length,sizes:[...new Set(zones.map(z=>Number(z.getAttribute("width"))))],
    selected:zone.getAttribute("aria-label"),width:right.width};
  preference.checked=false;preference.dispatchEvent(new Event("change"));
  click("[data-sort]");click("[data-compare]");
  await until("global comparison",()=>!!get(".pv-chart") && !get(".pv-work").inert);
  if(get("[data-multizone]"))throw Error("multizone disabled setting ignored");
  if(path.includes("mars")){
    click("[data-align]");
    click("[data-priority]");
  }
  click("[data-stack]");
  await until("full field",()=>!!get("[data-result]") && !!get(".pv-work canvas").dataset.image);
  const stackId=get(".pv-work canvas").dataset.image;
  const full=get("[data-label]").textContent;
  click("[data-review]");
  if(path.includes("saturn")){
    click(".pv-extra summary");
    for(const action of ["[data-local]","[data-weight]"]) {
      const pair=[...dialog.querySelectorAll<HTMLCanvasElement>(".pv-pair canvas")];
      const previous=pair.map(c=>c.dataset.image);
      click(action);
      await until(action,()=>pair.every((c,i)=>c.dataset.image!==previous[i] && c.width===crop));
    }
    click(".pv-extra summary");
  }
  click("[data-stack]");
  await until("pinned",()=>get(".pv-work canvas")?.dataset.image===stackId);
  click("[data-save]");
  await until("save",()=>!!get("[data-saved]")?.dataset.manifest);
  const manifest=get("[data-saved]").dataset.manifest!;
  click("[data-review]");
  click("[data-sort]");
  if(get<HTMLInputElement>("[data-rank]").value!==testRank || get(".pv-rates [aria-pressed=true]").dataset.rate!==suggested)throw Error("lost selection");
  click("[data-compare]");
  await until("cached",()=>get(".pv-work canvas")?.dataset.image===trial);
  click("[data-sort]");
  click(".pv-work [data-back]");
  if(get(".pv-grid").hidden)throw Error("inspection");
  await inspector.show(manifest);
  const offline=get<HTMLImageElement>("[data-offline]");
  if(!offline)throw Error(get("[role=status]").textContent??"offline");
  await offline.decode();
  if(!offline.naturalWidth)throw Error("saved stack");
  await inspector.show(path,manifest);
  if(!get("[data-analyze]"))throw Error(get("[role=status]").textContent??"resume");
  await until("resume",()=>!!get(".pv-work canvas")?.dataset.image);
  if(get(".pv-rates [aria-pressed=true]").dataset.rate!==suggested || get("[data-filter]").textContent!=="R"
    || get("[data-reset-exclude]").hidden===manual)throw Error("reopened selection");
  dialog.close();
  return {passed:true,directLabel,directResult,manifest,crop,suggested,samples,full,experimental,chart:box.toJSON()};
}
