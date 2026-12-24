import { t } from "../i18n/session.ts";
// Même séparation dans le canevas de traitement et dans les aperçus d’empilement.
export function divider(main = false) {
  const side = (title: string, id: string) => `<span><b ${main ? `id="${id}"` : ""}>${title}</b></span>`;
  return `<div class="split" ${main ? 'id="split" hidden' : ""} role="slider" tabindex="0"
    aria-label="${t("steps.comparison.beforeAndAfterDividerPosition")}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="50">
    ${side(t("steps.comparison.before"), "lblBefore")}${side(t("steps.comparison.after"), "lblAfter")}<i class="knob" aria-hidden="true">⇔</i></div>`;
}

export function position(el: HTMLElement, value: number) {
  const x = Math.min(1, Math.max(0, value));
  el.setAttribute("aria-valuenow", String(Math.round(x * 100)));
  el.style.left = x * 100 + "%";
  return x;
}

export function bindDivider(el: HTMLElement, current: () => number | null, move: (v: number) => void) {
  el.addEventListener("keydown", (event) => {
    const x = current();
    if (x == null) return;
    const keys: Record<string, number> = {
      ArrowLeft: x - 0.02,
      ArrowDown: x - 0.02,
      ArrowRight: x + 0.02,
      ArrowUp: x + 0.02,
      Home: 0,
      End: 1,
    };
    if (!Object.hasOwn(keys, event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    move(keys[event.key]);
  });
}

/** La séparation reste dans la fenêtre pendant le zoom sur le même point des deux images. */
export function bindComparison(box: HTMLElement) {
  const view = box.matches("[data-viewport]") ? box : box.querySelector<HTMLElement>("[data-viewport]")!;
  const split = view.querySelector<HTMLElement>(".split")!;
  const toggle = box.querySelector<HTMLButtonElement>("[data-comparison]")!;
  let fraction = box.hasAttribute("data-detail") ? 0.32 : 0.5;
  const move = (v: number) => {
    fraction = position(split, v);
    view.style.setProperty("--split", fraction * 100 + "%");
  };
  move(fraction);
  bindDivider(split, () => fraction, move);
  dragDivider(view, split, move);
  toggle.onclick = () => {
    split.hidden = !split.hidden;
    toggle.setAttribute("aria-pressed", String(!split.hidden));
    view.style.setProperty("--split", split.hidden ? "0%" : fraction * 100 + "%");
    if (split.hidden) toggle.focus({ preventScroll: true });
  };
  const scales = box.querySelectorAll<HTMLButtonElement>("button[data-scale]");
  for (const control of scales) {
    control.onclick = () => {
      view.dataset.scale = control.dataset.scale;
      for (const el of scales) el.setAttribute("aria-pressed", String(el === control));
    };
  }
}

export function dragDivider(view: HTMLElement, split: HTMLElement, move: (v: number) => void) {
  const slide = (ev: PointerEvent) => move((ev.clientX - view.getBoundingClientRect().left) / view.clientWidth);
  view.onpointerdown = (ev) => {
    if (split.hidden || ev.button !== 0 || (ev.target as Element).closest("button")) return;
    ev.preventDefault();
    view.setPointerCapture(ev.pointerId);
    split.focus({ preventScroll: true });
    slide(ev);
  };
  view.onpointermove = (ev) => {
    if (view.hasPointerCapture(ev.pointerId)) slide(ev);
  };
}
