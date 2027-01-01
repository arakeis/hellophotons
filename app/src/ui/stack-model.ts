import type { SpectralData } from "./stack-spectra.ts";
import { filterChoice, resolveBuiltIn, sameDefinition, sameFilterChoice, type FilterChoice } from "./filter-model.ts";
import { st, stackNumber, filterLabel } from "../i18n/stack-messages.ts";
import { locales } from "../i18n/language.ts";
import type { NativeMessage } from "../i18n/native.ts";
import { parseDecimal } from "../i18n/format.ts";
import { sessionLanguage } from "../i18n/session.ts";

// Le projet garde les choix par empreinte. Un dossier retrouvé ne peut donc
// ni remplacer une calibration, ni transmettre une correction à la nuit suivante.
export const kinds = {
  light: st("stack.calibration.lights"),
  dark: st("stack.calibration.darks"),
  flat: st("stack.calibration.flats"),
  darkFlat: st("stack.calibration.darkFlats"),
  bias: st("stack.calibration.biases"),
  unknown: st("stack.calibration.unknownKind"),
  result: st("stack.calibration.previousResults"),
};
export type Kind = keyof typeof kinds;
export const roles = ["dark", "flat", "darkFlat", "bias"] as const;
export type Role = (typeof roles)[number];
export const calibrationName = (role: Role) => st(`stack.calibration.single.${role}`);
export interface Metrics {
  brightStructure?: boolean;
  stars: number;
  width: number;
  round: number;
  background: number;
  noise: number;
  gradient: number;
  saturation: number;
  invalid: number;
  trail: number[] | null;
}
export interface Labels {
  kind: Kind;
  object: string;
  filter: string;
  creator: string;
}
export interface Frame extends Labels {
  /** Copie dans le plan de calcul et son bilan, indépendante de l’inventaire. */
  filterChoice?: FilterChoice;
  path: string;
  hash: string;
  bytes: number;
  master: boolean;
  applied?: ("dark" | "flat" | "bias")[];
  camera: string;
  date: string;
  night: string;
  exposure: number;
  temp: number | null;
  gain: number | null;
  offset: number | null;
  focal: number | null;
  bin: number[];
  width: number;
  height: number;
  channels: number;
  bayer: string;
  bits: number;
  library: boolean;
  metrics: Metrics | null;
  /** Connu du projet, mais absent du dernier inventaire. */
  missing?: boolean;
}
export interface Issue {
  path: string;
  reason: string;
  reasonMessage?: NativeMessage;
  creator?: string;
}
export const missingFileReason = "Fichier absent. Retrouve l’original pour réutiliser cette sélection.";
export function issueKind(issue: Issue) {
  if (issue.reasonMessage) {
    if (issue.reasonMessage.code === "stack.inventory.duplicate") return "duplicate";
    if (["stack.inventory.nonFits", "stack.inventory.nonFitsUnknown"].includes(issue.reasonMessage.code)) return "nonFits";
    return;
  }
  if (issue.reason === "Doublon identique") return "duplicate";
  if (/^Hors inventaire FITS · [^\r\n]+$/.test(issue.reason)) return "nonFits";
}
export interface DarkGainOverride {
  lightGain: number;
  darkGain: number;
  lights: string[];
  darks: string[];
}
export type Calibration = SpectralData & Record<Role, Frame[]> & { confirmSetup: boolean; darkGainOverride?: DarkGainOverride };
export interface Group {
  lights: Frame[];
  calibration: Calibration;
}
export interface Settings {
  priority: "balanced" | "sharp" | "faint";
  method: "weighted" | "mean" | "median";
  reject: "auto" | "sigma" | "winsor" | "none";
  low: number;
  high: number;
  normalize: "global" | "none" | "local";
  drizzle: boolean;
  /** Absent des projets enregistrés avant la correction des pixels défectueux. */
  cosmetic?: boolean;
}
export interface Plan {
  groups: Group[];
  folder: string;
  reference: string | null;
  settings: Settings;
  confirmedFilter: boolean;
  economic: boolean;
}
export interface Aligned {
  hash: string;
  metrics: Metrics;
  weight: number;
  registration: {
    transform: { a: number; b: number; tx: number; ty: number };
    gain: number;
    matched: number;
    checked: number;
    residual: number;
    zones: (number | null)[];
    overlap: number;
    before?: number | null;
    zoneBefore?: (number | null)[];
    zoneCounts?: number[];
  };
}
export interface Prep {
  reference: number;
  frames: Aligned[];
  bounds: { width: number; height: number; channels: number; scale: number };
  masters: { frame: Frame; sources: string[]; correction: string | null }[];
  workspace: number;
  free: number | null;
  seconds: number;
  key: string;
  asides?: Aside[];
}
export interface Aside {
  hash: string;
  name: string;
  reason: string;
  reasonMessage?: NativeMessage;
}
export interface CalibrationView extends Pair {
  detail?: (Pair & { x: number; y: number; channel: number; raw: number; corrected: number }) | null;
}
export interface Pair {
  before: string;
  after: string;
}
export interface Report {
  plan: Plan;
  preparation: Prep;
  path: string;
  fits: string;
  hash: string;
  released: number;
  elapsedMs: number;
  rejected: number;
  available: number;
  empty: number;
  defects?: number[] | null;
  comparison: Pair & {
    witness: number;
    watch: number;
    stars: Pair[];
    background: Pair;
    dispersion: number[];
    trail: Pair | null;
    mask: string | null;
  };
}
export interface Origin {
  filterSources?: string[];
  filterChoice?: FilterChoice;
  path: string;
  hash: string;
  project: string | null;
  /** Absent si le bilan n'indique pas la calibration de chaque pose retenue. */
  flatCoverage?: "none" | "mixed" | "all";
}

export function flatCoverage(r: Report): Origin["flatCoverage"] {
  const calibrated = new Map<string, boolean>();
  for (const group of r.plan.groups) {
    const flats = group.calibration?.flat;
    if (!Array.isArray(flats)) return undefined;
    for (const { hash } of group.lights) {
      if (!hash || calibrated.has(hash)) return undefined;
      calibrated.set(hash, flats.length > 0);
    }
  }
  // Les poses écartées à l'alignement ne participent pas au FITS.
  const kept = r.preparation.frames;
  if (!kept.length || kept.some(({ hash }) => !calibrated.has(hash))) return undefined;
  const withFlat = kept.filter(({ hash }) => calibrated.get(hash)).length;
  return withFlat === 0 ? "none" : withFlat === kept.length ? "all" : "mixed";
}
export interface Choice {
  darkGainOverride?: DarkGainOverride;
  links: Partial<Record<Role, string[]>>;
  confirmed: boolean;
  /** Vrai : proposé par l’application et recalculé. Faux : choisi à la main. */
  auto?: boolean;
}
export interface Recipe {
  nights: "" | "together" | "separate";
  settings: Settings;
  references: Record<string, string>;
  /** Réponse sur des flats d’une autre session. */
  flats?: "yes" | "no";
}
export interface StackProject extends SpectralData {
  /** Interprétation locale par empreinte. Les en-têtes restent intacts. */
  filterChoices?: Record<string, FilterChoice>;
  /** Périmètre choisi avant le tri. Les autres poses ne sont pas des rejets. */
  scope?: { hashes: string[]; mode: "together" | "one" | "separate" };
  /** Un classement proposé ne vaut jamais accord de calibration. */
  inferredDarks?: string[];
  paths: string[];
  folder: string;
  frames: Frame[];
  issues: Issue[];
  originals: Record<string, Labels>;
  excluded: string[];
  choices: Record<string, Choice>;
  recipes: Record<string, Recipe>;
  target: string;
  reports: Report[];
  // Les anciens projets ouvraient toujours la dernière intégration.
  activeReport?: number;
  triage?: Record<string, Triage>;
}
/** Tri d’une cible. */
export interface Triage {
  auto: boolean;
  /** Poses écartées par la proposition. */
  hashes: string[];
  /** Poses moins nettes écartées à la demande. Seules comptent celles encore exclues. */
  soft?: string[];
}
export function activeReport(p: StackProject) {
  const i = p.activeReport;
  return i !== undefined && Number.isInteger(i) && p.reports[i] ? i : Math.max(0, p.reports.length - 1);
}
export function originIndex(reports: Report[], origin: Origin) {
  // Deux calculs identiques peuvent avoir le même FITS, mais des bilans distincts.
  const exact = reports.findIndex((r) => r.hash === origin.hash && r.path === origin.path);
  return exact >= 0 ? exact : reports.findIndex((r) => r.hash === origin.hash);
}
export function withoutAsides(plan: Plan, prep: Prep): Plan {
  // Le moteur renvoie ses mesures pour les seules poses alignées, dans le même ordre.
  const out = new Set((prep.asides ?? []).map((a) => a.hash));
  const groups = plan.groups
    .map((g) => {
      const lights = g.lights.filter((f) => !out.has(f.hash));
      const a = g.calibration?.darkGainOverride;
      const calibration = a
        ? { ...g.calibration, darkGainOverride: { ...a, lights: a.lights.filter(h => !out.has(h)) } }
        : g.calibration;
      return { lights, calibration };
    })
    .filter((g) => g.lights.length);
  return { ...plan, groups };
}
export const reportLights = (r: Report) => r.plan.groups.flatMap((g) => g.lights);
export const reportNights = (r: Report) => [...new Set(reportLights(r).map((f) => f.night))];
export function sameSeries(a: Report, b: Report) {
  // Deux résultats de nuits séparées ne sont pas deux versions de la même nuit.
  if (targetKey(reportLights(a)[0]) !== targetKey(reportLights(b)[0])) return false;
  const nights = reportNights(b);
  return reportNights(a).some((night) => nights.includes(night));
}
export function laterIntegration(reports: Report[], index: number) {
  const current = reports[index];
  for (let i = reports.length - 1; i > index; --i) {
    if (current.hash !== reports[i].hash && sameSeries(current, reports[i])) return i;
  }
  return -1;
}
export function outputName(base: string, origin: Origin | null) {
  // Même cible et même nombre de poses ne garantissent pas la même intégration.
  return origin && /^[0-9a-f]{64}$/.test(origin.hash) ? base + "-" + origin.hash.slice(0, 8) : base;
}
export function stackInput(r: Report) {
  const { width, height, channels } = r.preparation.bounds;
  return { hash: r.hash, width, height, channels, poses: r.preparation.frames.length, seconds: r.preparation.seconds };
}
export const emptyProject = (): StackProject => ({
  paths: [],
  folder: "",
  frames: [],
  issues: [],
  originals: {},
  excluded: [],
  choices: {},
  recipes: {},
  target: "",
  reports: [],
});
export const defaults = (): Settings => ({
  priority: "balanced",
  method: "weighted",
  reject: "auto",
  normalize: "global",
  low: 3.5,
  high: 3.5,
  drizzle: false,
  cosmetic: true,
});
/** En dessous, aucune valeur ne se distingue assez sûrement des autres. */
export const MIN_REJECT = 5;
export function rejection(reject: Settings["reject"], poses: number) {
  if (reject === "none") return st("stack.calibration.noRejection");
  if (poses < MIN_REJECT) return st("stack.calibration.noRejectionAtLeastExposuresAreNeeded", { minimum: MIN_REJECT });
  return { auto: st("stack.calibration.automaticRejectionByExposureNoise"), sigma: st("stack.calibration.sigmaRejection"), winsor: st("stack.calibration.winsorisedRejection") }[reject];
}
export const labels = ({ object, filter, kind, creator }: Frame): Labels => ({ object, filter, kind, creator });
// Le format de projet peut réordonner les clés d’un objet à la sauvegarde.
export const sameLabels = (a: Labels | undefined, b: Labels) =>
  !!a && a.kind === b.kind && a.filter === b.filter && a.object === b.object && a.creator === b.creator;
export const sameLinks = (a: Choice["links"], b: Choice["links"]) =>
  roles.every((k) => (a[k]?.length ?? 0) === (b[k]?.length ?? 0) && !a[k]?.some((h, i) => h !== b[k]?.[i]));
export const fileName = (path: string) => path.split(/[\\/]/).pop()!;
export const seconds = (frames: Frame[]) => frames.reduce((s, f) => s + f.exposure, 0);
/** Une identité physique peut séparer des séries homonymes, jamais fusionner deux groupes. */
export function filterKey(c?: FilterChoice) {
  if (c?.record) return [c.record.id, c.record.revision];
  if (c?.confirmed) return ["manual", c.name, c.kind];
  return null;
}
export function targetKey(f: Frame) {
  const identity = filterKey(f.filterChoice);
  const fields: unknown[] = [f.object, f.filter, f.camera, f.width, f.height, f.channels, f.bin, f.bayer, f.bits];
  if (identity) fields.push(identity);
  return JSON.stringify(fields);
}

function usable(f: Frame) {
  const c = f.filterChoice;
  return !!c?.record || (c?.snapshot?.status ?? resolveBuiltIn(c?.raw ?? f.filter).status) !== "ambiguous";
}

export function sameOptics(a: Frame, b: Frame) {
  if (!usable(a) || !usable(b) || a.filter.toLowerCase() !== b.filter.toLowerCase()) return false;
  const x = a.filterChoice, y = b.filterChoice;
  if (JSON.stringify(filterKey(x)) !== JSON.stringify(filterKey(y))) return false;
  if (!x?.record) {
    // Si le filtre était absent, la déclaration explicite du projet fait foi
    // pour ce master flat. Ne jamais rapprocher deux libellés physiques différents.
    const master = a.kind === "flat" && a.master || b.kind === "flat" && b.master;
    const source = (f: Frame) => master && f.filterChoice?.raw === "" && !f.filterChoice.confirmed
      ? f.filter : f.filterChoice?.raw ?? f.filter;
    return source(a).toLowerCase() === source(b).toLowerCase();
  }
  return x.kind === y?.kind && x.name === y.name && sameDefinition(x, y);
}

/** Reconnaître uniquement les nouvelles acquisitions. Une relecture conserve les choix par empreinte. */
export function bindFrameFilters(p: StackProject, fresh: Set<string> = new Set()) {
  const freshChoices = new Map<string, FilterChoice>();
  for (const f of p.frames) {
    if (fresh.has(f.hash) && !p.filterChoices?.[f.hash] && (f.kind === "flat" || f.kind === "light")) {
      const raw = p.originals[f.hash]?.filter ?? f.filter;
      const selection = freshChoices.get(raw) ?? filterChoice(raw);
      freshChoices.set(raw, selection);
      (p.filterChoices ??= {})[f.hash] = { ...selection };
    }
    const c = p.filterChoices?.[f.hash];
    if (!c || f.filterChoice === c) continue;
    const target = targetKey(f), group = groupKey(f);
    f.filterChoice = c;
    // Un ancien projet #6/#7 utilisait seulement le libellé de regroupement.
    if (!c.snapshot && target !== targetKey(f)) {
      const next = targetKey(f);
      if (p.target === target) p.target = next;
      if (p.recipes[target]) p.recipes[next] ??= structuredClone(p.recipes[target]);
      if (p.triage?.[target]) p.triage[next] ??= structuredClone(p.triage[target]);
      const old = p.choices[group];
      if (old) p.choices[groupKey(f)] ??= { links: structuredClone(old.links), auto: false, confirmed: false };
    }
  }
}
export const groupKey = (f: Frame) => JSON.stringify([targetKey(f), f.night, f.exposure, f.gain, f.offset, ...(f.applied ?? [])]);
export const batchKey = (f: Frame) =>
  JSON.stringify([
    groupKey(f),
    f.kind,
    f.master ? f.hash : "",
    f.library,
    f.focal,
    f.path.slice(0, -fileName(f.path).length),
  ]);
export const targetName = (f: Frame) =>
  [f.object || st("stack.home.unknownTarget"), f.filterChoice?.record ? f.filterChoice.name : filterLabel(f.filter) || st("stack.calibration.unknownFilter"), f.camera || st("stack.calibration.unknownCamera")].join(" · ");
export function batches<T>(frames: T[], key: (f: T) => string): T[][] {
  const groups = new Map<string, T[]>();
  for (const f of frames) {
    const k = key(f);
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k)!.push(f);
  }
  return [...groups.values()];
}
// Un passage à minuit ne coupe pas une série de calibrations. Une longue pause
// sépare deux séries de flats, car le montage a pu bouger entre elles.
export function lots(frames: Frame[]) {
  const series = (f: Frame) => ["dark", "flat", "darkFlat", "bias"].includes(f.kind);
  const result = batches(
    frames.filter((f) => !series(f)),
    (f) => (f.kind === "result" ? JSON.stringify(["result", f.creator]) : batchKey(f)),
  );
  for (const set of batches(frames.filter(series), (f) => batchKey({ ...f, night: "" }))) {
    let current: Frame[] = [];
    for (const f of set.sort((a, b) => a.date.localeCompare(b.date))) {
      const last = current.at(-1);
      const gap = last ? (Date.parse(f.date) - Date.parse(last.date)) / 1000 - last.exposure : 0;
      const close = Number.isFinite(gap) ? gap < 1800 : last?.night === f.night;
      if (last && !close && (f.kind === "flat" || last.night !== f.night)) {
        result.push(current);
        current = [];
      }
      current.push(f);
    }
    if (current.length) result.push(current);
  }
  return result.sort((a, b) => a[0].date.localeCompare(b[0].date));
}
const degrees = (temperature: number) => stackNumber(temperature, 1);
export function temperatures(frames: Frame[]) {
  const values = frames.flatMap((f) => (f.temp == null ? [] : [f.temp]));
  if (!values.length) return st("stack.calibration.unknownTemperature");
  const lo = Math.min(...values),
    hi = Math.max(...values);
  return (
    (lo === hi ? st("stack.calibration.temperature", { value: degrees(lo) }) : st("stack.calibration.temperatureRange", { min: degrees(lo), max: degrees(hi) })) + (values.length === frames.length ? "" : " · " + st("stack.calibration.unknownTemperatures", { count: frames.length - values.length }))
  );
}
export const targets = (p: StackProject) =>
  batches(
    p.frames.filter((f) => !f.library && !f.master && f.kind === "light"),
    targetKey,
  );
export function selected(p: StackProject) {
  const all = targets(p).find((g) => targetKey(g[0]) === p.target) ?? [];
  if (!p.scope) return all;
  const ids = new Set(p.scope.hashes);
  return all.filter((f) => ids.has(f.hash));
}
export function retained(p: StackProject) {
  const excluded = new Set(p.excluded);
  return selected(p).filter((f) => !excluded.has(f.hash));
}
export const recipe = (p: StackProject): Recipe =>
  (p.recipes[p.target] ??= { nights: "", settings: defaults(), references: {} });
export const choice = (p: StackProject, f: Frame): Choice =>
  (p.choices[groupKey(f)] ??= { links: {}, confirmed: false });
/** Cible ouverte par défaut : la plus longuement photographiée. */
export function mainTarget(p: StackProject) {
  const best = targets(p).sort((a, b) => seconds(b) - seconds(a) || b.length - a.length)[0];
  return best ? targetKey(best[0]) : "";
}
/** Suit des fichiers dont le contenu a changé sans perdre les choix du projet. */
export function rehash(p: StackProject, changed: Map<string, string>) {
  const swap = (h: string) => changed.get(h) ?? h;
  if (p.filterChoices) p.filterChoices = Object.fromEntries(Object.entries(p.filterChoices).map(([hash, c]) => [swap(hash), c]));
  if (p.scope) p.scope.hashes = p.scope.hashes.map(swap);
  if (p.inferredDarks) p.inferredDarks = p.inferredDarks.map(swap);
  p.excluded = p.excluded.map(swap);
  for (const t of Object.values(p.triage ?? {})) {
    t.hashes = t.hashes.map(swap);
    if (t.soft) t.soft = t.soft.map(swap);
  }
  for (const c of Object.values(p.choices)) for (const k of roles) if (c.links[k]) c.links[k] = c.links[k]!.map(swap);
  for (const r of Object.values(p.recipes)) for (const key in r.references) r.references[key] = swap(r.references[key]);
}
/** Reporte un nouvel inventaire dans le projet, sans toucher aux choix faits à la main. */
export function merge(p: StackProject, frames: Frame[], issues: Issue[]) {
  const old = new Map(p.frames.map((f) => [f.hash, f]));
  const known = new Set(frames.map((f) => f.hash));
  const places = new Map(frames.map((f) => [f.path, f]));
  for (const f of frames) {
    const prior = old.get(f.hash);
    if (prior && p.originals[f.hash]) Object.assign(f, labels(prior));
  }
  // Un fichier réécrit au même endroit remplace l’ancien. Une autre prise qui
  // porte le même nom n’hérite de rien.
  const changed = new Map<string, string>(),
    replaced = new Set<string>();
  const shot = (f: Frame) => JSON.stringify([f.date, f.exposure, f.width, f.height, f.channels, f.bits]);
  for (const f of p.frames) {
    const next = places.get(f.path);
    if (known.has(f.hash) || !next) continue;
    if (shot(f) !== shot(next)) {
      replaced.add(f.hash);
      delete p.originals[f.hash];
      continue;
    }
    if (old.has(next.hash)) continue;
    changed.set(f.hash, next.hash);
    if (p.originals[f.hash]) {
      p.originals[next.hash] = labels(next);
      Object.assign(next, labels(f));
      delete p.originals[f.hash];
    }
  }
  rehash(p, changed);
  p.excluded = p.excluded.filter((h) => !replaced.has(h));
  const manual = Object.values(p.choices).filter((c) => !c.auto);
  const linked = (h: string) => manual.some((c) => Object.values(c.links).some((items) => items.includes(h)));
  for (const f of p.frames) {
    if (known.has(f.hash) || changed.has(f.hash) || replaced.has(f.hash) || (f.library && !linked(f.hash))) continue;
    issues.push({ path: f.path, reason: missingFileReason });
    frames.push({ ...f, missing: true });
  }
  for (const issue of issues) issue.creator = p.issues.find((i) => i.path === issue.path)?.creator;
  p.frames = frames.sort((a, b) => a.date.localeCompare(b.date) || a.path.localeCompare(b.path));
  p.issues = issues;
  const nights = new Set([...old.values()].filter((f) => f.kind === "light").map((f) => targetKey(f) + f.night));
  for (const f of frames) {
    if (old.has(f.hash) || f.kind !== "light") continue;
    const r = p.recipes[targetKey(f)],
      c = p.choices[groupKey(f)];
    if (r && !nights.has(targetKey(f) + f.night)) {
      // Une réponse donnée pour d’autres nuits ne vaut pas pour celle-ci.
      r.nights = "";
      delete r.flats;
    }
    if (c) {
      // Avant le récapitulatif, une validation était toujours faite à la main.
      if (c.confirmed) c.auto ??= false;
      c.confirmed = false;
    }
  }
  if (frames.some((f) => !old.has(f.hash) && f.kind === "flat"))
    for (const r of Object.values(p.recipes)) delete r.flats;
}
/** Retire du projet les fichiers absents annoncés, pas ceux des autres cibles. */
export function forgetMissing(p: StackProject, lost: Frame[]) {
  const gone = new Set(lost.filter((f) => f.missing).map((f) => f.hash));
  p.frames = p.frames.filter((f) => !gone.has(f.hash));
  for (const hash of gone) if (p.filterChoices) delete p.filterChoices[hash];
  for (const h of gone) delete p.originals[h];
  if (p.scope) p.scope.hashes = p.scope.hashes.filter((h) => !gone.has(h));
  if (p.inferredDarks) p.inferredDarks = p.inferredDarks.filter((h) => !gone.has(h));
  // Les exclusions restent : une pose écartée le sera encore si son disque revient.
  for (const c of Object.values(p.choices)) {
    if (!roles.some((k) => c.links[k]?.some((h) => gone.has(h)))) continue;
    c.confirmed = false;
    if (c.auto) c.links = {};
    else {
      for (const k of roles) c.links[k] = (c.links[k] ?? []).filter((h) => !gone.has(h));
      if (!c.links.flat!.length) c.links.darkFlat = [];
      c.auto = false;
    }
  }
}
export function median(values: number[]) {
  const v = values.slice().sort((a, b) => a - b);
  return (v[Math.floor(v.length / 2)] + v[Math.floor((v.length - 1) / 2)]) / 2;
}
export function quality(group: Frame[]) {
  const criteria = [
    ["stars", st("stack.calibration.detections"), true],
    ["width", st("stack.calibration.widthPx"), false],
    ["round", st("stack.calibration.roundness"), true],
    ["background", st("stack.calibration.background"), false],
    ["gradient", st("stack.calibration.variation"), false],
  ] as const;
  const refs = criteria.map(([k]) => median(group.flatMap((f) => (f.metrics ? [f.metrics[k]] : []))));
  return group.map((f) => {
    const m = f.metrics;
    const items = criteria.map(([k, name, higher], i) => {
      const value = m?.[k] ?? NaN,
        ref = refs[i];
      const ratio = higher ? value / ref : ref / value;
      return { criterion: k, name, value, ref, points: Math.round(100 * Math.min(1, ratio)) };
    });
    const worst = items.slice().sort((a, b) => a.points - b.points)[0];
    const score =
      group.length < 2 ||
      !m ||
      m.stars < 4 ||
      items.some((x) => x.ref <= 0 || x.value < 0 || !Number.isFinite(x.points))
        ? null
        : worst.points;
    const alerts = [
      score == null ? st("stack.calibration.scoreUnavailable") : score < 70 ? worst.name : "",
      m?.trail ? st("stack.calibration.possibleTrail") : "",
      m && m.saturation > 0.01 ? st("stack.calibration.saturation") : "",
      m && m.invalid > 0 ? st("stack.calibration.missingPixels") : "",
    ].filter(Boolean);
    return { f, items, score, alerts, worst: worst.criterion };
  });
}
// Le signal thermique double environ tous les 6 °C. Au-delà de 3 °C d’écart,
// la soustraction laisse un résidu visible. On prévient sans interdire.
function temperatureGap(a: Frame[], b: Frame[]) {
  const mid = (v: Frame[]) => median(v.flatMap((f) => (f.temp == null ? [] : [f.temp])));
  const gap = Math.abs(mid(a) - mid(b));
  return Number.isFinite(gap) ? gap : 0;
}
// Juste au-dessus de la limite, « 3 °C » ne se comprendrait pas.
const gapText = (gap: number) => st("stack.calibration.temperatureDifference", { value: degrees(gap < 3.5 ? Math.max(3.1, gap) : Math.round(gap)) });
const heatNote = (gap: number) => st("stack.calibration.thermalDifference", { gap: gapText(gap) });
/**
 * Un flat court reçoit beaucoup de lumière et presque pas de signal thermique. Jusqu’à
 * cette durée en secondes, la température de ses dark-flats ne compte pas.
 */
export const DARK_FLAT_SECONDS = 10;
/** Règles réglables dans l’application. Zéro : la température compte toujours. */
export const limits = { darkFlatSeconds: DARK_FLAT_SECONDS };
/** Valeur saisie dans les Réglages, ou rien si elle n’est pas utilisable. */
export function darkFlatLimit(text: string | null, language = sessionLanguage) {
  const n = text == null ? undefined : parseDecimal(text, language);
  return n !== undefined && n >= 0 && n <= 60 ? n : undefined;
}
export const heatMatters = (role: Role, seconds: number) =>
  role === "dark" || (role === "darkFlat" && seconds > limits.darkFlatSeconds);
/** Écart de température laissé de côté parce que les flats sont courts. */
export function ignoredHeat({ flat, darkFlat }: Record<Role, Frame[]>) {
  const gap = temperatureGap(darkFlat, flat);
  if (gap <= 3 || heatMatters("darkFlat", darkFlat[0].exposure)) return "";
  const { exposure } = darkFlat[0],
    length = exposure.toLocaleString(locales[sessionLanguage], { maximumSignificantDigits: 2 });
  const why = exposure > DARK_FLAT_SECONDS ? st("stack.calibration.asSetInYourPreferences") : st("stack.calibration.becauseAnExposureThisShortCollectsVery");
  return st("stack.calibration.sDarkFlatsFromTheFlatsIgnored", { exposure: length, gap: gapText(gap), reason: why, limit: limits.darkFlatSeconds.toLocaleString(locales[sessionLanguage]) });
}
/** Calibration concernée par une remarque : celle des brutes ou celle des flats. */
export interface Remark {
  on: "dark" | "flat";
  text: string;
}
/** Points à lire avant de valider les associations d’un groupe. */
export function cautions(cal: Linked, lights: Frame[]) {
  const notes: Remark[] = [];
  if (cal.darkGainOverride) notes.push({ on: "dark", text: gainNotice(cal.darkGainOverride) });
  const black = cal.dark.length || cal.bias.length || lights.every(f => alreadyApplied(f, "dark"));
  if (cal.flat.length && !cal.flat[0].master && !cal.darkFlat.length && !cal.bias.length)
    notes.push({ on: "flat", text: st("stack.calibration.flatWithoutADarkFlatOrBias") });
  if (cal.flat.length && !black)
    notes.push({ on: "flat", text: st("stack.calibration.flatWithoutADarkOrBiasFor") });
  const dark = temperatureGap(cal.dark, lights);
  if (dark > 3) notes.push({ on: "dark", text: st("stack.calibration.darkTemperatureWarning", { gap: heatNote(dark) }) });
  const flat = temperatureGap(cal.darkFlat, cal.flat);
  if (flat > 3 && heatMatters("darkFlat", cal.darkFlat[0].exposure)) notes.push({ on: "flat", text: st("stack.calibration.darkFlatTemperatureWarning", { gap: heatNote(flat) }) });
  return notes;
}
export const sameLength = (a: number, b: number) => a > 0 && b > 0 && Math.abs(a - b) <= 1e-6 * Math.max(a, b, 1);
/** Réglages renseignés et différents : ni le même niveau noir, ni la même échelle. */
export const clashes = (a: Frame, b: Frame) =>
  [
    [a.gain, b.gain],
    [a.offset, b.offset],
  ].some(([x, y]) => x != null && y != null && x !== y);
/** Le moteur ne sait dématricer que ces motifs. */
export const knownBayer = (f: Frame) => ["", "RGGB", "GRBG", "GBRG", "BGGR"].includes(f.bayer);
/** Même tolérance que le moteur. Une focale absente ne tranche pas. */
export function flatExclusion(f: Frame, light: Frame) {
  if (!f.master && (f.metrics?.saturation ?? 0) > 0.1) return "saturated";
  if (f.focal && light.focal && f.focal > 0 && light.focal > 0 && Math.abs(f.focal - light.focal) > light.focal * 0.01)
    return "focalRange";
  return "";
}
/** Écarts qui interdisent une association, comme les contrôle le moteur. */
const compatibilityLabels = {
  applied: st("stack.calibration.alreadyApplied"),
  missing: st("stack.calibration.fileMissing"),
  sensor: st("stack.calibration.sensorFormat"),
  camera: st("stack.calibration.camera"),
  gain: st("stack.calibration.gain"),
  offset: st("stack.calibration.offset"),
  filter: st("stack.calibration.filter"),
  depth: st("stack.calibration.depth"),
  scale: st("stack.calibration.scale"),
  focal: st("stack.calibration.incompatibleFocalLength"),
  invalidFlat: st("stack.calibration.emptyOrSaturatedFlat"),
  kind: st("stack.calibration.imageType"),
  duration: st("stack.calibration.exposureTime"),
  masters: st("stack.calibration.multipleMasters"),
};
export type CompatibilityCode = keyof typeof compatibilityLabels;
export const compatibilityLabel = (code: CompatibilityCode) => compatibilityLabels[code];
export function alreadyApplied(f: Frame, role: Role) {
  if (role === "flat") return f.applied?.includes("flat") ?? false;
  return role !== "darkFlat" && !!f.applied?.some(r => r === "dark" || r === "bias");
}
export function mismatch(role: Role, f: Frame, r: Frame, filter: string) {
  const differs = (a: number | null, b: number | null) => a != null && b != null && a !== b;
  return ([
    f.missing ? "missing" : "",
    alreadyApplied(r, role) ? "applied" : "",
    f.width !== r.width ||
    f.height !== r.height ||
    f.channels !== r.channels ||
    String(f.bin) !== String(r.bin) ||
    f.bayer !== r.bayer
      ? "sensor"
      : "",
    f.camera && r.camera && f.camera.toLowerCase() !== r.camera.toLowerCase() ? "camera" : "",
    differs(f.gain, r.gain) ? "gain" : "",
    differs(f.offset, r.offset) ? "offset" : "",
    role === "flat" && (!f.filter || f.filter.toLowerCase() !== filter.toLowerCase() || !sameOptics(f, r)) ? "filter" : "",
    // Un master flottant est remis à l’échelle, pas un entier d’une autre profondeur.
    role !== "flat" && f.bits !== r.bits && (!f.master || (f.bits > 0 && r.bits > 0)) ? "depth" : "",
    // Des images entre 0 et 1 et un master flottant plus grand : unité inconnue.
    role !== "flat" && f.master && f.bits < 0 && r.bits < 0 && (r.metrics?.background ?? 2) <= 1 && (f.metrics?.background ?? 0) > 1
      ? "scale"
      : "",
    role === "flat" && flatExclusion(f, r) === "focalRange" ? "focal" : "",
    role === "flat" && !f.master && f.metrics && (f.metrics.saturation > 0.1 || f.metrics.background <= 0)
      ? "invalidFlat"
      : "",
  ] as const).filter(code => code !== "");
}
type Linked = Record<Role, Frame[]> & { darkGainOverride?: DarkGainOverride };

const sameHashes = (hashes: string[], frames: Frame[]) => {
  if (!Array.isArray(hashes) || hashes.length !== frames.length) return false;
  const ids = new Set(hashes);
  return frames.every(f => ids.delete(f.hash));
};

/** Le consentement ne dépend ni du chemin ni de l’ordre des fichiers. */
export function gainMatches(a: DarkGainOverride, lights: Frame[], darks: Frame[]) {
  return Number.isFinite(a.lightGain) && Number.isFinite(a.darkGain) && a.lightGain !== a.darkGain &&
    sameHashes(a.lights, lights) && sameHashes(a.darks, darks) &&
    lights.every(f => f.kind === "light" && !f.missing && f.gain === a.lightGain) &&
    darks.every(f => f.kind === "dark" && !f.missing && f.gain === a.darkGain);
}

export const gainNotice = (a: DarkGainOverride) => st("stack.gain.applied", {
  light: stackNumber(a.lightGain, 20), dark: stackNumber(a.darkGain, 20),
});

/** Uniquement les darks des brutes. Les critères des autres calibrations restent stricts. */
export function canOverrideGain(lights: Frame[], darks: Frame[]) {
  if (!lights.length || !darks.length || (darks.length > 1 && darks.some(d => d.master))) return false;
  const light = lights[0];
  return lights.every(f => !f.missing && f.kind === "light" && groupKey(f) === groupKey(light)) &&
    darks.every(d => d.kind === "dark" && d.gain === darks[0].gain && sameLength(d.exposure, light.exposure)
      && !clashes(d, darks[0]) && mismatch("dark", d, light, light.filter).join() === "gain");
}

export function approveGain(p: StackProject, lights: Frame[], darks: Frame[]) {
  const f = lights[0];
  if (!canOverrideGain(lights, darks)) throw Error(st("stack.workflow.incompatibleSet"));
  const c = choice(p, f);
  const replacesBias = doubleBias({ ...calibration(p, f), dark: darks });
  const a = { lightGain: f.gain!, darkGain: darks[0].gain!, lights: lights.map(x => x.hash), darks: darks.map(x => x.hash) };
  c.links.dark = [...a.darks];
  c.darkGainOverride = a;
  c.auto = c.confirmed = false;
  if (replacesBias) c.links.bias = [];
}

export function clearDark(c: Choice) {
  delete c.darkGainOverride;
  c.links.dark = [];
  c.confirmed = c.auto = false;
}

/** Le dark des brutes contient déjà le niveau que retirerait le bias. */
export const doubleBias = ({ dark, flat, darkFlat, bias }: Linked) =>
  !!dark.length && !!bias.length && (!flat.length || flat[0].master || !!darkFlat.length);
/** Raison pour laquelle le moteur refuserait ces associations. */
export function refusal(light: Frame, cal: Linked): Remark | undefined {
  const a = cal.darkGainOverride;
  const allowed = a && light.gain === a.lightGain && Array.isArray(a.lights) && a.lights.includes(light.hash) &&
    sameHashes(a.darks, cal.dark) && cal.dark.every(d => d.gain === a.darkGain);
  if (a && !allowed) return { on: "dark", text: st("stack.gain.changed") };
  const flat = cal.flat[0];
  if (doubleBias(cal)) return { on: "dark", text: st("stack.calibration.theDarkAlreadyIncludesTheBiasRemove") };
  if (cal.darkFlat.length && !flat) return { on: "flat", text: st("stack.calibration.darkFlatsAreLinkedWithoutAFlat") };
  if (cal.darkFlat.length && flat.master) return { on: "flat", text: st("stack.calibration.aMasterFlatIsAlreadyCorrectedRemove") };
  for (const role of roles) {
    const items = cal[role];
    if (!items.length) continue;
    const reference = role === "darkFlat" ? flat : light;
    const timed = role === "dark" || role === "darkFlat" ? reference : cal.darkFlat.length ? items[0] : null;
    const errors = new Set<CompatibilityCode>(
      items.flatMap((f) => [
        ...(f.kind === role || (role === "darkFlat" && f.kind === "dark") ? [] : ["kind" as const]),
        ...mismatch(role, f, reference, light.filter).filter(code => !(role === "dark" && allowed && code === "gain")),
        ...(role !== "bias" && timed && !sameLength(f.exposure, timed.exposure) ? ["duration" as const] : []),
        ...(f.gain != null && items[0].gain != null && f.gain !== items[0].gain ? ["gain" as const] : []),
        ...(f.offset != null && items[0].offset != null && f.offset !== items[0].offset ? ["offset" as const] : []),
        ...(f.master && items.length > 1 ? ["masters" as const] : []),
      ]),
    );
    if (errors.size)
      return {
        on: role === "dark" || role === "bias" ? "dark" : "flat",
        text: st("stack.calibration.chooseAgain", { calibrations: kinds[role], reasons: [...errors].map(compatibilityLabel).join(", ") }),
      };
  }
}
export function candidates(p: StackProject, light: Frame, role: Role) {
  const flatIds = new Set(choice(p, light).links.flat);
  const flat = role === "darkFlat" ? p.frames.find((f) => flatIds.has(f.hash)) : undefined;
  const reference = role === "darkFlat" ? flat : light;
  if (!reference || (role === "darkFlat" && reference.master)) return [];
  const items = p.frames.filter(
    (f) =>
      !f.missing &&
      (f.kind === role || (role === "darkFlat" && f.kind === "dark")) &&
      (!(role === "dark" || role === "darkFlat") || sameLength(f.exposure, reference.exposure)),
  );
  // Un flat saturé ne doit pas disqualifier les autres fichiers du lot.
  const key = groupKey(light);
  const refs = role === "flat" ? retained(p).filter(x => groupKey(x) === key) : [];
  const groups = role === "flat" ? batches(items, (f) => flatExclusion(f, light)) : [items];
  return groups.flatMap(lots)
    .map((frames) => {
      const errors = [...new Set(frames.flatMap((f) => mismatch(role, f, reference, light.filter)))];
      if (role === "flat" && !errors.includes("focal") &&
          refs.some(x => flatExclusion(frames[0],x) === "focalRange")) errors.push("focal");
      const gap = heatMatters(role, frames[0].exposure) ? temperatureGap(frames, [reference]) : 0;
      return { frames, errors, warnings: gap > 3 ? [heatNote(gap)] : [] };
    })
    .sort((a, b) => a.errors.length - b.errors.length || a.warnings.length - b.warnings.length || b.frames[0].date.localeCompare(a.frames[0].date));
}
export function calibration(p: StackProject, f: Frame, group?: Frame[]): Calibration {
  const c = choice(p, f);
  const get = (role: Role) =>
    (c.links[role] ?? []).map((hash) => {
      const item = p.frames.find((x) => x.hash === hash);
      if (!item || (item.kind !== role && !(role === "darkFlat" && item.kind === "dark")))
        throw Error(st("stack.calibration.findOrSelectAgain", { calibrations: kinds[role] }));
      return { ...item, kind: role };
    });
  const dark = get("dark");
  if (c.darkGainOverride) {
    const lights = group ?? retained(p).filter(x => groupKey(x) === groupKey(f));
    if (!gainMatches(c.darkGainOverride, lights, dark)) throw Error(st("stack.gain.changed"));
  }
  return {
    dark,
    flat: get("flat"),
    darkFlat: get("darkFlat"),
    bias: get("bias"),
    confirmSetup: c.confirmed,
    ...(c.darkGainOverride ? { darkGainOverride: structuredClone(c.darkGainOverride) } : {}),
  };
}
export function plans(p: StackProject, economic: boolean): Plan[] {
  const keep = retained(p),
    r = recipe(p),
    nights = batches(keep, (f) => f.night);
  if (!keep.length) throw Error(st("stack.calibration.noLightsRetained"));
  if (keep.some((f) => f.missing)) throw Error(st("stack.calibration.someRetainedLightsAreMissing"));
  if (!p.folder) throw Error(st("stack.calibration.chooseWorkingFolder"));
  if (nights.length > 1 && !r.nights) throw Error(st("stack.calibration.confirmTheFilterOrSplitTheNights"));
  return (r.nights === "separate" ? nights : [keep]).map((set) => {
    if (set.length < 2) throw Error(st("stack.calibration.eachResultNeedsAtLeastTwoExposures"));
    if (set.some(f => !sameOptics(set[0], f))) throw Error(st("stack.workflow.specifyTheFilterModel"));
    if (!knownBayer(set[0])) throw Error(st("stack.calibration.unknownBayerPattern"));
    if (set.some((f) => !(f.exposure > 0))) throw Error(st("stack.calibration.missingExposureTime"));
    const settings = batches(set, (f) => JSON.stringify([f.gain, f.offset])).map((g) => g[0]);
    if (settings.some((a) => settings.some((b) => clashes(a, b))))
      throw Error(st("stack.calibration.exposuresWithDifferentGainOrOffsetCannot"));
    if (r.settings.drizzle && set.length < 3) throw Error(st("stack.calibration.drizzleNeedsAtLeastThreeExposuresPer"));
    const groups = batches(set, groupKey).map((lights) => {
      if (!choice(p, lights[0]).confirmed) throw Error(st("stack.calibration.checkTheLinksForEachGroup"));
      const linked = calibration(p, lights[0], lights);
      const error = lights.map(f => refusal(f,linked)).find(Boolean);
      if (error) throw Error(error.text);
      return { lights, calibration: linked };
    });
    const reference = r.references[set[0].night] ?? null;
    return {
      groups,
      settings: { ...r.settings },
      confirmedFilter: r.nights === "together",
      economic,
      folder: p.folder,
      reference: set.some((f) => f.hash === reference) ? reference : null,
    };
  });
}
export function weights(prep: Prep, s: Settings) {
  const values = prep.frames.map(({ metrics: m, registration: r }) => {
    if (s.method !== "weighted") return 1;
    const n = Math.max(1e-10, m.noise * r.gain),
      w = Math.max(0.5, m.width);
    return s.priority === "sharp" ? 1 / w ** 2 : s.priority === "faint" ? 1 / n ** 2 : 1 / (w * n ** 2);
  });
  const mean = values.reduce((a, b) => a + b, 0) / values.length;
  return values.map((v) => v / mean);
}

/** Le choix enregistré au calcul prime toujours sur l’inventaire éditable. */
function reportChoices(p: StackProject, r: Report) {
  const frozen = new Map((r.plan ? reportLights(r) : []).map(f => [f.hash, f.filterChoice]));
  return r.preparation.frames.map(f => r.plan ? frozen.get(f.hash) : p.filterChoices?.[f.hash]);
}

function commonChoice(choices: (FilterChoice | undefined)[]): FilterChoice | undefined {
  const first = choices[0];
  if (!first || (!first.confirmed && !first.snapshot)) return undefined;
  if (!choices.every(c => sameFilterChoice(c, first) || (first.record && c?.kind === first.kind &&
      c.name === first.name && sameDefinition(c, first)))) return undefined;
  return structuredClone(first);
}

export function reportFilterChoice(p: StackProject, r: Report) {
  return commonChoice(reportChoices(p, r));
}

/** Un bilan contradictoire ne doit pas être réinterprété depuis le FILTER du FITS. */
export function handoffFilterChoice(p: StackProject, r: Report): FilterChoice | undefined {
  const choices = reportChoices(p, r);
  const common = commonChoice(choices);
  if (common || !choices.some(c => c?.record)) return common;
  const raw = choices.every(c => c?.raw === choices[0]?.raw) ? choices[0]?.raw ?? "" : "";
  return {
    raw, name: raw.slice(0, 66), kind: "unknown", confirmed: false,
    snapshot: { version: 1, source: "metadata", status: "ambiguous" },
  };
}
