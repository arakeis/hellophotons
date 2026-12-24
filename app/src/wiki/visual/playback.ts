import { t } from "../../i18n/session";
import "./visual.css";

export async function loadPhotos(urls: string[]) {
  return Promise.all(
    urls.map(async (src) => {
      const photo = new Image();
      photo.src = src;
      await photo.decode();
      return photo;
    }),
  );
}

// Une lecture volontaire. Changer d'onglet détruit le lecteur et ses écouteurs.
export function playback(
  button: HTMLButtonElement,
  signal: AbortSignal,
  render: (phase: number) => void,
  caption: (done: boolean, reduced: boolean) => string,
  duration: number,
) {
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let phase = 0,
    frame = 0,
    stamp = 0;
  function refresh() {
    button.textContent = frame
      ? t("wiki.noise.pause")
      : phase > 0 && phase < 1
        ? t("wiki.noise.resume")
        : caption(phase === 1, reduced.matches);
  }
  function stop() {
    cancelAnimationFrame(frame);
    frame = 0;
    refresh();
  }
  function reset() {
    phase = 0;
    stop();
  }
  function tick(now: number) {
    phase = Math.min(1, phase + Math.max(0, now - stamp) / duration);
    stamp = now;
    render(phase);
    if (phase === 1) stop();
    else frame = requestAnimationFrame(tick);
  }
  button.onclick = () => {
    if (frame) return stop();
    if (phase === 1 || reduced.matches) {
      phase = phase === 1 ? 0 : 1;
      render(phase);
      refresh();
      return;
    }
    stamp = performance.now();
    frame = requestAnimationFrame(tick);
    refresh();
  };
  document.addEventListener(
    "visibilitychange",
    () => {
      if (document.hidden) stop();
    },
    { signal },
  );
  reduced.addEventListener(
    "change",
    () => {
      reset();
      render(0);
    },
    { signal },
  );
  signal.addEventListener("abort", stop, { once: true });
  refresh();
  return reset;
}
