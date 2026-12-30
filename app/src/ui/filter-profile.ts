import { sha256 } from "@noble/hashes/sha2.js";
import { bytesToHex } from "@noble/hashes/utils.js";
import { filterCatalogue, resolveBuiltIn, resolveFilter, sameFilterData, type Entry, type FilterChoice } from "./filter-model.ts";

const revisionPrefix = "hp.color.response.v2.";
const definitionPrefix = "hp.color.response.v3.";

// Une fiche peut porter 20 000 points. Garder une clé courte et indépendante
// de l'ordre des champs JSON, sans altérer l'ordre ni l'unité des mesures.
function fingerprint(definition: Entry) {
  const data = JSON.stringify(definition, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.keys(v).sort().map(k => [k, v[k]]))
      : v,
  );
  return bytesToHex(sha256(new TextEncoder().encode(data)));
}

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
  const fields = JSON.stringify([sensor, raw, source, category, ...setup]);
  let key = revisionPrefix + fields;
  const definition = choice.snapshot?.definition;
  if (definition) {
    const builtin = definition.origin === "built-in" && filterCatalogue.find(r => r.id === definition.id);
    if (!builtin || !sameFilterData(builtin, definition)) {
      key = definitionPrefix + fingerprint(definition) + "." + fields;
      // Une clé sans empreinte ne peut départager deux copies personnelles.
      // Seul le repli historique des modèles intégrés de première génération reste possible.
      if (!builtin || builtin.revision === definition.revision || definition.transmissionCurve != null) return [key];
    }
  }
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
    // Une révision intégrée archivée peut avoir une clé historique. Si la v2
    // l'avait déjà remplacée ou supprimée, ne jamais ressusciter ce profil.
    if (keys.length > 1 && key.startsWith(definitionPrefix)) {
      const fields = key.slice(key.indexOf(".", definitionPrefix.length) + 1);
      if (storage.getItem(revisionPrefix + fields) !== null) return null;
    }
  }
  return null;
}
