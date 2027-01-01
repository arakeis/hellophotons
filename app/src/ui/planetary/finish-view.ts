import { display, t } from "../../i18n/session.ts";
import { zoomView } from "./curves.ts";
import { detailMax, type Recipe } from "./finish-model.ts";

export interface Disk { x:number; y:number; previewHalf:number }
export interface Frame { preview:string; disk?:Disk }
export interface Half extends Frame { count:number }
export const number=(n:number)=>display.number(n,{maximumFractionDigits:2});

export const tick='<svg aria-hidden="true" width="18" height="18"><use href="#i-ok"/></svg>';

export function photoPair(caption:string) {
  return `<figure>
    <div class="pv-view">
      <canvas role="img"></canvas><div class="pf-layer"><canvas role="img"></canvas></div>
      <span data-left></span><span data-right></span>
      <div class="pf-cut" role="slider" aria-label="${t("ui.pfinish.cut")}" aria-valuemin="0" aria-valuemax="100" tabindex="0"><b>↔</b></div>
    </div>
    <figcaption>
      <strong data-label>${caption}</strong>
      <span class="pf-working">${t("ui.pfinish.processing")}</span>
      <button class="tb" data-mode="before" hidden>A</button>
      <button class="tb" data-mode="split" title="${t("ui.pfinish.slide")}">${t("ui.pfinish.split")}</button>
      <button class="tb" data-mode="after" hidden>B</button>
      <button class="tb" data-zoom aria-pressed="false">${t("ui.planetary.zoom")}</button>
    </figcaption>
  </figure>`;
}

export function markup(rgb:boolean) {
  const scale=(name:string,label:string,max:number,min=0)=>`<label class="pf-scale">${label}
    <input type="range" min="${min}" max="${max}" step="0.01" data-scale="${name}"><output></output></label>`;
  const gain=(name:string,label:string)=>`<label>${label}<input type="number" step="0.01" min="0.25" max="3" data-gain="${name}"></label>`;
  const offset=(name:string,label:string)=>`<div>${["dx","dy"].map(axis=>`<label>${label} ${axis==="dx"?"X":"Y"}
    <input type="number" min="-8" max="8" step="0.01" data-channel="${name}" data-axis="${axis}"></label>`).join("")}</div>`;
  return `<div class="pv-grid pf-grid">
    ${photoPair(t("ui.pfinish.finished"))}
    <aside data-editor><div class="pf-content">
      <p data-provenance hidden></p>
      <h3 tabindex="-1">${t("ui.pfinish.details")}</h3>
      <div class="pf-tools">${[t("ui.pfinish.none"),t("ui.pfinish.gentle"),t("ui.pfinish.medium"),t("ui.pfinish.strong")].map((s,i)=>`<button class="tb" data-level="${i}">${s}</button>`).join("")}</div>
      <p data-tip></p>
      <details data-layers><summary>${t("ui.pfinish.layers")}</summary><p>${t("ui.pfinish.help")}</p>
      ${[t("ui.pfinish.fine"),t("ui.pfinish.small"),t("ui.pfinish.mid"),t("ui.pfinish.large")].map((name,i)=>scale(String(i),name,detailMax[i])).join("")}
      ${scale("denoise",t("ui.pfinish.noise"),1)}${scale("contrast",t("ui.pfinish.contrast"),1,-0.5)}
      <details data-profiles><summary>${t("ui.pfinish.profile")}</summary><p>${t("ui.pfinish.profileHint")}</p>
        <div class="pf-tools"><input maxlength="50" data-name aria-label="${t("ui.pfinish.profile")}"><button class="tb" data-store>${t("ui.pfinish.store")}</button></div>
        <div class="pf-tools"><select data-list aria-label="${t("ui.pfinish.profile")}"></select><button class="tb" data-apply>${t("ui.pfinish.load")}</button>
        <button class="tb" data-delete>${t("ui.pfinish.remove")}</button></div>
      </details></details>
      <details class="pf-psf">
        <summary>${t("ui.pfinish.psf")} <span data-active></span></summary>
        <p data-psf-off hidden>${t("ui.pfinish.psfOff")}</p>
        <div data-measured hidden>
          <p data-measurement></p>
          <label class="pf-scale">${t("ui.pfinish.passes")}<input type="range" min="0" max="8" step="1" data-passes><output></output></label>
          <p>${t("ui.pfinish.passesHelp")}</p>
        </div>
        <form data-psf>
          <p>${t("ui.pfinish.psfHint")}</p>
          <label>${t("ui.pfinish.conditions")}<input name="setup" required maxlength="240"></label>
          <div class="pf-rgb">
            <label>${t("ui.pfinish.imageScale")}<input type="number" step="any" min="0.0001" max="100" name="imageScale" required></label>
            <label>${t("ui.pfinish.psfScale")}<input type="number" step="any" min="0.0001" max="100" name="psfScale" required></label>
          </div>
          <label><input type="checkbox" name="compatible" required>${t("ui.pfinish.compatible")}</label>
          <button class="tb" data-import-psf>${t("ui.pfinish.usePsf")}</button>
        </form>
      </details>
      <section ${rgb?"":"hidden"}>
        <strong>${t("ui.pfinish.color")}</strong>
        <label><input type="checkbox" data-align> ${t("ui.pfinish.align")}</label><p data-offset></p>
        <label><input type="checkbox" data-tint> ${t("ui.pfinish.tint")}</label><p data-color></p>
        <details><summary>${t("ui.pfinish.rgb")}</summary><p>${t("ui.pfinish.axis")}</p>
          <div class="pf-rgb">${offset("red",t("ui.pfinish.red"))}${offset("blue",t("ui.pfinish.blue"))}</div>
          <p>${t("ui.pfinish.gains")}</p>
          <div class="pf-rgb">${gain("0",t("ui.pfinish.red"))}${gain("1",t("ui.pfinish.green"))}${gain("2",t("ui.pfinish.blue"))}</div>
          ${scale("saturation",t("ui.pfinish.saturation"),2)}
        </details>
      </section>
      <section ${rgb?"":"hidden"}><label><input type="checkbox" data-raw> <span data-compare-label>${t("ui.pfinish.compareRaw")}</span></label><p data-baseline></p></section>
      <div class="pf-tools">
        <button class="tb" data-check>${t("ui.pfinish.check")}</button>
        <button class="tb" data-reset>${t("ui.pfinish.reset")}</button>
      </div>
    </div>
    <div class="pf-actions">
      <p data-edits></p>
      <button class="btn reco" data-summary>${t("ui.pfinish.showSummary")}</button>
      <p>${t("ui.pfinish.editable")}</p>
    </div>
    </aside>
    <aside data-summary-panel hidden>
      <div class="pf-content">
        <strong class="pf-ok">${tick} ${t("ui.pfinish.done")}</strong>
        <h3 tabindex="-1" data-origin></h3>
        <section>
          <strong class="pf-line">${tick} <span data-treatment></span></strong>
          <p data-colours></p>
          <button class="pf-link" data-edit>${t("ui.pfinish.edit")}</button>
        </section>
        <section aria-live="polite">
          <strong data-project></strong><p data-project-hint></p><p data-project-path></p>
          <strong class="pf-ok" data-exported></strong><p data-export-path></p>
        </section>
      </div>
      <div class="pf-actions">
        <button class="btn reco" data-write="save">${t("ui.pfinish.save")}</button>
        <button class="tb" data-formats>${t("ui.pfinish.export")}</button>
        <button class="pf-link" data-trials hidden>${t("ui.pfinish.trials")}</button>
      </div>
    </aside>
    <aside data-formats-panel hidden>
      <div class="pf-content">
        <h3 tabindex="-1">${t("ui.pfinish.format")}</h3>
        <p data-file-hint></p>
        <label><input type="radio" name="format" value="export" checked>${t("ui.pfinish.fitsChoice")}</label>
        <label><input type="radio" name="format" value="tiff">${t("ui.pfinish.tiffChoice")}</label>
        <label><input type="radio" name="format" value="png">${t("ui.pfinish.social")}</label>
        <p data-format-hint></p>
        <section aria-live="polite"><strong data-filename></strong><p data-size></p></section>
        <button class="pf-link" data-write="raw">${t("ui.pfinish.exportRaw")}</button>
      </div>
      <div class="pf-actions">
        <button class="btn reco" data-output data-write="export">${t("ui.pfinish.export")}</button>
        <button class="tb" data-return>${t("ui.pfinish.backSummary")}</button>
      </div>
    </aside>
    <aside data-groups hidden><h3 tabindex="-1">${t("ui.pfinish.checkTitle")}</h3>
      <p>${t("ui.pfinish.checkHint")}</p><p>${t("ui.pfinish.checkLook")}</p><p>${t("ui.pfinish.checkLimit")}</p>
      <button class="btn reco" data-back>${t("ui.pfinish.return")}</button>
    </aside>
  </div>`;
}

export function viewer(parent:HTMLElement,radius?:number) {
  const figure=parent.querySelector("figure")!;
  const get=(s:string)=>figure.querySelector<HTMLElement>(s)!;
  const [right,left]=figure.querySelectorAll("canvas");
  const stage=get(".pv-view"), cut=get(".pf-cut");
  const resize=new ResizeObserver(zoomView(figure));
  resize.observe(stage);
  let mode="split", split=50, previous={mode,split}, context:"edit"|"groups"|"summary"="edit";
  const toggle=get("[data-mode=split]");
  function show(next=mode,value=split) {
    mode=next;
    split=Math.min(100,Math.max(0,value));
    stage.style.setProperty("--cut",(mode==="split"?split:mode==="before"?100:0)+"%");
    cut.setAttribute("aria-valuenow",String(Math.round(split)));
    cut.hidden=mode!=="split";
    get("[data-left]").hidden=mode==="after";
    get("[data-right]").hidden=mode==="before" || (mode==="after" && context!=="groups");
    for(const b of figure.querySelectorAll<HTMLElement>("[data-mode]")){
      b.setAttribute("aria-pressed",String(mode===b.dataset.mode));
      if(b!==toggle)b.hidden=context!=="groups";
    }
  }
  for(const b of figure.querySelectorAll<HTMLElement>("[data-mode]"))b.onclick=()=>show(b===toggle && mode==="split" && context!=="groups"?"after":b.dataset.mode);
  figure.onkeydown=e=>{
    if(e.key.toLowerCase()==="c" && !e.metaKey && !e.ctrlKey && !e.altKey)toggle.click();
  };
  function drag(e:PointerEvent) {
    const rect=stage.getBoundingClientRect();
    show("split",100*(e.clientX-rect.left)/rect.width);
  }
  cut.onpointerdown=e=>{if(e.isPrimary && !e.button){cut.setPointerCapture(e.pointerId);drag(e)}};
  cut.onpointermove=e=>{if(cut.hasPointerCapture(e.pointerId))drag(e)};
  cut.onkeydown=e=>{
    const value:Record<string,number>={ArrowLeft:split-2,ArrowRight:split+2,Home:0,End:100};
    if(e.key in value){e.preventDefault();show("split",value[e.key])}
  };
  show();
  async function decode(frame:Frame) {
    const image=new Image();
    image.src="data:image/png;base64,"+frame.preview;
    await image.decode();
    return (canvas:HTMLCanvasElement,label:string)=>{
      const disk=frame.disk;
      canvas.width=radius?2*radius:image.naturalWidth;
      canvas.height=radius?2*radius:image.naturalHeight;
      canvas.getContext("2d")!.drawImage(image,disk && radius?radius-Math.round(disk.x):0,disk && radius?radius-Math.round(disk.y):0);
      canvas.setAttribute("aria-label",label);
    };
  }
  return {
    close:()=>resize.disconnect(),
    compare:()=>show("split"),
    show,
    async pair(a:Frame,b:Frame,labels:[string,string],next:typeof context) {
      const [first,second]=await Promise.all([decode(a),decode(b)]);
      if(next!==context){
        if(context==="edit")previous={mode,split};
        context=next;
        if(next==="edit")show(previous.mode,previous.split);
        else show(next==="groups"?"split":"after",50);
      }
      first(left,labels[0]);second(right,labels[1]);
      get("[data-left]").textContent=labels[0];get("[data-right]").textContent=labels[1];
    }
  };
}

export function controls(editor:HTMLElement,recipe:Recipe,level:number) {
  for(const button of editor.querySelectorAll<HTMLElement>("[data-level]"))
    button.setAttribute("aria-pressed",String(Number(button.dataset.level)===level));
  for(const input of editor.querySelectorAll<HTMLInputElement>("[data-scale]")){
    const key=input.dataset.scale!;
    const value=key==="contrast"||key==="denoise"||key==="saturation"?recipe[key]:recipe.details[Number(key)];
    input.value=String(value);
    input.nextElementSibling!.textContent=number(value);
  }
  for(const input of editor.querySelectorAll<HTMLInputElement>("[data-channel],[data-gain]")){
    const {gain,channel,axis}=input.dataset;
    const value=gain!==undefined?recipe.gains[+gain]:recipe.alignment[channel as "red"|"blue"][axis as "dx"|"dy"];
    input.value=value.toFixed(2);
  }
}
