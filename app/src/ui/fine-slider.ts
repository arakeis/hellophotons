import { escapeHtml, t } from "../i18n/session.ts";

/** Boutons liés à un curseur natif. Le curseur reste la seule source des événements input. */
export function fineSliderButtons(key: string, label: string, step: string, value: string, disabled: boolean): string {
  const button = (direction: -1 | 1) => {
    const title = escapeHtml(t(direction < 0 ? "steps.fineSlider.decrease" : "steps.fineSlider.increase", { label, step }));
    return `<button type="button" data-step="${direction}" aria-controls="g-${key}" aria-label="${title}" title="${title}" ${disabled ? "disabled" : ""}>${direction < 0 ? "−" : "+"}</button>`;
  };
  return `<div class="fine-buttons">${button(-1)}<output id="o-${key}" for="g-${key}">${value}</output>${button(1)}</div>`;
}

export function bindFineSlider(input: HTMLInputElement, signal: AbortSignal): void {
  const row = input.closest<HTMLElement>(".fine-slider")!;
  const minus = row.querySelector<HTMLButtonElement>('[data-step="-1"]')!;
  const plus = row.querySelector<HTMLButtonElement>('[data-step="1"]')!;
  const sync = () => {
    const min = Number(input.min), max = Number(input.max), value = input.valueAsNumber;
    minus.disabled = input.disabled || value <= min;
    plus.disabled = input.disabled || value >= max;
    row.style.setProperty("--progress", (100 * (value - min) / (max - min)) + "%");
  };
  sync();
  input.addEventListener("input", sync, { signal });

  for (const button of [minus, plus]) {
    const move = () => {
      if (button.disabled || input.disabled || !input.isConnected || signal.aborted) return;
      const before = input.value;
      if (button === minus) input.stepDown();
      else input.stepUp();
      if (input.value !== before) input.dispatchEvent(new Event("input", { bubbles: true }));
    };
    let repeated = false;
    let timer = 0;
    const stop = () => window.clearTimeout(timer);
    const repeat = () => {
      if (!input.isConnected || button.disabled || signal.aborted) return;
      repeated = true;
      move();
      timer = window.setTimeout(repeat, 105);
    };
    button.addEventListener("pointerdown", (event) => {
      if (event.button !== 0 || !event.isPrimary) return;
      stop();
      repeated = false;
      button.setPointerCapture(event.pointerId);
      timer = window.setTimeout(repeat, 390);
    }, { signal });
    for (const name of ["pointerup", "pointercancel", "lostpointercapture"]) {
      button.addEventListener(name, stop, { signal });
    }
    button.addEventListener("click", event => {
      // Un clic clavier reste actif après un appui long interrompu.
      if (!repeated || event.detail === 0) move();
      repeated = false;
    }, { signal });
    button.addEventListener("contextmenu", event => event.preventDefault(), { signal });
    window.addEventListener("blur", stop, { signal });
    document.addEventListener("visibilitychange", stop, { signal });
    signal.addEventListener("abort", stop, { once: true });
  }
}
