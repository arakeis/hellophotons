import { displayPercent as pct, t } from "../../i18n/session.ts";
import { rates, type Balance } from "./balance.ts";

export function buttons() {
  return `<div class="pv-rates" role="group" aria-label="${t("ui.planetary.portion")}">
    ${rates.map(k => `<button type="button" class="tb" data-rate="${k}">${pct(k)}</button>`).join("")}</div>`;
}

export function chartMarkup({samples,pick}: Balance) {
  const scale = (high: boolean) => {
    const limit = high ? Math.max : Math.min;
    return `<div class="pv-scale">
      <span class="pv-sharp">${pct(limit(...samples.map(s=>s.sharpness)),1)}</span>
      ${high ? t("ui.planetary.scales") : t("ui.planetary.portion")}
      <span class="pv-clean">${pct(limit(...samples.map(s=>s.reduction)),1)}</span>
    </div>`;
  };
  const rate = pct(pick.rate), detail = pct(pick.sharpness,1), base = pct(samples[0].rate);
  const reason = pick.reduction > 0
    ? t("ui.planetary.balanceReason",{detail,gain:pct(pick.reduction,1),base})
    : t("ui.planetary.noGain",{detail,base});
  return `<h3>${t("ui.planetary.balance")}</h3>
    <p>${t("ui.planetary.clickCurve")}</p>
    <div class="pv-values" aria-live="polite">
      <span class="pv-sharp">● ${t("ui.planetary.sharpness")}<strong data-sharp></strong></span>
      <span class="pv-clean">■ ${t("ui.planetary.reduction")}<strong data-clean></strong></span>
    </div>
    <section>${scale(true)}<svg class="pv-chart" role="img" aria-label="${t("ui.planetary.balance")}"></svg>
      ${scale(false)}${buttons()}</section>
    <div class="pv-advice"><strong>${t("ui.planetary.suggest",{rate})}</strong>
      <p>${reason}</p><button class="tb" data-suggest="${pick.rate}">${t("ui.planetary.tryRate",{rate})}</button></div>
    <details><summary>${t("ui.planetary.read")}</summary>
      <p>${t("ui.planetary.curveRef")}</p><p>${t("ui.planetary.curveHelp")}</p><p>${t("ui.planetary.curveRule")}</p>
      <table><thead><tr><th>${t("ui.planetary.portion")}</th><th>${t("ui.planetary.sharpness")}</th><th>${t("ui.planetary.reduction")}</th></tr></thead>
      <tbody>${samples.map(s=>`<tr><td>${pct(s.rate)}</td><td>${pct(s.sharpness,1)}</td><td>${pct(s.reduction,1)}</td></tr>`).join("")}</tbody></table>
    </details>`;
}

export function drawChart(chart: SVGSVGElement, {samples,pick}: Balance, rate: number) {
  const {width:w, height:h} = chart.getBoundingClientRect();
  if (!w || !h) return;
  const step = w/samples.length;
  const x = (k: number) => step*(rates.indexOf(k)+0.5);
  const y = (v: number) => 10+(h-20)*(1-v);
  function series(key: "sharp"|"smooth") {
    const points = samples.map(s => `${x(s.rate)},${y(s[key])}`).join(" ");
    const marks = samples.map(s => {
      const r = s.rate===rate ? 6 : 4, cy = y(s[key]), cx = x(s.rate);
      return key==="sharp" ? `<circle cx="${cx}" cy="${cy}" r="${r}"/>`
        : `<rect x="${cx-r}" y="${cy-r}" width="${2*r}" height="${2*r}" rx="1"/>`;
    }).join("");
    return `<g class="${key==="sharp"?"pv-sharp":"pv-clean"}"><polyline points="${points}"/>${marks}</g>`;
  }
  chart.innerHTML = `<rect fill="#162b43" x="${x(rate)-step/2}" width="${step}" height="${h}"/>
    ${[0,.5,1].map(t=>`<path stroke="#273041" d="M0 ${y(t)}H${w}"/>`).join("")}
    <path stroke="#8cdec5" stroke-dasharray="4 4" stroke-width="1.5" d="M${x(pick.rate)} 0V${h}"/>
    ${series("sharp")}${series("smooth")}`;
}

export function zoomView(root: HTMLElement) {
  let zoom = false, x = 0, y = 0;
  const view = root.querySelector<HTMLElement>(".pv-view")!;
  const button = root.querySelector<HTMLButtonElement>("[data-zoom]")!;
  button.title = t("ui.planetary.pan");
  function move(dx: number,dy: number) {
    const canvas=view.querySelector("canvas")!;
    const scale=2*Math.min(view.clientWidth/canvas.width,view.clientHeight/canvas.height);
    const clamp = (v:number, size:number, pixels:number) => Math.sign(v)*Math.min(Math.abs(v),Math.max(0,(pixels*scale-size)/2));
    x = clamp(dx,view.clientWidth,canvas.width);
    y = clamp(dy,view.clientHeight,canvas.height);
    root.style.setProperty("--pv-transform",`translate(${x}px, ${y}px) scale(${zoom?2:1})`);
  }
  button.onclick = () => {
    zoom = !zoom;
    root.classList.toggle("pv-zoomed",zoom);
    button.setAttribute("aria-pressed",String(zoom));
    move(0,0);
  };
  button.onkeydown = e => {
    if (!zoom || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const step = Math.max(1, Math.round(Math.min(view.clientWidth,view.clientHeight)/10));
    switch (e.key) {
      case "ArrowLeft": move(x-step,y); break;
      case "ArrowRight": move(x+step,y); break;
      case "ArrowUp": move(x,y-step); break;
      case "ArrowDown": move(x,y+step); break;
      default: return;
    }
    e.preventDefault();
  };
  for (const canvas of root.querySelectorAll("canvas")) {
    let startX=0,startY=0;
    canvas.onpointerdown = e => {
      if (!zoom || !e.isPrimary || e.button!==0) return;
      startX=e.clientX-x;
      startY=e.clientY-y;
      canvas.setPointerCapture(e.pointerId);
    };
    canvas.onpointermove = e => {
      if (canvas.hasPointerCapture(e.pointerId)) move(e.clientX-startX,e.clientY-startY);
    };
  }
  move(0,0);
  return () => move(x,y);
}
