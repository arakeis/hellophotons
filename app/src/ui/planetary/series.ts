import { closeButton } from "./dialog.ts";
import { Channel } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { invoke } from "../../i18n/ipc.ts";
import { display, t } from "../../i18n/session.ts";
import { batchForm, nameOf } from "./series-batch.ts";
import type { SeriesReport } from "./series-model.ts";
import { player } from "./series-player.ts";
import "./series.css";

export interface SeriesFiles { directory?:string; destination?:string; fits?:string }
export interface Controls {
  run(label:string,work:()=>Promise<void>,onSuccess?:HTMLElement):Promise<void>;
  request<T>(action:object,step?:number,total?:number):Promise<T>;
  notify(message:string):void;
  fits():Promise<string|null>;
  destination():Promise<string|null>;
}

export function seriesError(code:unknown) {
  switch(code){
    case "cancelled":return "";
    case "duplicateCapture":case "overlappingCaptures":case "invalidSeriesGeometry":
    case "filterConflict":case "missingCapture":case "partialFrames":return t(`ui.series.${code}` as const);
    case "differentSeries":return t("ui.rotation.different");
    case "sizeOverflow":return t("ui.rotation.memory");
    case "movingFeatures":return t("ui.rotation.stable");
    case "missingSeriesTime":return t("ui.series.noTime");
    case "sourceChanged":return t("ui.series.changed");
    case "invalidSeriesTime":return t("ui.series.invalidTime");
    case "storageFull": return t("ui.planetary.storageFull");
    case "finishWrite":return t("ui.pfinish.write");
    case "invalidHeader":case "noUsableFrames":case "unsupportedFormat":case "unreadableFrame":
      return t(`ui.planetary.${code}` as const);
    case "invalidSession":return t("ui.planetary.sessionError");
    case "invalidFinishProject":return t("ui.pfinish.bad");
    default:return t("ui.series.fail");
  }
}

export async function openSeries(paths?:string[],files:SeriesFiles={}) {
  if(document.querySelector(".ps-dialog[open]"))return;
  const inputs=paths??(await open({multiple:true,title:t("ui.series.choose"),
    filters:[{name:"SER / JSON / HelloPhotons",extensions:["ser","SER","json","hellophotons"]}]}))??[];
  if(!inputs?.length || document.querySelector(".ps-dialog[open]"))return;
  const dialog=document.createElement("dialog");
  dialog.className="external-dialog pv-dialog ps-dialog";
  dialog.setAttribute("aria-labelledby","ps-title");
  dialog.innerHTML=`<header><h2 id="ps-title">${t("ui.series.title")}</h2>
      <small data-date></small><select data-group hidden aria-label="${t("ui.series.group")}"></select>
      ${closeButton()}</header>
    <div class="pv-progress"><span id="ps-status" role="status"></span><progress aria-labelledby="ps-status" max="1" hidden></progress>
      <button class="tb" data-stop hidden>${t("ui.planetary.stop")}</button></div>
    <div class="ps-main"></div>`;
  const body=dialog.querySelector<HTMLElement>(".ps-main")!;
  const status=dialog.querySelector<HTMLElement>("[role=status]")!;
  const group=dialog.querySelector<HTMLSelectElement>("[data-group]")!;
  const stop=dialog.querySelector<HTMLButtonElement>("[data-stop]")!;
  const progress=dialog.querySelector("progress")!;
  const close=dialog.querySelector<HTMLButtonElement>("[data-close]")!;
  document.body.append(dialog);dialog.showModal();
  let active="",locked=false,cancelled=false,dispose=()=>{};
  const notify=(message:string)=>{status.textContent=message};
  stop.onclick=()=>{
    cancelled=stop.disabled=true;
    if(active)void invoke("planetary_finish_cancel",{requestId:active});
  };
  close.onclick=()=>{
    if(locked)return;
    dispose();dialog.close();dialog.remove();
  };
  dialog.oncancel=e=>{e.preventDefault();if(!stop.hidden)stop.click();else close.click()};
  async function run(label:string,work:()=>Promise<void>,onSuccess?:HTMLElement){
    if(locked||!dialog.open)return;
    const focus=document.activeElement;
    let destination:HTMLElement|undefined;
    cancelled=false;
    close.disabled=group.disabled=body.inert=locked=true;
    notify(label);
    try {await work();destination=onSuccess;if(status.textContent===label)notify("")}
    catch(error){notify(seriesError(error))}
    finally {
      progress.hidden=stop.hidden=true;
      close.disabled=body.inert=locked=false;
      group.disabled=group.options.length<2;
      // WebKit renvoie le focus au document quand le panneau devient inerte.
      if(destination)destination.focus();
      else if(document.activeElement===document.body || document.activeElement===dialog || document.activeElement===stop){
        const target=focus instanceof HTMLElement && dialog.contains(focus) ? focus : close;
        target.focus({preventScroll:true});
      }
    }
  }
  async function request<T>(action:object,step=0,total=1):Promise<T>{
    if(cancelled)throw "cancelled";
    const requestId=crypto.randomUUID(),channel=new Channel<number>();
    active=requestId;
    progress.hidden=stop.hidden=stop.disabled=false;
    progress.value=step/total;
    channel.onmessage=value=>{if(active===requestId)progress.value=(step+value)/total};
    try{return await invoke<T>("planetary_series",{action,requestId,progress:channel})}
    finally{active=""}
  }
  const controls:Controls={run,request,notify,fits:async()=>files.fits??await save({
    title:t("ui.rotation.save"),defaultPath:"HelloPhotons.fits",filters:[{name:"FITS",extensions:["fits"]}]
  }),destination:async()=>files.destination??await save({
    title:t("ui.series.exportTitle"),defaultPath:"HelloPhotons.png",filters:[{name:"APNG",extensions:["png","apng"]}]
  })};
  async function show(report:SeriesReport){
    dialog.dataset.path=report.path;
    body.replaceChildren();
    const {series}=report;
    if(series.cancelled || !series.rows.length){
      const alert=document.createElement("p");alert.className="ps-alert";
      alert.textContent=t(series.cancelled?"ui.series.stopped":"ui.series.empty");
      body.append(alert);
    }
    if(series.errors.length){
      const errors=document.createElement("details");
      errors.className="ps-errors";
      errors.open=true;
      const title=document.createElement("summary");
      title.textContent=t("ui.series.errors",{n:display.number(series.errors.length)});
      errors.append(title);
      for(const [id,code] of series.errors){
        const line=document.createElement("p");
        line.textContent=[id+1,inputs[id]&&nameOf(inputs[id])!=="series.json"?nameOf(inputs[id]):"",seriesError(code)].filter(Boolean).join(" · ");
        errors.append(line);
      }
      body.append(errors);
    }
    if(series.rows.length){
      const view=player(dialog,body,report,controls);
      dispose=view.dispose;
      dialog.scrollTop=0;
      await view.init();
    }
  }
  if(inputs.length===1 && nameOf(inputs[0])==="series.json"){
    await run(t("ui.planetary.loading"),async()=>show(await request({kind:"open",path:inputs[0]})));
  }else if(inputs.length>128)notify(t("ui.series.limit"));
  else if(inputs.some(p=>!(/\.(ser|hellophotons)$/i.test(p)||nameOf(p)==="session.json")))notify(t("ui.series.badInput"));
  else batchForm(body,inputs,action=>void run(t("ui.series.processing"),async()=>{
    const directory=files.directory??await open({directory:true,multiple:false,title:t("ui.series.target")});
    if(!directory)return;
    const report=await request<SeriesReport>({...action,directory});
    cancelled=false;
    await show(report);
  }));
}
