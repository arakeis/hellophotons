import type { HistoryLine } from "../types";

// Les réglages du formulaire ne contiennent que les options modifiables.
// La méthode et la version appliquées appartiennent à la recette.
export function appliedColor(history: readonly Pick<HistoryLine, "step" | "action" | "params">[]) {
  const entry = [...history].reverse().find(item => item.step === 4);
  if (entry?.action !== "applied") return null;
  const params = entry.params;
  if (params?.method !== "gaia") return "integrated";
  return params.responseProfile || params.gaiaSolar ? "gaia" : "legacy-gaia";
}

export function colorLabels(applied: ReturnType<typeof appliedColor>, integratedPreview: boolean) {
  if (integratedPreview) return ["Avant l’équilibrage", "Aperçu de l’équilibrage"];
  if (applied === "gaia" || applied === "legacy-gaia") return ["Avant l’étalonnage", "Après l’étalonnage Gaia"];
  return ["Avant l’équilibrage", "Après l’équilibrage"];
}
