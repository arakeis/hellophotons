import type { Identity } from "../types";
import catalogueData from "../../../crates/hp-analyze/src/filter-catalogue.json" with { type: "json" };
import rules from "../../../crates/hp-analyze/src/filter-rules.json" with { type: "json" };

export type FilterKind = "unknown" | "broadband" | "uv-ir" | "light-pollution" | "dual-band" | "multiband" | "none";
export interface FilterChoice { raw: string; name: string; kind: FilterKind; confirmed?: boolean }
export const filterKinds: FilterKind[] = ["unknown", "broadband", "uv-ir", "light-pollution", "dual-band", "multiband", "none"];
export const filterResolved = (kind: FilterKind) => kind !== "unknown" && kind !== "multiband";
export const normalizeFilter = (name: string) => name.toLowerCase().replaceAll("α", "a").replace(/[^\p{L}\p{N}]/gu, "");
export function classifyFilter(raw: string | null | undefined): FilterKind {
  const key = normalizeFilter(raw ?? "");
  const matches = matchFilters(raw ?? "");
  if (matches.length > 1) return "multiband";
  if (matches.length === 1) return matches[0].processingKind as FilterKind;
  return (Object.entries(rules).find(([, names]) => names.includes(key))?.[0] as FilterKind | undefined) ?? "unknown";
}
export function validFilterChoice(v: unknown): v is FilterChoice {
  if (!v || typeof v !== "object") return false;
  const c = v as FilterChoice;
  return typeof c.raw === "string" && typeof c.name === "string" && c.name.length <= 66 && c.raw.length <= 4096
    && (c.confirmed === undefined || typeof c.confirmed === "boolean") && filterKinds.includes(c.kind) && !/[\x00-\x1f\x7f]/.test(c.name);
}
export function filterChoice(raw: string | null | undefined): FilterChoice {
  const name = raw ?? "";
  return { raw: name, name, kind: classifyFilter(raw) };
}

export const filterCatalogue = catalogueData;
export function matchFilters(raw: string) {
  const key = normalizeFilter(raw);
  return filterCatalogue.filter(r => [`${r.manufacturer} ${r.model}`, ...r.aliases, ...r.aliases.map(a => `${r.manufacturer} ${a}`)]
    .some(a => normalizeFilter(a) === key));
}

/** Le choix du filtre ne transforme jamais une image mono en image couleur. */
export function applyFilterChoice(identity: Identity, choice: FilterChoice) {
  identity.filterChoice = { ...choice };
  if (identity.imageType !== "mono") identity.imageType = choice.kind === "dual-band" ? "biband" : "osc";
}

export function sameFilterChoice(a?: FilterChoice, b?: FilterChoice) {
  return a?.kind === b?.kind && a?.name === b?.name && a?.raw === b?.raw && a?.confirmed === b?.confirmed;
}
