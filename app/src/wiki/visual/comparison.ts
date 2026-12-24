import { t, display } from "../../i18n/session";
import { bindDivider, divider, dragDivider, position } from "../../ui/comparison";
import { loadPhotos, playback } from "./playback";
import type { ComparisonGuide } from "./guides";
import red from "./R.webp";
import blue from "./B.webp";
import green from "./G.webp";
import raw from "./raw.webp";
import bands from "./bands.webp";
import model from "./model.webp";
import fixed from "./fixed.webp";
import linear from "./linear.webp";
import soft from "./soft.webp";
import stretched from "./ghs.webp";
import detail from "./detail.webp";
import mask from "./mask.webp";
import enhanced from "./boost.webp";
import originalBins from "./linear.json";
import softBins from "./soft.json";
import stretchedBins from "./ghs.json";
import "./comparison.css";

interface View {
  url: string;
  label: string;
  hint: string;
  bins?: number[];
}
interface Guide {
  left: string;
  label: string;
  views: View[];
  more: string;
}
function sample(guide: ComparisonGuide): Guide {
  const before = t("steps.comparison.before");
  switch (guide) {
    case "channels":
      return {
        left: green,
        label: t("wiki.demo.green"),
        more: t("wiki.demo.correlation"),
        views: [
          { url: red, label: t("wiki.demo.red"), hint: t("wiki.demo.redHint") },
          { url: blue, label: t("wiki.demo.blue"), hint: t("wiki.demo.blueHint") },
          { url: bands, label: t("wiki.demo.rgb"), hint: t("wiki.demo.rgbHint") },
        ],
      };
    case "stretch":
      return {
        left: linear,
        label: t("wiki.demo.linear"),
        more: t("wiki.demo.histHint"),
        views: [
          {
            url: stretched,
            label: "GHS · " + display.number(6.25),
            hint: t("wiki.demo.stretchHint"),
            bins: stretchedBins,
          },
          { url: soft, label: "GHS · " + display.number(5.2), hint: t("wiki.demo.stretchHint"), bins: softBins },
        ],
      };
    case "gradient":
      return {
        left: raw,
        label: before,
        more: t("wiki.demo.gradientInfo"),
        views: [
          { url: fixed, label: t("wiki.demo.fixed"), hint: t("wiki.demo.fixedHint") },
          { url: model, label: t("wiki.demo.model"), hint: t("wiki.demo.modelHint") },
        ],
      };
    case "boost":
      return {
        left: detail,
        label: before,
        more: t("wiki.demo.boostInfo"),
        views: [
          { url: enhanced, label: t("wiki.demo.detail"), hint: t("wiki.demo.detailHint") },
          { url: mask, label: t("wiki.demo.mask"), hint: t("wiki.demo.maskHint") },
        ],
      };
  }
}

// Même échelle logarithmique pour le pic linéaire et les deux étirements.
function histogram(bins: number[], left: string, right: string) {
  const curve = (values: number[], color: string) => {
    const points = values
      .map((n, i) => `${i * 4 + 2},${62 - (58 * Math.log1p(n)) / Math.log1p(840 * 420)}`)
      .join(" ");
    return `<polygon fill="${color}" fill-opacity=".2" points="0,62 ${points} 512,62"/>
   <polyline fill="none" stroke="${color}" stroke-width="1.6" points="${points}"/>`;
  };
  return `<div class="demo-hist"><div><span>${left}</span><span>${right}</span></div>
 <svg role="img" aria-label="${t("wiki.demo.histogram")}" viewBox="0 0 512 64" preserveAspectRatio="none">
 ${curve(bins, "#8fc9ff")}${curve(originalBins, "#ffd084")}</svg></div>`;
}

export async function mountComparison(host: HTMLElement, signal: AbortSignal, guide: ComparisonGuide) {
  const { left, label, views, more } = sample(guide);
  const [base, ...images] = await loadPhotos([left, ...views.map((v) => v.url)]);
  if (signal.aborted) return;
  host.innerHTML = `<section class="visual-guide demo-guide">
   <div class="guide-row"><h3>${t(`wiki.demo.${guide}`)}</h3><span>${t("wiki.noise.sample")}</span></div>
   <div class="demo-field">${divider()}</div>
   <div class="demo-tools">${views.map((v) => `<button type="button" aria-pressed="false"><img src="${v.url}" alt="">${v.label}</button>`).join("")}
     <button class="btn ghost" type="button"></button>
   </div>
   <p role="status"></p><div class="demo-plot"></div>
   <details><summary>${t(guide === "channels" ? "wiki.demo.measure" : "wiki.demo.settings")}</summary><p>${more}</p></details>
 </section>`;
  const field = host.querySelector<HTMLElement>(".demo-field")!;
  const split = field.querySelector<HTMLElement>(".split")!;
  const [leftTag, rightTag] = split.querySelectorAll("b");
  const buttons = host.querySelectorAll<HTMLButtonElement>(".demo-tools [aria-pressed]");
  const play = host.querySelector<HTMLButtonElement>(".demo-tools .btn")!;
  const plot = host.querySelector<HTMLElement>(".demo-plot")!;
  const status = host.querySelector<HTMLElement>("[role=status]")!;
  field.prepend(base, ...images);
  base.alt = leftTag.textContent = label;
  split.setAttribute("aria-label", t("wiki.demo.drag"));
  let fraction = 0.5;
  function move(value: number) {
    fraction = position(split, value);
    field.style.setProperty("--fraction", fraction * 100 + "%");
  }
  // Balayage sur demande. Le glisser ou une touche redonne immédiatement la main.
  let start = 0.5;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const reset = playback(
    play,
    signal,
    (phase) => {
      if (reduced.matches) {
        move(phase ? 0 : 1);
        return;
      }
      if (phase === 0) {
        move(start);
        return;
      }
      const ease = (v: number) => (1 - Math.cos(v * Math.PI)) / 2;
      move(phase < 0.31 ? start + (1 - start) * ease(phase / 0.31) : 1 - ease((phase - 0.31) / 0.69));
    },
    (done, staticMode) => t(staticMode ? "wiki.demo.swap" : done ? "wiki.demo.restore" : "wiki.demo.sweep"),
    3800,
  );
  function manual(value: number) {
    reset();
    move(value);
    start = fraction;
  }
  bindDivider(split, () => fraction, manual);
  dragDivider(field, split, manual);
  function select(index: number) {
    const view = views[index];
    images.forEach((photo, i) => {
      photo.hidden = i !== index;
      photo.alt = views[i].label;
      buttons[i].setAttribute("aria-pressed", String(index === i));
    });
    rightTag.textContent = view.label;
    status.textContent = view.hint;
    plot.innerHTML = view.bins ? histogram(view.bins, label, view.label) : "";
    manual(guide === "stretch" ? 0.36 : guide === "gradient" && index === 0 ? 0.78 : guide === "channels" ? 0.4 : 0.5);
  }
  buttons.forEach((button, i) => (button.onclick = () => select(i)));
  select(0);
}
