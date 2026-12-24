import { t } from "../../i18n/session";
import { chapterAt, duration, stills } from "./geometry";
import { createScene } from "./scene";

/** Les temps commandent la lecture d'un exemple déjà calculé. */
export function mountPlayer(host: HTMLElement, photos: HTMLImageElement[], signal: AbortSignal) {
  const chapters = [t("wiki.noise.layers"), t("wiki.noise.reduce"), t("wiki.noise.compare")];
  const hints = [t("wiki.noise.layerHint"), t("wiki.noise.reduceHint"), t("wiki.noise.checkHint")];
  host.innerHTML = `
    <canvas role="img"></canvas>
    <div class="noise-controls">
      <button type="button" class="noise-play"></button>
      ${chapters.map(title => `<button type="button" data-part>${title}</button>`).join("")}
    </div>
    <p aria-live="polite"></p>`;
  const canvas = host.querySelector("canvas")!;
  const paint = createScene(canvas, photos);
  const play = host.querySelector("button")!;
  const parts = host.querySelectorAll<HTMLButtonElement>("[data-part]");
  const preference = matchMedia("(prefers-reduced-motion: reduce)");
  let clock = 0, last = 0, request = 0;

  function labels() {
    const part = chapterAt(clock);
    const label = preference.matches ? (part === 2 ? "review" : "next")
      : request ? "pause" : clock >= duration ? "replay" : clock ? "resume" : "play";
    play.textContent = t(`wiki.noise.${label}`);
    parts.forEach((button, i) => button.setAttribute("aria-pressed", String(part === i)));
    canvas.setAttribute("aria-label", hints[part]);
    host.querySelector("p")!.textContent = hints[part];
  }
  function stop() {
    cancelAnimationFrame(request);
    request = 0;
    labels();
  }
  function select(index: number) {
    clock = index ? stills[index] : 0;
    stop();
    paint(stills[index]);
  }
  function tick(now: number) {
    const old = chapterAt(clock);
    clock = Math.min(duration, clock + Math.max(0, Math.min(.075, (now - last) / 1000)));
    last = now;
    paint(clock);
    if (clock === duration) return stop();
    if (old !== chapterAt(clock)) labels();
    request = requestAnimationFrame(tick);
  }
  play.onclick = () => {
    if (preference.matches) return select((chapterAt(clock) + 1) % parts.length);
    if (request) return stop();
    if (clock === duration) clock = 0;
    last = performance.now();
    request = requestAnimationFrame(tick);
    labels();
  };
  parts.forEach((button, i) => button.onclick = () => select(i));
  const observer = new ResizeObserver(() => paint(clock || stills[0]));
  observer.observe(canvas);
  preference.addEventListener("change", () => select(chapterAt(clock)), { signal });
  document.addEventListener("visibilitychange", () => { if (document.hidden) stop() }, { signal });
  signal.addEventListener("abort", () => { cancelAnimationFrame(request); observer.disconnect() }, { once: true });
  select(0);
  return { stop, start() {
    if (!preference.matches && !request) play.click();
  }};
}
