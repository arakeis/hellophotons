import type { Planetary } from "./controller.ts";
import { sessionLanguage, t } from "../../i18n/session.ts";
import { utc } from "./model.ts";

async function until(ready: () => boolean) {
  const started = performance.now();
  while (!ready()) {
    if (performance.now() - started > 8000) throw new Error("SER timeout");
    await new Promise(resolve => setTimeout(resolve, 10));
  }
}

/** HP_UI_CONTRACT=planetary · lecture réelle dans la fenêtre Tauri. */
export async function inspectCapture(inspector: Planetary, file: string) {
  const started = performance.now();
  await inspector.show(file);
  const dialog = document.querySelector<HTMLDialogElement>(".pv-dialog[open]")!;
  const recover = dialog.querySelector<HTMLButtonElement>("[data-recover]");
  if (recover) {
    if (dialog.querySelector("[data-photo][src]")) throw new Error("premature preview");
    recover.click();
  }
  const manual = dialog.querySelector<HTMLButtonElement>("[data-inspect]");
  if (!manual) throw Error("automatic inspection");
  manual.click();
  await until(() => !dialog.querySelector(".pv-live"));
  const slider = dialog.querySelector<HTMLInputElement>("input[type=range]");
  if (!slider) throw new Error(dialog.textContent ?? "SER");
  const rows = [...dialog.querySelectorAll("dl > div")].map(row => row.getBoundingClientRect());
  if (rows.length !== 3 || rows.some((row, i) => i > 0 && row.top < rows[i-1].bottom)) {
    throw new Error("metadata layout");
  }
  const img = dialog.querySelector<HTMLImageElement>("[data-photo]")!;
  const seek = (i: number) => {
    slider.value = String(i);
    slider.dispatchEvent(new Event("input"));
  };
  const last = Number(slider.max);
  const read = async (index: number) => {
    await until(() => img.dataset.frame === String(index));
    await img.decode();
    if (!img.naturalWidth || !img.naturalHeight || dialog.scrollWidth > dialog.clientWidth + 1) throw new Error("preview");
  };
  const frames = [];
  for (const index of [0, Math.ceil(last / 2), last, 0]) {
    const start = performance.now();
    if (index === last) {
      // Plusieurs requêtes rapprochées ne doivent jamais faire réapparaître une position obsolète.
      for (let i = 1; i < Math.min(20, last); i++) seek(i);
    }
    if (frames.length) seek(index);
    await read(index);
    frames.push({index, width: img.naturalWidth, height: img.naturalHeight, ticks: img.dataset.ticks,
      utc: dialog.querySelector("[data-utc]")!.textContent, ms: Math.round(performance.now() - (frames.length ? start : started))});
  }
  if (img.dataset.frame !== "0") throw new Error("late response");

  const times = [];
  if (last >= 1199) {
    for (let n = 1; n <= 40; n++) {
      const index = (n * 337) % (last + 1);
      const start = performance.now();
      seek(index);
      await read(index);
      times.push(Math.round(performance.now() - start));
    }
  }
  const details = dialog.querySelector("details")!;
  details.open = true;
  const form = details.querySelector<HTMLFormElement>("[data-metadata]")!;
  const field = (name: string) => form.elements.namedItem(name) as HTMLInputElement;
  const text = (key: string) => dialog.querySelector(`[data-${key}]`)!.textContent;
  const camera = text("camera");
  const filter = text("filter");
  const timed = img.dataset.ticks !== "0";
  if (field("offset").disabled === timed || dialog.scrollWidth > dialog.clientWidth + 1 ||
      [...form.querySelectorAll("input,button")].some(el => !el.getClientRects().length)) {
    throw new Error("metadata controls");
  }
  field("camera").value = "Cam <1>";
  field("filter").value = "R";
  if (timed) field("offset").value = "-1,125";
  form.requestSubmit();
  if (text("metadata-error") !== t("ui.planetary.missingReason") || text("camera") !== camera) {
    throw new Error("missing reason");
  }
  field("reason").value = "P1";
  form.requestSubmit();
  if (text("metadata-error") || text("camera") !== "Cam <1>" || text("filter") !== "R" ||
      !text("provenance")?.includes("P1")) throw new Error("capture corrections");
  for (const index of [last, 0]) {
    if (Number(img.dataset.frame) !== index) { seek(index); await read(index); }
    const raw = frames.find(f => f.index === index)!.ticks!;
    if (img.dataset.ticks !== raw || text("utc") !== (timed ? utc(BigInt(raw) - 11250000n) : t("ui.planetary.noTime")) ||
        (timed && !text("raw-time")?.includes(raw))) throw new Error("corrected time");
  }
  form.reset();
  if (text("camera") !== camera || text("filter") !== filter || text("provenance") ||
      text("utc") !== frames[0].utc || field("offset").value !== "0") throw new Error("metadata reset");
  dialog.close();
  return {passed: true, language: sessionLanguage, recovery: !!recover, frames,
    metadata: {timed, reset: true}, times};
}

/** Contrôle du parcours automatique complet dans une vraie fenêtre Tauri. */
export async function checkLive(inspector: Planetary, file: string) {
  await inspector.show(file);
  const dialog=document.querySelector<HTMLDialogElement>(".pv-dialog[open]")!;
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>dialog.querySelector<T>(s)!;
  const live=get(".pv-live");
  if(!live)throw Error("inspection");
  const samples=new Set<string>(), images=new Set<string>();
  const pause=get<HTMLButtonElement>("[data-pause]");
  let paused=false,updates=0;
  // WebKit espace les minuteries d'une fenêtre masquée. Relever chaque aperçu
  // décodé au moment où son numéro est associé aux pixels dans le DOM.
  const photo=get<HTMLImageElement>(".pv-live img");
  const observer=new MutationObserver(records=>{
    for(const record of records){
      if(record.target===live)updates=Number(live.dataset.measured);
      if(record.target===photo && photo.dataset.image)
        (updates ? images : samples).add(photo.dataset.image);
    }
  });
  observer.observe(photo,{attributeFilter:["data-image"]});
  observer.observe(live,{attributeFilter:["data-measured"]});
  const start=performance.now();
  while(live.isConnected){
    if(performance.now()-start>120000)throw Error("scan timeout");
    if(!paused && !pause.hidden && Number(live.dataset.measured)>0) {
      pause.click();
      await until(()=>!pause.disabled || !live.isConnected);
      if(live.isConnected && pause.textContent===t("ui.planetary.continueScan")){
        await new Promise(resolve=>setTimeout(resolve,120));
        const count=live.dataset.measured;
        await new Promise(resolve=>setTimeout(resolve,220));
        if(live.dataset.measured!==count)throw Error("pause");
        paused=true;
        pause.click();
        await until(()=>!pause.disabled || !live.isConnected);
      }
    }
    await new Promise(resolve=>setTimeout(resolve,16));
  }
  observer.disconnect();
  if(!get("[data-rank]"))throw Error(get("#pv-status").textContent??"ranking");
  const canvas=get<HTMLCanvasElement>(".pv-sorted canvas");
  await until(()=>!!canvas.dataset.image);
  const title=get(".pv-sorted aside h3");
  if(document.activeElement!==title || getComputedStyle(title).outlineStyle!=="none")
    throw Error("ranking title focus: "+document.activeElement?.tagName+" / "+getComputedStyle(title).outlineStyle);
  const first=Number(canvas.dataset.image)+1;
  const label=get(".pv-tag").textContent;
  if(!get(".pv-winner") || !get(".pv-peak").textContent || dialog.scrollWidth>dialog.clientWidth+1)throw Error("winner");
  get("[data-peer]").click();
  await until(()=>Number(canvas.dataset.image)+1!==first);
  const second=Number(canvas.dataset.image)+1;
  get("[data-score]").click();
  const range=get<HTMLInputElement>("[data-rank]");
  range.focus();
  if(document.activeElement!==range || getComputedStyle(get(".pv-quality")).outlineStyle==="none")
    throw Error("missing keyboard focus on quality curve");
  if(range.valueAsNumber!==2)throw Error("rank");
  range.value="1";range.dispatchEvent(new Event("input"));
  await until(()=>Number(canvas.dataset.image)+1===first);
  get("[data-time]").click();
  if(get(".pv-tag").textContent!==label)throw Error("label");
  dialog.close();
  return {passed:true,visibility:document.visibilityState,samples:[...samples],images:images.size,updates,paused,first,second,label};
}
