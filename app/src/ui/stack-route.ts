import { st } from "../i18n/stack-messages.ts";
// Une cible à la fois. Les filtres et formats de capteur restent des recettes
// indépendantes, y compris quand une seule action lance plusieurs résultats.
import {
  batches,
  calibration,
  choice,
  doubleBias,
  fileName,
  flatExclusion,
  groupKey,
  labels,
  lots,
  median,
  mismatch,
  recipe,
  retained,
  roles,
  sameLabels,
  sameLength,
  sameLinks,
  type Choice,
  selected,
  targetKey,
  targets,
  type Frame,
  type StackProject,
} from "./stack-model.ts";
import { accepted, carry, suggest, summarize } from "./stack-summary.ts";

export type Mode = NonNullable<StackProject["scope"]>["mode"];
export interface Series {
  frames: Frame[];
  original: string;
  filter: string;
  include: boolean;
}
export interface Pick {
  mode: Mode;
  night: string;
  rows: Series[];
  confirmed: boolean;
}
export const objects = (p: StackProject) =>
  batches(
    p.frames.filter((f) => !f.library && !f.master && f.kind === "light"),
    (f) => f.object,
  ).sort((a, b) => b.length - a.length);

export function pickFor(p: StackProject, frames: Frame[]): Pick {
  const ids = new Set(p.scope?.hashes);
  const old = frames.find((f) => ids.has(f.hash));
  const original = (f: Frame) => p.originals[f.hash]?.filter ?? f.filter;
  const rows = batches(frames, (f) => JSON.stringify([f.night, original(f), targetKey(f)])).map((group) => ({
    frames: group,
    original: original(group[0]),
    filter: group[0].filter,
    include: !old || group.some((f) => ids.has(f.hash)),
  }));
  const mode = old ? p.scope!.mode : "together";
  // Une nuit non visitée n’est pas une série décochée.
  if (mode === "one") for (const row of rows) if (row.frames[0].night !== old!.night) row.include = true;
  return {
    mode,
    night: (old ?? frames[0]).night,
    rows,
    confirmed:
      !!old &&
      mode === "together" &&
      frames.filter((f) => ids.has(f.hash)).every((f) => p.recipes[targetKey(f)]?.nights === "together"),
  };
}
export const nightsOf = (pick: Pick) =>
  batches(
    pick.rows.flatMap((r) => r.frames),
    (f) => f.night,
  );
export const visible = (pick: Pick) => pick.rows.filter((r) => pick.mode !== "one" || r.frames[0].night === pick.night);
const chosen = (pick: Pick) => visible(pick).filter((r) => r.include);
export const askFilters = (pick: Pick) => {
  const rows = visible(pick);
  return rows.length > 1 || rows.some((r) => !r.filter || !r.include || r.filter !== r.original);
};
export function forecast(pick: Pick) {
  const groups = new Map<string, Series[]>();
  for (const row of chosen(pick)) {
    const f = row.frames[0];
    const key = JSON.stringify([targetKey({ ...f, filter: row.filter }), pick.mode === "separate" ? f.night : ""]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(row);
  }
  const sets = [...groups.values()];
  return { sets, mixed: sets.some((s) => s.length > 1), frames: sets.flat().flatMap((r) => r.frames) };
}
export function seriesKeys(p: StackProject) {
  if (!p.scope) return [p.target];
  const ids = new Set(p.scope.hashes);
  return targets(p)
    .filter((set) => set.some((f) => ids.has(f.hash)))
    .sort((a, b) => b.length - a.length)
    .map((g) => targetKey(g[0]));
}
export function suggestSeries(p: StackProject) {
  const current = p.target;
  let changed = false;
  try {
    for (const key of seriesKeys(p)) {
      p.target = key;
      if (suggest(p)) changed = true;
    }
  } finally {
    p.target = current;
  }
  return changed;
}
export function applyPick(p: StackProject, pick: Pick) {
  const { frames, mixed } = forecast(pick);
  if (!frames.length) throw Error(st("stack.selection.chooseAtLeastOneSeries"));
  if (mixed && !pick.confirmed) throw Error(st("stack.selection.confirmThatTheSeriesUseTheSame"));
  // Deux calibrations manuelles distinctes ne peuvent pas devenir le même groupe.
  const manual = new Map<string, Choice["links"]>();
  for (const row of chosen(pick)) {
    for (const f of row.frames) {
      const was = p.choices[groupKey(f)];
      if (!was || was.auto || (!was.confirmed && !Object.keys(was.links).length)) continue;
      const to = groupKey({ ...f, filter: row.filter });
      const value = was.links;
      if (manual.has(to) && !sameLinks(manual.get(to)!, value))
        throw Error(st("stack.selection.theseSeriesHaveDifferentCalibrationsCheckTheir"));
      manual.set(to, structuredClone(value));
    }
  }
  for (const { frames: group, filter } of chosen(pick)) {
    for (const f of group) {
      if (f.filter === filter) continue;
      const target = targetKey(f),
        key = groupKey(f);
      p.originals[f.hash] ??= labels(f);
      f.filter = filter;
      carry(p, f, target, key);
      choice(p, f).confirmed = false;
      if (sameLabels(p.originals[f.hash], f)) delete p.originals[f.hash];
    }
  }
  for (const [key, links] of manual) {
    const dest = p.choices[key];
    if (dest?.auto || !dest || !sameLinks(dest.links, links))
      p.choices[key] = { links, auto: false, confirmed: false };
  }
  p.scope = { mode: pick.mode, hashes: frames.map((f) => f.hash) };
  const keys = seriesKeys(p);
  for (const target of keys) {
    p.target = target;
    recipe(p).nights = pick.mode === "separate" ? "separate" : pick.mode === "one" ? "" : "together";
  }
  p.target = keys[0];
}
export function results(p: StackProject) {
  return seriesKeys(p).map((target) => {
    const series = { ...p, target };
    return { series, first: selected(series)[0], summary: summarize(series) };
  });
}
export function pendingPlans(p: StackProject, economic: boolean) {
  const all = results(p);
  const stop = all.find((s) => s.summary.blocker);
  if (stop) throw Error(stop.summary.blocker);
  if (!all.length || all.some((s) => s.first.object !== all[0].first.object)) throw Error(st("stack.selection.chooseASingleTarget"));
  return all.flatMap(({ series }) => accepted(series, economic));
}

// Comparer en ADU à une brute du même capteur. Ni un fichier nommé DARK,
// ni un fond bas sans les mesures de structure ne suffisent à eux seuls.
export interface DarkLot {
  frames: Frame[];
  reference: Frame;
}
export function probableDarks(p: StackProject): DarkLot[] {
  const lights = selected(p).filter((f) => !f.missing && f.metrics && f.metrics.background > 0);
  const possible = p.frames.filter((f) => {
    const m = f.metrics;
    return (
      f.kind === "unknown" &&
      !f.missing &&
      !f.library &&
      !f.master &&
      !!m &&
      m.brightStructure === false &&
      m.saturation < 0.001 &&
      m.invalid === 0 &&
      m.noise > 1e-10 &&
      m.background >= 0 &&
      m.gradient <= 5 * m.noise
    );
  });
  return lots(possible).flatMap((frames) => {
    const f = frames[0];
    const refs = lights.filter((l) => sameLength(l.exposure, f.exposure) && !mismatch("dark", f, l, l.filter).length);
    if (!refs.length) return [];
    const sky = median(refs.map((l) => l.metrics!.background));
    const reference = refs.reduce((a, b) =>
      Math.abs(a.metrics!.background - sky) <= Math.abs(b.metrics!.background - sky) ? a : b,
    );
    const credible = frames.filter((x) => {
      const m = x.metrics!;
      const named = /(?:^|[^a-z])dark(?:s|frame)?(?:[^a-z]|$)/i.test(fileName(x.path));
      return (
        m.background + 3 * m.noise < sky * (named ? 0.6 : 0.3) &&
        (named || (frames.length >= 3 && x.camera && x.gain != null && x.temp != null))
      );
    });
    return credible.length ? [{ frames: credible, reference }] : [];
  });
}
export function classify(p: StackProject, frames: Frame[]) {
  const possible = new Set(probableDarks(p).flatMap((lot) => lot.frames));
  if (!frames.length || frames.some((f) => !possible.has(f))) throw Error(st("stack.selection.checkTheSelectedDarks"));
  for (const f of frames) {
    p.originals[f.hash] ??= labels(f);
    f.kind = "dark";
  }
  p.inferredDarks = [...new Set([...(p.inferredDarks ?? []), ...frames.map((f) => f.hash)])];
}
export function darkOptions(p: StackProject) {
  const ids = new Set(p.inferredDarks);
  const groups = batches(retained(p), groupKey);
  return lots(p.frames.filter((f) => f.kind === "dark" && ids.has(f.hash) && !f.missing)).flatMap((frames) => {
    const compatible = groups.filter((g) =>
      frames.every((f) => sameLength(f.exposure, g[0].exposure) && !mismatch("dark", f, g[0], g[0].filter).length),
    );
    if (!compatible.length) return [];
    const linked = compatible.filter(([f]) => choice(p, f).links.dark?.some((h) => frames.some((d) => d.hash === h)));
    const free = compatible.filter((lights) => {
      const c = choice(p, lights[0]);
      return (
        c.auto &&
        !c.links.dark?.length &&
        frames.every((d) => lights.every((l) => d.temp != null && l.temp != null && Math.abs(d.temp - l.temp) <= 3))
      );
    });
    return [{ frames, linked, free }];
  });
}
// Une correction de type retire aussi les associations désormais impossibles.
export function unclassify(p: StackProject, frame: Frame) {
  const inferred = p.inferredDarks?.includes(frame.hash);
  if (inferred) p.inferredDarks = p.inferredDarks!.filter((h) => h !== frame.hash);
  for (const c of Object.values(p.choices)) {
    for (const role of roles) {
      if (!c.links[role]?.includes(frame.hash)) continue;
      c.links[role] = c.links[role]!.filter((h) => h !== frame.hash);
      if (role === "flat" && !c.links.flat?.length) c.links.darkFlat = [];
      c.confirmed = false;
      if (inferred && role === "dark" && !c.links.dark?.length && !c.links.flat?.length && !c.links.bias?.length)
        c.auto = true;
    }
  }
}

/** Exclusions certaines pour toutes les brutes de cette sélection seulement. */
export function discardedFlats(p: StackProject) {
  const refs = batches(selected(p), (f) => String(f.focal)).map((g) => g[0]);
  if (!refs.length) return [];
  return batches(p.frames.filter((f) => f.kind === "flat" && !f.missing && !f.library &&
    refs.every((r) => flatExclusion(f, r))), (f) => JSON.stringify([flatExclusion(f, refs[0]), f.focal, f.night]));
}
export function issueGroups(p: StackProject) {
  const discarded = new Set(discardedFlats(p).flat());
  const lights = selected(p);
  const local = p.frames.filter((f) => !f.missing && !f.master && !f.library);
  const unknown = lots(
    local.filter(
      (f) =>
        f.kind === "unknown" && (!p.scope || !f.exposure || lights.some((l) => sameLength(l.exposure, f.exposure))),
    ),
  );
  const flats = local.filter(
    (f) =>
      f.kind === "flat" && !discarded.has(f) &&
      !f.filter &&
      (!p.scope ||
        lights.some(
          (l) =>
            (!f.night ||
              !l.night ||
              f.night === l.night ||
              Math.abs(Date.parse(l.date) - Date.parse(f.date)) <= 86400000) &&
            f.width === l.width &&
            f.height === l.height &&
            f.bayer === l.bayer &&
            (!f.camera || !l.camera || f.camera.toLowerCase() === l.camera.toLowerCase()),
        )),
  );
  // Une ligne par dossier, séance et état, même si les durées des flats fluctuent de quelques ms.
  return [
    ...unknown,
    ...batches(flats, (f) =>
      JSON.stringify([
        f.path.slice(0, -fileName(f.path).length),
        groupKey({ ...f, exposure: 0 }),
        f.focal,
      ]),
    ),
  ];
}
export function toggleDark(p: StackProject, i: number) {
  const lot = darkOptions(p)[i];
  if (!lot) throw Error(st("stack.selection.checkTheCalibrationLinks"));
  for (const [f] of lot.linked.length ? lot.linked : lot.free) {
    const c = choice(p, f);
    c.links.dark = lot.linked.length ? [] : lot.frames.map((x) => x.hash);
    if (doubleBias(calibration(p, f))) c.links.bias = [];
    c.auto = !!lot.linked.length;
    c.confirmed = false;
  }
}
