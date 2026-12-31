import { t, escapeHtml } from "../../i18n/session.ts";
import type { openFinish,FinishFiles } from "./finish.ts";

export type Stage = "raw"|"processed"|"unknown";
export const stageName=(s:Stage)=>s==="raw"?t("ui.pfinish.rawInput"):s==="processed"?t("ui.pfinish.processed"):t("ui.pfinish.unknown");

export function importedStack(parent:HTMLElement,path:string,start:typeof openFinish,files?:FinishFiles) {
  parent.innerHTML=`<form class="pf-source"><h3>${t("ui.pfinish.external")} · ${escapeHtml(path.split(/[\\/]/).pop()!)}</h3>
    <p>${t("ui.pfinish.externalHint")}</p>
    <label>${t("ui.pfinish.source")}<input name="provenance" maxlength="240" required></label>
    <label>${t("ui.pfinish.stage")}<select name="stage">
      ${(["unknown","raw","processed"] as const).map(s=>`<option value="${s}">${stageName(s)}</option>`).join("")}
    </select></label>
    <button class="btn reco" data-finish>${t("ui.pfinish.start")}</button></form>`;
  const form=parent.querySelector("form")!;
  form.onsubmit=e=>{
    e.preventDefault();
    const data=new FormData(form);
    const provenance=String(data.get("provenance")).trim();
    if(provenance)void start({kind:"external",path,provenance,stage:data.get("stage") as Stage},files);
    else form.querySelector("input")!.focus();
  };
  form.querySelector("input")!.focus();
}
