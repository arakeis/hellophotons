/** Valeur d'affichage : les types TypeScript ne valident pas un JSON reçu. */
export function htmlNumber(value: unknown, fallback = 0, min = -Infinity, max = Infinity): number {
  return typeof value === "number" && Number.isFinite(value)
    ? Math.max(min, Math.min(max, value)) : fallback;
}
