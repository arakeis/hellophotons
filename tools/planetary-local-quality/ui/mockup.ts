import { closeButton } from "../../../app/src/ui/planetary/dialog.ts";
import { photoPair, viewer } from "../../../app/src/ui/planetary/finish-view.ts";
import { zoomView } from "../../../app/src/ui/planetary/curves.ts";
import { sessionLanguage, t } from "../../../app/src/i18n/session.ts";

declare global { interface Window { __LQ_DATA__:any; __LQ_READY__:boolean; __LQ_CHECKS__:any } }
const en=sessionLanguage==="en";
const text=(fr:string,eng:string)=>en?eng:fr;
const $=<T extends Element=HTMLElement>(s:string)=>document.querySelector<T>(s)!;
const all=window.__LQ_DATA__;
let geometry="auto",caseName="JUP",selected:number|undefined,summary=false,visible=true;
let view:ReturnType<typeof viewer>|undefined,observer:ResizeObserver|undefined;
let generation=0;
let detailGeneration=0,pairing=false;
let desiredPair:{target:ReturnType<typeof viewer>;before:string;after:string;ticket:number}|undefined;
const regionColor=(i:number)=>["#8fc9ff","#b7a4ff","#78d7ca","#e0e7f2"][i%4];
const regionDash=(i:number)=>["none","4 2","1.5 2","6 2 1 2"][i%4];
const num=(n:number)=>n.toLocaleString(en?"en":"fr");
const decode=async(src:string)=>{const image=new Image();image.src=src;await image.decode();return image;};
const svg=(body:string)=>`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">${body}</svg>`;
const gridIcon=svg('<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>');

document.documentElement.lang=en?"en":"fr";
document.body.innerHTML=`<div class="demo-controls"><span>${text("Maquette · résultats réels","Mockup · real results")}</span><label>${text("Capture","Capture")} <select data-case><option value="JUP">Jupiter</option><option value="SAT">${text("Saturne","Saturn")}</option><option value="MARS">Mars</option></select></label><label>${text("Essai calculé","Calculated trial")} <select data-geometry>${Object.entries(all).map(([k,v]:any)=>`<option value="${k}" ${k===geometry?"selected":""}>${k==="auto"?text("Automatique","Automatic"):v.label}</option>`).join("")}</select></label><a href="?lang=${en?"fr":"en"}">${en?"Français":"English"}</a></div><main id="host"></main><p class="demo-note">${text("Proposition d’écran, à valider. Multizone désactivé par défaut dans l’app ; cette maquette consulte des résultats déjà calculés.","Screen proposal, pending approval. Multizone is off by default in the app; this mockup opens precomputed results.")}</p>`;

function current(){return all[geometry].captures[caseName];}
function node(){return current().nodes.find((n:any)=>n.id===selected);}

function layout(){
  view?.close();observer?.disconnect();
  $(".demo-note").textContent=text("Proposition d’écran, à valider. Multizone désactivé par défaut dans l’app ; cette maquette consulte des résultats déjà calculés.","Screen proposal, pending approval. Multizone is off by default in the app; this mockup opens precomputed results.");
  const c=current();
  selected=c.nodes.filter((n:any)=>n.layer===0).sort((a:any,b:any)=>Math.hypot(a.x-c.width*.5,a.y-c.height*.5)-Math.hypot(b.x-c.width*.5,b.y-c.height*.5))[0]?.id;
  summary=false;
  $("#host").innerHTML=`<section class="external-dialog pv-dialog mz-dialog" role="dialog" aria-modal="false" aria-labelledby="pv-title"><header><div class="mz-brand">${gridIcon}<h2 id="pv-title">${t("ui.planetary.title")}</h2><span class="mz-capture">${en&&caseName==="SAT"?"Saturn":c.name}</span></div>${closeButton()}</header>
  <div class="mz-grid"><section class="mz-photo"><figure class="mz-main"><div class="pv-view"><canvas role="img" aria-label="${text("Image empilée et zones calculées","Stacked image and calculated zones")}"></canvas><svg class="mz-mesh" viewBox="0 0 ${c.width} ${c.height}" aria-label="${text("Zones d’alignement","Alignment regions")}" role="group"></svg><span class="mz-stamp">${text("Sélection locale · calcul terminé","Local selection · calculation complete")}</span></div><figcaption><button class="tb" data-map aria-pressed="true">${gridIcon}<span>${text("Zones","Regions")}</span></button><span class="sp"></span><button class="tb" data-zoom aria-pressed="false">${t("ui.planetary.zoom")}</button></figcaption></figure>
  <div class="mz-legend">${c.layers.map((l:any,i:number)=>`<button class="tb" data-layer="${i}" aria-pressed="true" style="--mz-color:${regionColor(i)};--mz-marker:${10*l.size/c.layers[0].size}px"><i class="mz-square ${i?"large":""}"></i>${l.size} × ${l.size} px <span>${l.count}</span></button>`).join("")}<span>${text("Clique un repère pour voir sa sélection.","Choose a marker to inspect its selection.")}</span></div></section>
  <aside class="mz-aside"><div class="mz-content"><div data-inspection><div class="mz-eyebrow">${text("LES ZONES D’EMPILEMENT","STACKING REGIONS")}</div><h3>${text("À chaque détail,<br>ses meilleures images.","Each detail gets<br>its best frames.")}</h3><p class="mz-intro">${c.automatic?text("La taille et le nombre s’adaptent aux structures de cette image.","Sizes and count adapt to the structures in this image."):text("Les petites zones suivent les détails fins. Les grandes donnent un repère plus stable.","Small regions follow fine detail. Larger ones provide a steadier reference.")}</p>
  ${c.automatic?`<p class="mz-auto-time">${num(c.nodes.length)} ${text("zones choisies en","regions chosen in")} ${c.automatic.placement_ms.toLocaleString(en?"en":"fr",{maximumFractionDigits:1})} ms<small>${text("À partir de la référence déjà calculée.","Using the already calculated reference.")}</small></p>`:""}<div class="mz-zone-heading"><span class="mz-position"></span><strong data-zone-title></strong><span data-zone-size></span><div class="sp"></div><button class="tb mz-arrow" data-prev aria-label="${text("Zone précédente","Previous region")}">‹</button><button class="tb mz-arrow" data-next aria-label="${text("Zone suivante","Next region")}">›</button></div>
  <div class="mz-loupe pf-grid">${photoPair(text("Ce détail, après empilement","This detail, after stacking"))}</div>
  <div class="mz-selection"><div><strong>${num(c.kept)}</strong><span>${text("images retenues ici","frames selected here")}</span><small>${text("sur","out of")} ${num(c.frames)}</small></div><canvas class="mz-frames" width="1200" height="50" role="img"></canvas><div class="mz-frames-legend"><span><i></i>${text("Retenues","Selected")}</span><span><i class="other"></i>${text("Écartées ici","Not selected here")}</span><small>${text("Ordre de capture","Capture order")}</small></div><p data-changed></p></div>
  <details class="mz-examples"><summary>${text("Voir deux images de cette zone","See two frames from this region")}</summary><div class="mz-source-pair"><figure><img data-keep alt=""><figcaption>${text("Retenue ici","Selected here")}<span data-keep-index></span></figcaption></figure><figure><img data-reject alt=""><figcaption>${text("Écartée ici","Not selected here")}<span data-reject-index></span></figcaption></figure></div><p>${text("Deux exemples réels, recentrés sur la même zone. Le choix vient du score local.","Two actual examples, centred on the same region. Selection uses the local score.")}</p></details>
  <details class="mz-numbers"><summary>${text("Voir les images retenues","See selected frame numbers")}</summary><p data-indices></p></details></div>
  <div data-summary hidden><span class="mz-done">✓ ${text("Empilement terminé","Stacking complete")}</span><h3>${text("Les zones se réunissent.<br>À toi de juger les détails.","The regions come together.<br>Judge the detail for yourself.")}</h3><p>${c.nodes.length?text("La sélection locale réduit le résidu entre demi-piles. Le gain de détail reste modeste et dépend de la zone.","Local selection reduces the residual between half-stacks. Detail gains remain modest and vary by region."):text("Aucune zone locale fiable : le résultat global est conservé.","No reliable local regions: the global result is retained.")}</p><dl>${c.layers.map((l:any)=>`<div><dt>${text("Zones de","Regions of")} ${l.size} px</dt><dd>${l.count}</dd></div>`).join("")}<div><dt>${text("Images par zone","Frames per region")}</dt><dd>${c.kept}</dd></div></dl><button class="tb" data-return>${text("Revoir les zones","Review regions")}</button><p class="mz-saved">${text("Résultat calculé. Aucun projet ni export créé par cette maquette.","Result calculated. This mockup has not created a project or export.")}</p></div></div>
  <div class="mz-actions"><p>${text("Un aperçu expérimental, sur ta vraie capture.","An experimental preview of the actual capture.")}</p><button class="btn reco" data-result>${text("Voir le résultat","View result")} <span>→</span></button><button class="tb" data-review hidden>${text("Revoir les zones","Review regions")}</button></div></aside></div></section>`;
  const main=$(".mz-main"),canvas=$<HTMLCanvasElement>(".mz-main canvas");
  canvas.width=c.width;canvas.height=c.height;
  const id=++generation;
  void decode(c.after).then(image=>{if(id===generation)canvas.getContext("2d")!.drawImage(image,0,0)});
  const redraw=zoomView(main);observer=new ResizeObserver(redraw);observer.observe($(".mz-main .pv-view"));
  view=viewer($(".mz-loupe"));view.show("after");
  $("[data-close]").addEventListener("click",()=>{view?.close();observer?.disconnect();$(".mz-dialog").hidden=true;$(".demo-note").innerHTML=text('Fenêtre fermée. <button class="tb" data-reopen>Rouvrir la maquette</button>','Window closed. <button class="tb" data-reopen>Reopen mockup</button>');$("[data-reopen]").addEventListener("click",()=>layout());});
  $("[data-map]").addEventListener("click",()=>{visible=!visible;$("[data-map]").setAttribute("aria-pressed",String(visible));paintMesh();});
  document.querySelectorAll<HTMLButtonElement>("[data-layer]").forEach(button=>button.onclick=()=>{const pressed=button.getAttribute("aria-pressed")==="true";const active=document.querySelectorAll('[data-layer][aria-pressed="true"]').length;if(pressed&&active===1)return;button.setAttribute("aria-pressed",String(!pressed));const allowed=allowedNodes();if(!allowed.some((n:any)=>n.id===selected))selected=allowed[0]?.id;paintMesh();updateDetail();});
  $("[data-prev]").addEventListener("click",()=>step(-1));$("[data-next]").addEventListener("click",()=>step(1));
  $("[data-result]").addEventListener("click",()=>showSummary(true));$("[data-return]").addEventListener("click",()=>showSummary(false));$("[data-review]").addEventListener("click",()=>showSummary(false));
  if(!c.nodes.length){
    $('[data-inspection] h3').textContent=text('Aucune zone locale fiable.','No reliable local regions.');
    $('.mz-intro').textContent=text('L’alignement global est conservé.','Global alignment is retained.');
    document.querySelectorAll<HTMLElement>('.mz-zone-heading,.mz-loupe,.mz-selection,.mz-examples,.mz-numbers').forEach(e=>e.hidden=true);
  }
  paintMesh();updateDetail();window.__LQ_READY__=true;
}
function allowedNodes(){const enabled=[...document.querySelectorAll<HTMLButtonElement>('[data-layer][aria-pressed="true"]')].map(b=>Number(b.dataset.layer));return current().nodes.filter((n:any)=>enabled.includes(n.layer));}
function step(delta:number){const list=allowedNodes();if(!list.length)return;const i=list.findIndex((n:any)=>n.id===selected);choose(list[(i+delta+list.length)%list.length].id);}
function choose(id:number){selected=id;paintMesh();updateDetail();document.querySelector<SVGGElement>(`[data-node="${selected}"]`)?.focus({preventScroll:true});}
function paintMesh(){
  const c=current(),list=allowedNodes();
  const chosen=node();
  $(".mz-mesh").innerHTML=visible&&!summary&&chosen?`<defs><filter id="mz-shadow"><feDropShadow dx="0" dy="0" stdDeviation="1" flood-opacity=".85"/></filter></defs>${list.map((n:any)=>`<g role="button" tabindex="${n.id===selected?0:-1}" aria-label="${text("Zone","Region")} ${n.number}, ${n.size} pixels" data-node="${n.id}" class="mz-node ${n.layer?"coarse":""} ${n.id===selected?"selected":""}" style="--mz-color:${regionColor(n.layer)};--mz-dash:${regionDash(n.layer)}" transform="translate(${n.x} ${n.y})">${n.layer?'<circle class="mz-hit coarse-hit" r="5"/><circle class="mz-dot" r="3.8" fill="none"/>':'<rect class="mz-hit" x="-3" y="-3" width="6" height="6"/><path class="mz-dot" d="M-2.2 0H2.2M0-2.2V2.2"/>'}<rect class="mz-outline" x="${-n.size/2}" y="${-n.size/2}" width="${n.size}" height="${n.size}" rx="1"/></g>`).join("")}<g class="mz-selected-bracket" transform="translate(${chosen.x} ${chosen.y})" pointer-events="none"><rect class="mz-selected-border" x="${-chosen.size/2}" y="${-chosen.size/2}" width="${chosen.size}" height="${chosen.size}" rx="1"/><path d="${bracket(chosen.size/2)}"/><text x="${chosen.size/2+4}" y="${-chosen.size/2+5}">${chosen.size} × ${chosen.size} px</text></g>`:"";
  document.querySelectorAll<SVGGElement>('[data-node]').forEach(g=>{g.onclick=()=>choose(Number(g.dataset.node));g.onkeydown=e=>{if(e.key==="Enter"||e.key===" "){e.preventDefault();choose(Number(g.dataset.node));}else if(["ArrowRight","ArrowLeft","ArrowUp","ArrowDown"].includes(e.key)){e.preventDefault();step(e.key==="ArrowLeft"||e.key==="ArrowUp"?-1:1);document.querySelector<SVGGElement>(`[data-node="${selected}"]`)?.focus();}};});
}
function bracket(r:number){const k=Math.min(r*.4,5);return `M${-r} ${-r+k}V${-r}H${-r+k}M${r-k} ${-r}H${r}V${-r+k}M${r} ${r-k}V${r}H${r-k}M${-r+k} ${r}H${-r}V${r-k}`;}
async function paintPair(){
  if(pairing)return;
  pairing=true;
  try{
    while(desiredPair){
      const request=desiredPair;desiredPair=undefined;
      if(request.target!==view)continue;
      await request.target.pair({preview:request.before},{preview:request.after},[text("Global","Global"),text("Local","Local")],"edit");
    }
  }finally{pairing=false;}
}
function updateDetail(){
  const c=current(),n=node();
  if(!n)return;
  $("[data-zone-title]").textContent=text("Zone ","Region ")+num(n.number);$("[data-zone-size]").textContent=n.size+" × "+n.size+" px";
  const clean=(src:string)=>src.split(",")[1];
  $("[data-changed]").textContent=text(`${num(n.changed)} images choisies différemment du tri global.`,`${num(n.changed)} frames differ from the global selection.`);
  $("[data-keep]").setAttribute("src",n.keep);$("[data-keep]").setAttribute("alt",text(`Image ${n.keepIndex}, retenue dans cette zone`,`Frame ${n.keepIndex}, selected in this region`));
  $("[data-reject]").setAttribute("src",n.reject);$("[data-reject]").setAttribute("alt",text(`Image ${n.rejectIndex}, écartée dans cette zone`,`Frame ${n.rejectIndex}, not selected in this region`));
  $("[data-keep-index]").textContent="#"+num(n.keepIndex);$("[data-reject-index]").textContent="#"+num(n.rejectIndex);
  $("[data-indices]").textContent=n.indices.map((i:number)=>num(i+1)).join(" · ");
  const bar=$<HTMLCanvasElement>(".mz-frames"),ctx=bar.getContext("2d")!,kept=new Set(n.indices);
  ctx.clearRect(0,0,1200,50);
  for(let i=0;i<c.frames;i++){ctx.fillStyle=kept.has(i)?"#5aa8ff":"#354052";const x=(i%240)*5,y=Math.floor(i/240)*10;ctx.fillRect(x,y,3,7);}
  bar.setAttribute("aria-label",text(`${c.kept} images retenues sur ${c.frames}, en ordre de capture.`,`${c.kept} out of ${c.frames} frames selected, in capture order.`));
  window.__LQ_CHECKS__={node:n.id,kept:n.indices.length,changed:n.changed,size:n.size,summary};
  if(view){desiredPair={target:view,before:clean(n.before),after:clean(n.after),ticket:++detailGeneration};void paintPair();}
}
function showSummary(value:boolean){summary=value;$("[data-inspection]").hidden=value;$("[data-summary]").hidden=!value;$("[data-result]").hidden=value;$("[data-review]").hidden=!value;paintMesh();const heading=$<HTMLElement>(value?'[data-summary] h3':'[data-inspection] h3');heading.tabIndex=-1;heading.focus({preventScroll:true});}
$<HTMLSelectElement>("[data-case]").onchange=e=>{caseName=(e.target as HTMLSelectElement).value;layout();};
$<HTMLSelectElement>("[data-geometry]").onchange=e=>{geometry=(e.target as HTMLSelectElement).value;layout();};
document.addEventListener("keydown",e=>{if(e.key==="Escape"){if(summary)showSummary(false);else $<HTMLButtonElement>("[data-close]").click();}});
layout();
