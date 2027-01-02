import { sessionLanguage, t } from "../../i18n/session";
import { type ObjectId, objects } from "./objects";
import { createModel, palette } from "./model";
import fr from "./fr.json";
import en from "./en.json";
import "./view.css";
import { overlay } from "../../i18n/translations";

const translations = import.meta.glob(["./*.json", "!./fr.json", "!./en.json"], { eager: true, import: "default" });
const copy = sessionLanguage === "fr" ? fr : overlay(en, translations[`./${sessionLanguage}.json`]);

const photos = import.meta.glob<string>("./*.jpg", {
  eager: true,
  import: "default",
});

export function mountRelief(
  content: HTMLElement,
  signal: AbortSignal,
  id: ObjectId,
) {
  const text = copy[id],
    photo = objects[id];
  const [a, b] = palette(id);
  const source = photos[`./${id}.jpg`] ?? `welcome/${id}.jpg`;
  const label = t("wiki.relief.diagram");
  content.innerHTML = `<section class="sky-relief">
 <h3>${text.question}</h3>
 <div class="sky-stage">
 <div class="sky-views">
 <div><img src="${source}" alt="${content.closest(".fiche")?.querySelector("h2")?.textContent?.trim() ?? id}"><b>Photo</b></div>
 <div><canvas role="img" aria-label="${label}" aria-describedby="sky-caption"></canvas><b>${label}</b></div>
 </div>
 <div class="sky-key"><span style="--dot:${a}">${text.first}</span><span style="--dot:${b}">${text.second}</span></div>
 <div class="sky-controls"><button type="button"></button><div><input type="range" min="0" max="100" aria-label="${text.start} → ${text.end}"><div class="sky-ends"><span>${text.start}</span><span>${text.end}</span></div></div></div>
 <p id="sky-caption">${text.caption}</p></div>
 <div class="wcredit">${t("wiki.relief.note")}<br>
 <a href="${photo.url}" data-wiki-external>Photo ↗</a> · ${photo.credit}</div></section>`;
  const canvas = content.querySelector("canvas")!,
    slider = content.querySelector("input")!,
    button = content.querySelector("button")!;
  const draw = createModel(canvas, id);
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let phase = reduced.matches ? 0.65 : 0,
    frame = 0,
    last = 0;
  function refresh() {
    slider.value = String(Math.round(100 * phase));
    draw(phase);
    button.textContent = frame
      ? t("wiki.noise.pause")
      : reduced.matches
        ? phase === 1
          ? text.start
          : text.end
        : phase === 1
          ? t("wiki.noise.replay")
          : phase
            ? t("wiki.noise.resume")
            : "▶ " + t("wiki.noise.play");
  }
  function pause() {
    cancelAnimationFrame(frame);
    frame = 0;
  }
  function seek(value: number) {
    pause();
    phase = Math.min(1, Math.max(0, value));
    refresh();
  }
  function tick(now: number) {
    if (now - last >= 33) {
      phase = Math.min(1, phase + (now - last) / 6000);
      last = now;
      if (phase === 1) pause();
      refresh();
    }
    if (frame) frame = requestAnimationFrame(tick);
  }
  button.onclick = () => {
    if (frame) return seek(phase);
    if (reduced.matches) return seek(phase === 1 ? 0 : 1);
    if (phase === 1) phase = 0;
    last = performance.now();
    frame = requestAnimationFrame(tick);
    refresh();
  };
  slider.oninput = () => seek(slider.valueAsNumber / 100);
  let anchor = 0;
  canvas.onpointerdown = (e) => {
    if (!e.isPrimary) return;
    seek(phase);
    anchor = e.clientX - phase * canvas.clientWidth;
    canvas.setPointerCapture(e.pointerId);
  };
  canvas.onpointermove = (e) => {
    if (canvas.hasPointerCapture(e.pointerId))
      seek((e.clientX - anchor) / canvas.clientWidth);
  };
  const observer = new ResizeObserver(() => draw(phase));
  observer.observe(canvas);
  reduced.addEventListener("change", () => seek(phase), { signal });
  document.addEventListener(
    "visibilitychange",
    () => {
      if (document.hidden) seek(phase);
    },
    { signal },
  );
  signal.addEventListener(
    "abort",
    () => {
      pause();
      observer.disconnect();
    },
    { once: true },
  );
  refresh();
}
