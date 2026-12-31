import { display, displayPercent, escapeHtml, t } from "../../i18n/session.ts";
import { rates } from "./balance.ts";
import { applyProfile, neutral, preset } from "./finish-model.ts";
import { offsetTicks } from "./model.ts";

export function nameOf(path:string){return path.split(/[\\/]/).pop()!}

function metadata(local:boolean) {
  const hint=local?'placeholder="'+t("ui.series.default")+'"':"required";
  return `<div class="ps-fields">
    <label>${t("ui.series.object")}<input name="object" maxlength="160" ${hint}></label>
    <label>${t("ui.series.setup")}<input name="setup" maxlength="160" ${hint}></label>
    <label>${t("ui.planetary.filter")}<input name="filter" maxlength="160" ${hint}></label>
  </div>`;
}

function rate(local:boolean) {
  return `<label>${t("ui.planetary.portion")}<select name="percent">
    ${local?`<option value="">${t("ui.series.default")}</option>`:""}
    ${rates.map(n=>`<option value="${n}" ${!local&&n===25?"selected":""}>${displayPercent(n)}</option>`).join("")}
  </select></label>`;
}

export function batchForm(parent:HTMLElement,paths:string[],submit:(action:object)=>void) {
  const hasVideo=paths.some(p=>/\.ser$/i.test(p));
  const profiles=new Map<string,unknown>();
  try {
    for(const [name,value] of JSON.parse(localStorage.getItem("hp.planetary.sharpness.v1")??"[]")){
      if(typeof name==="string")profiles.set(name,value);
    }
  } catch { /* Les préréglages restent disponibles. */ }
  parent.innerHTML=`<form class="ps-batch">
    <h3>${t("ui.series.batch")}</h3>
    <p>${t("ui.series.shared")}</p>
    <section data-common>
      ${metadata(false)}
      <div class="ps-fields">
        <label>${t("ui.series.strength")}<select name="profile">
          <option value="">${t("ui.series.preserve")}</option>
          <option value="1">${t("ui.pfinish.gentle")}</option>
          <option value="2">${t("ui.pfinish.medium")}</option>
          <option value="3">${t("ui.pfinish.strong")}</option>
        </select></label>
        <label><input name="rgb" type="checkbox" checked> ${t("ui.series.rgb")}</label>
      </div>
      ${hasVideo?`<h3>${t("ui.series.video")}</h3>
        <div class="ps-fields">${rate(false)}
          <label><input name="local" type="checkbox"> ${t("ui.planetary.local")}</label>
          <label><input name="weighted" type="checkbox"> ${t("ui.planetary.weighted")}</label>
        </div>`:""}
    </section>
    <h3>${t("ui.series.files",{n:display.number(paths.length)})}</h3>
    ${paths.map((path,i)=>`<details data-input>
      <summary>${i+1} · ${escapeHtml(nameOf(path))}</summary>
      <p>${escapeHtml(path)}</p>${metadata(true)}
      ${/\.ser$/i.test(path)?`<div class="ps-fields">${rate(true)}
        <label>${t("ui.planetary.offset")}<input name="offset" value="0" maxlength="24"></label>
        <label>${t("ui.planetary.reason")}<input name="reason" maxlength="500"></label>
      </div>`:`<p>${t("ui.series.existing")}</p>`}
      <p role="alert"></p></details>`).join("")}
    <footer><p>${t("ui.series.batchHelp")}</p><button class="btn reco" data-build>${t("ui.series.build")}</button></footer>
  </form>`;
  const form=parent.querySelector("form")!;
  const common=form.querySelector("[data-common]")!;
  const value=(el:Element,key:string)=>el.querySelector<HTMLInputElement>(`[name="${key}"]`)?.value.trim()??"";
  const checked=(key:string)=>!!common.querySelector<HTMLInputElement>(`[name="${key}"]`)?.checked;
  const list=form.querySelector<HTMLSelectElement>("[name=profile]")!;
  for(const name of profiles.keys())list.add(new Option(name,"@"+name));
  const entries=[...form.querySelectorAll<HTMLDetailsElement>("[data-input]")];
  form.onsubmit=e=>{
    e.preventDefault();
    for(const key of ["object","setup","filter"]){
      if(!value(common,key)){common.querySelector<HTMLInputElement>(`[name="${key}"]`)!.focus();return}
    }
    const options=(percent:number)=>({selection:{percent},local:checked("local"),weighted:checked("weighted")});
    const inputs=[];
    for(const [i,el] of entries.entries()){
      const error=el.querySelector<HTMLElement>("[role=alert]")!;
      error.textContent="";
      const field=(k:string)=>value(el,k)||value(common,k);
      const corrections=[];
      try{
        const offset=offsetTicks(value(el,"offset")||"0");
        const reason=value(el,"reason");
        if(offset&&!reason)throw Error("missingReason");
        if(offset)corrections.push({field:"utcOffsetTicks",value:String(offset),reason,original:"0"});
      }catch(err){
        el.open=true;
        const reason=err instanceof Error && err.message==="missingReason";
        error.textContent=t(reason?"ui.planetary.missingReason":"ui.planetary.invalidOffset");
        el.querySelector<HTMLInputElement>(reason?"[name=reason]":"[name=offset]")!.focus();return;
      }
      const percent=value(el,"percent");
      inputs.push({path:paths[i],object:field("object"),filter:field("filter"),setup:field("setup"),
        options:percent?options(+percent):null,corrections,suggestRgb:checked("rgb")});
    }
    let profile=null;
    if(list.value){
      const {details,denoise,contrast}=list.value.startsWith("@")
        ?applyProfile(neutral(),profiles.get(list.value.slice(1))):preset(neutral(),+list.value);
      profile={details,denoise,contrast};
    }
    submit({kind:"batch",inputs,options:options(+(value(common,"percent")||25)),profile});
  };
  common.querySelector("input")!.focus();
}
