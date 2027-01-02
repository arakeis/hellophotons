import { comparison } from "./series-comparison.ts";
import { dirname, join } from "@tauri-apps/api/path";
import { display, displayPercent, sessionLanguage, t } from "../../i18n/session.ts";
import { decimalSeparator } from "../../i18n/format.ts";
import { zoomView } from "./curves.ts";
import { openFinish } from "./finish.ts";
import { conflict, groupRows, ticks, timeline, type SeriesReport, type SeriesRow } from "./series-model.ts";
import { seriesError, type Controls } from "./series.ts";

const num=(n:number)=>display.number(n);
const seconds=(n:number)=>display.number(n,{maximumFractionDigits:n<0.01?7:2})+" s";
const clock=(s:string)=>s.slice(11,23).replace(".",decimalSeparator(sessionLanguage));
const date=(s:string)=>new Date(s.slice(0,23)+"Z").toLocaleDateString(sessionLanguage,{timeZone:"UTC",dateStyle:"long"});

function markup(){
  return `<div class="pv-grid ps-grid">
    <figure>
      <div class="pv-view">
        <canvas role="img"></canvas><span data-stamp></span>
        <button class="tb" data-zoom aria-pressed="false">${t("ui.planetary.zoom")}</button>
      </div>
      <figcaption hidden></figcaption>
      <div class="ps-transport">
        <button class="tb" data-prev aria-label="${t("ui.series.prev")}">◀</button>
        <button class="btn reco" data-play></button>
        <button class="tb" data-next aria-label="${t("ui.series.next")}">▶</button>
        <label><span>${t("ui.series.speed")}</span>
          <select data-speed aria-label="${t("ui.series.speed")}">
            ${[1,2,3,6].map(n=>`<option value="${n}" ${n===3?"selected":""}>${t("ui.series.fps",{n:num(n)})}</option>`).join("")}
          </select>
        </label>
      </div>
      <div class="ps-axis">
        <div class="ps-scroll"><div class="ps-track" role="group" aria-label="${t("ui.series.track")}"></div></div>
        <div class="ps-line"><span data-first></span><span>UTC</span><span data-last></span></div>
      </div>
    </figure>
    <aside>
      <section><div class="ps-line"><h3 data-which aria-live="polite"></h3><span data-duration></span></div>
        <p data-origin></p>
        <label><input type="checkbox" data-keep> ${t("ui.series.include")}</label>
      </section>
      <section><h4>${t("ui.series.track")}</h4>
        <p>${t("ui.series.how")}</p><p data-length></p>
      </section>
      <section><h4 data-count></h4>
        <label><input type="checkbox" data-notes> ${t("ui.series.notes")}</label>
        <p data-pace></p>
      </section>
      <button type="button" class="tb" data-compare>${t("ui.rotation.open")}</button>
      <details><summary>${t("ui.series.rotate")}</summary><p>${t("ui.series.field")}</p><p>${t("ui.series.centered")}</p></details>
    </aside>
  </div>
  <details class="ps-review"><summary>${t("ui.series.review")}</summary><p data-description></p>
    <div data-list></div><p data-index></p>
  </details>
  <form class="ps-export">
    <label>${t("ui.series.author")}<input name="author" maxlength="160" required pattern=".*\\S.*"></label>
    <div><label><input name="times" type="checkbox" required> ${t("ui.series.times")}</label>
    <label><input name="geometry" type="checkbox" required> ${t("ui.series.geometry")}</label></div>
    <button class="btn reco" data-export>${t("ui.series.export")}</button>
    <p>${t("ui.series.exportHelp")}</p>
  </form>`;
}

export function player(dialog:HTMLDialogElement,parent:HTMLElement,report:SeriesReport,controls:Controls){
  const {path,series}=report;
  const {request,run,notify}=controls;
  parent.insertAdjacentHTML("beforeend",markup());
  const get=<T extends HTMLElement=HTMLElement>(s:string)=>dialog.querySelector<T>(s)!;
  const button=(s:string)=>get<HTMLButtonElement>(s);
  const canvas=get<HTMLCanvasElement>("canvas"),figure=get("figure");
  const group=get<HTMLSelectElement>("[data-group]"),speed=get<HTMLSelectElement>("[data-speed]");
  const play=button("[data-play]"),keep=get<HTMLInputElement>("[data-keep]"),notes=get<HTMLInputElement>("[data-notes]");
  const track=get(".ps-track"),list=get("[data-list]"),form=get<HTMLFormElement>(".ps-export");
  const author=get<HTMLInputElement>("[name=author]"),times=get<HTMLInputElement>("[name=times]"),geometry=get<HTMLInputElement>("[name=geometry]");
  const groups=groupRows(series.rows);
  const excluded=new Set(series.rows.filter(r=>!r.dates).map(r=>r.id));
  const parts=(r:SeriesRow)=>[r.group.object,r.group.filter,r.group.setup,r.group.camera,r.group.width+" × "+r.group.height].filter(Boolean).join(" · ");
  groups.forEach((g,i)=>group.add(new Option(groups.length===1?g[0].group.object:parts(g[0]),String(i))));
  group.hidden=false;
  group.disabled=groups.length===1;
  get("[data-index]").textContent=path;
  const resize=zoomView(figure);
  const observer=new ResizeObserver(resize);
  observer.observe(get(".pv-view"));
  let rows:SeriesRow[]=[],current=0,timer:number|undefined,playing=false,revision=0;
  let points:(HTMLButtonElement|null)[]=[];
  const selected=()=>rows.filter(r=>!excluded.has(r.id));
  const caption=get("figcaption");
  const which=get("[data-which]");
  const fps=()=>Number(speed.value);

  function movie(frames:SeriesRow[]){
    return {frames:frames.map(({id})=>({id,clockwiseDeg:null})),fps:fps(),author:author.value.trim(),
      annotated:notes.checked,timesVerified:times.checked,geometryVerified:geometry.checked};
  }

  function stop(){
    revision++;
    playing=false;
    window.clearTimeout(timer);
    play.textContent="▶ "+t("ui.series.play");
    play.setAttribute("aria-label",t("ui.series.play"));
    which.setAttribute("aria-live","polite");
    dialog.dataset.playing="false";
  }

  function updateCaption(){
    const row=rows[current];
    caption.hidden=!notes.checked;
    caption.textContent=[row.group.object,row.dates?.mean.replace("T"," ").replace("Z"," UTC"),
      row.group.filter,row.group.setup,row.group.camera,author.value.trim()].filter(Boolean).join(" · ");
  }

  function sync(){
    const row=rows[current],d=row.dates,chosen=selected(),why=conflict(chosen);
    dialog.dataset.current=String(row.id);
    get("[data-date]").textContent=d?date(d.mean)+" · UTC":t("ui.series.undated");
    get("[data-stamp]").textContent=d?clock(d.mean)+" UTC":t("ui.series.undated");
    which.textContent=t("ui.series.frame",{n:num(current+1),total:num(rows.length)});
    get("[data-duration]").textContent=d?seconds(Number(ticks(d.last)-ticks(d.first))/1e7):"";
    get("[data-origin]").textContent=row.name+" · "+t("ui.series.observed",{count:num(row.count),rate:displayPercent(row.percent)});
    keep.checked=!excluded.has(row.id);keep.disabled=!d;
    const valid=chosen.length>=2&&!why;
    button("[data-compare]").disabled=!chosen.length;
    play.disabled=button("[data-export]").disabled=!valid;
    get("[data-count]").textContent=valid?t("ui.series.animation",{time:seconds(chosen.length/fps())}):t("ui.series.incomplete");
    get("[data-pace]").textContent=why?seriesError(why):valid?t("ui.series.pace",{n:num(chosen.length)}):t("ui.series.min");
    get("[data-pace]").classList.toggle("pv-alert",!!why);
    const tabStop=points[current]??points.find(Boolean);
    rows.forEach((r,i)=>{
      const included=!excluded.has(r.id),active=String(i===current);
      const b=points[i];
      if(b){
        b.classList.toggle("ps-skip",!included);
        b.setAttribute("aria-current",active);
        b.tabIndex=b===tabStop?0:-1;
        b.setAttribute("aria-label",b.title+" · "+t(included?"ui.planetary.kept":"ui.planetary.excluded"));
      }
      const item=list.children[i];
      item.querySelector("input")!.checked=included;
      item.querySelector("button")!.setAttribute("aria-current",active);
    });
    updateCaption();
  }

  // Cache borné par la taille décodée. Le cadrage dépend du plus grand
  // demi-côté retenu. Une pile exclue reste examinable séparément.
  const cache=new Map<string,HTMLImageElement>();
  let bytes=0;
  function framesFor(row:SeriesRow){
    const chosen=selected();
    return excluded.has(row.id)||conflict(chosen)?[row]:chosen;
  }
  function key(row:SeriesRow,frames:SeriesRow[]){
    return row.id+":"+Math.max(...frames.map(f=>f.half));
  }
  async function fetchFrame(row:SeriesRow,frames:SeriesRow[],step=0,total=1){
    const id=key(row,frames);
    const cached=cache.get(id);
    if(cached){cache.delete(id);cache.set(id,cached);return cached}
    const result=await request<{preview:string}>({kind:"preview",path,id:row.id,movie:movie(frames)},step,total);
    const img=new Image();
    img.src="data:image/png;base64,"+result.preview;
    await img.decode();
    bytes+=img.width*img.height*4;
    while(bytes>128*1024*1024 && cache.size){
      const [old,image]=cache.entries().next().value!;
      bytes-=image.width*image.height*4;
      cache.delete(old);
    }
    cache.set(id,img);
    return img;
  }

  function paint(i:number,img:HTMLImageElement){
    current=i;
    canvas.width=img.width;canvas.height=img.height;
    canvas.getContext("2d")!.drawImage(img,0,0);
    canvas.setAttribute("aria-label",[rows[i].group.object,t("ui.series.single",{n:num(i+1)}),rows[i].name].join(" · "));
    resize();sync();
    dialog.dataset.ready="true";
  }
  async function displayFrame(i:number){
    const row=rows[i];
    try{paint(i,await fetchFrame(row,framesFor(row)))}
    catch(error){
      stop();current=i;sync();
      canvas.width=canvas.width;
      dialog.dataset.ready="false";
      throw error;
    }
  }
  function pick(i:number){
    stop();
    void run(t("ui.planetary.loading"),()=>displayFrame((i+rows.length)%rows.length));
  }
  function change(i:number,on:boolean){
    if(on)excluded.delete(rows[i].id);else excluded.add(rows[i].id);
    times.checked=geometry.checked=false;
    pick(i);
  }

  function next(){
    const frames=selected();
    const j=frames.findIndex(r=>r.id===rows[current].id);
    const row=j<0?frames.find(r=>rows.indexOf(r)>current)??frames[0]:frames[(j+1)%frames.length];
    const i=rows.indexOf(row),img=cache.get(key(row,frames));
    if(img){paint(i,img);schedule()}
    else void run(t("ui.planetary.loading"),async()=>{await displayFrame(i);schedule()});
  }
  // Ancrer les échéances sur la cadence, sans accumuler le temps de dessin.
  // Après un chargement lent, reprendre normalement au lieu de sauter des piles.
  let deadline=0;
  function schedule(reset=false){
    window.clearTimeout(timer);
    if(!playing)return;
    const now=performance.now(),period=1000/fps();
    deadline=reset || deadline+period<=now ? now+period : deadline+period;
    timer=window.setTimeout(next,deadline-now);
  }
  play.onclick=()=>{
    if(playing){stop();return}
    void run(t("ui.series.preload"),async()=>{
      const generation=revision;
      const frames=selected();
      const capacity=Math.floor(128*1024*1024/(Math.max(...frames.map(r=>r.half))**2*16));
      const n=Math.min(frames.length,capacity);
      const first=frames.findIndex(r=>rows.indexOf(r)>=current);
      for(let i=0;i<n;i++){
        const row=frames[(Math.max(0,first)+i)%frames.length];
        await fetchFrame(row,frames,i,n);
        if(generation!==revision)return;
      }
      playing=true;dialog.dataset.playing="true";play.textContent="Ⅱ "+t("ui.series.pause");
      play.setAttribute("aria-label",t("ui.series.pause"));
      which.setAttribute("aria-live","off");
      if(excluded.has(rows[current].id)){deadline=performance.now();next()}else schedule(true);
    });
  };
  button("[data-compare]").onclick=()=>{
    stop();
    comparison(dialog,path,selected(),series.rows.filter(r=>!excluded.has(r.id)),controls);
  };
  button("[data-prev]").onclick=()=>pick(current-1);
  button("[data-next]").onclick=()=>pick(current+1);
  speed.onchange=()=>{sync();schedule(true)};
  keep.onchange=()=>change(current,keep.checked);
  notes.onchange=author.oninput=updateCaption;
  form.onsubmit=e=>{
    e.preventDefault();stop();
    void run(t("ui.series.saving"),async()=>{
      const dest=await controls.destination();
      if(!dest)return;
      const destination=/\.(?:a?png)$/.test(dest)?dest:dest+".png";
      await request({kind:"export",path,movie:movie(selected()),destination});
      button("[data-export]").dataset.path=destination;
      notify(t("ui.pfinish.saved",{path:destination}));
    });
  };

  async function init(){
    stop();cache.clear();bytes=0;current=0;
    rows=groups[+group.value];
    times.checked=geometry.checked=false;
    if(button("[data-zoom]").getAttribute("aria-pressed")==="true")button("[data-zoom]").click();
    const axis=timeline(rows);
    track.replaceChildren();list.replaceChildren();
    get(".ps-axis").hidden=!axis;
    get("[data-first]").textContent=axis?clock(axis.first):"";
    get("[data-last]").textContent=axis?clock(axis.last):"";
    get("[data-length]").textContent=axis?t("ui.series.span",{time:seconds(axis.seconds)}):t("ui.series.noTime");
    get("[data-description]").textContent=parts(rows[0]);
    button("[data-prev]").disabled=button("[data-next]").disabled=rows.length===1;
    track.style.minWidth=(rows.length*40)+"px";
    points=rows.map((r,i)=>{
      const title=t("ui.series.single",{n:num(i+1)});
      const item=document.createElement("div");
      item.innerHTML=`<label><input type="checkbox"> ${title}</label><span></span><time></time>
        <button class="tb" type="button">${t("ui.series.inspect")}</button>
        <button class="tb" type="button" data-finish>${t("ui.series.openProject")}</button>`;
      const check=item.querySelector("input")!;
      check.disabled=!r.dates;
      for(const action of item.querySelectorAll("button")){
        action.setAttribute("aria-label",action.textContent+" · "+title);
      }
      check.onchange=()=>change(i,check.checked);
      item.querySelector("span")!.textContent=r.name+" · "+displayPercent(r.percent);
      item.querySelector("time")!.textContent=r.dates?r.dates.mean.replace("T"," ").replace("Z"," UTC"):t("ui.series.noTime");
      item.querySelector("button")!.onclick=()=>{pick(i);dialog.scrollTop=0};
      item.querySelector<HTMLButtonElement>("[data-finish]")!.onclick=async()=>{
        stop();
        const project=await join(await dirname(path),"capture-"+String(r.id).padStart(3,"0")+".hellophotons");
        await openFinish({kind:"project",path:project});
      };
      list.append(item);
      const bar=axis?.bars[i];
      if(!bar)return null;
      const b=document.createElement("button");
      b.type="button";b.title=title+" · "+clock(r.dates!.mean)+" UTC";
      b.style.left=bar.start+"%";b.style.width=(bar.end-bar.start)+"%";
      b.innerHTML=`<b></b><i></i><span>${i+1}</span>`;
      b.style.setProperty("--point",(bar.end===bar.start?0:100*(bar.point-bar.start)/(bar.end-bar.start))+"%");
      b.onclick=()=>pick(i);
      b.onkeydown=e=>{
        const keys=["ArrowLeft","ArrowRight","Home","End"];
        if(!keys.includes(e.key))return;
        e.preventDefault();
        const dated=points.filter((p):p is HTMLButtonElement=>p!==null);
        const j=dated.indexOf(b);
        const dest=e.key==="Home"?0:e.key==="End"?dated.length-1:
          (j+(e.key==="ArrowLeft"?-1:1)+dated.length)%dated.length;
        dated[dest].focus();pick(points.indexOf(dated[dest]));
      };
      track.append(b);return b;
    });
    sync();
    await displayFrame(0);
  }
  group.onchange=()=>{stop();void run(t("ui.planetary.loading"),init)};
  const visibility=()=>{if(document.hidden)stop()};
  document.addEventListener("visibilitychange",visibility);
  return {init,dispose:()=>{
    stop();observer.disconnect();cache.clear();
    document.removeEventListener("visibilitychange",visibility);
  }};
}
