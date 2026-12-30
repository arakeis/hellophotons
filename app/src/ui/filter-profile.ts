import { resolveBuiltIn, resolveFilter, type FilterChoice } from "./filter-model.ts";

/** Conserver la clé historique pour les anciens projets. Une correction
 * ne doit jamais emprunter le profil du montage précédent. */
export function profileKeys(
  camera: string | null | undefined,
  header: string | null | undefined,
  category: string,
  choice?: FilterChoice | null,
): string[] {
  const sensor = camera?.trim().toLowerCase();
  if (!sensor) return [];
  const raw = header?.trim().toLowerCase() ?? "";
  const legacy = "hp.color.response." + JSON.stringify([sensor, raw, category]);
  if (!choice?.snapshot && !choice?.record) return [legacy];
  const source = choice.raw.trim().toLowerCase();
  const setup = choice.record ? [choice.record.id, choice.record.revision] : [choice.name, choice.kind];
  const key = "hp.color.response.v2." + JSON.stringify([sensor, raw, source, category, ...setup]);
  // Les anciennes clés n’identifient pas un modèle sur un alias partagé.
  // Une clé v2 explicite, y compris « profil retiré », a toujours priorité.
  const resolved = resolveFilter(raw);
  if (!raw || source !== raw || resolved.status === "ambiguous") return [key];
  if (choice.record) {
    // Les fiches de la première version du catalogue portaient la révision 1.
    const original = resolveBuiltIn(raw);
    return original.status === "unique" &&
      original.ids[0] === choice.record.id &&
      choice.record.revision === 1 &&
      choice.snapshot?.definition?.origin !== "user"
      ? [key, legacy]
      : [key];
  }
  return !choice.confirmed && choice.snapshot?.status === "generic" && resolved.status === "generic"
    ? [key, legacy]
    : [key];
}

export function readProfile(storage: Pick<Storage, "getItem">, keys: string[]) {
  for (const key of keys) {
    const saved = storage.getItem(key);
    if (saved !== null) return JSON.parse(saved);
  }
  return null;
}
