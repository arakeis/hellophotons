import { t, displayPercent } from "../../i18n/session";
import { observeNoisePreview, type Comparison } from "./preview";
import { zones } from "./geometry";
import { mountComparison } from "./compare";
import before from "./avant.png";
import soft from "./v35.png";
import strong from "./v75.png";
import "./lesson.css";

const presets = ["sky", "filament", "star"] as const;
type Zone = typeof presets[number] | "custom";
const hints = {
  sky: "wiki.noise.skyHint", filament: "wiki.noise.wispHint", star: "wiki.noise.starHint", custom: "wiki.noise.inspect",
} as const;

async function example() {
  return Promise.all([before, soft, strong].map(async url => {
    const photo = new Image();
    photo.src = url;
    await photo.decode();
    return photo;
  }));
}

export function mountLesson(host: HTMLElement, signal: AbortSignal) {
  host.innerHTML = `<section class="noise-guide">
    <div class="noise-controls noise-source">
      <button type="button" data-mine hidden>${t("wiki.noise.mine")}</button>
      <button type="button" data-example>${t("wiki.noise.sample")}</button>
      <button type="button" data-film></button>
    </div>
    <p class="noise-message" role="status" hidden></p>
    <div class="noise-still" hidden>
      <div class="noise-view"></div>
      <div class="noise-controls noise-target">
        ${presets.map(id => `<button type="button" data-zone="${id}">${t(`wiki.noise.${id}`)}</button>`).join("")}
        <button type="button" data-pick>${t("wiki.noise.patch")}</button>
      </div>
      <p class="noise-hint" aria-live="polite"></p>
      <div class="noise-controls noise-options">
        <div class="noise-measure" hidden><span>${t("wiki.noise.variation")}</span><strong></strong></div>
        <div class="noise-power" role="group" aria-label="${t("wiki.noise.levels")}">
          <button type="button">${displayPercent(35)}</button>
          <button type="button">${displayPercent(75)}</button>
          <button type="button">${displayPercent(35)} ↔ ${displayPercent(75)}</button>
        </div>
        <button type="button" data-boost title="${t("wiki.noise.boostHint")}"></button>
      </div>
    </div>
    <div class="noise-film" hidden></div>
    <details>
      <summary>${t("wiki.noise.why")}</summary>
      <p>${t("wiki.noise.how")}</p>
      <p data-estimate>${t("wiki.noise.estimate")}</p>
      <div data-method><p>${t("wiki.noise.origin")}</p><p>${t("wiki.noise.explain")}</p></div>
    </details>
  </section>`;
  const get = <T extends HTMLElement = HTMLElement>(q: string) => host.querySelector<T>(q)!;
  const still = get(".noise-still"), film = get(".noise-film"), status = get(".noise-message");
  const mine = get("[data-mine]"), sample = get<HTMLButtonElement>("[data-example]");
  const animate = get("[data-film]"), boost = get("[data-boost]"), pick = get("[data-pick]");
  const hint = get(".noise-hint");
  const choices = [...host.querySelectorAll<HTMLButtonElement>("[data-zone]")];
  const strengths = [...host.querySelectorAll<HTMLButtonElement>(".noise-power button")];
  const viewer = mountComparison(get(".noise-view"));
  let pair: Comparison | null = null;
  let zone: Zone = "sky", level = 1, enhanced = true;
  let mode: "mine" | "sample" | "film" = "sample";
  let photos: Promise<HTMLImageElement[]> | undefined;
  let player: ReturnType<typeof import("./player").mountPlayer> | undefined;
  let revision = 0, interacted = false, picking = false;
  const pressed = (el: HTMLElement, state: boolean) => el.setAttribute("aria-pressed", String(state));

  function controls() {
    choices.forEach(button => pressed(button, button.dataset.zone === zone && !picking));
    strengths.forEach((button, i) => pressed(button, i === level));
    pressed(pick, picking);
    pressed(boost, enhanced);
    const local = mode === "mine";
    const change = !picking && (local ? zone === "sky" : zone !== "custom") ? viewer.change : null;
    const measure = get(".noise-measure");
    measure.hidden = change === null;
    if (change !== null) {
      const sign = change < 0 ? "−" : change > 0 ? "+" : "";
      get(".noise-measure strong").textContent = sign + displayPercent(Math.abs(change));
    }
    boost.textContent = t("wiki.noise.boost", {gain: String(viewer.gain)});
    choices[0].textContent = t(local ? "wiki.noise.quiet" : "wiki.noise.sky");
    hint.textContent = t(picking ? "wiki.noise.place" : hints[zone]);
  }

  async function render(reset = false) {
    const id = ++revision;
    const valid = () => !signal.aborted && id === revision;
    player?.stop();
    const local = mode === "mine" && pair;
    const motion = mode === "film";
    mine.hidden = !pair;
    sample.disabled = !pair && !motion;
    pressed(mine, !!local);
    pressed(sample, !local);
    sample.textContent = motion ? t("wiki.noise.sample") + " · HelloPhotons" : t("wiki.noise.sample");
    pressed(animate, motion);
    animate.textContent = t(motion ? "wiki.noise.back" : "wiki.noise.animate");
    get("[data-method]").hidden = !!local;
    get("[data-estimate]").textContent = t(local ? "wiki.noise.estimate" : "wiki.noise.exampleEstimate");
    get(".noise-power").hidden = !!local;
    choices.forEach(button => button.hidden = !!local);
    if (reset) {
      picking = false;
      viewer.select(false);
      zone = local ? "custom" : "sky";
      enhanced = !local;
      level = 1;
    }
    status.hidden = true;
    try {
      if (local) {
        viewer.show([local.before, local.after], [t("steps.comparison.before"), t("steps.comparison.after")],
          null, false);
        enhanced = viewer.hasPatch;
        zone = enhanced ? "sky" : "custom";
        choices[0].hidden = !viewer.hasPatch;
      } else {
        if (reset || motion) {
          status.hidden = false;
          status.textContent = t("wiki.noise.loading");
          film.hidden = still.hidden = true;
        }
        const images = await (photos ??= example());
        if (!valid()) return;
        if (motion) {
          if (!player) {
            const { mountPlayer } = await import("./player");
            if (!valid()) return;
            player = mountPlayer(film, images, signal);
          }
        } else {
          const left = level === 2 ? 1 : 0;
          const right = level === 0 ? 1 : 2;
          viewer.show([images[left], images[right]],
            [left ? displayPercent(35) : t("steps.comparison.before"), displayPercent(right === 1 ? 35 : 75)],
            zone === "custom" ? viewer.center : zones[zone], enhanced, left ? images[0] : undefined);
        }
      }
      // La mesure et le gain dépendent des pixels chargés par viewer.show.
      controls();
      status.hidden = true;
      film.hidden = !motion;
      still.hidden = motion;
      if (motion) player?.start();
    } catch {
      if (!valid()) return;
      film.hidden = still.hidden = true;
      status.hidden = false;
      status.textContent = t("wiki.noise.unavailable");
      photos = undefined;
    }
  }

  function switchTo(next: typeof mode) {
    if (mode === next) return;
    const reset = mode === "mine" || next === "mine";
    if (picking) { picking = false; viewer.select(false) }
    mode = next;
    void render(reset);
  }
  mine.onclick = () => switchTo("mine");
  sample.onclick = () => switchTo("sample");
  animate.onclick = () => switchTo(mode === "film" ? "sample" : "film");
  choices.forEach((button, i) => button.onclick = () => {
    picking = false;
    viewer.select(false);
    zone = presets[i];
    if (mode === "mine") {
      enhanced = true;
      viewer.restorePatch();
    } else viewer.boost(enhanced, zones[zone]);
    controls();
  });
  strengths.forEach((button, i) => button.onclick = () => { level = i; void render() });
  pick.onclick = () => {
    picking = !picking;
    viewer.select(picking);
    controls();
  };
  viewer.events.addEventListener("manual", () => {
    enhanced = false;
    zone = "custom";
    controls();
  });
  viewer.events.addEventListener("picked", () => {
    if (mode === "mine" && zone === "sky") {
      picking = false;
      controls();
      return;
    }
    zone = "custom";
    picking = false;
    controls();
  });
  boost.onclick = () => {
    enhanced = !enhanced;
    viewer.boost(enhanced);
    controls();
  };
  host.querySelector("section")!.addEventListener("pointerdown", () => interacted = true, {once:true});
  host.querySelector("section")!.addEventListener("keydown", () => interacted = true, {once:true});
  observeNoisePreview(signal, value => {
    pair = value;
    mine.hidden = !pair;
    sample.disabled = !pair && mode !== "film";
    if (mode === "mine" || !interacted) {
      mode = pair ? "mine" : "sample";
      void render(true);
    }
  });
}
