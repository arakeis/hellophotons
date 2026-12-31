import { sessionLanguage, t } from "../../i18n/session.ts";
import { invoke } from "../../i18n/ipc.ts";
import { dirname, join } from "@tauri-apps/api/path";
import { openSeries } from "./series.ts";
import type { Planetary } from "./controller.ts";

/** Exerce le lecteur sur les six projets du contrôle P4. Les seuls chemins
 * d'écriture fournis au lieu du sélecteur sont sous le dossier du contrat. */
export async function checkSeries(inspector:Planetary,path:string,folder:string){
  const dialog=()=>document.querySelector<HTMLDialogElement>(".ps-dialog[open]");
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>dialog()!.querySelector<T>(s)!;
  const click=(s:string)=>get(s).click();
  const ready=()=>!!dialog()&&!get(".ps-main").inert;
  async function until(label:string,fn:()=>boolean){
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>60000)throw Error(label+" "+dialog()?.innerText.slice(0,320));
      await new Promise(resolve=>setTimeout(resolve,35));
    }
  }
  const check=(v:unknown,label:string)=>{if(!v)throw Error(label+" "+dialog()?.innerText.slice(0,320))};
  const frame=()=>get<HTMLCanvasElement>("canvas").toDataURL();
  const size=()=>get("canvas").getBoundingClientRect();
  const count=()=>dialog()!.querySelectorAll(".ps-track button").length;
  const field=(n:string)=>get<HTMLInputElement>(`[name="${n}"]`);
  const sample=path.endsWith(".ser");
  if(sample){
    // Les six extraits de Jupiter arrivent dans l'ordre inverse de leurs heures.
    const root=await dirname(path);
    const captures=await Promise.all([6,5,4,3,2,1].map(i=>join(root,`part-${i}.ser`)));
    await openSeries(captures,{directory:folder});
    field("object").value="Jupiter";field("filter").value="R";field("setup").value="MONO-01";
    click("[data-build]");
    await until("captures",ready);
    check(count()===6 && !get(".ps-errors") && !!dialog()?.dataset.path,"six captures");
    path=dialog()!.dataset.path!;
    click("[data-close]");await until("close batch",()=>!dialog());
  }
  await inspector.show(path);
  check(ready()&&count()===6&&dialog()?.dataset.ready==="true","reopen");
  const baseline=frame(),view=size().toJSON();
  const object=get<HTMLSelectElement>("[data-group]").selectedOptions[0].text;
  check(size().height>175&&dialog()!.scrollWidth<=dialog()!.clientWidth+2,"layout");
  click("[data-zoom]");
  check(get("[data-zoom]").getAttribute("aria-pressed")==="true","zoom");
  const pan=()=>get("figure").style.getPropertyValue("--pv-transform");
  const center=pan();
  for(const key of ["ArrowUp","ArrowLeft"]){
    get("[data-zoom]").dispatchEvent(new KeyboardEvent("keydown",{key}));
  }
  check(pan()!==center,"keyboard pan");
  click("[data-zoom]");
  click("[data-zoom]");
  check(pan()===center,"recenter");
  check(get("canvas").getAttribute("aria-label")?.includes(object),"image name");
  click(".ps-track button:nth-child(3)");
  await until("pick",ready);
  check(frame()!==baseline && dialog()?.dataset.current==="3","timestamp");
  get(".ps-track button:nth-child(3)").focus();
  get(".ps-track button:nth-child(3)").dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowRight"}));
  await until("arrow",ready);
  check(dialog()?.dataset.current==="2","keyboard");
  check(document.activeElement===get(".ps-track button:nth-child(4)"),"keyboard focus "+document.activeElement?.tagName);
  for(const [key,n] of [["End",6],["Home",1],["ArrowLeft",6],["ArrowLeft",5],["ArrowLeft",4]] as const){
    document.activeElement!.dispatchEvent(new KeyboardEvent("keydown",{key}));
    await until(key,ready);
    const bar=get(".ps-track button:nth-child("+n+")");
    check(document.activeElement===bar&&bar.getAttribute("aria-current")==="true",key+" focus");
    check(bar.tabIndex===0 && dialog()!.querySelectorAll('.ps-track [tabindex="0"]').length===1,"timeline tab");
  }
  click("[data-keep]");await until("exclude",ready);
  check(!!get(".ps-track .ps-skip"),"exclusion");
  check(get(".ps-skip").getAttribute("aria-label")?.includes(t("ui.planetary.excluded")),"exclusion label");
  const speed=get<HTMLSelectElement>("[data-speed]");
  speed.value="6";speed.dispatchEvent(new Event("change"));
  await invoke("autotest_trace",{message:JSON.stringify({visibility:document.visibilityState,playDisabled:get<HTMLButtonElement>("[data-play]").disabled,view})});
  // Mesurer le dessin dans la vue Web, même si le compositeur suspend le rafraîchissement.
  const samples:{id:string;time:number}[]=[];
  const observer=new MutationObserver(()=>{
    samples.push({id:dialog()!.dataset.current!,time:performance.now()});
  });
  observer.observe(dialog()!,{attributes:true,attributeFilter:["data-current"]});
  get("[data-play]").focus();
  click("[data-play]");
  await until("play",ready);
  check(dialog()?.dataset.playing==="true","start");
  check(document.activeElement===get("[data-play]")&&get("[data-which]").getAttribute("aria-live")==="off","quiet playback");
  const started=performance.now();
  while(samples.length<11 && performance.now()-started<12000){
    await new Promise(resolve=>setTimeout(resolve,30));
  }
  click("[data-play]");
  observer.disconnect();
  const seen=new Set(samples.map(s=>s.id));
  check(seen.size===5&&!seen.has("2")&&dialog()?.dataset.playing==="false","playback");
  check(samples.length>=6&&samples.every((s,i)=>s.id===["1","0","5","4","3"][i%5]),"playback order");
  check(get("[data-which]").getAttribute("aria-live")==="polite","manual updates");
  const playback={visibility:document.visibilityState,fps:Number(speed.value),
    intervalsMs:samples.slice(1).map((s,i)=>s.time-samples[i].time)};
  click("[data-close]");await until("close",()=>!dialog());
  const parent=await dirname(path),dest=await join(folder,"movie.png");
  const fits=await join(folder,"field.fits"),rgb=await join(folder,"rgb.fits");
  const projects=await Promise.all([0,1,2,3,4,5].map(i=>join(parent,"capture-00"+i+".hellophotons")));
  await openSeries([...projects,await join(folder,"missing.ser")],{directory:folder,destination:dest,fits});
  field("object").value=object;field("filter").value=sample?"R":"RGB";field("setup").value=sample?"MONO-01":"P0";
  click("[data-build]");
  await until("batch",ready);
  check(count()===6 && !!get(".ps-errors") && frame()===baseline,"preserve");
  const index=dialog()!.dataset.path;
  click(".ps-track button:nth-child(2)");await until("inspect",ready);
  click("[data-keep]");await until("skip",ready);
  click("[data-notes]");
  field("author").value="HelloPhotons P4";
  field("author").dispatchEvent(new Event("input"));
  check(get("figcaption").textContent?.includes("HelloPhotons P4"),"caption");
  click("[data-export]");check(ready()&&!get("[data-export]").dataset.path,"confirmation");
  click("[name=times]");click("[name=geometry]");
  click("[data-export]");await until("export",ready);
  check(get("[data-export]").dataset.path===dest,"movie");
  async function compare(mode:string,n:number,output?:string){
    get("[data-compare]").focus();
    click("[data-compare]");await until("measure",ready);
    check(document.activeElement===get("[data-back]"),"comparison focus");
    const tab='[data-mode="'+mode+'"]';
    if(get(tab).getAttribute("aria-pressed")!=="true"){
      click(tab);await until("mode",ready);
    }
    check(get(tab).getAttribute("aria-pressed")==="true","mode");
    if(mode==="rgb")click("[name=align]");
    const panels=dialog()!.querySelectorAll("fieldset");
    check(panels.length===n,"selected stacks");
    panels.forEach((el,i)=>{
      const set=(name:string,value:number)=>{el.querySelector<HTMLInputElement>("[name="+name+"]")!.value=String(value)};
      set("north",i);set("west",20+i);set("latitude",3);
    });
    field("source").value="Test P4 · angles synthétiques";
    click("[data-calculate]");
    check(ready()&&get("[data-result]").hidden,"confirmation");
    click("[name=checked]");
    if(mode!=="field")click("[name=stable]");
    click("[data-calculate]");await until("comparison",ready);
    check(document.activeElement===get("[data-view=whole]"),"result focus");
    const images=dialog()!.querySelectorAll<HTMLImageElement>(".pc-pair img");
    check(!get("[data-result]").hidden&&images[0].naturalWidth>0&&images[0].src!==images[1].src,"project");
    check(dialog()!.scrollWidth<=dialog()!.clientWidth+2,"pair width");
    for(const z of ["centre","edge","whole"]){
      click("[data-view="+z+"]");check(get("[data-result]").dataset.zoom===z,"zoom "+z);
    }
    if(output){
      click("[data-fits]");await until("fits",ready);
      check(get("[data-fits]").dataset.path===output,"fits path");
    }
    click(".ps-compare summary");
    field("north").value="12";field("north").dispatchEvent(new Event("input",{bubbles:true}));
    check(get("[data-result]").hidden&&!field("checked").checked,"invalidate");
    click("[data-back]");
    check(document.activeElement===get("[data-compare]"),"return focus");
  }
  if(object.toLowerCase()==="jupiter")await compare("globe",5);
  await compare("field",5,fits);
  check(count()===6&&!get<HTMLInputElement>("[data-keep]").checked,"return selection");
  click(".ps-review summary");
  click("[data-finish]");
  await until("finish",()=>!!document.querySelector('.pf-dialog[open][data-ready="true"]'));
  document.querySelector<HTMLElement>(".pf-dialog [data-close]")!.click();
  await until("return",()=>!document.querySelector(".pf-dialog[open]"));
  click("[data-close]");await until("end",()=>!dialog());
  const base=sample?await dirname(folder):await dirname(parent);
  const bands=["R","G","B"];
  const paths=await Promise.all(bands.map(b=>join(base,"synthetic-"+b+".ser")));
  await openSeries(paths,{directory:folder,fits:rgb});
  field("object").value="Jupiter";field("filter").value="R";field("setup").value="Test";
  dialog()!.querySelectorAll<HTMLInputElement>("[data-input] [name=filter]").forEach((el,i)=>el.value=bands[i]);
  click("[data-build]");await until("mono",ready);
  check(count()===1,"mono input");
  await compare("rgb",3,rgb);
  click("[data-close]");await until("end rgb",()=>!dialog());
  return {passed:true,language:sessionLanguage,width:innerWidth,height:innerHeight,index,dest,view,seen:[...seen],playback,fits,rgb,object};
}
