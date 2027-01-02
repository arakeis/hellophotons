import { scienceCopy } from "./copy";
import { layout, player, rotation } from "./player";
import { figures } from "./figures";
import fr from "./fr/lessons.json";
import en from "./en/lessons.json";
import type { ScienceTopic } from "./topics";

import pose19 from "../visual/pose19.png";
import pose32 from "../visual/pose32.png";
import pose53 from "../visual/pose53.png";
import R from "../visual/R.webp";
import G from "../visual/G.webp";
import B from "../visual/B.webp";
import bands from "../visual/bands.webp";
import raw from "./assets/raw.webp";
import neutral from "./assets/neutral.webp";
import balanced from "./assets/balanced.webp";
import avant from "../noise/avant.png";
import v35 from "../noise/v35.png";
import v75 from "../noise/v75.png";
import linear from "../visual/linear.webp";
import soft from "../visual/soft.webp";
import ghs from "../visual/ghs.webp";
import full from "./assets/full.webp";
import object from "./assets/object.webp";
import mask from "../visual/mask.webp";
import detail from "../visual/detail.webp";
import boost from "../visual/boost.webp";

export type ExampleTopic = keyof typeof fr;
// `mode`, `a` et `b` désignent une figure ou une image, pas un texte.
const lessons = scienceCopy<typeof fr | typeof en>("lessons", fr, en, ["mode", "a", "b"]);
export type Step = {
  name: string;
  q: string;
  lesson: string;
  mode: string;
} & (
  | { graph: string; param: string | string[]; min: number; max: number; start: number }
  | { a: string; b: string; left: string; right: string; caption: string }
);
export type Relief = { level: number; drop: number; heights: string };

const sources: Record<ExampleTopic, Record<string, string>> = {
  calibration: {},
  drizzle: {},
  empilement: { pose19, pose32, pose53, pose: "/stack/iris-pose.jpg", empilement: "/stack/iris-empilement.jpg" },
  couleurs: { R, G, B, bands, raw, neutral, balanced },
  debruitage: { avant, v35, v75 },
  etirement: { linear, soft, ghs },
  etoiles: { full, object },
  finition: { mask, detail, boost },
};

export async function mount(root: HTMLElement, signal: AbortSignal, principle: () => void, topic: ScienceTopic) {
  if (topic === "gradient" || topic === "deconvolution") throw new Error(topic);
  const lesson = lessons[topic];
  const steps: Step[] = lesson.steps;
  const images: Record<string, HTMLImageElement> = {};
  await Promise.all(
    Object.entries(sources[topic]).map(async ([name, src]) => {
      const im = new Image();
      im.src = src;
      await im.decode();
      images[name] = im;
    }),
  );
  const textures: Record<string, HTMLImageElement | HTMLCanvasElement> = { ...images };
  let relief: Relief[] = [];
  if (topic === "debruitage") {
    const [{ detailTexture }, { default: scales }] = await Promise.all([
      import("../noise/scene"),
      import("../noise/scales.json"),
    ]);
    relief = scales.relief;
    scales.bands.forEach((s, i) => {
      textures["band" + i] = detailTexture(s, i);
    });
  }
  if (signal.aborted) return;
  const ui = layout(
    root,
    `<div id="sci-plate">
   <div class="science-photo-header"><b id="sci-object"></b><span id="sci-origin"></span></div>
   <canvas id="sci-photo" width="640" height="432" role="img"></canvas><div id="sci-key"></div>
 </div>`,
  );
  const { el, text, setCut } = ui;
  const scene = figures(root, ui, topic, textures, relief);
  const photo = el("photo"),
    slider = el("slider"),
    options = el("selection");
  let step = steps[0],
    value = 0;
  text("about p", lesson.info);
  if (topic === "empilement") {
    const credit = document.createElement("a");
    credit.href = "https://creativecommons.org/licenses/by/4.0/";
    credit.dataset.wikiExternal = "";
    credit.textContent = "Arnaud de Villèle — NGC 7023 (nébuleuse de l'Iris) — CC BY 4.0";
    el("about p").append(" ", credit);
  }
  const comparison = steps.find((s) => "a" in s);
  if (comparison && "a" in comparison) {
    const { a, b, left, right } = comparison;
    const box = el("compare"),
      first = images[a],
      second = images[b];
    el("before").src = first.src;
    el("after").src = second.src;
    el("before").alt = left;
    el("after").alt = right;
    box.style.aspectRatio = first.width + "/" + first.height;
    box.style.maxWidth = Math.round((414 * first.width) / first.height) + "px";
    ui.compareImages(left, right, (v) => {
      pause(true);
      setCut(v);
    });
  }
  function draw() {
    scene.draw(step, value);
  }
  function setValue(n: number) {
    value = n;
    if (!options.hidden)
      Array.from(options.children).forEach((b, i) => b.setAttribute("aria-pressed", String(i === n)));
    else slider.value = String(n);
    draw();
  }
  function select(index: number) {
    step = steps[index];
    scene.reset();
    text("question", step.q);
    el("lesson").hidden = false;
    el("lesson").innerHTML = step.lesson;
    el("scene").hidden = !("param" in step);
    el("compare").hidden = !el("scene").hidden;
    el("settings").hidden = true;
    options.hidden = true;
    if ("a" in step) {
      text("caption", step.caption);
      setCut(48);
      return;
    }
    text("graphTag", step.graph);
    const rotate = scene.spatial.includes(step.mode);
    el("graph").classList.toggle("flat", !rotate);
    el("reset").hidden = !rotate;
    el("mesh").tabIndex = rotate ? 0 : -1;
    photo.classList.toggle("direct", ["flat", "zoom"].includes(step.mode));
    if (Array.isArray(step.param)) {
      options.hidden = false;
      options.replaceChildren(
        ...step.param.map((label, i) => {
          const b = document.createElement("button");
          b.type = "button";
          b.textContent = label;
          b.onclick = () => {
            pause(true);
            setValue(i);
          };
          return b;
        }),
      );
    } else {
      el("settings").hidden = false;
      text("param", step.param);
      slider.min = String(step.min);
      slider.max = String(step.max);
    }
    setValue(step.start);
  }
  function animate(_chapter: number, phase: number) {
    const u = Math.min(1, Math.max(0, (phase - 0.13) / 0.67)),
      ease = u * u * (3 - 2 * u);
    if ("a" in step) {
      setCut(80 - 66 * ease);
      return;
    }
    const n = Array.isArray(step.param)
      ? Math.min(step.param.length - 1, Math.floor((phase * step.param.length) / 0.92))
      : Math.round(step.min + (step.max - step.min) * ease);
    if (n !== value) setValue(n);
  }
  const { pause } = player(ui, signal, {
    chapters: steps.map((s) => s.name),
    select,
    animate,
    duration: steps.map(() => 9700),
    draw,
    principle,
  });
  slider.oninput = () => {
    pause(true);
    setValue(slider.valueAsNumber);
  };
  function moveMarker(e: PointerEvent) {
    if (!("param" in step)) return;
    const r = photo.getBoundingClientRect();
    const v = (100 * (e.clientX - r.left)) / r.width;
    const x = step.mode === "flat" ? Math.floor(v) + 1 : Math.round(v);
    setValue(Math.max(step.min, Math.min(x, step.max)));
  }
  photo.onpointerdown = (e) => {
    if (!photo.classList.contains("direct") || e.button !== 0) return;
    pause(true);
    photo.setPointerCapture(e.pointerId);
    moveMarker(e);
  };
  photo.onpointermove = (e) => {
    if (photo.hasPointerCapture(e.pointerId)) moveMarker(e);
  };
  function reset() {
    pause(true);
    scene.reset();
    draw();
  }
  el("reset").onclick = reset;
  rotation(
    el("mesh"),
    (dx, dy) => {
      pause(true);
      scene.turn(dx, dy);
      draw();
    },
    reset,
  );
  return { pause, draw };
}
