const numeric = new Set(["step", "strength", "intensity", "protection", "stars", "details", "smoothing", "b", "lp", "hp", "target", "black", "sp", "stretch", "level", "x", "y", "width", "height", "rotate", "radius", "axisRatio", "angle", "power", "maxPower", "soft", "contrast", "saturation", "filaments", "broad", "colorProtection", "diffuse"]);
const engines = new Set(["bxt", "integrated", "nxt", "graxpert", "sxt", "starnet"]);

/** Un brouillon importé traverse les mêmes frontières de type que les contrôles.
 * Les textes (noms de caméra, profils) restent des textes, jamais des nombres
 * interpolés dans un attribut HTML. */
export function validSavedDraft(value: unknown): boolean {
  if (!value || typeof value !== "object") return false;
  const draft = value as Record<string, unknown>;
  const bxt = draft.bxt as Record<string, unknown> | null;
  if (!Number.isInteger(draft.step) || Number(draft.step) < 1 || Number(draft.step) > 12
    || !Array.isArray(draft.noiseDrafts) || !Array.isArray(draft.dustEdits)
    || !bxt || bxt.engine !== "bxt" || typeof bxt.stars !== "number" || typeof bxt.details !== "number"
    || !draft.opticsOptions || !draft.colorVariants || !draft.graxpertSettings) return false;
  let count = 0;
  const visit = (item: unknown, key: string, depth: number): boolean => {
    if (++count > 100000 || depth > 30) return false;
    if (item === null || item === undefined) return true;
    if (typeof item === "number") return Number.isFinite(item);
    if (key === "engine" && typeof item === "string") return engines.has(item);
    if (numeric.has(key) && typeof item !== "number" && typeof item !== "object") {
      // `diffuse` est aussi un choix booléen dans la sélection des poussières.
      if (key === "diffuse" && typeof item === "boolean") return true;
      return false;
    }
    if (typeof item === "string") return item.length <= 100000;
    if (typeof item === "boolean") return true;
    if (Array.isArray(item)) {
      if (key === "zones" && item.some(zone => !zone || typeof zone !== "object" || typeof zone.id !== "number" || !Number.isSafeInteger(zone.id))) return false;
      return item.length <= 10000 && item.every(entry => visit(entry, "", depth + 1));
    }
    if (typeof item === "object") return Object.entries(item).every(([name, entry]) =>
      name !== "__proto__" && name !== "prototype" && name !== "constructor" && visit(entry, name, depth + 1));
    return false;
  };
  return visit(draft, "", 0);
}
