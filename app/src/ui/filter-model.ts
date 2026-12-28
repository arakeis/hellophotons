import type { Identity } from "../types";
import { invoke } from "../i18n/ipc.ts";
import catalogueData from "../../../crates/hp-analyze/src/filter-catalogue.json" with { type: "json" };
import rules from "../../../crates/hp-analyze/src/filter-rules.json" with { type: "json" };

export type FilterKind = "unknown" | "broadband" | "uv-ir" | "light-pollution" | "dual-band" | "multiband" | "none";
export interface FilterChoice {
  raw: string;
  name: string;
  kind: FilterKind;
  confirmed?: boolean;
  record?: { id: string; revision: number };
}
export const filterKinds: FilterKind[] = [
  "unknown",
  "broadband",
  "uv-ir",
  "light-pollution",
  "dual-band",
  "multiband",
  "none",
];
export const filterResolved = (kind: FilterKind) => kind !== "unknown" && kind !== "multiband";
// Même clé que hp_analyze::filter::normalize, y compris les largeurs décimales.
export const normalizeFilter = (name: string) =>
  name
    .toLowerCase()
    .replaceAll("α", "a")
    .replace(/[^\p{L}\p{N}]/gu, (ch, i, s) =>
      (ch === "." || ch === ",") && /[0-9]/.test(s[i - 1]) && /[0-9]/.test(s[i + 1]) ? "." : "",
    );
export const filterCatalogue = catalogueData;
export const physicalKinds = [
  "unknown",
  "broadband",
  "uv-ir",
  "light-pollution",
  "single",
  "dual",
  "tri",
  "quad",
  "multi",
] as const;
export type Physical = (typeof physicalKinds)[number];
export interface PersonalFields {
  manufacturer: string;
  model: string;
  physicalKind: Physical;
  aliases: string[];
}
export interface Personal extends PersonalFields {
  id: string;
  revision: number;
  origin: "user";
  processingKind: FilterKind;
}
export type Entry = (typeof catalogueData)[number] | Personal;
export function isPersonal(r: Entry): r is Personal {
  return r.origin === "user";
}
export const title = (r: { manufacturer: string; model: string }) =>
  [r.manufacturer, r.model].filter(Boolean).join(" ");
type Resolution = {
  status: "unknown" | "absent" | "composition" | "generic" | "unique" | "ambiguous";
  ids: string[];
  kind: FilterKind;
};
interface Library {
  token: string;
  records: Personal[];
  index: Record<string, Resolution>;
  readOnly: boolean;
  recovered: boolean;
}
export type Change =
  | ({ action: "save"; id?: string; shared: boolean } & PersonalFields)
  | { action: "delete"; id: string };
export let library: Library = { token: "", records: [], index: {}, readOnly: true, recovered: false };
export const entries = (): Entry[] => [...library.records, ...filterCatalogue];
export async function loadFilters() {
  try {
    library = await invoke<Library>("filter_library");
  } catch {
    library.readOnly = true;
  }
}
export async function changeFilter(change: Change) {
  library = await invoke<Library>("change_filter", { token: library.token, change });
}

// La table exacte vient du moteur. Le repli sans IPC ne voit que les données embarquées.
export function resolveFilter(raw?: string | null): Resolution {
  if (!raw?.trim()) return { status: "absent", ids: [], kind: "unknown" };
  const key = normalizeFilter(raw);
  if (Object.hasOwn(library.index, key)) return library.index[key];
  const unknown: Resolution = { status: "unknown", ids: [], kind: "unknown" };
  if (library.token) return unknown;
  if (["sho", "hoo"].includes(key)) return { ...unknown, status: "composition" };
  const matches = filterCatalogue.filter((r) =>
    [
      title(r),
      ...r.aliases,
      ...r.aliases
        .filter((a) => !normalizeFilter(a).startsWith(normalizeFilter(r.manufacturer)))
        .map((a) => r.manufacturer + " " + a),
    ].some((a) => normalizeFilter(a) === key),
  );
  const ids = matches.map((r) => r.id);
  if (ids.length > 1) return { status: "ambiguous", ids, kind: "multiband" };
  if (ids.length === 1) return { status: "unique", ids, kind: matches[0].processingKind as FilterKind };
  const kind = Object.entries(rules).find(([, names]) => names.includes(key))?.[0] as FilterKind | undefined;
  return kind ? { status: "generic", ids, kind } : unknown;
}

export const classifyFilter = (raw?: string | null) => resolveFilter(raw).kind;
export function matchFilters(raw: string) {
  const { ids } = resolveFilter(raw);
  return entries().filter((r) => ids.includes(r.id));
}

export function validFilterChoice(v: unknown): v is FilterChoice {
  if (!v || typeof v !== "object") return false;
  const c = v as FilterChoice;
  return (
    typeof c.raw === "string" &&
    typeof c.name === "string" &&
    c.name.length <= 66 &&
    c.raw.length <= 4096 &&
    (c.record === undefined ||
      (!!c.record &&
        typeof c.record.id === "string" &&
        /^[a-z0-9-]{1,100}$/.test(c.record.id) &&
        Number.isInteger(c.record.revision) &&
        c.record.revision > 0 &&
        c.record.revision <= 0xffffffff)) &&
    (c.confirmed === undefined || typeof c.confirmed === "boolean") &&
    filterKinds.includes(c.kind) &&
    !/[\x00-\x1f\x7f]/.test(c.name)
  );
}
export function filterChoice(raw: string | null | undefined): FilterChoice {
  const name = raw ?? "";
  return { raw: name, name, kind: classifyFilter(raw) };
}

export function selectFilter(raw: string, r: Entry): FilterChoice {
  return {
    raw,
    name: title(r),
    kind: r.processingKind as FilterKind,
    confirmed: true,
    record: { id: r.id, revision: r.revision },
  };
}

/** Le choix du filtre ne transforme jamais une image mono en image couleur. */
export function applyFilterChoice(identity: Identity, choice: FilterChoice) {
  identity.filterChoice = { ...choice };
  if (identity.imageType !== "mono") identity.imageType = choice.kind === "dual-band" ? "biband" : "osc";
}

export function sameFilterChoice(a?: FilterChoice, b?: FilterChoice) {
  return (
    a?.kind === b?.kind &&
    a?.name === b?.name &&
    a?.raw === b?.raw &&
    a?.confirmed === b?.confirmed &&
    a?.record?.id === b?.record?.id &&
    a?.record?.revision === b?.record?.revision
  );
}
