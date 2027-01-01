import { bindDivider, divider, dragDivider, position } from "../../ui/comparison";
import { t } from "../../i18n/session";
import "./player.css";

export interface Experiment {
  pause(reset?: boolean): void;
  draw(): void;
}
const glyphs = {
  cube: '<path d="m12 2 9 5v10l-9 5-9-5V7zM3 7l9 5 9-5M12 12v10"/>',
  restore: '<path d="M3 10a9 9 0 1 1 2 8M3 4v6h6"/>',
  drag: '<path d="M8 16c-9-2-8-7 0-8m8 0c8 2 9 6 0 8m-3-3 3 3-3 3M5 5l3 3-3 3"/>',
  play: '<path d="M6 4v16l14-8z" fill="currentColor"/>',
  pause: '<path d="M8 5v14m8-14v14" stroke-width="4"/>',
  next: '<path d="m9 6 6 6-6 6"/>',
};
const icon = (id: keyof typeof glyphs) => `<svg aria-hidden="true" viewBox="0 0 24 24">${glyphs[id]}</svg>`;

type Part<K extends string> = K extends "mesh" | "marks" | "process" | "spot" | "sample" | "photo"
  ? HTMLCanvasElement
  : K extends "field" | "before" | "after"
    ? HTMLImageElement
    : K extends "slider" | "showCorrected"
      ? HTMLInputElement
      : K extends "about"
        ? HTMLDetailsElement
        : K extends "half"
          ? HTMLButtonElement
          : HTMLElement;

export function layout(root: HTMLElement, photo: string, controls = "") {
  root.innerHTML = `
    <h3 id="sci-question" aria-live="polite"></h3>
    <p id="sci-lesson" hidden></p>
    <div class="science-stage">
      <div id="sci-scene">
        ${photo}
        <div id="sci-graph">
          <canvas id="sci-mesh" role="img" tabindex="0"></canvas>
          <div class="science-tools"><b>${icon("cube")}<span id="sci-graphTag"></span></b>
            <button type="button" id="sci-side" hidden></button>
            <button type="button" id="sci-reset">${icon("restore")}</button>
          </div>
          <div id="sci-gesture">${icon("drag")}<span></span></div>
        </div>
      </div>
      <div id="sci-compare" hidden>
        <img id="sci-after" alt=""><img id="sci-before" alt="">${divider()}
      </div>
      <div id="sci-settings" hidden><label for="sci-slider" id="sci-param"></label>
        <input type="range" min="0" max="100" step="1" id="sci-slider">
        <output for="sci-slider" id="sci-value"></output>
        <button type="button" id="sci-half" hidden></button>
      </div>
      <div class="science-switches" id="sci-selection" hidden></div>${controls}
      <p id="sci-caption"></p>
    </div>
    <div class="science-transport">
      <button type="button" id="sci-watch" class="btn reco"></button>
      <div id="sci-chapters"></div>
      <button type="button" id="sci-advance"><span></span>${icon("next")}</button>
    </div>
    <details id="sci-about"><summary>${t("wiki.science.images")}</summary><p></p></details>`;
  function el<K extends string>(key: K): Part<K> {
    return root.querySelector<Part<K>>("#sci-" + key)!;
  }
  function text(key: string, value: string) {
    el(key).textContent = value;
  }
  function title(key: string, value: string) {
    el(key).title = value;
    el(key).setAttribute("aria-label", value);
  }
  title("reset", t("wiki.science.reset"));
  const compare = el("compare");
  const split = compare.querySelector<HTMLElement>(".split")!;
  const labels = split.querySelectorAll("b");
  let cut = 0.5;
  function setCut(percent: number) {
    cut = position(split, percent / 100);
    compare.style.setProperty("--cut", cut * 100 + "%");
  }
  function compareImages(left: string, right: string, onChange: (percent: number) => void) {
    labels[0].textContent = left;
    labels[1].textContent = right;
    const move = (v: number) => onChange(Math.round(Math.min(1, Math.max(0, v)) * 100));
    bindDivider(split, () => cut, move);
    dragDivider(compare, split, move);
  }
  return { el, text, title, setCut, compareImages };
}

type Frame = ReturnType<typeof layout>;
type Timeline = {
  chapters: string[];
  duration: number[];
  select: (chapter: number) => void;
  animate: (chapter: number, phase: number) => void;
  draw: () => void;
  principle: () => void;
};

/** Un seul lecteur pour les dix fiches. Chaque ouverture possède ses mesures et sa caméra. */
export function player(ui: Frame, signal: AbortSignal, timeline: Timeline): Experiment {
  const { el, text, title } = ui;
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  const watch = el("watch");
  const last = timeline.chapters.length - 1;
  let index = 0,
    progress = 0,
    animation = 0;
  function transport() {
    watch.hidden = motion.matches;
    const action = animation ? "pause" : progress === 1 ? "replay" : progress ? "resume" : "play";
    watch.innerHTML = icon(animation ? "pause" : progress === 1 ? "restore" : "play") + t(`wiki.science.${action}`);
    title("watch", action === "play" ? t("wiki.science.animate") : t(`wiki.science.${action}`));
  }
  function pause(reset = false) {
    cancelAnimationFrame(animation);
    animation = 0;
    if (reset) progress = 0;
    transport();
  }
  const buttons = timeline.chapters.map((name, i) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = name;
    button.setAttribute("aria-label", i + 1 + " · " + name);
    button.onclick = () => select(i);
    el("chapters").append(button);
    return button;
  });
  function select(i: number, automatic = false) {
    if (!automatic) pause(true);
    index = i;
    progress = 0;
    buttons.forEach((b, j) => {
      if (j === i) b.setAttribute("aria-current", "step");
      else b.removeAttribute("aria-current");
    });
    text("advance span", i === last ? t("wiki.science.principle") : t("wiki.science.next"));
    timeline.select(i);
    const dialog = watch.closest("dialog")!;
    if (el("question").getBoundingClientRect().top < dialog.getBoundingClientRect().top) dialog.scrollTop = 0;
  }
  el("advance").onclick = () => (index === last ? timeline.principle() : select(index + 1));
  watch.onclick = () => {
    if (animation) return pause();
    if (motion.matches) return;
    if (progress === 1) select(0);
    let previous = performance.now();
    function tick(now: number) {
      const elapsed = Math.max(0, Math.min(now - previous, 100));
      progress = Math.min(1, progress + elapsed / timeline.duration[index]);
      previous = now;
      timeline.animate(index, progress);
      if (progress === 1) {
        if (index === last) return pause();
        select(index + 1, true);
      }
      animation = requestAnimationFrame(tick);
    }
    animation = requestAnimationFrame(tick);
    transport();
  };
  select(0);
  const observer = new ResizeObserver(() => timeline.draw());
  observer.observe(el("graph"));
  const visibility = () => {
    if (document.hidden) pause();
  };
  const preference = () => pause(true);
  document.addEventListener("visibilitychange", visibility);
  motion.addEventListener("change", preference);
  signal.addEventListener(
    "abort",
    () => {
      pause();
      observer.disconnect();
      document.removeEventListener("visibilitychange", visibility);
      motion.removeEventListener("change", preference);
    },
    { once: true },
  );
  return { pause, draw: timeline.draw };
}

export function rotation(surface: HTMLCanvasElement, move: (dx: number, dy: number) => void, reset: () => void) {
  let drag: { id: number; x: number; y: number } | null = null;
  surface.onpointerdown = (e) => {
    if (!e.isPrimary || e.button !== 0 || surface.tabIndex < 0) return;
    surface.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY };
  };
  surface.onpointermove = (e) => {
    if (!drag || drag.id !== e.pointerId) return;
    move(e.clientX - drag.x, e.clientY - drag.y);
    drag.x = e.clientX;
    drag.y = e.clientY;
  };
  surface.onlostpointercapture = () => {
    drag = null;
  };
  surface.onkeydown = (e) => {
    if (e.key === "Home") {
      e.preventDefault();
      reset();
      return;
    }
    const delta = { ArrowRight: [12, 0], ArrowLeft: [-12, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] }[e.key];
    if (!delta) return;
    e.preventDefault();
    move(delta[0], delta[1]);
  };
}
