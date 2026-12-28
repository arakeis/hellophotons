import type { GhsParams } from "./stretch-form.ts";

export type StretchKey = "stretch" | "sp" | "black" | "b" | "lp" | "hp";

export function stretchValue(p: GhsParams, key: StretchKey): number {
  return key === "stretch" || key === "sp" || key === "black" ? p.channels[0][key] : p[key];
}

/**
 * Le moteur propose des valeurs plus précises que les graduations HTML.
 * Compter les pas depuis la graduation initiale et conserver le reste exact.
 * Un canal déjà à zéro ne doit pas dériver lors d’un aller-retour.
 */
export function adjustStretch(p: GhsParams, origin: GhsParams, key: StretchKey, position: number,
  min: number, max: number, step: number): void {
  const start = stretchValue(origin, key);
  const ticks = Math.round((position - min) / step) - Math.round((start - min) / step);
  const value = ticks === 0 ? start : position <= min ? min : position >= max ? max
    : Math.max(min, Math.min(max, start + ticks * step));
  if (key === "black") {
    const delta = value - start;
    p.channels.forEach((channel, i) => {
      channel.black = Math.max(0, Math.min(.99, origin.channels[i].black + delta));
    });
  } else if (key === "stretch" || key === "sp") {
    p.channels.forEach((channel, i) => { channel[key] = ticks === 0 ? origin.channels[i][key] : value; });
  } else {
    p[key] = value;
  }
}
