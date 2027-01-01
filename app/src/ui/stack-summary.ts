import { resolveFilter, sameDefinition } from "./filter-model.ts";
import { st, civilNight, nightDate, stackCount, stackList, stackNumber, filterLabel } from "../i18n/stack-messages.ts";
import { sessionLanguage } from "../i18n/session.ts";
import { locales } from "../i18n/language.ts";
// Récapitulatif d’un empilement : ce que l’application propose, pourquoi, et les
// rares questions auxquelles seule la personne qui a fait les images peut répondre.
// Une proposition n’écrase jamais un choix fait à la main.
import {
  alreadyApplied,
  batches,
  candidates,
  clearDark,
  gainMatches,
  calibrationName,
  cautions,
  choice,
  clashes,
  fileName,
  filterKey,
  flatExclusion,
  compatibilityLabel,
  groupKey,
  heatMatters,
  ignoredHeat,
  kinds,
  knownBayer,
  median,
  MIN_REJECT,
  mismatch,
  plans,
  quality,
  recipe,
  refusal,
  retained,
  sameLinks,
  sameOptics,
  sameLength,
  seconds,
  selected,
  targetKey,
  temperatures,
  type Choice,
  type Frame,
  type Role,
  type StackProject,
  type Triage,
} from "./stack-model.ts";

/** Note en dessous de laquelle une pose est proposée à l’écart. */
export const WEAK = 60;
/** En dessous, une note relative au groupe n’a pas de sens. */
const COMPARABLE = 5;
/** Écart de largeur des étoiles à partir duquel deux parties d’une nuit diffèrent. */
const FOCUS = 1.15;
/** Un lot plus petit ajoute trop de bruit pour être relié d’office. */
const MIN_LOT = 5;

export interface Question {
  id: "variant" | "nights" | "single" | "flats";
  /** Nuit concernée, quand la question ne porte que sur l’une d’elles. */
  night?: string;
  title: string;
  text: string;
  options: [string, string][];
  value: string;
}
export interface Line {
  id: string;
  state: "ok" | "none" | "ask";
  title: string;
  shortTitle?: string;
  text: string;
  more: string[];
  warnings?: string[];
  action?: [string, string];
  /** Seconde action, affichée avant la principale. */
  also?: [string, string];
}
export interface Summary {
  lights: Frame[];
  nights: string[];
  questions: Question[];
  lines: Line[];
  /** Nombre d’images produites. */
  images: number;
  /** Fichiers absents dont ce calcul a besoin. */
  lost: Frame[];
  /** Ce qui empêche encore de lancer le calcul. */
  blocker: string;
}

const poses = (n: number) => stackCount("stack.count.pose", n);
export const hours = (s: number) => {
  const m = Math.round(s / 60);
  if (s < 60) return st("stack.progress.seconds", { seconds: Math.round(s) });
  return m < 60 ? st("stack.summary.minutes", { minutes: String(m) }) : st("stack.progress.hoursAndMinutes", { hours: Math.floor(m / 60), minutes: String(m % 60).padStart(2, "0") });
};
const secondsText = (n: number) => n.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: 3 }) + " s";
/** « 49 poses de 300 s », ou « 40 poses de 300 s + 12 de 60 s » quand les durées diffèrent. */
export function shots(frames: Frame[]) {
  const timed = frames.filter((f) => f.exposure > 0).sort((a, b) => b.exposure - a.exposure);
  const lots = batches(timed, (f) => stackNumber(f.exposure, 3));
  if (!lots.length) return poses(frames.length);
  const untimed = frames.length - timed.length;
  const rest = untimed ? st("stack.summary.withoutAnExposureTime", { count: untimed.toLocaleString(locales[sessionLanguage]) }) : "";
  // Au-delà de trois durées, la liste devient plus longue qu’utile.
  if (lots.length > 3) return st("stack.summary.exposureTimeRange", { exposures: poses(timed.length), minimum: stackNumber(timed.at(-1)!.exposure, 3), maximum: secondsText(timed[0].exposure), untimed: rest });
  return lots.map((g, i) => st("stack.summary.exposureTime", { exposures: i ? g.length.toLocaleString(locales[sessionLanguage]) : poses(g.length), duration: secondsText(g[0].exposure) })).join(" + ") + rest;
}
const from = (f: Frame) => civilNight(f.night)
  ? st("stack.summary.fromDate", { date: nightDate(f.night) })
  : st("stack.summary.withAnUnknownDate");
export const nightOf = (night: string) => civilNight(night)
  ? st("stack.summary.nightOf", { date: nightDate(night) })
  : st("stack.date.theUnknownNight");
const capital = (s: string) => s[0].toLocaleUpperCase(locales[sessionLanguage]) + s.slice(1);
const dated = (lots: Frame[][]) => {
  const known = uniq(lots.map((l) => l[0].night)).filter(civilNight).map(night => nightDate(night));
  return known.length ? st("stack.summary.theyWereTakenOn", { dates: list(known) }) : st("stack.summary.theirDateIsMissing");
};
const daysApart = (a: Frame, b: Frame) => Math.abs(Date.parse(a.night) - Date.parse(b.night)) / 86400000;
const instant = (f: Frame) => Date.parse(f.date.slice(0, 19).replace(" ", "T") + "Z") / 3600000;
const span = (g: Frame[]) => [Math.min(...g.map(instant)), Math.max(...g.map((f) => instant(f) + f.exposure / 3600))];
/** Heures entre deux séries. Une nuit passe minuit : les dates seules se trompent de session. */
function hoursApart(a: Frame[], b: Frame[]) {
  const [s, t] = span(a),
    [u, v] = span(b);
  const gap = Math.max(0, u - t, s - v);
  if (Number.isFinite(gap)) return gap;
  const days = daysApart(a[0], b[0]);
  return Number.isFinite(days) ? 24 * days : 1e6;
}
const list = (items: string[]) => stackList.format(items);
const uniq = <T>(items: T[]) => [...new Set(items)];
const settingsKey = (f: Frame) => JSON.stringify([f.gain, f.offset]);

/** Raisons de ne pas relier un lot compatible sans avis explicite. */
export function doubts(role: Role, frames: Frame[], reference: Frame): string[] {
  const f = frames[0];
  const oneSided = (a: unknown, b: unknown) => (a == null || a === "") !== (b == null || b === "");
  const heat = (v: Frame[]) => (v.some((x) => x.temp != null) ? 1 : null);
  return [
    oneSided(f.camera, reference.camera) ? st("stack.summary.cameraUnspecified") : "",
    oneSided(f.gain, reference.gain) ? st("stack.summary.gainUnspecified") : "",
    oneSided(f.offset, reference.offset) ? st("stack.summary.offsetUnspecified") : "",
    heatMatters(role, f.exposure) && oneSided(heat(frames), heat([reference]))
      ? st("stack.summary.temperatureUnspecified")
      : "",
    !f.master && frames.length < MIN_LOT ? st("stack.summary.only", { images: stackCount("stack.count.image", frames.length) }) : "",
  ].filter(Boolean);
}

/** Lots reliables sans question, le plus proche en premier. */
function sure(p: StackProject, lights: Frame[], role: Role): Frame[][] {
  const light = lights[0];
  const flatIds = new Set(choice(p, light).links.flat);
  const flat = role === "darkFlat" ? p.frames.find((f) => flatIds.has(f.hash)) : undefined;
  const reference = role === "darkFlat" && flat ? flat : light;
  const heat = (g: Frame[]) => {
    const t = g.flatMap((f) => (f.temp == null ? [] : [f.temp]));
    return t.length && reference.temp != null
      ? Math.floor(Math.abs(t.reduce((a, b) => a + b, 0) / t.length - reference.temp))
      : 0;
  };
  const far = (g: Frame[]) => hoursApart(g, role === "darkFlat" && flat ? [flat] : lights);
  // Quand la température ne compte pas, la date départage seule les lots.
  const warmth = (a: Frame[], b: Frame[]) => (role === "bias" || heatMatters(role, a[0].exposure) ? heat(a) - heat(b) : 0);
  return candidates(p, light, role)
    .filter((l) => !l.frames.some((f) => p.inferredDarks?.includes(f.hash)))
    .filter((l) => !l.errors.length && !l.warnings.length && !doubts(role, l.frames, reference).length)
    .map((l) => l.frames)
    .sort((a, b) => (role === "flat" ? +sameSession(b, lights) - +sameSession(a, lights) : 0) || +a[0].library - +b[0].library || warmth(a, b) || far(a) - far(b));
}

const hashes = (lot?: Frame[]) => lot?.map((f) => f.hash) ?? [];
/** Le flat a-t-il été pris la même nuit, ou à moins d’un jour d’elle ? */
const sameSession = (flat: Frame[], lights: Frame[]) => hoursApart(flat, lights) <= 24;

interface Proposal {
  links: Choice["links"];
  /** Flats utilisables à condition que le montage n’ait pas changé. */
  doubtful?: Frame[];
}
function proposal(p: StackProject, lights: Frame[], answer = recipe(p).flats): Proposal {
  const c = choice(p, lights[0]),
    before = c.links;
  const links: Record<Role, string[]> = { dark: [], flat: [], darkFlat: [], bias: [] };
  c.links = links;
  try {
    links.dark = hashes(sure(p, lights, "dark")[0]);
    const bias = hashes(sure(p, lights, "bias")[0]);
    if (!links.dark.length) links.bias = bias;
    // Sans niveau noir, diviser par le flat déformerait le fond.
    if (!links.dark.length && !links.bias.length && !alreadyApplied(lights[0], "dark")) return { links };
    let doubtful: Frame[] | undefined;
    for (const lot of sure(p, lights, "flat")) {
      links.flat = hashes(lot);
      const black = lot[0].master ? [] : hashes(sure(p, lights, "darkFlat")[0]);
      const usable = lot[0].master || black.length || bias.length;
      const near = sameSession(lot, lights);
      if (usable && !near) doubtful ??= lot;
      if (!usable || (!near && answer !== "yes")) {
        links.flat = [];
        continue;
      }
      links.darkFlat = black;
      if (!lot[0].master && !black.length) links.bias = bias;
      if (near) doubtful = undefined;
      break;
    }
    return { links, doubtful };
  } finally {
    c.links = before;
  }
}

const untouched = (c: Choice) => !!c.auto || (c.auto !== false && !c.confirmed && !Object.keys(c.links).length);

/** Trop peu d’étoiles pour aligner. Les étoiles ne sont pas cherchées sur les calibrations. */
const starless = (p: StackProject, f: Frame) =>
  !!f.metrics && f.metrics.stars < 4 && ["light", "unknown"].includes(p.originals[f.hash]?.kind ?? "light");
/** Poses moins nettes que la personne a choisi d’écarter. */
function softOut(p: StackProject): Frame[] {
  const soft = new Set(p.triage?.[p.target]?.soft);
  return selected(p).filter((f) => soft.has(f.hash) && p.excluded.includes(f.hash));
}
/** Poses que le choix des poses nettes n’a pas mises à part. */
function others(p: StackProject): Frame[] {
  const soft = new Set(softOut(p));
  return selected(p).filter((f) => !soft.has(f));
}
/** Poses à proposer à l’écart, avec leur raison. */
export function weak(p: StackProject) {
  return batches(selected(p), groupKey).flatMap((g) => {
    const blind = g.filter((f) => starless(p, f)).map((f) => ({ f, code: "starless", reason: st("stack.summary.almostNoStarsDetected") }));
    if (g.length < COMPARABLE) return blind;
    const low = quality(g).filter((x) => x.score != null && x.score < WEAK && !starless(p, x.f));
    return [...blind, ...low.map((x) => ({ f: x.f, code: x.worst, reason: why[x.worst] }))];
  });
}
/**
 * Cherche les moments où la netteté change au cours d’une série. La note compare
 * à la médiane : elle ne voit rien quand les poses les moins nettes dominent.
 */
export function focusChange(group: Frame[]): { soft: Frame[]; ratio: number; when: string } | undefined {
  const all = group.filter((f) => (f.metrics?.width ?? 0) > 0).sort((a, b) => a.date.localeCompare(b.date));
  const w = all.map((f) => f.metrics!.width),
    n = w.length;
  const spread = (from: number, to: number) => {
    const v = w.slice(from, to),
      m = median(v);
    return v.reduce((s, x) => s + Math.abs(x - m), 0);
  };
  // Coupures qui laissent le moins de variance dans chaque partie. Une médiane sur
  // trois poses retire d’abord les valeurs isolées. Une mise au point refaite dans
  // la nuit demande deux coupures.
  const sum = [0],
    square = [0];
  w.forEach((_, i) => {
    const v = median(w.slice(Math.max(0, i - 1), i + 2));
    sum.push(sum[i] + v);
    square.push(square[i] + v * v);
  });
  const variance = (from: number, to: number) => square[to] - square[from] - (sum[to] - sum[from]) ** 2 / (to - from);
  let one: number[] = [],
    two: number[] = [],
    least = [Infinity, Infinity];
  for (let i = COMPARABLE; i <= n - COMPARABLE; ++i) {
    const left = variance(0, i),
      single = left + variance(i, n);
    if (single < least[0]) [one, least] = [[0, i, n], [single, least[1]]];
    for (let j = i + COMPARABLE; j <= n - COMPARABLE; ++j) {
      const double = left + variance(i, j) + variance(j, n);
      if (double < least[1]) [two, least] = [[0, i, j, n], [least[0], double]];
    }
  }
  const cost = (edges: number[]) => edges.slice(1).reduce((s, to, i) => s + spread(edges[i], to), 0);
  const valid = (edges: number[]) => {
    const m = edges.slice(1).map((to, i) => median(w.slice(edges[i], to)));
    // Un écart faible, seul ou devant la dispersion des poses, n’est pas un changement.
    return m.slice(1).every((x, i) => {
      const [lo, hi] = [Math.min(x, m[i]), Math.max(x, m[i])];
      return hi / lo >= FOCUS && hi - lo >= (3 * cost(edges)) / n;
    });
  };
  const edges = [two, one].find((x) => x.length && valid(x));
  if (!edges) return;
  const parts = edges.slice(1).map((to, i) => ({ from: edges[i], to, width: median(w.slice(edges[i], to)) }));
  const best = Math.min(...parts.map((x) => x.width));
  const blurred: { from: number; to: number }[] = [];
  for (const { from, to, width } of parts) {
    if (width < FOCUS * best) continue;
    if (blurred.at(-1)?.to === from) blurred.at(-1)!.to = to;
    else blurred.push({ from, to });
  }
  const measured = blurred.flatMap((x) => all.slice(x.from, x.to));
  // Une pose sans mesure appartient à la partie où elle a été prise.
  const inside = (f: Frame) =>
    !!f.date && blurred.some(({ from, to }) => (!from || f.date > all[from - 1].date) && (to === n || f.date < all[to].date));
  const soft = group.filter((f) => ((f.metrics?.width ?? 0) > 0 ? measured.includes(f) : inside(f)));
  const sharp = all.filter((f) => !measured.includes(f));
  const at = (i: number) => all[i].date.slice(11, 16);
  const when = all.every((f) => f.date.length >= 16)
    ? list(blurred.map(({ from, to }) => (!from ? st("stack.summary.before", { time: at(to) }) : to === n ? st("stack.summary.from", { time: at(from) }) : st("stack.summary.fromTo", { start: at(from), end: at(to) })))) + " UTC"
    : st("stack.summary.onSomeOfTheExposures");
  const mid = (v: Frame[]) => median(v.map((f) => f.metrics!.width));
  return { soft, ratio: mid(measured) / mid(sharp), when };
}
const focusChanges = (p: StackProject, frames = retained(p)) => batches(frames, groupKey).flatMap((g) => focusChange(g) ?? []);
/** Poses retenues, signalées comme moins nettes que les autres. */
export const blurred = (p: StackProject) => new Set(focusChanges(p).flatMap((x) => hashes(x.soft)));
/** Ce que l’on gagne et ce que l’on perd en écartant `soft` des poses `from`, par image produite. */
function trades(p: StackProject, from: Frame[], soft: Frame[]) {
  const out = new Set(soft);
  const separate = recipe(p).nights === "separate";
  const width = (v: Frame[]) => {
    const w = v.flatMap((f) => ((f.metrics?.width ?? 0) > 0 ? [f.metrics!.width] : []));
    return Math.round((10 * w.reduce((a, b) => a + b, 0)) / w.length) / 10;
  };
  const px = (n: number) => n.toLocaleString(locales[sessionLanguage], { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const images = separate ? batches(from, (f) => f.night) : [from];
  return images
    .filter((all) => all.some((f) => out.has(f)))
    .map((all) => {
      const kept = all.filter((f) => !out.has(f));
      // Le bruit d’une moyenne suit la racine du temps de pose.
      const noise = Math.sqrt(seconds(all) / seconds(kept));
      return {
        image: images.length > 1 ? nightOf(all[0].night) : "",
        // Une autre nuit, encore moins nette, peut masquer le gain.
        stars: width(kept) < width(all) ? st("stack.summary.averageStarWidthPxInsteadOfPx", { keptWidth: px(width(kept)), allWidth: px(width(all)) }) : st("stack.summary.noImprovementInAverageStarWidth"),
        left: hours(seconds(kept)),
        total: hours(seconds(all)),
        noise: !Number.isFinite(noise)
          ? ""
          : noise >= 1.95
            ? st("stack.summary.aboutTimesAsMuchNoise", { factor: noise.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: 1 }) })
            : st("stack.summary.aboutMoreNoise", { percent: Math.max(1, Math.round(100 * (noise - 1))) }),
      };
    });
}
function focusLines(p: StackProject): Line[] {
  const all = selected(p),
    out = softOut(p),
    changes = focusChanges(p),
    lines: Line[] = [];
  const causes =
    st("stack.summary.focusMayHaveShiftedForExampleAfter");
  const inspect = (f: Frame): [string, string] => [`inspect:${all.indexOf(f)}`, st("stack.summary.examineTheseExposures")];
  const noise = (set: ReturnType<typeof trades>) =>
    set.filter((t) => t.noise).map((t) => st("stack.summary.expectInTheBackground", { image: t.image ? st("stack.summary.of2", { night: t.image }) : "", noise: t.noise }));
  if (out.length) {
    const set = trades(p, [...retained(p), ...out], out);
    lines.push({
      id: "sharp",
      state: "ok",
      title: st("stack.summary.softExcluded", { count: out.length }),
      text: set
        .map((t) => st("stack.summary.ofExposureTimeRemainsOutOf", { stars: capital((t.image ? `${t.image} : ` : "") + t.stars), remaining: t.left, total: t.total }))
        .join(" "),
      more: [causes, ...noise(set)],
      also: ["softBack", out.length > 1 ? st("stack.summary.bringThemBack") : st("stack.summary.bringItBack")],
      action: inspect(out[0]),
    });
  }
  if (changes.length) {
    const soft = changes.flatMap((x) => x.soft),
      set = trades(p, retained(p), soft);
    const text = changes.map(
      ({ soft, ratio, when }) => st("stack.summary.starsAreWider", { night: capital(nightOf(soft[0].night)), time: when, percent: Math.round(100 * (ratio - 1)) }),
    );
    lines.push({
      id: "focus",
      state: "none",
      title: st("stack.summary.lessSharpThanTheOthers", { exposures: poses(soft.length) }),
      text: st("stack.summary.theyStayInTheStack", { measurements: text.join(" "), result: set
        .map((t) => st("stack.summary.withoutThemExpectWithOfExposureTime", { image: t.image ? st("stack.summary.for", { night: t.image }) : "", stars: t.stars, remaining: t.left, total: t.total }))
        .join(" ") }),
      more: [causes, ...noise(set), st("stack.summary.keepingAllExposuresOftenHelpsAFaint")],
      also: ["sharpOnly", st("stack.summary.stackOnlyTheSharpExposures")],
      action: inspect(soft[0]),
    });
  }
  return lines;
}
/** Écarte les poses signalées comme moins nettes, ou les reprend toutes. */
export function sharpOnly(p: StackProject, only: boolean) {
  const t = ((p.triage ??= {})[p.target] ??= { auto: false, hashes: [] });
  const out = softOut(p);
  if (only) {
    out.push(...focusChanges(p).flatMap((x) => x.soft));
    t.soft = hashes(out);
    p.excluded = uniq([...p.excluded, ...t.soft]);
  } else {
    delete t.soft;
    p.excluded = p.excluded.filter((h) => !out.some((f) => f.hash === h));
  }
  suggest(p);
}
function triage(p: StackProject) {
  const all = selected(p);
  p.triage ??= {};
  // Après une correction de cible ou de filtre, les exclusions proposées sous
  // l’ancien nom restent des propositions.
  const mine = new Set(all.map((f) => f.hash));
  let moved = false;
  const soft: string[] = [];
  for (const [key, t] of Object.entries(p.triage)) {
    if (key !== p.target && t.soft) {
      soft.push(...t.soft.filter((h) => mine.has(h)));
      t.soft = t.soft.filter((h) => !mine.has(h));
    }
    const shared = new Set(t.auto && key !== p.target ? t.hashes.filter((h) => mine.has(h)) : []);
    if (!shared.size) continue;
    moved = true;
    t.hashes = t.hashes.filter((h) => !shared.has(h));
    p.excluded = p.excluded.filter((h) => !shared.has(h));
  }
  if (!p.triage[p.target]) {
    // Projet antérieur au récapitulatif : ses exclusions viennent de la personne.
    const chosen = all.some((f) => p.excluded.includes(f.hash) && !soft.includes(f.hash));
    const checked = batches(all, groupKey).some((g) => choice(p, g[0]).confirmed);
    p.triage[p.target] = { auto: moved || (!chosen && !checked), hashes: [] };
  }
  const t = p.triage[p.target];
  // Une pose reprise à la main n’est plus à part.
  if (t.soft || soft.length) t.soft = uniq([...(t.soft ?? []), ...soft]).filter((h) => p.excluded.includes(h));
  // Sous leur nouveau nom, des poses floues seules n’ont plus rien de moins net que les autres.
  if (soft.length)
    for (const g of batches(all, groupKey)) {
      if (g.some((f) => !p.excluded.includes(f.hash))) continue;
      const alone = new Set(hashes(g).filter((h) => t.soft!.includes(h)));
      t.soft = t.soft!.filter((h) => !alone.has(h));
      p.excluded = p.excluded.filter((h) => !alone.has(h));
    }
  if (!t.auto) return;
  const apart = new Set(t.soft);
  const base = p.excluded.filter((h) => !t.hashes.includes(h) && !apart.has(h));
  const found = weak(p)
    .map((x) => x.f.hash)
    .filter((h) => !base.includes(h));
  const out = new Set([...base, ...apart, ...found]);
  t.hashes = [...t.hashes.filter((h) => !mine.has(h)), ...(all.filter((f) => !out.has(f.hash)).length >= 2 ? found : [])];
  // Une pose faible et moins nette reste une proposition de la note, même sans ce choix.
  if (t.soft) t.soft = t.soft.filter((h) => !t.hashes.includes(h));
  p.excluded = [...base, ...(t.soft ?? []), ...t.hashes];
}
/** Une cible renommée garde ce qui a été décidé à la main sous son ancien nom. */
export function carry(p: StackProject, f: Frame, target: string, group: string) {
  const to = targetKey(f),
    key = groupKey(f);
  // Un nom déjà utilisé puis abandonné ne garde que des décisions périmées.
  const others = p.frames.filter((x) => x !== f && x.kind === "light" && targetKey(x) === to);
  if (to !== target) {
    const triage = (p.triage ??= {}),
      stale = triage[to];
    if (triage[target] && !others.length && stale) {
      if (stale.auto) p.excluded = p.excluded.filter((h) => !stale.hashes.includes(h));
      if (stale.soft) triage[target].soft = uniq([...(triage[target].soft ?? []), ...stale.soft]);
      delete triage[to];
    }
    if (triage[target] && !triage[target].auto) triage[to] ??= { auto: false, hashes: [] };
    if (p.recipes[target] && !(p.recipes[to] && others.length)) p.recipes[to] = { ...structuredClone(p.recipes[target]), nights: "" };
  }
  const c = p.choices[group];
  if (key === group || !c) return;
  if (!others.some((x) => groupKey(x) === key)) delete p.choices[key];
  if (!untouched(c)) p.choices[key] ??= { links: structuredClone(c.links), confirmed: false, auto: false };
}
/** Changer de fiche n’autorise pas à remplacer les flats d’une recette.
 * Conserver les liens à contrôler et invalider les accords concernés. */
export function assignFilter(p: StackProject, frames: Frame[], value: NonNullable<Frame["filterChoice"]>) {
  for (const f of frames) {
    const raw = p.originals[f.hash]?.filter ?? f.filter;
    const next = { ...value, raw };
    if (!next.record && next.snapshot && resolveFilter(raw).status === "ambiguous") {
      next.snapshot = { ...next.snapshot, status: "ambiguous" };
    }
    const target = targetKey(f), group = groupKey(f);
    const changed = JSON.stringify(filterKey(f.filterChoice)) !== JSON.stringify(filterKey(next)) ||
      !sameDefinition(f.filterChoice, next);
    (p.filterChoices ??= {})[f.hash] = f.filterChoice = next;
    if (!changed) continue;
    if (f.kind === "light") {
      const previous = p.choices[group];
      carry(p, f, target, group);
      if (p.target === target) p.target = targetKey(f);
      const current = choice(p, f);
      if (previous && !Object.keys(current.links).length) current.links = structuredClone(previous.links);
      current.auto = current.confirmed = false;
      const r = p.recipes[targetKey(f)];
      if (r) { r.nights = ""; delete r.flats; }
    }
    if (f.kind === "flat") {
      // Un flat renommé ne doit pas non plus remplacer automatiquement
      // le lot déjà retenu dans sa nouvelle série.
      for (const light of p.frames) {
        if (light.kind !== "light") continue;
        const c = p.choices[groupKey(light)];
        if (c && (c.links.flat?.includes(f.hash) || (c.auto && sameOptics(f, light))))
          c.auto = c.confirmed = false;
      }
    }
  }
}

/** Le tri de la cible devient celui de la personne et n’est plus recalculé. */
export function ownTriage(p: StackProject) {
  own(p, false);
}
function own(p: StackProject, auto: boolean) {
  const soft = p.triage?.[p.target]?.soft?.filter((h) => p.excluded.includes(h)) ?? [];
  const t: Triage = { auto, hashes: [], ...(soft.length ? { soft } : {}) };
  (p.triage ??= {})[p.target] = t;
}
export function setTriage(p: StackProject, propose: boolean) {
  // Le choix de n’empiler que les poses nettes a son propre bouton.
  const mine = new Set(hashes(others(p))),
    soft = softOut(p);
  p.excluded = p.excluded.filter((h) => !mine.has(h));
  own(p, propose);
  if (soft.length) {
    // Les poses rendues par le tri rejoignent la partie où elles ont été prises.
    const again = focusChanges(p, selected(p)).flatMap((x) => x.soft);
    const t = p.triage![p.target];
    t.soft = uniq(hashes([...soft, ...again]));
    p.excluded = uniq([...p.excluded, ...t.soft]);
  }
  suggest(p);
}

/** Remplit les choix encore libres. Renvoie vrai si la recette a changé. */
export function suggest(p: StackProject): boolean {
  if (!selected(p).length) return false;
  const picture = () =>
    JSON.stringify([p.excluded, batches(retained(p), groupKey).map((g) => [choice(p, g[0]).links, choice(p, g[0]).confirmed])]);
  const before = picture();
  triage(p);
  for (const g of batches(retained(p), groupKey)) {
    const c = choice(p, g[0]);
    if (c.darkGainOverride) {
      const ids = new Set(c.links.dark);
      const darks = p.frames.filter(f => ids.has(f.hash));
      if (c.auto || !gainMatches(c.darkGainOverride, g, darks)) clearDark(c);
    }
    if (!untouched(c)) {
      // Un ancien projet peut contenir un lot désormais exclu. Ne pas lui substituer un autre lot.
      if (c.links.flat?.length) {
        const excluded = new Set(p.frames.filter((f) => f.kind === "flat" && g.some((l) => flatExclusion(f, l))).map((f) => f.hash));
        c.links.flat = c.links.flat.filter((id) => !excluded.has(id));
        if (!c.links.flat.length) {
          c.links.darkFlat = [];
          if (c.links.dark?.length) c.links.bias = [];
        }
      }
      continue;
    }
    const { links } = proposal(p, g);
    if (!sameLinks(links, c.links)) c.confirmed = false;
    c.links = links;
    c.auto = true;
  }
  return before !== picture();
}

export function answer(p: StackProject, id: Question["id"], value: string, night?: string) {
  const keep = retained(p),
    r = recipe(p);
  // La réponse vaut aussi pour les poses floues déjà à part : elles ne reviendront pas contre elle.
  const pool = [...keep, ...softOut(p)],
    t = p.triage?.[p.target];
  const drop = (test: (f: Frame) => boolean) => {
    const out = hashes(pool.filter(test));
    p.excluded = uniq([...p.excluded, ...out]);
    if (t?.soft) t.soft = t.soft.filter((h) => !out.includes(h));
  };
  if (id === "nights") r.nights = value === "together" ? "together" : "separate";
  if (id === "flats") r.flats = value === "yes" ? "yes" : "no";
  if (id === "variant") {
    const here = (f: Frame) => night === undefined || f.night === night;
    const chosen = keep.find((f) => here(f) && settingsKey(f) === value);
    if (chosen) drop((f) => here(f) && clashes(f, chosen));
  }
  if (id === "single") {
    if (value === "together") r.nights = "together";
    else {
      const alone = batches(keep, (f) => f.night).filter((g) => g.length < 2).map((g) => g[0].night);
      drop((f) => alone.includes(f.night));
    }
  }
  suggest(p);
}

function questions(p: StackProject): Question[] {
  const keep = retained(p),
    r = recipe(p),
    out: Question[] = [];
  const nights = batches(keep, (f) => f.night);
  const separate = r.nights === "separate";
  if (nights.length > 1 && (!p.scope || !r.nights)) {
    const filter = keep[0].filter;
    out.push({
      id: "nights",
      title: nights.length === 2 ? st("stack.summary.sameFilterOnBothNights") : st("stack.summary.sameFilterOnAllNights", { nights: nights.length }),
      text: st("stack.summary.chooseYesForOneImageOrOne", { filter: filter ? st("stack.summary.theyAreAllLabelled", { filter: filterLabel(filter) }) : st("stack.summary.theirFilterIsUnspecified") }),
      options: [
        ["together", st("stack.summary.yesCombineThem")],
        ["separate", st("stack.summary.noOrIMUnsure")],
      ],
      value: r.nights,
    });
  }
  // Des gains différents ne partagent ni le même niveau noir ni la même échelle.
  for (const set of separate ? nights : nights.length < 2 || r.nights ? [keep] : []) {
    const options = batches(set, settingsKey)
      .filter(([a]) => set.some((b) => clashes(a, b)))
      .sort((a, b) => seconds(b) - seconds(a));
    if (!options.length) continue;
    out.push({
      id: "variant",
      ...(separate ? { night: set[0].night } : {}),
      title: separate && nights.length > 1 ? st("stack.summary.whichSettingsShouldBeStackedFor", { night: nightOf(set[0].night) }) : st("stack.summary.whichSettingsShouldBeStacked"),
      text: st("stack.summary.exposuresWithDifferentGainOrOffsetCannot"),
      options: options.map((g) => [
        settingsKey(g[0]),
        st("stack.summary.gainOffset", { gain: String(g[0].gain ?? "?"), offset: String(g[0].offset ?? "?"), exposures: poses(g.length), duration: hours(seconds(g)) }),
      ]),
      value: "",
    });
  }
  const alone = separate ? nights.filter((g) => g.length < 2) : [];
  if (alone.length && alone.length < nights.length)
    out.push({
      id: "single",
      title: alone.length > 1 ? st("stack.summary.theseNightsHaveOnlyOneExposureEach") : st("stack.summary.thisNightHasOnlyOneExposure"),
      text: st("stack.summary.stackingNeedsTwoExposures", { nights: capital(list(alone.map((g) => nightOf(g[0].night)))) }),
      options: [
        ["drop", alone.length > 1 ? st("stack.summary.setThemAside") : st("stack.summary.setItAside")],
        ["together", st("stack.summary.sameFilterCombineAllNights")],
      ],
      value: "",
    });
  // Calculé sans la réponse, pour que les dates restent affichées ensuite.
  const doubtful = batches(keep, groupKey)
    .filter((g) => untouched(choice(p, g[0])))
    .flatMap((g) => proposal(p, g, "yes").doubtful ?? [])
    .map((f) => [f]);
  if (doubtful.length)
    out.push({
      id: "flats",
      title: st("stack.summary.sameOpticalSetupAsTheFlats"),
      text: st("stack.summary.cameraRotationFocusAndFilterMustMatch", { dates: dated(doubtful) }),
      options: [
        ["yes", st("stack.summary.yesUseThem")],
        ["no", st("stack.summary.noOrIMUnsure")],
      ],
      value: r.flats ?? "",
    });
  return out;
}

const why = {
  stars: st("stack.summary.fewStarsDetected"),
  width: st("stack.summary.broadStars"),
  round: st("stack.summary.elongatedStars"),
  background: st("stack.summary.backgroundTooBright"),
  gradient: st("stack.summary.unevenBackground"),
};
function triageLine(p: StackProject): Line {
  const all = others(p),
    out = all.filter((f) => p.excluded.includes(f.hash)),
    t = p.triage?.[p.target];
  const line: Pick<Line, "id" | "state" | "more"> = { id: "triage", state: "ok", more: [] };
  const proposed = t?.auto ? out.filter((f) => t.hashes.includes(f.hash)) : [];
  if (proposed.length) {
    const reasons = batches(
      weak(p).filter((x) => t!.hashes.includes(x.f.hash)),
      (x) => x.code,
    ).sort((a, b) => b.length - a.length);
    const others = out.length - proposed.length;
    return {
      ...line,
      title: st("stack.summary.suggestedExclusions", { count: proposed.length }),
      text: st("stack.summary.less", { prefix: reasons.length > 1 ? st("stack.summary.mainReason") : st("stack.summary.reason"), reason: reasons[0][0].reason, duration: hours(seconds(proposed)) }),
      more: [
        ...reasons.map((g) => `${poses(g.length)} · ${g[0].reason}`),
        ...batches(proposed, (f) => f.night).map((g) => `${capital(nightOf(g[0].night))} · ${poses(g.length)}`),
        ...(others ? [st("stack.summary.alreadySetAsideForOtherReasons", { exposures: poses(others) })] : []),
        st("stack.summary.theScoreComparesEachExposureWithOthers", { threshold: WEAK }),
      ],
      action: ["keepAll", st("stack.summary.keepAll")],
    };
  }
  if (out.length)
    return {
      ...line,
      title: st("stack.summary.setAside", { exposures: poses(out.length) }),
      text: st("stack.summary.yourChoiceIsSavedLess", { duration: hours(seconds(out)) }),
      more: [st("stack.summary.reviewIndividualExposuresInAdjustEachStep")],
      action: ["proposeAgain", st("stack.summary.restoreTheSuggestedSelection")],
    };
  const blind = all.filter((f) => starless(p, f)).length;
  if (all.length - blind < 2 && blind)
    return {
      ...line,
      state: "none",
      title: st("stack.summary.almostNoStarsDetected2"),
      text: st("stack.summary.theseExposuresAreUnlikelyToAlignInspect"),
      action: ["inspect:0", st("stack.summary.examineExposures")],
    };
  const comparable = batches(all, groupKey).some((g) => g.length >= COMPARABLE);
  const found = weak(p).filter((x) => all.includes(x.f)).length,
    apart = softOut(p).length;
  if (found && t?.auto)
    return {
      ...line,
      state: "none",
      title: st("stack.summary.fewUsableExposures"),
      text: st("stack.summary.fewUsable", { count: found }),
      action: ["inspect:0", st("stack.summary.examineExposures")],
    };
  return {
    ...line,
    title: apart
      ? st("stack.summary.retained", { count: all.length })
      : found || !comparable || focusChanges(p).length
        ? st("stack.summary.allExposuresRetained")
        : st("stack.summary.allExposuresLookGood"),
    text: found
      ? st("stack.summary.weakRetained", { count: found })
      : comparable
        ? apart ? st("stack.summary.noOtherExclusions") : st("stack.summary.noExclusions")
        : st("stack.summary.thereAreTooFewExposuresToCompare"),
    ...(found ? { more: [st("stack.summary.youKeptThem")], action: ["proposeAgain", st("stack.summary.restoreTheSuggestedSelection")] as [string, string] } : {}),
  };
}

const named = (role: Role, frames: Frame[]) => {
  const one = calibrationName(role);
  return frames[0].master ? st("stack.summary.master", { calibration: one }) : stackCount(`stack.count.${role}`, frames.length);
};
/** Meilleurs dark-flats d’un lot de flats qui n’est pas encore relié. */
function darkFlatsFor(p: StackProject, light: Frame, flats: Frame[]) {
  const c = choice(p, light),
    before = c.links;
  c.links = { ...before, flat: hashes(flats) };
  try {
    return candidates(p, light, "darkFlat")[0];
  } finally {
    c.links = before;
  }
}
const choose = st("stack.summary.youCanChooseASetInAdjust");
/** Pourquoi rien n’a été relié pour ce rôle, et ce qu’il est possible de faire. */
function absence(p: StackProject, lights: Frame[], role: "dark" | "flat"): { text: string; advice?: string } {
  const light = lights[0];
  // La durée seule ne permet pas de reconnaître un dark.
  const maybe = p.frames.filter((f) => f.kind === "unknown" && !f.missing && f.exposure === light.exposure).length;
  if (role === "dark" && maybe && !candidates(p, light, role).length)
    return {
      text: st("stack.summary.unknownMatchingExposure", { count: maybe, duration: secondsText(light.exposure) }),
      advice: st("stack.summary.checkTheseImagesBeforeLinkingThem"),
    };
  const every = p.frames.filter((f) => f.kind === role && !f.missing);
  if (!every.length)
    return {
      text: p.frames.some((f) => f.kind === role)
        ? st("stack.summary.calibrationMissing", { calibrations: kinds[role].toLowerCase() })
        : st("stack.summary.calibrationAbsent", { calibration: calibrationName(role) }),
    };
  if (role === "flat" && every.every((f) => flatExclusion(f, light))) {
    const saturated = every.filter((f) => flatExclusion(f, light) === "saturated").length;
    const reasons = [saturated && st("stack.summary.saturatedFlats", { count: saturated }),
      every.length > saturated && st("stack.summary.flatsOutsideRange", { count: every.length - saturated })];
    return { text: st("stack.summary.flatsExcluded", { reasons: list(reasons.filter((reason): reason is string => !!reason)) }) };
  }
  const lots = candidates(p, light, role);
  if (!lots.length) {
    const found = uniq(every.map((f) => f.exposure)).sort((a, b) => a - b);
    return {
      text:
        light.exposure > 0
          ? st("stack.summary.darksOfAreNeededTheAvailableOnes", { required: secondsText(light.exposure), available: list(found.slice(0, 4).map(secondsText)) })
          : st("stack.summary.theLightsExposureTimeIsUnspecified"),
    };
  }
  const proposed = new Set(proposal(p, lights, "yes").links[role]);
  const ready = p.frames.filter((f) => proposed.has(f.hash));
  if (ready.length)
    return {
      text:
        role === "dark" || choice(p, light).auto === false || sameSession(ready, lights)
          ? st("stack.summary.aCompatibleSetIsAvailableLinkIt")
          : st("stack.summary.theFlatsAreFromAnotherSession", { dates: dated([ready]) }),
      advice: choose,
    };
  const best = lots[0];
  const name = `${kinds[role].toLowerCase()} ${from(best.frames[0])}`;
  if (best.errors.length) {
    if (role === "flat" && best.errors.length === 1 && best.errors[0] === "filter") {
      const other = best.frames[0].filter;
      const missing = [other ? "" : st("stack.summary.forTheFlats"), light.filter ? "" : st("stack.summary.forTheLights")].filter(Boolean);
      return {
        text: other ? st("stack.summary.theAvailableFlatsAreForFilter", { filter: filterLabel(other) }) : st("stack.summary.theFilterOfTheAvailableFlatsIs"),
        ...(missing.length
          ? { advice: st("stack.summary.specifyTheFilterAtIdentifyTheImages", { appliesTo: list(missing) }) }
          : {}),
      };
    }
    return { text: st("stack.summary.calibrationIncompatible", { calibrations: name, reasons: list(best.errors.map(compatibilityLabel)) }) };
  }
  const unsure = [...best.warnings, ...doubts(role, best.frames, light)];
  if (unsure.length) return { text: st("stack.summary.calibrationToReview", { calibrations: name, reasons: list(unsure) }), advice: choose };
  if (role === "flat") {
    const { dark, bias } = proposal(p, lights).links;
    if (!dark?.length && !bias?.length) return { text: st("stack.summary.theLightsAlsoNeedDarksOrBiases") };
    const found = darkFlatsFor(p, light, best.frames);
    if (found) {
      const why = found.errors.length ? found.errors.map(compatibilityLabel) : [...found.warnings, ...doubts("darkFlat", found.frames, best.frames[0])];
      if (why.length) return { text: st("stack.summary.theAvailableFlatsHaveDarkFlatsCheck", { reasons: list(why) }), advice: choose };
    }
    return { text: st("stack.summary.theAvailableFlatsNeedDarkFlatsOr") };
  }
  return { text: st("stack.summary.aCompatibleSetIsAvailableLinkIt"), advice: choose };
}
const purpose = {
  dark: st("stack.summary.aDarkIsTakenWithTheSensor"),
  flat: st("stack.summary.aFlatIsAnImageOfAn"),
};
function calibrationLine(p: StackProject, role: "dark" | "flat"): Line {
  const groups = batches(retained(p), groupKey);
  const linked = (g: Frame[], r: Role) => {
    const ids = new Set(choice(p, g[0]).links[r] ?? []);
    return p.frames.filter((f) => ids.has(f.hash));
  };
  const lines = { id: role, more: [] as string[] };
  const withRole = groups.filter((g) => linked(g, role).length);
  const count = (set: Frame[][]) => set.reduce((n, g) => n + g.length, 0);
  if (!withRole.length) {
    if (groups.length && groups.every(([light]) => alreadyApplied(light, role))) {
      return {
        ...lines,
        state: "ok",
        title: st(role === "dark" ? "stack.summary.blackAlreadyCorrected" : "stack.summary.flatAlreadyApplied"),
        text: st("stack.summary.pixInsightCalibration"),
        more: [purpose[role]],
      };
    }
    const biased = role === "dark" ? groups.filter((g) => linked(g, "bias").length) : [];
    const reasons = groups.map((g) => absence(p, g, role));
    const reason = uniq(reasons.map((x) => x.text)).join(" ");
    const advice = uniq(reasons.flatMap((x) => x.advice ?? []));
    if (biased.length)
      return {
        ...lines,
        state: "none",
        title: st("stack.summary.biasWithoutDark"),
        text: st("stack.summary.theBiasRemovesTheSensorSBlack", { reason: reason }),
        more: [purpose.dark, ...biased.map((g) => st("stack.summary.for2", { bias: named("bias", linked(g, "bias")), exposures: poses(g.length) })), ...advice],
      };
    // Un master dont les réglages manquent doit être proposé à la vérification
    // sans l’appliquer silencieusement. La fiche du lot garde les incompatibilités.
    let action: Line["action"];
    if (retained(p).length >= 2 && p.frames.some(f => f.kind === role && f.master && !f.missing)) {
      for (const [index, group] of groups.entries()) {
        const lots = candidates(p, group[0], role).filter(lot => lot.frames[0].master);
        if (lots.some(lot => !lot.errors.length)) {
          action = [`reviewMaster:${role}:${index}`, st("stack.summary.reviewMaster", { calibration: calibrationName(role) })];
          break;
        }
        const flat = role === "flat" && lots.find(lot => lot.errors.length === 1 && lot.errors[0] === "filter" &&
          (!group[0].filter || !lot.frames[0].filter))?.frames[0];
        if (flat) action = [`reviewFlatFilter:${index}:${flat.hash}`, st("stack.summary.reviewFlatFilter")];
      }
    }
    return {
      ...lines,
      action,
      state: "none",
      title: st("stack.summary.withoutCalibration", { calibration: calibrationName(role) }),
      text: role === "flat" ? st("stack.summary.checkForVignettingAndDustShadows", { reason: reason }) : reason,
      more: [purpose[role], ...advice],
    };
  }
  const all = withRole.length === groups.length;
  const sets = batches(withRole.flatMap((g) => linked(g, role)).filter((f, i, v) => v.indexOf(f) === i), (f) =>
    JSON.stringify(withRole.map((g) => (choice(p, g[0]).links[role] ?? []).includes(f.hash))),
  );
  const frames = sets.flat();
  const ready = frames.filter((f) => f.master).length;
  const title =
    ready && ready < frames.length
      ? st("stack.summary.andLinked", { masters: stackCount("stack.count.master", ready), calibrations: stackCount(`stack.count.${role}`, frames.length - ready) })
      : sets.length > 1 && !ready
      ? st("stack.summary.linked", { count: frames.length, calibrations: kinds[role].toLowerCase() })
      : sets.length > 1
        ? st("stack.summary.masterLinked", { count: sets.length, calibration: calibrationName(role) })
        : st(frames.length > 1 ? "stack.summary.linkedSet" : "stack.summary.linkedSingle", { calibration: named(role, frames) });
  const filter = groups[0][0].filter;
  const others = uniq(frames.map((f) => f.filter)).filter((x) => x.toLowerCase() !== filter.toLowerCase());
  const text =
    role === "dark"
      ? st("stack.summary.sameExposureTimeAsTheLights", { duration: list(uniq(frames.map((f) => secondsText(f.exposure)))), temperature: frames.some((f) => f.temp != null) ? `, ${temperatures(frames)}` : "" })
      : others.length
        ? st("stack.summary.flatsForLights", { flatFilter: others.map((x) => (x ? `« ${filterLabel(x)} »` : st("stack.summary.withNoFilterSpecified"))).join(", "), lightFilter: filter ? `« ${filterLabel(filter)} »` : st("stack.summary.withNoFilterSpecified") })
        : st("stack.summary.sameFilterAsTheLightsConfirmThat");
  return {
    ...lines,
    state: all ? "ok" : "none",
    shortTitle: all && sets.length === 1 && !ready ? named(role, frames) : undefined,
    title: all ? title : st("stack.summary.someGroupsCalibrated", { calibrations: title, count: count(withRole), total: count(groups) }),
    text: all ? text : `${text} ${uniq(groups.filter((g) => !withRole.includes(g)).map((g) => absence(p, g, role).text)).join(" ")}`,
    more: [
      ...withRole.map((g) => {
        const lot = linked(g, role),
          dark = linked(g, "darkFlat"),
          bias = role === "flat" && !dark.length && !lot[0].master ? linked(g, "bias") : [];
        const black = dark.length ? named("darkFlat", dark) : bias.length ? named("bias", bias) : "";
        return st("stack.summary.lights", { lightDate: from(g[0]), exposures: poses(g.length), calibration: named(role, lot), calibrationDate: from(lot[0]), level: role === "flat" && black ? ` · ${black}` : "" });
      }),
      ...(role === "flat"
        ? uniq(withRole.map((g) => ignoredHeat({ dark: [], flat: linked(g, "flat"), darkFlat: linked(g, "darkFlat"), bias: [] }))).filter(Boolean)
        : []),
      choose,
    ],
  };
}

/** Calibrations du projet absentes du disque, qui auraient pu servir à ce groupe. */
function vanished(p: StackProject, lights: Frame[]): Frame[] {
  const light = lights[0],
    c = choice(p, light);
  if (!untouched(c)) return [];
  const gone = (role: Role, to = light) =>
    p.frames.filter(
      (f) =>
        f.kind === role &&
        f.missing &&
        !f.library &&
        mismatch(role, f, to, light.filter).length === 1 &&
        (role === "flat" || role === "bias" || sameLength(f.exposure, to.exposure)),
    );
  const out: Frame[] = [];
  if (!c.links.dark?.length) {
    out.push(...gone("dark"));
    if (!c.links.bias?.length) out.push(...gone("bias"));
  }
  if (!c.links.flat?.length) {
    out.push(...gone("flat"));
    const flat = p.frames.find(
      (f) => f.kind === "flat" && !f.master && !mismatch("flat", { ...f, missing: false }, light, light.filter).length,
    );
    if (flat) out.push(...gone("darkFlat", flat));
  }
  return out;
}

export function summarize(p: StackProject): Summary {
  const lights = retained(p),
    r = recipe(p),
    asked = questions(p);
  const sets = r.nights === "separate" ? batches(lights, (f) => f.night) : [lights];
  const fewest = Math.min(...sets.map((g) => g.length));
  const lines = [triageLine(p), ...focusLines(p)];
  const problems: string[] = [];
  const linked = new Set(batches(lights, groupKey).flatMap((g) => Object.values(choice(p, g[0]).links).flat()));
  const wanted = new Set(batches(lights, groupKey).flatMap((g) => vanished(p, g)));
  const lost = p.frames.filter((f) => f.missing && (linked.has(f.hash) || wanted.has(f) || lights.includes(f)));
  if (lost.length) {
    // Sans aucune brute présente, continuer viderait le projet.
    const rest = p.frames.some((f) => f.kind === "light" && !f.library && !f.missing);
    problems.push(st("stack.summary.locateTheMissingFilesToContinue"));
    lines.unshift({
      id: "missing",
      state: "ask",
      title: st("stack.summary.missingFiles", { count: lost.length }),
      text: st("stack.summary.forExampleReconnectTheDriveAndRefresh", { file: fileName(lost[0].path), choice: rest ? st("stack.summary.orContinueWithout", { files: lost.length > 1 ? "eux" : "lui" }) : "" }),
      more: [...lost.slice(0, 8).map((f) => f.path), ...(lost.length > 8 ? [st("stack.summary.andMore", { count: lost.length - 8 })] : [])],
      action: rest ? ["forgetMissing", lost.length > 1 ? st("stack.summary.continueWithoutThem") : st("stack.summary.continueWithoutIt")] : ["scan", st("stack.summary.refreshInventory")],
      ...(rest ? { also: ["scan", st("stack.summary.refreshInventory")] as [string, string] } : {}),
    });
  }
  if (lights.length && !knownBayer(lights[0])) {
    problems.push(st("stack.summary.unknownBayerPattern"));
    lines.unshift({
      id: "bayer",
      state: "ask",
      title: st("stack.summary.unknownBayerPattern2", { pattern: lights[0].bayer }),
      text: st("stack.summary.stackingSupportsRggbGrbgGbrgAndBggr"),
      more: [],
    });
  }
  if (lights.some((f) => f.channels === 1 && !f.bayer)) {
    lines.push({
      id: "mono",
      state: "none",
      title: st("stack.summary.monoResult"),
      text: st("stack.summary.noBayer"),
      more: [],
    });
  }
  const timeless = lights.filter((f) => !(f.exposure > 0));
  if (timeless.length) {
    problems.push(st("stack.summary.missingExposureTime"));
    lines.unshift({
      id: "timeless",
      state: "ask",
      title: st("stack.summary.exposureTimeMissingFromTheHeaderFor", { exposures: poses(timeless.length) }),
      text: st("stack.summary.theCalculationNeedsTheExposureTimeOf"),
      more: [],
      ...(timeless.length < lights.length ? { action: ["dropTimeless", timeless.length > 1 ? st("stack.summary.setThemAside") : st("stack.summary.setItAside")] as [string, string] } : {}),
    });
  }
  if (r.settings.drizzle && fewest < 3 && lights.length > 1) {
    problems.push(st("stack.summary.drizzleNeedsAtLeast3Exposures"));
    lines.push({
      id: "drizzle",
      state: "ask",
      title: st("stack.summary.drizzleUnavailableWithFewerThan3Exposures"),
      text: st("stack.summary.thisAdvancedOptionDoublesTheImageSize"),
      more: [],
      action: ["noDrizzle", st("stack.summary.turnItOff")],
    });
  }
  if (lights.length) lines.push(calibrationLine(p, "dark"), calibrationLine(p, "flat"));
  const associated = batches(lights, groupKey).map((g) => {
    const { links, darkGainOverride } = choice(p, g[0]);
    const get = (role: Role) => {
      const ids = new Set(links[role]);
      return p.frames.filter((f) => ids.has(f.hash));
    };
    return { g, cal: { darkGainOverride, dark: get("dark"), flat: get("flat"), darkFlat: get("darkFlat"), bias: get("bias") } };
  });
  // Chaque alerte se lit sous la calibration qu’elle concerne.
  const warn = (on: "dark" | "flat", texts: string[], state: Line["state"]) => {
    const line = lines.find((l) => l.id === on);
    if (!line || !texts.length) return;
    line.warnings = uniq([...(line.warnings ?? []), ...texts]);
    line.state = state;
    if (state === "ask") line.action = ["proposeLinks", st("stack.summary.restoreTheSuggestedSelection")];
  };
  const notes = associated.flatMap(({ g, cal }) => cautions(cal, g));
  for (const on of ["dark", "flat"] as const) warn(on, notes.filter((x) => x.on === on).map((x) => x.text), "none");
  const pixels = r.settings.cosmetic !== false;
  const trails = r.settings.reject !== "none" && fewest >= MIN_REJECT;
  const seen = lights.filter((f) => f.metrics?.trail).length;
  const text = [
    seen ? st("stack.summary.exposuresWithTrail", { count: seen }) : "",
    trails
      ? ""
      : r.settings.reject === "none"
        ? st("stack.summary.trailRejectionIsTurnedOffInAdvanced")
        : st("stack.summary.atLeastExposuresAreNeededToRemove", { minimum: MIN_REJECT }),
    st("stack.summary.exposuresThatCannotBeAlignedWillBe"),
  ];
  lines.push({
    id: "safe",
    state: trails && pixels ? "ok" : "none",
    title: trails
      ? pixels
        ? st("stack.summary.trailsAndDefectivePixelsFilteredDuringStacking")
        : st("stack.summary.trailsFilteredDuringStacking")
      : pixels
        ? st("stack.summary.defectivePixelsCorrectedTrailsRetained")
        : st("stack.summary.trailsAndDefectivePixelsRetained"),
    text: text.filter(Boolean).join(" "),
    more: [],
  });
  const unknown = p.frames.filter((f) => f.kind === "unknown" && !f.missing && (!p.scope || lights.some((l) => sameLength(l.exposure, f.exposure))));
  if (unknown.length) {
    const lengths = uniq(unknown.map((f) => f.exposure)).filter((x) => x > 0);
    lines.push({
      id: "unknown",
      state: "none",
      title: st("stack.summary.ofUnknownType", { images: stackCount("stack.count.image", unknown.length) }),
      text: st("stack.summary.forExample", { file: fileName(unknown[0].path), duration: lengths.length === 1 ? `, ${secondsText(lengths[0])}` : "", exclusion: unknown.length > 1 ? st("stack.summary.theyWillStayOutOfTheStack") : st("stack.summary.itWillStayOutOfTheStack") }),
      action: ["identify", st("stack.summary.checkTheseImages")],
      more: [],
    });
  }
  const open = asked.filter((q) => !q.value).length;
  let blocker = open
    ? open > 1
      ? st("stack.summary.answerTheQuestionsToContinue")
      : st("stack.summary.answerTheQuestionToContinue")
    : lights.length < 2
      ? st("stack.summary.atLeastTwoExposuresAreNeeded")
      : (problems[0] ?? (fewest < 2 ? st("stack.summary.keepTwoExposuresPerNightOrCombine") : p.folder ? "" : st("stack.summary.chooseWhereToSaveTheResults")));
  if (!blocker) {
    // Dernier contrôle avec la vraie recette, sans valider à la place de la personne.
    try {
      accepted({ ...p, choices: structuredClone(p.choices), recipes: structuredClone(p.recipes) });
    } catch (error) {
      const refused = associated.flatMap(({ g, cal }) => refusal(g[0], cal) ?? []);
      blocker = refused.length ? st("stack.summary.checkTheCalibrationLinks") : st("stack.summary.checkTheExposures");
      for (const x of refused) warn(x.on, [x.text], "ask");
      if (!refused.length)
        lines.unshift({
          id: "recipe",
          state: "ask",
          title: st("stack.summary.theseExposuresCannotBeStackedTogether"),
          text: error instanceof Error ? error.message : String(error),
          more: [],
        });
    }
  }
  return { lights, nights: uniq(lights.map((f) => f.night)), questions: asked, lines, images: sets.length, lost, blocker };
}
/** Rend à l’application le choix des calibrations de la cible. */
export function proposeLinks(p: StackProject) {
  for (const g of batches(retained(p), groupKey)) {
    const c = choice(p, g[0]);
    delete c.darkGainOverride;
    Object.assign(c, { links: {}, confirmed: false, auto: true });
  }
  suggest(p);
}
/** La validation unique du récapitulatif vaut accord pour chaque groupe. */
export function accepted(p: StackProject, economic = true) {
  for (const g of batches(retained(p), groupKey)) choice(p, g[0]).confirmed = true;
  return plans(p, economic);
}
/** Place occupée au plus fort du calcul, avant de connaître le champ exact. */
export function space(p: StackProject): number {
  const r = recipe(p),
    keep = retained(p);
  const sets = r.nights === "separate" ? batches(keep, (f) => f.night) : [keep];
  return Math.max(
    0,
    ...sets.map((g) => {
      const f = g[0];
      if (!f) return 0;
      const pixels = f.width * f.height * (f.bayer ? 3 : f.channels) * (r.settings.drizzle ? 4 : 1);
      return pixels * 4 * 1.1 * (g.length + 1);
    }),
  );
}
