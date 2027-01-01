import { validSpectrum, type Spectrum } from "./filter-spectrum.ts";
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
  snapshot?: {
    version: 1;
    source: "metadata" | "selection" | "manual";
    status: Resolution["status"];
    definition?: Entry;
    candidates?: string[];
  };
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
  spectrum?: Spectrum;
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
  if (library.token) return { status: "unknown", ids: [], kind: "unknown" };
  return resolveBuiltIn(raw);
}

// Un seul index des alias embarqués. Les filtres personnels restent résolus par library.index.
const builtInNames = new Map<string, (typeof filterCatalogue)[number][]>();
for (const record of filterCatalogue) {
  const manufacturer = normalizeFilter(record.manufacturer);
  const names = [title(record), ...record.aliases];
  for (const alias of record.aliases) {
    if (!normalizeFilter(alias).startsWith(manufacturer)) names.push(record.manufacturer + " " + alias);
  }
  for (const key of new Set(names.map(normalizeFilter))) {
    const matches = builtInNames.get(key) ?? [];
    matches.push(record);
    builtInNames.set(key, matches);
  }
}

export function resolveBuiltIn(raw: string): Resolution {
  if (!raw.trim()) return { status: "absent", ids: [], kind: "unknown" };
  const unknown: Resolution = { status: "unknown", ids: [], kind: "unknown" };
  const key = normalizeFilter(raw);
  if (["sho", "hoo"].includes(key)) return { ...unknown, status: "composition" };
  const matches = builtInNames.get(key) ?? [];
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

// Les fichiers viennent éventuellement d’une autre machine. Ne jamais
// utiliser des liens de protocole arbitraire ou une fiche incohérente.
function validSnapshot(c: FilterChoice) {
  const s = c.snapshot;
  if (s === undefined) return true;
  if (
    !s ||
    s.version !== 1 ||
    !["metadata", "selection", "manual"].includes(s.source) ||
    !["absent", "unknown", "generic", "composition", "unique", "ambiguous"].includes(s.status) ||
    (s.candidates !== undefined && (!Array.isArray(s.candidates) || s.candidates.some((a) => typeof a !== "string")))
  )
    return false;
  const r = s.definition;
  if (!r) return !c.record && s.status !== "unique";
  if (
    s.status !== "unique" ||
    !c.record ||
    r.id !== c.record.id ||
    r.revision !== c.record.revision ||
    typeof r.manufacturer !== "string" ||
    typeof r.model !== "string" ||
    title(r) !== c.name ||
    r.processingKind !== c.kind ||
    !physicalKinds.includes(r.physicalKind as Physical) ||
    !Array.isArray(r.aliases) ||
    r.aliases.some((a) => typeof a !== "string")
  )
    return false;
  if (isPersonal(r)) return r.spectrum === undefined || validSpectrum(r.spectrum);
  return (
    r.origin === "built-in" &&
    !("spectrum" in r) &&
    Array.isArray(r.sourceUrls) &&
    r.sourceUrls.every((url) => typeof url === "string" && /^https?:\/\//i.test(url)) &&
    typeof r.notes?.fr === "string" &&
    typeof r.notes?.en === "string" &&
    Array.isArray(r.passbands) &&
    r.passbands.every(
      (b) =>
        b &&
        typeof b.lines === "string" &&
        [b.centerNm, b.fwhmNm, b.toleranceNm].every((n) => n === null || Number.isFinite(n)) &&
        (b.rangeNm === null ||
          (Array.isArray(b.rangeNm) && b.rangeNm.length === 2 && b.rangeNm.every(Number.isFinite))),
    )
  );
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
    validSnapshot(c) &&
    !/[\x00-\x1f\x7f]/.test(c.name)
  );
}
export function filterChoice(raw: string | null | undefined): FilterChoice {
  const value = raw ?? "";
  const { status, kind } = resolveFilter(value);
  const matches = matchFilters(value);
  if (status === "unique" && matches.length === 1) return selectFilter(value, matches[0], "metadata");
  const snapshot: FilterChoice["snapshot"] = { version: 1, source: "metadata", status };
  if (status === "ambiguous") snapshot.candidates = matches.map(title);
  return { raw: value, name: value.slice(0, 66), kind, confirmed: false, snapshot };
}

export function manualFilter(raw: string, name: string, kind: FilterKind): FilterChoice {
  const [record, other] = matchFilters(name);
  if (record && !other && title(record) === name && record.processingKind === kind)
    return selectFilter(raw, record, "manual");
  const status = resolveFilter(raw).status === "ambiguous" ? "ambiguous" : "unknown";
  return { raw, name, kind, confirmed: true, snapshot: { version: 1, source: "manual", status } };
}

export function selectFilter(
  raw: string,
  r: Entry,
  source: NonNullable<FilterChoice["snapshot"]>["source"] = "selection",
): FilterChoice {
  return {
    raw,
    name: title(r),
    kind: r.processingKind as FilterKind,
    confirmed: source !== "metadata",
    record: { id: r.id, revision: r.revision },
    snapshot: { version: 1, source, status: "unique", definition: structuredClone(r) },
  };
}

/** Le choix du filtre ne transforme jamais une image mono en image couleur. */
export function applyFilterChoice(identity: Identity, choice: FilterChoice) {
  identity.filterChoice = { ...choice };
  if (identity.imageType !== "mono") identity.imageType = choice.kind === "dual-band" ? "biband" : "osc";
}

// Les objets JSON peuvent revenir du moteur avec leurs champs dans un autre ordre.
// Les spectres partagés par les poses d'un même lot se comparent par référence.
export function sameFilterData(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  if (Array.isArray(a) || Array.isArray(b))
    return Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((v, i) => sameFilterData(v, b[i]));
  const left = a as Record<string, unknown>, right = b as Record<string, unknown>;
  const keys = Object.keys(left).filter(k => left[k] !== undefined);
  return keys.length === Object.keys(right).filter(k => right[k] !== undefined).length &&
    keys.every(k => Object.hasOwn(right, k) && sameFilterData(left[k], right[k]));
}

export function sameDefinition(a?: FilterChoice, b?: FilterChoice) {
  return a?.record?.id === b?.record?.id && a?.record?.revision === b?.record?.revision &&
    sameFilterData(a?.snapshot?.definition, b?.snapshot?.definition);
}

export function sameFilterChoice(a?: FilterChoice, b?: FilterChoice) {
  return (
    a?.kind === b?.kind &&
    a?.name === b?.name &&
    a?.raw === b?.raw &&
    a?.confirmed === b?.confirmed &&
    sameDefinition(a, b) &&
    a?.snapshot?.version === b?.snapshot?.version &&
    a?.snapshot?.status === b?.snapshot?.status &&
    a?.snapshot?.source === b?.snapshot?.source
  );
}
