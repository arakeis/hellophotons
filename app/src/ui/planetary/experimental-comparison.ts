import { display, t } from "../../i18n/session.ts";

interface Zone { index:number; x:number; y:number; size:number }
export interface ExperimentalComparison {
  images:[string,string]; width:number; height:number; zones:Zone[];
  frames:number; candidates:number;
}
const colours = ["#78b8ff", "#b59aff", "#72dfcb", "#d2dbe8"];

/** Render the two computed stacks with one display mapping. Coordinates come
 * from the engine; every window remains visible, selection is drawn last. */
export async function renderExperimental(pair:HTMLElement, data:ExperimentalComparison, alive:()=>boolean) {
  const bitmaps:ImageBitmap[]=[];
  try {
    // Decode locally: fetch(data:) would violate the native connect-src policy.
    for (const png of data.images) {
      const bytes=Uint8Array.from(atob(png),c=>c.charCodeAt(0));
      bitmaps.push(await createImageBitmap(new Blob([bytes],{type:"image/png"})));
    }
    if (!alive() || !pair.isConnected) return;
    pair.querySelectorAll("figure").forEach((figure, i) => {
      figure.querySelector("figcaption")!.textContent = i ? t("settings.multizone.local") : t("ui.planetary.global");
      const canvas = figure.querySelector("canvas")!;
      canvas.width=data.width; canvas.height=data.height;
      canvas.getContext("2d")!.drawImage(bitmaps[i],0,0);
      canvas.style.visibility="";
      canvas.setAttribute("aria-label",figure.querySelector("figcaption")!.textContent!);
    });
    const view=pair.querySelectorAll(".pv-view")[1];
    const svg=document.createElementNS("http://www.w3.org/2000/svg","svg");
    svg.classList.add("pv-zones");
    svg.setAttribute("viewBox",`0 0 ${data.width} ${data.height}`);
    const sizes=[...new Set(data.zones.map(z=>z.size))].sort((a,b)=>a-b);
    const label=document.createElement("p");
    label.setAttribute("role","status");
    label.className="pv-zone-label";
    const select=(rect:SVGRectElement,z:Zone)=>{
      svg.querySelectorAll("rect").forEach(r=>r.setAttribute("aria-pressed",String(r===rect)));
      svg.append(rect);
      label.textContent=t("settings.multizone.zone",{index:display.number(z.index+1),size:display.number(z.size)});
    };
    for (const z of [...data.zones].sort((a,b)=>b.size-a.size)) {
      const rect=document.createElementNS(svg.namespaceURI,"rect") as SVGRectElement;
      for(const [k,v] of Object.entries({x:z.x-z.size/2,y:z.y-z.size/2,width:z.size,height:z.size}))rect.setAttribute(k,String(v));
      rect.setAttribute("stroke",colours[sizes.indexOf(z.size)%colours.length]);
      rect.setAttribute("vector-effect","non-scaling-stroke");
      rect.setAttribute("role","button");rect.setAttribute("tabindex","0");rect.setAttribute("aria-pressed","false");
      rect.setAttribute("aria-label",t("settings.multizone.zone",{index:display.number(z.index+1),size:display.number(z.size)}));
      rect.onclick=()=>select(rect,z);
      rect.onkeydown=e=>{if(e.key==="Enter"||e.key===" "){e.preventDefault();select(rect,z)}};
      svg.append(rect);
    }
    view.append(svg);
    const legend=document.createElement("p");
    legend.className="pv-zone-sizes";
    sizes.forEach((size,i)=>{const span=document.createElement("span");span.style.color=colours[i%colours.length];span.textContent=`${display.number(size)} × ${display.number(size)} px`;legend.append(span)});
    pair.append(legend,label);
  } finally { bitmaps.forEach(b=>b.close()); }
}
