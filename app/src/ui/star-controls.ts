import { displayPercent } from "../i18n/session.ts";
export interface StarFinish { brightness: number; saturation: number }
export interface StarSettings {
  starsV2?: StarFinish | null;
  starsAmount: number;
  starsSize: number;
}

/** Les curseurs de réintégration modifient aussi l’aperçu, avant tout export. */
export function bindStarControls(root: HTMLElement, settings: StarSettings, preview: () => void): void {
  for (const [id, key] of [["stars-amount", "starsAmount"], ["stars-size", "starsSize"]] as const) {
    root.querySelector<HTMLInputElement>(`#${id}`)?.addEventListener("input", event => {
      const value = (event.currentTarget as HTMLInputElement).valueAsNumber;
      if (!Number.isFinite(value)) return;
      settings[key] = Math.max(0, Math.min(100, value));
      const output = root.querySelector(`output[for=${id}]`);
      if (output) output.textContent = displayPercent(settings[key]);
      preview();
    });
  }

  for (const key of ["brightness", "saturation"] as const) {
    const id = "stars-" + key;
    root.querySelector<HTMLInputElement>("#" + id)?.addEventListener("input", event => {
      const value = (event.currentTarget as HTMLInputElement).valueAsNumber;
      if (!Number.isFinite(value)) return;
      const next = { ...(settings.starsV2 ?? {brightness:100, saturation:100}) };
      next[key] = Math.max(0, Math.min(200, value));
      settings.starsV2 = next;
      const output = root.querySelector("output[for=" + id + "]");
      if (output) output.textContent = displayPercent(next[key]);
      preview();
    });
  }
}
