import { join,dirname } from "@tauri-apps/api/path";
import { t } from "../../i18n/session.ts";
import type { Planetary } from "./controller.ts";

/** Exerce les commandes et contrôles de la fenêtre sur le corpus P0, sans sélecteur de fichiers. */
export async function checkFinish(inspector:Planetary,path:string,folder:string,openProject:(path:string)=>Promise<void>){
  const node=<T extends HTMLElement=HTMLElement>(s:string)=>document.querySelector<T>(s)!;
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>node<T>(".pf-dialog[open] "+s);
  const click=(s:string)=>get(s).click();
  async function until(label:string,ready:()=>boolean){
    const start=performance.now();
    while(!ready()){
      const status=get("[role=status]")?.textContent || node(".pv-work")?.previousElementSibling?.querySelector("span")?.textContent;
      if(performance.now()-start>120000)throw Error(label+" timeout "+status);
      await new Promise(resolve=>setTimeout(resolve,35));
    }
  }
  const main=()=>node<HTMLDialogElement>(".pv-dialog:not(.pf-dialog)[open]");
  const pv=(s:string)=>main().querySelector<HTMLElement>(s)!;
  const ready=()=>node(".pf-dialog[open]")?.dataset.ready==="true";
  const canvas=()=>get<HTMLCanvasElement>("canvas");
  const original=()=>get<HTMLCanvasElement>(".pf-layer canvas");
  const finish=()=>node<HTMLDialogElement>(".pf-dialog[open]");
  async function summary(){
    click("[data-summary]");
    await until("summary",()=>ready()&&!get("[data-summary-panel]").hidden);
    if(!get(".pf-cut").hidden || !get("[data-editor]").hidden)throw Error("summary view");
  }
  function write(kind:string){
    if(kind!=="save"){
      if(get("[data-formats-panel]").hidden)click("[data-formats]");
      if(kind!=="raw")click(`input[value="${kind}"]`);
    }
    const button=get(`[data-write="${kind}"]`);
    if(!button.getClientRects().length)throw Error("hidden "+kind);
    button.click();
    return button;
  }
  if(/\.fits?$/i.test(path)){
    const psf=await join(await dirname(folder),"psf-test.fits");
    const files={psf,destination:(kind:string)=>join(folder,kind+(kind==="save"?".hellophotons":kind==="tiff"?".tif":".fits"))};
    async function imported(file:string,stage:string) {
      await inspector.show(file,undefined,undefined,files);
      node<HTMLInputElement>(".pf-source [name=provenance]").value="P3 · test";
      node<HTMLSelectElement>(".pf-source [name=stage]").value=stage;
      node<HTMLFormElement>(".pf-source").requestSubmit();
      await until("import",()=>ready()||!!get("[role=status]")?.textContent?.includes("incompatible"));
      if(!ready()||!get("[data-check]").hidden||!get("[data-provenance]").textContent?.includes("P3 · test"))throw Error("import metadata");
    }
    await imported(path,"raw");
    const raw=canvas().toDataURL(), fullWidth=canvas().width, fullHeight=canvas().height;
    if(raw!==original().toDataURL())throw Error("unexpected initial processing");
    click(".pf-psf summary");
    const field=(name:string)=>get<HTMLInputElement>(`[data-psf] [name="${name}"]`);
    field("setup").value="Test PSF synthétique";
    field("imageScale").value="0.14";
    field("psfScale").value="0.21";
    field("compatible").checked=true;
    const form=get<HTMLFormElement>("[data-psf]");
    form.requestSubmit();
    await until("bad sampling",()=>!get(".pf-main").inert);
    if(!get("[role=status]").textContent || !get("[data-measured]").hidden)throw Error("incompatible sampling accepted");
    field("psfScale").value="0.14";
    form.requestSubmit();
    await until("PSF",()=>!get(".pf-main").inert&&ready());
    if(get("[data-measured]").hidden || canvas().toDataURL()===raw)throw Error("no PSF effect "+get("[role=status]").textContent);
    const passes=get<HTMLInputElement>("[data-passes]");
    if(get("[data-right]").textContent!=="PSF ×2")throw Error("PSF label");
    const progress=get<HTMLProgressElement>("progress");
    const cancel=new MutationObserver(()=>{
      if(!progress.hidden && progress.value>0){cancel.disconnect();click("[data-stop]")}
    });
    cancel.observe(progress,{attributes:true,attributeFilter:["value"]});
    passes.value="8";passes.dispatchEvent(new Event("input"));
    await until("cancel PSF",ready);
    cancel.disconnect();
    if(passes.valueAsNumber!==0 || canvas().toDataURL()!==raw)throw Error("PSF cancellation");
    passes.value="3";passes.dispatchEvent(new Event("input"));
    await until("iterations",ready);
    const expected=canvas().toDataURL();
    await summary();
    const writes:Record<string,string>={};
    for(const kind of ["export","tiff","save"]){
      const button=write(kind);
      await until(kind,()=>!get(".pf-main").inert);
      if(!button.dataset.path)throw Error("write "+kind+" "+get("[role=status]").textContent);
      writes[kind]=button.dataset.path;
    }
    click("[data-close]");await until("close",()=>!finish());
    await imported(writes.tiff,"processed");
    if(!get("[data-psf]").hidden||canvas().width!==fullWidth||canvas().height!==fullHeight||canvas().toDataURL()===raw)throw Error("TIFF import");
    const width=canvas().width,height=canvas().height;
    click("[data-close]");await until("close TIFF",()=>!finish());main().close();
    await openProject(writes.save);
    if(!ready() || get<HTMLInputElement>("[data-passes]").value!=="3" || canvas().toDataURL()!==expected)throw Error("PSF project");
    click("[data-close]");await until("end",()=>!finish());
    return {passed:true,width,height,writes,psf:true};
  }
  const files={destination:(kind:string)=>join(folder,kind+(kind==="save"?".hellophotons":kind==="png"?".png":kind==="tiff"?".tif":".fits"))};
  await inspector.show(path,undefined,async()=>folder,files);
  await until("ranking",()=>!!pv(".pv-work canvas")?.dataset.image);
  pv("[data-compare]").click();
  await until("balance",()=>!!pv(".pv-chart")&&!!pv(".pv-work canvas")?.dataset.image);
  pv("[data-rate='25']").click();
  pv("[data-stack]").click();
  await until("stack",()=>!!pv("[data-finish]"));
  await until("pair",()=>!!pv(".pf-layer canvas")?.dataset.image && !!pv(".pv-work canvas")?.dataset.image);
  if(pv("[data-stack]") || pv(".pv-chart") || !pv(".pf-cut").hidden)throw Error("stack still active");
  pv("[data-mode=split]").click();
  if(pv(".pf-cut").hidden)throw Error("raw comparison");
  const stackId=pv(".pv-work canvas").dataset.image;
  pv("[data-review]").click();
  pv("[data-rate='50']").click();
  pv("[data-cancel-trial]").click();
  await until("pinned",()=>pv(".pv-work canvas")?.dataset.image===stackId);
  pv("[data-save]").click();
  await until("session",()=>!!pv("[data-saved]")?.dataset.manifest);
  const session=pv("[data-saved]").dataset.manifest!;
  pv("[data-finish]").click();
  await until("finish",ready);
  const view=canvas().getBoundingClientRect();
  if(view.width<210||view.height<175||finish().scrollWidth>finish().clientWidth+2)throw Error("layout "+JSON.stringify(view));
  if(canvas().toDataURL()===original().toDataURL())throw Error("unchanged");
  const baseline=original().toDataURL();
  const alignment=get<HTMLInputElement>("[data-channel=red][data-axis=dx]");
  const before=alignment.value;
  alignment.value="1.25";alignment.dispatchEvent(new Event("change"));
  await until("manual alignment",ready);
  if(original().toDataURL()===baseline)throw Error("red alignment");
  click("[data-reset]");
  await until("neutral",ready);
  if(original().toDataURL()!==canvas().toDataURL())throw Error("reset");
  click("[data-level='2']");click("[data-align]");click("[data-tint]");
  await until("restore",ready);
  if(original().toDataURL()!==baseline || alignment.value!==before)throw Error("restore suggestions");
  click("[data-zoom]");
  get(".pf-cut").dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowLeft"}));
  if(get(".pf-cut").getAttribute("aria-valuenow")!=="48")throw Error("slider");
  click("[data-raw]");
  await until("raw",ready);
  if(original().toDataURL()===baseline)throw Error("same colour");
  click("[data-level='1']");
  await until("soft",ready);
  const soft=canvas().toDataURL();
  click("[data-layers] summary");
  const inputs=[...finish().querySelectorAll<HTMLInputElement>("[data-layers] input[type=range]")];
  const custom=[1.98,2.49,5.51,0.53,0.33,0.57];
  for(let i=0;i<custom.length;i++){
    inputs[i].value=String(custom[i]);
    inputs[i].dispatchEvent(new Event("input"));
  }
  await until("custom",ready);
  const expected=canvas().toDataURL();
  if(expected===soft||get("[data-level][aria-pressed=true]"))throw Error("layers");
  const values=inputs.map(i=>i.value);
  await summary();
  if(canvas().toDataURL()!==expected || get("[data-project-path]").textContent)throw Error("custom summary");
  click("[data-trials]");
  click("[data-rate='50']");
  click("[data-cancel-trial]");
  if(canvas().toDataURL()!==expected || get("[data-summary-panel]").hidden)throw Error("lost summary");
  click("[data-edit]");
  await until("edit",()=>ready()&&!get("[data-editor]").hidden);
  if(inputs.some((v,i)=>v.value!==values[i]) || canvas().toDataURL()!==expected ||
     get(".pf-cut").getAttribute("aria-valuenow")!=="48")throw Error("lost settings");
  const position=inputs[0].getBoundingClientRect();
  if(!position.width || position.left<0 || position.right>finish().getBoundingClientRect().right+1)throw Error("layers layout");
  click("[data-profiles] summary");
  const name="HP test "+crypto.randomUUID().slice(0,8);
  get<HTMLInputElement>("[data-name]").value=name;
  click("[data-store]");
  if(get<HTMLSelectElement>("[data-list]").value!==name)throw Error("store profile");
  try {
    click("[data-level='3']");
    await until("strong",ready);
    if(inputs[1].valueAsNumber!==25 || inputs[2].valueAsNumber!==11 || canvas().toDataURL()===soft)
      throw Error("strong detail scales");
    click("[data-apply]");
    await until("profile",ready);
    if(canvas().toDataURL()!==expected)throw Error("profile mismatch");
  } finally {click("[data-delete]")}
  click("[data-profiles] summary");
  click("[data-layers] summary");
  // Sur une mire courte, les minuteries de WebKit peuvent manquer tout le calcul.
  const progress=get<HTMLProgressElement>("progress");
  const stop=get<HTMLButtonElement>("[data-stop]");
  let interrupted=false;
  const observer=new MutationObserver(()=>{
    if(!interrupted && !stop.hidden && progress.value>0){
      interrupted=true;
      stop.click();
    }
  });
  observer.observe(progress,{attributes:true,attributeFilter:["value"]});
  try{
    click("[data-check]");
    await until("cancel",()=>!get(".pf-main").inert);
    if(!interrupted)throw Error("no cancellable progress");
  }finally{observer.disconnect()}
  if(!get("[data-groups]").hidden||canvas().toDataURL()!==expected)throw Error("cancel changed preview");
  click("[data-check]");
  await until("halves",()=>!get("[data-groups]").hidden);
  if(canvas().toDataURL()===original().toDataURL())throw Error("identical halves");
  const halves=[get("[data-left]").textContent,get("[data-right]").textContent];
  click("[data-back]");
  await until("return",()=>ready() && get("[data-groups]").hidden);
  if(canvas().toDataURL()!==expected||get(".pf-cut").getAttribute("aria-valuenow")!=="48")throw Error("lost edit");
  await summary();
  const writes:Record<string,string>={};
  for(const kind of ["raw","tiff","export","save","png"]){
    const button=write(kind);
    await until(kind,()=>!get(".pf-main").inert);
    if(!button.dataset.path)throw Error(kind+" "+get("[role=status]").textContent);
    writes[kind]=button.dataset.path!;
    if(kind==="export" && (get("[data-project-path]").textContent || !finish().hasAttribute("data-dirty")))throw Error("export marked saved");
  }
  if(get("[data-project-path]").textContent!==writes.save || get("[data-export-path]").textContent!==writes.png)
    throw Error("missing destinations");
  const duplicate=write("export");
  await until("duplicate",()=>!get(".pf-main").inert);
  if(duplicate.dataset.path || get("[role=status]").textContent!==t("ui.pfinish.exists"))throw Error("overwritten");
  click("[data-return]");
  if(get("[data-export-path]").textContent!==writes.png || canvas().toDataURL()!==expected)throw Error("lost after refusal");
  click("[data-close]");
  await until("close",()=>!finish());
  await inspector.show(session);
  pv("[data-finish]").click();
  await until("offline",ready);
  if(original().toDataURL()!==baseline)throw Error("session mismatch");
  click("[data-close]");
  await until("close offline",()=>!finish());
  main().close();
  await openProject(writes.save);
  if(!ready()||canvas().toDataURL()!==expected)throw Error("project mismatch");
  const reopened=[...finish().querySelectorAll<HTMLInputElement>("[data-layers] input[type=range]")];
  if(reopened.some((v,i)=>v.value!==values[i]))throw Error("parameters");
  await summary();
  if(get("[data-project-path]").textContent!==writes.save || get("[data-export-path]").textContent)throw Error("project state");
  click("[data-close]");
  await until("done",()=>!finish());
  return {passed:true,view:view.toJSON(),session,halves,values,writes};
}
