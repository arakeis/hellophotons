import { t, display } from "../../i18n/session";
import { cropReading, examples } from "./guides";
import { drawPlanes } from "./planes";
import { loadPhotos, playback } from "./playback";
import profiles from "./profiles.json";
import first from "./edgeA.png";
import second from "./edgeB.png";
import p19 from "./pose19.png";
import p32 from "./pose32.png";
import p53 from "./pose53.png";
import "./crop.css";

function profile(canvas: HTMLCanvasElement, index: number) {
  const values = profiles[index],
    w = canvas.clientWidth,
    h = canvas.clientHeight;
  const scale = devicePixelRatio;
  canvas.width = Math.round(w * scale);
  canvas.height = Math.round(h * scale);
  const c = canvas.getContext("2d")!;
  c.scale(scale, scale);
  const peak = Math.max(...values);
  const ratio = display.number(peak, { maximumFractionDigits: 1 });
  canvas.setAttribute("aria-label", t("wiki.crop.chart", { ratio }));
  const y = (v: number) => h - 5 - ((v * (h - 14)) / Math.ceil(peak * 2 + 0.2)) * 2;
  const threshold = y(1.5);
  // Même abscisse que la colonne photographiée. Une colonne vide n'a pas de mesure.
  const path = new Path2D();
  let end = 0;
  for (let i = 0; i < values.length; i++) {
    const v = values[values.length - 1 - i];
    if (!v) continue;
    end = ((i + 0.5) * w) / values.length;
    path.lineTo(end, y(v));
  }
  const area = new Path2D(path);
  area.lineTo(end, h);
  area.lineTo(0, h);
  area.closePath();
  for (const [color, top, bottom] of [
    ["#ffd084", 0, threshold],
    ["#8fc9ff", threshold, h],
  ] as const) {
    c.save();
    c.beginPath();
    c.rect(0, top, w, bottom - top);
    c.clip();
    c.strokeStyle = color;
    c.lineWidth = 1.6;
    c.stroke(path);
    c.fillStyle = color + "44";
    c.fill(area);
    c.restore();
  }
  c.setLineDash([4, 4]);
  c.beginPath();
  c.moveTo(0, threshold);
  c.lineTo(w, threshold);
  c.strokeStyle = "#bfccdc";
  c.stroke();
  c.fillStyle = "#c6d6ea";
  c.font = "550 12px system-ui";
  c.fillText(t("wiki.crop.profile"), 10, 15);
  c.fillText(t("wiki.crop.threshold"), 10, threshold - 4);
  c.textAlign = "right";
  c.fillStyle = "#ffdc9d";
  c.fillText("× " + ratio, w - 10, h - 10);
}

export async function mountCrop(host: HTMLElement, signal: AbortSignal) {
  const [a, b, c, skyA, skyB] = await loadPhotos([p19, p32, p53, first, second]);
  if (signal.aborted) return;
  host.innerHTML = `<section class="visual-guide crop-guide">
    <div class="crop-story">
      <canvas width="1230" height="762" role="img" aria-label="${t("wiki.crop.layers")}"></canvas>
      <div><h3></h3><p></p><button class="btn ghost" type="button"></button></div>
    </div>
    <div class="guide-row"><h3>${t("wiki.crop.challenge")}</h3>
      <select aria-label="${t("wiki.crop.example")}">${examples.map((e) => `<option>${t("wiki.crop.name", { name: e.name, n: String(e.frames) })}</option>`).join("")}</select></div>
    <div class="crop-stage">
      <div class="crop-field"><img alt=""><div class="crop-veil"></div><i></i>
      <span>${t("wiki.crop.kept")}</span><span>${t("wiki.crop.removed")}</span></div>
      <canvas role="img"></canvas><div class="crop-line"></div>
      <svg aria-hidden="true" viewBox="0 0 32 32"><circle cx="16" cy="16" r="16" fill="white"/><path d="M13 11l-5 5 5 5m6-10 5 5-5 5" fill="none" stroke="#111927" stroke-width="2"/></svg>
      <input type="range" min="1" max="320" aria-label="${t("wiki.crop.edge")}">
    </div>
    <div class="guide-row"><div role="status"><strong></strong><p></p></div><button type="button" class="btn ghost"></button></div>
    <details><summary></summary><p></p></details>
  </section>`;
  const story = host.querySelector<HTMLElement>(".crop-story")!;
  const ctx = story.querySelector("canvas")!.getContext("2d")!;
  const show = (phase: number) => {
    drawPlanes(ctx, [a, b, c], phase);
    story.querySelector("h3")!.textContent = t(phase === 1 ? "wiki.crop.fewer" : "wiki.crop.why");
    story.querySelector("p")!.textContent = t(phase === 1 ? "wiki.crop.last" : "wiki.crop.follow");
  };
  show(0);
  playback(
    story.querySelector("button")!,
    signal,
    show,
    (done) => t(done ? "wiki.crop.separate" : "wiki.crop.stack"),
    2900,
  );
  const select = host.querySelector("select")!;
  const slider = host.querySelector("input")!;
  const stage = host.querySelector<HTMLElement>(".crop-stage")!;
  const field = stage.querySelector<HTMLElement>(".crop-field")!;
  const sky = field.querySelector("img")!;
  const [left, right] = field.querySelectorAll("span");
  const reset = host.querySelector<HTMLButtonElement>(".guide-row button")!;
  const status = host.querySelector<HTMLElement>("[role=status]")!;
  function move() {
    const example = examples[select.selectedIndex];
    const edge = slider.valueAsNumber;
    const { cut, state, distance } = cropReading(example, edge);
    const message = state === "safe" ? t("wiki.crop.safe", { n: String(distance) }) : t(`wiki.crop.${state}`);
    stage.style.setProperty("--at", edge / 3.2 + "%");
    left.hidden = (edge * field.clientWidth) / 320 < 102;
    right.hidden = (cut * field.clientWidth) / 320 < 88;
    status.querySelector("strong")!.textContent = (cut === example.proposed ? "" : cut + " px · ") + message;
    status.querySelector("p")!.textContent = t(
      cut === example.proposed ? "wiki.crop.try" : cut < example.proposed ? "wiki.crop.left" : "wiki.crop.right",
    );
    slider.setAttribute("aria-valuetext", t("wiki.crop.cut", { n: String(cut) }) + ". " + message);
  }
  function resize() {
    const i = select.selectedIndex;
    const { starX, starY } = examples[i];
    field.style.setProperty("--sx", (starX + 0.5) / 3.2 + "%");
    field.style.setProperty("--sy", ((starY + 0.5) * field.clientWidth) / 320 + sky.offsetTop + "px");
    profile(stage.querySelector("canvas")!, i);
    move();
  }
  function change() {
    const i = select.selectedIndex,
      e = examples[i],
      n = String(e.proposed);
    sky.src = [skyA, skyB][i].src;
    slider.valueAsNumber = 320 - (i === 0 ? e.proposed : 30);
    reset.textContent = t("wiki.crop.suggest", { n });
    host.querySelector("summary")!.textContent = t("wiki.crop.more", { n });
    host.querySelector("details p")!.textContent = t("wiki.crop.explain", { n: String(e.proposed - 2) });
    resize();
  }
  reset.onclick = () => {
    slider.valueAsNumber = 320 - examples[select.selectedIndex].proposed;
    move();
  };
  slider.oninput = move;
  select.onchange = change;
  change();
  const observer = new ResizeObserver(resize);
  observer.observe(field);
  signal.addEventListener("abort", () => observer.disconnect(), { once: true });
}
