// Récapitulatif d’un empilement : ce que l’application propose, pourquoi, et les
// rares questions auxquelles seule la personne qui a fait les images peut répondre.
// Une proposition n’écrase jamais un choix fait à la main.
import {
  batches,
  candidates,
  cautions,
  choice,
  clashes,
  fileName,
  flatExclusion,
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

const plural = (n: number, one: string, many = one + "s") => `${n.toLocaleString("fr-FR")} ${n > 1 ? many : one}`;
const poses = (n: number) => plural(n, "pose");
export const hours = (s: number) => {
  const m = Math.round(s / 60);
  if (s < 60) return `${Math.round(s)} s`;
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")}`;
};
const secondsText = (n: number) => n.toLocaleString("fr-FR", { maximumFractionDigits: 3 }) + " s";
/** « 49 poses de 300 s », ou « 40 poses de 300 s + 12 de 60 s » quand les durées diffèrent. */
export function shots(frames: Frame[]) {
  const timed = frames.filter((f) => f.exposure > 0).sort((a, b) => b.exposure - a.exposure);
  const lots = batches(timed, (f) => secondsText(f.exposure));
  if (!lots.length) return poses(frames.length);
  const untimed = frames.length - timed.length;
  const rest = untimed ? ` + ${untimed.toLocaleString("fr-FR")} sans durée` : "";
  // Au-delà de trois durées, la liste devient plus longue qu’utile.
  if (lots.length > 3) return `${poses(timed.length)} de ${secondsText(timed.at(-1)!.exposure).slice(0, -2)} à ${secondsText(timed[0].exposure)}${rest}`;
  return lots.map((g, i) => `${i ? g.length.toLocaleString("fr-FR") : poses(g.length)} de ${secondsText(g[0].exposure)}`).join(" + ") + rest;
}
const day = (night: string) => {
  const d = new Date(night + "T12:00:00Z");
  return Number.isNaN(d.getTime())
    ? "date inconnue"
    : d.toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" }).replace(/^1 /, "1er ");
};
const from = (f: Frame) => (day(f.night) === "date inconnue" ? "de date inconnue" : `du ${day(f.night)}`);
export const nightOf = (night: string) => (day(night) === "date inconnue" ? "la nuit sans date" : `la nuit du ${day(night)}`);
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
/** Phrase complète, car « ils datent du date inconnue » ne veut rien dire. */
const dated = (lots: Frame[][]) => {
  const known = uniq(lots.map((l) => day(l[0].night))).filter((d) => d !== "date inconnue");
  return known.length ? `Ils datent du ${list(known.map((d, i) => (i ? "du " : "") + d))}.` : "Leur date n’est pas renseignée.";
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
const list = (items: string[]) =>
  items.length < 2 ? items.join("") : items.slice(0, -1).join(", ") + " et " + items[items.length - 1];
const uniq = <T>(items: T[]) => [...new Set(items)];
const settingsKey = (f: Frame) => JSON.stringify([f.gain, f.offset]);

/** Raisons de ne pas relier un lot compatible sans avis explicite. */
export function doubts(role: Role, frames: Frame[], reference: Frame): string[] {
  const f = frames[0];
  const oneSided = (a: unknown, b: unknown) => (a == null || a === "") !== (b == null || b === "");
  const heat = (v: Frame[]) => (v.some((x) => x.temp != null) ? 1 : null);
  return [
    oneSided(f.camera, reference.camera) ? "caméra non renseignée" : "",
    oneSided(f.gain, reference.gain) ? "gain non renseigné" : "",
    oneSided(f.offset, reference.offset) ? "offset non renseigné" : "",
    heatMatters(role, f.exposure) && oneSided(heat(frames), heat([reference]))
      ? "température non renseignée"
      : "",
    !f.master && frames.length < MIN_LOT ? `${plural(frames.length, "image")} seulement` : "",
  ].filter(Boolean);
}

/** Lots reliables sans question, le plus proche en premier. */
function sure(p: StackProject, lights: Frame[], role: Role): Frame[][] {
  const light = lights[0];
  const flat = p.frames.find((f) => choice(p, light).links.flat?.includes(f.hash));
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
    if (!links.dark.length && !links.bias.length) return { links };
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
export function weak(p: StackProject): { f: Frame; reason: string }[] {
  return batches(selected(p), groupKey).flatMap((g) => {
    const blind = g.filter((f) => starless(p, f)).map((f) => ({ f, reason: "presque aucune étoile détectée" }));
    if (g.length < COMPARABLE) return blind;
    const low = quality(g).filter((x) => x.score != null && x.score < WEAK && !starless(p, x.f));
    return [...blind, ...low.map((x) => ({ f: x.f, reason: why[x.alerts[0]] ?? "mesures faibles" }))];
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
    ? list(blurred.map(({ from, to }) => (!from ? `avant ${at(to)}` : to === n ? `à partir de ${at(from)}` : `de ${at(from)} à ${at(to)}`))) + " UTC"
    : "sur une partie des poses";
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
  const px = (n: number) => n.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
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
        stars: width(kept) < width(all) ? `étoiles de ${px(width(kept))} px en moyenne au lieu de ${px(width(all))}` : "étoiles pas plus fines en moyenne",
        left: hours(seconds(kept)),
        total: hours(seconds(all)),
        noise: !Number.isFinite(noise)
          ? ""
          : noise >= 1.95
            ? `environ ${noise.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} fois plus de bruit`
            : `environ ${Math.max(1, Math.round(100 * (noise - 1)))} % de bruit en plus`,
      };
    });
}
function focusLines(p: StackProject): Line[] {
  const all = selected(p),
    out = softOut(p),
    changes = focusChanges(p),
    lines: Line[] = [];
  const causes =
    "La mise au point a pu bouger, par exemple au retournement au méridien ou avec la température. Le ciel peut aussi s’être dégradé.";
  const inspect = (f: Frame): [string, string] => [`inspect:${all.indexOf(f)}`, "Examiner ces poses"];
  const noise = (set: ReturnType<typeof trades>) =>
    set.filter((t) => t.noise).map((t) => `Pour le fond${t.image ? ` de ${t.image}` : ""}, compte ${t.noise}.`);
  if (out.length) {
    const set = trades(p, [...retained(p), ...out], out);
    lines.push({
      id: "sharp",
      state: "ok",
      title: `${poses(out.length)} moins nette${out.length > 1 ? "s" : ""} à l’écart, à ta demande`,
      text: set
        .map((t) => `${capital((t.image ? `${t.image} : ` : "") + t.stars)}. Il reste ${t.left} de pose sur ${t.total}.`)
        .join(" "),
      more: [causes, ...noise(set)],
      also: ["softBack", out.length > 1 ? "Les reprendre" : "La reprendre"],
      action: inspect(out[0]),
    });
  }
  if (changes.length) {
    const soft = changes.flatMap((x) => x.soft),
      set = trades(p, retained(p), soft);
    const text = changes.map(
      ({ soft, ratio, when }) => `${capital(nightOf(soft[0].night))}, ${when}, les étoiles sont ${Math.round(100 * (ratio - 1))} % plus larges.`,
    );
    lines.push({
      id: "focus",
      state: "none",
      title: `${poses(soft.length)} moins nettes que les autres`,
      text: `${text.join(" ")} Elles restent dans le calcul. ${set
        .map((t) => `Sans elles${t.image ? `, pour ${t.image}` : ""} : ${t.stars}, mais ${t.left} de pose au lieu de ${t.total}.`)
        .join(" ")}`,
      more: [causes, ...noise(set), "Pour un objet faible, tout garder est souvent préférable. Pour des détails fins, essaie les poses nettes."],
      also: ["sharpOnly", "N’empiler que les poses nettes"],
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
      title: nights.length === 2 ? "Même filtre les deux nuits ?" : `Même filtre les ${nights.length} nuits ?`,
      text: `${filter ? `Elles sont toutes marquées « ${filter} ».` : "Leur filtre n’est pas renseigné."} Oui : une seule image. Sinon : une image par nuit.`,
      options: [
        ["together", "Oui, les réunir"],
        ["separate", "Non ou je ne sais pas"],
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
      title: separate && nights.length > 1 ? `Quels réglages empiler pour ${nightOf(set[0].night)} ?` : "Quels réglages empiler ?",
      text: "Des poses de gain ou d’offset différents ne se combinent pas. Les autres seront mises à l’écart.",
      options: options.map((g) => [
        settingsKey(g[0]),
        `Gain ${g[0].gain ?? "?"}, offset ${g[0].offset ?? "?"} · ${poses(g.length)}, ${hours(seconds(g))}`,
      ]),
      value: "",
    });
  }
  const alone = separate ? nights.filter((g) => g.length < 2) : [];
  if (alone.length && alone.length < nights.length)
    out.push({
      id: "single",
      title: alone.length > 1 ? "Ces nuits n’ont qu’une pose" : "Cette nuit n’a qu’une pose",
      text: `${capital(list(alone.map((g) => nightOf(g[0].night))))}. Il en faut deux pour empiler.`,
      options: [
        ["drop", alone.length > 1 ? "Les écarter" : "L’écarter"],
        ["together", "Même filtre : réunir toutes les nuits"],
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
      title: "Montage inchangé depuis les flats ?",
      text: `${dated(doubtful)} Caméra, rotation, mise au point et filtre doivent être les mêmes.`,
      options: [
        ["yes", "Oui, les utiliser"],
        ["no", "Non ou je ne sais pas"],
      ],
      value: r.flats ?? "",
    });
  return out;
}

const why: Record<string, string> = {
  Détections: "peu d’étoiles détectées",
  "Largeur (px)": "étoiles étalées",
  Rondeur: "étoiles allongées",
  Fond: "fond trop clair",
  Variation: "fond irrégulier",
};
function triageLine(p: StackProject): Line {
  const all = others(p),
    out = all.filter((f) => p.excluded.includes(f.hash)),
    t = p.triage?.[p.target];
  const line: Pick<Line, "id" | "state" | "more"> = { id: "triage", state: "ok", more: [] };
  const proposed = t?.auto ? out.filter((f) => t.hashes.includes(f.hash)) : [];
  if (proposed.length) {
    const reasons = batches(
      weak(p).filter((x) => t!.hashes.includes(x.f.hash)).map((x) => ({ ...x.f, creator: x.reason })),
      (f) => f.creator,
    ).sort((a, b) => b.length - a.length);
    const others = out.length - proposed.length;
    return {
      ...line,
      title: `${poses(proposed.length)} proposée${proposed.length > 1 ? "s" : ""} à l’écart`,
      text: `${reasons.length > 1 ? "Surtout : " : "Raison : "}${reasons[0][0].creator}. ${hours(seconds(proposed))} en moins.`,
      more: [
        ...reasons.map((g) => `${poses(g.length)} · ${g[0].creator}`),
        ...batches(proposed, (f) => f.night).map((g) => `${capital(nightOf(g[0].night))} · ${poses(g.length)}`),
        ...(others ? [`${poses(others)} déjà à l’écart par ailleurs.`] : []),
        `La note compare chaque pose à celles de sa nuit. Le seuil est de ${WEAK} sur 100.`,
      ],
      action: ["keepAll", "Tout garder"],
    };
  }
  if (out.length)
    return {
      ...line,
      title: `${poses(out.length)} à l’écart`,
      text: `Ton choix est conservé. ${hours(seconds(out))} en moins.`,
      more: ["Tu peux revoir chaque pose dans « Régler chaque étape »."],
      action: ["proposeAgain", "Reprendre la proposition"],
    };
  const blind = all.filter((f) => starless(p, f)).length;
  if (all.length - blind < 2 && blind)
    return {
      ...line,
      state: "none",
      title: "Presque aucune étoile détectée",
      text: "Ces poses ne pourront sans doute pas être alignées. Regarde-les avant de lancer le calcul.",
      action: ["inspect:0", "Examiner les poses"],
    };
  const comparable = batches(all, groupKey).some((g) => g.length >= COMPARABLE);
  const found = weak(p).filter((x) => all.includes(x.f)).length,
    apart = softOut(p).length;
  if (found && t?.auto)
    return {
      ...line,
      state: "none",
      title: "Peu de poses utilisables",
      text: `${poses(found)} ${found > 1 ? "semblent faibles" : "semble faible"}, mais il en resterait moins de deux sans ${found > 1 ? "elles" : "elle"}.`,
      action: ["inspect:0", "Examiner les poses"],
    };
  return {
    ...line,
    title: apart
      ? `${poses(all.length)} gardées`
      : found || !comparable || focusChanges(p).length
        ? "Toutes les poses sont gardées"
        : "Toutes les poses sont bonnes",
    text: found
      ? `${poses(found)} plus faible${found > 1 ? "s" : ""} que les autres reste${found > 1 ? "nt" : ""} dans le calcul.`
      : comparable
        ? `Aucune ${apart ? "autre " : ""}exclusion proposée.`
        : "Il y en a trop peu pour les comparer entre elles.",
    ...(found ? { more: ["Tu les as gardées."], action: ["proposeAgain", "Reprendre la proposition"] as [string, string] } : {}),
  };
}

const named = (role: Role, frames: Frame[]) => {
  const one = { dark: "dark", flat: "flat", darkFlat: "dark-flat", bias: "bias" }[role];
  return frames[0].master ? `Master ${one}` : `${frames.length} ${frames.length > 1 ? kinds[role].toLowerCase() : one}`;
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
const choose = "Tu peux choisir un lot dans « Régler chaque étape ».";
/** Pourquoi rien n’a été relié pour ce rôle, et ce qu’il est possible de faire. */
function absence(p: StackProject, lights: Frame[], role: "dark" | "flat"): { text: string; advice?: string } {
  const light = lights[0];
  // La durée seule ne permet pas de reconnaître un dark.
  const maybe = p.frames.filter((f) => f.kind === "unknown" && !f.missing && f.exposure === light.exposure).length;
  if (role === "dark" && maybe && !candidates(p, light, role).length)
    return {
      text: `${plural(maybe, "image")} de type inconnu ${maybe > 1 ? "durent" : "dure"} ${secondsText(light.exposure)} comme les brutes. Type à vérifier.`,
      advice: "Vérifie ces images avant de les associer.",
    };
  const every = p.frames.filter((f) => f.kind === role && !f.missing);
  if (!every.length)
    return {
      text: p.frames.some((f) => f.kind === role)
        ? `Les ${kinds[role].toLowerCase()} du projet sont introuvables.`
        : `Aucun ${role} dans tes images ni dans la bibliothèque.`,
    };
  if (role === "flat" && every.every((f) => flatExclusion(f, light))) {
    const saturated = every.filter((f) => flatExclusion(f, light) === "saturé").length;
    const reasons = [saturated && plural(saturated, "flat saturé", "flats saturés"),
      every.length > saturated && plural(every.length - saturated, "flat hors plage", "flats hors plage")];
    return { text: "Écartés automatiquement · " + reasons.filter(Boolean).join(" et ") + "." };
  }
  const lots = candidates(p, light, role);
  if (!lots.length) {
    const found = uniq(every.map((f) => f.exposure)).sort((a, b) => a - b);
    return {
      text:
        light.exposure > 0
          ? `Il faut des darks de ${secondsText(light.exposure)}. Ceux trouvés durent ${list(found.slice(0, 4).map(secondsText))}.`
          : "La durée des brutes n’est pas renseignée.",
    };
  }
  const ready = p.frames.filter((f) => proposal(p, lights, "yes").links[role]?.includes(f.hash));
  if (ready.length)
    return {
      text:
        role === "dark" || choice(p, light).auto === false || sameSession(ready, lights)
          ? "Un lot compatible existe, mais il n’est pas relié."
          : `Les flats trouvés ne sont pas de la même session. ${dated([ready])}`,
      advice: choose,
    };
  const best = lots[0];
  const name = `${kinds[role].toLowerCase()} ${from(best.frames[0])}`;
  if (best.errors.length) {
    if (role === "flat" && best.errors.join() === "filtre") {
      const other = best.frames[0].filter;
      const missing = [other ? "" : "des flats", light.filter ? "" : "des brutes"].filter(Boolean);
      return {
        text: other ? `Les flats trouvés sont pour le filtre « ${other} ».` : "Le filtre des flats trouvés n’est pas renseigné.",
        ...(missing.length
          ? { advice: `Indique le filtre ${missing.join(" et ")} à l’étape « Identifier les images », dans « Régler chaque étape ».` }
          : {}),
      };
    }
    return { text: `Les ${name} ne conviennent pas : ${list(best.errors)}.` };
  }
  const unsure = [...best.warnings, ...doubts(role, best.frames, light)];
  if (unsure.length) return { text: `Les ${name} sont à vérifier : ${list(unsure)}.`, advice: choose };
  if (role === "flat") {
    const { dark, bias } = proposal(p, lights).links;
    if (!dark?.length && !bias?.length) return { text: "Il faudrait aussi des darks ou des bias pour les brutes." };
    const found = darkFlatsFor(p, light, best.frames);
    if (found) {
      const why = found.errors.length ? found.errors : [...found.warnings, ...doubts("darkFlat", found.frames, best.frames[0])];
      if (why.length) return { text: `Les flats trouvés ont des dark-flats, à vérifier : ${list(why)}.`, advice: choose };
    }
    return { text: "Il manque des dark-flats ou des bias pour corriger les flats trouvés." };
  }
  return { text: "Un lot compatible existe, mais il n’est pas relié.", advice: choose };
}
const purpose = {
  dark: "Un dark est une image prise bouchon fermé, de même durée que les brutes. Il retire le signal thermique du capteur. Sans lui, tu peux continuer : l’image gardera plus de points chauds et un fond moins régulier.",
  flat: "Un flat est l’image d’une surface uniformément éclairée. Il corrige les coins sombres et les ombres de poussières. Sans lui, tu peux continuer : ces défauts resteront visibles.",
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
    const biased = role === "dark" ? groups.filter((g) => linked(g, "bias").length) : [];
    const reasons = groups.map((g) => absence(p, g, role));
    const reason = uniq(reasons.map((x) => x.text)).join(" ");
    const advice = uniq(reasons.flatMap((x) => x.advice ?? []));
    if (biased.length)
      return {
        ...lines,
        state: "none",
        title: "Sans dark, avec un bias",
        text: `${reason} Le bias retire le niveau du capteur, pas le signal thermique.`,
        more: [purpose.dark, ...biased.map((g) => `${named("bias", linked(g, "bias"))} pour ${poses(g.length)}`), ...advice],
      };
    return {
      ...lines,
      state: "none",
      title: `Sans ${role}`,
      text: role === "flat" ? `${reason} Contrôle le vignettage et les poussières.` : reason,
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
      ? `${plural(ready, "master")} et ${plural(frames.length - ready, role)} associés`
      : sets.length > 1 && !ready
      ? `${frames.length} ${kinds[role].toLowerCase()} associés`
      : sets.length > 1
        ? `${sets.length} masters ${role} associés`
        : `${named(role, frames)} associé${frames.length > 1 ? "s" : ""}`;
  const filter = groups[0][0].filter;
  const others = uniq(frames.map((f) => f.filter)).filter((x) => x.toLowerCase() !== filter.toLowerCase());
  const text =
    role === "dark"
      ? `${list(uniq(frames.map((f) => secondsText(f.exposure))))}${frames.some((f) => f.temp != null) ? `, ${temperatures(frames)}` : ""} : même durée que les brutes.`
      : others.length
        ? `Flats ${others.map((x) => (x ? `« ${x} »` : "sans filtre renseigné")).join(", ")} pour des brutes ${filter ? `« ${filter} »` : "sans filtre renseigné"}.`
        : "Même filtre que les brutes. En validant, tu confirmes le même montage optique.";
  return {
    ...lines,
    state: all ? "ok" : "none",
    title: all ? title : `${title} pour ${count(withRole)} poses sur ${count(groups)}`,
    text: all ? text : `${text} ${uniq(groups.filter((g) => !withRole.includes(g)).map((g) => absence(p, g, role).text)).join(" ")}`,
    more: [
      ...withRole.map((g) => {
        const lot = linked(g, role),
          dark = linked(g, "darkFlat"),
          bias = role === "flat" && !dark.length && !lot[0].master ? linked(g, "bias") : [];
        const black = dark.length ? named("darkFlat", dark) : bias.length ? named("bias", bias) : "";
        return `Brutes ${from(g[0])} (${poses(g.length)}) · ${named(role, lot)} ${from(lot[0])}${role === "flat" && black ? ` · ${black}` : ""}`;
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
    problems.push("Retrouve les fichiers absents pour continuer");
    lines.unshift({
      id: "missing",
      state: "ask",
      title: `${plural(lost.length, "fichier")} introuvable${lost.length > 1 ? "s" : ""}`,
      text: `Par exemple « ${fileName(lost[0].path)} ». Rebranche le disque puis actualise l’inventaire${rest ? `, ou continue sans ${lost.length > 1 ? "eux" : "lui"}` : ""}.`,
      more: [...lost.slice(0, 8).map((f) => f.path), ...(lost.length > 8 ? [`… et ${lost.length - 8} de plus.`] : [])],
      action: rest ? ["forgetMissing", lost.length > 1 ? "Continuer sans eux" : "Continuer sans lui"] : ["scan", "Actualiser l’inventaire"],
      ...(rest ? { also: ["scan", "Actualiser l’inventaire"] as [string, string] } : {}),
    });
  }
  if (lights.length && !knownBayer(lights[0])) {
    problems.push("Motif de Bayer inconnu");
    lines.unshift({
      id: "bayer",
      state: "ask",
      title: `Motif de Bayer inconnu · ${lights[0].bayer}`,
      text: "L’empilement lit les motifs RGGB, GRBG, GBRG et BGGR (carte FITS BAYERPAT).",
      more: [],
    });
  }
  const timeless = lights.filter((f) => !(f.exposure > 0));
  if (timeless.length) {
    problems.push("Durée de pose absente");
    lines.unshift({
      id: "timeless",
      state: "ask",
      title: `Durée absente de l’en-tête de ${poses(timeless.length)}`,
      text: "Le calcul a besoin de la durée de chaque pose (carte FITS EXPTIME).",
      more: [],
      ...(timeless.length < lights.length ? { action: ["dropTimeless", timeless.length > 1 ? "Les écarter" : "L’écarter"] as [string, string] } : {}),
    });
  }
  if (r.settings.drizzle && fewest < 3 && lights.length > 1) {
    problems.push("Le Drizzle demande au moins 3 poses");
    lines.push({
      id: "drizzle",
      state: "ask",
      title: "Drizzle impossible avec moins de 3 poses",
      text: "Cette option, activée dans les réglages avancés, double la taille de l’image.",
      more: [],
      action: ["noDrizzle", "La désactiver"],
    });
  }
  if (lights.length) lines.push(calibrationLine(p, "dark"), calibrationLine(p, "flat"));
  const associated = batches(lights, groupKey).map((g) => {
    const links = choice(p, g[0]).links;
    const get = (role: Role) => p.frames.filter((f) => links[role]?.includes(f.hash));
    return { g, cal: { dark: get("dark"), flat: get("flat"), darkFlat: get("darkFlat"), bias: get("bias") } };
  });
  // Chaque alerte se lit sous la calibration qu’elle concerne.
  const warn = (on: "dark" | "flat", texts: string[], state: Line["state"]) => {
    const line = lines.find((l) => l.id === on);
    if (!line || !texts.length) return;
    line.warnings = uniq([...(line.warnings ?? []), ...texts]);
    line.state = state;
    if (state === "ask") line.action = ["proposeLinks", "Reprendre la proposition"];
  };
  const notes = associated.flatMap(({ g, cal }) => cautions(cal, g));
  for (const on of ["dark", "flat"] as const) warn(on, notes.filter((x) => x.on === on).map((x) => x.text), "none");
  const pixels = r.settings.cosmetic !== false;
  const trails = r.settings.reject !== "none" && fewest >= MIN_REJECT;
  const seen = lights.filter((f) => f.metrics?.trail).length;
  const text = [
    seen ? `${poses(seen)} ${seen > 1 ? "portent" : "porte"} une traînée possible.` : "",
    trails
      ? ""
      : r.settings.reject === "none"
        ? "Le rejet des traînées est désactivé dans les options avancées."
        : `Il faut au moins ${MIN_REJECT} poses pour retirer les traînées d’avions et de satellites.`,
    "Les poses impossibles à aligner seront mises de côté et listées au bilan.",
  ];
  lines.push({
    id: "safe",
    state: trails && pixels ? "ok" : "none",
    title: trails
      ? pixels
        ? "Traînées et pixels défectueux filtrés pendant le calcul"
        : "Traînées filtrées pendant le calcul"
      : pixels
        ? "Pixels défectueux corrigés, traînées non filtrées"
        : "Traînées et pixels défectueux non filtrés",
    text: text.filter(Boolean).join(" "),
    more: [],
  });
  const unknown = p.frames.filter((f) => f.kind === "unknown" && !f.missing && (!p.scope || lights.some((l) => sameLength(l.exposure, f.exposure))));
  if (unknown.length) {
    const lengths = uniq(unknown.map((f) => f.exposure)).filter((x) => x > 0);
    lines.push({
      id: "unknown",
      state: "none",
      title: `${plural(unknown.length, "image")} de type inconnu`,
      text: `Par exemple « ${fileName(unknown[0].path)} »${lengths.length === 1 ? `, ${secondsText(lengths[0])}` : ""}. ${unknown.length > 1 ? "Elles ne sont pas utilisées" : "Elle n’est pas utilisée"}.`,
      action: ["identify", "Vérifier ces images"],
      more: [],
    });
  }
  const open = asked.filter((q) => !q.value).length;
  let blocker = open
    ? open > 1
      ? "Réponds aux questions pour continuer"
      : "Réponds à la question pour continuer"
    : lights.length < 2
      ? "Il faut au moins deux poses"
      : (problems[0] ?? (fewest < 2 ? "Il faut deux poses par nuit, ou des nuits réunies" : p.folder ? "" : "Choisis où enregistrer"));
  if (!blocker) {
    // Dernier contrôle avec la vraie recette, sans valider à la place de la personne.
    try {
      accepted({ ...p, choices: structuredClone(p.choices), recipes: structuredClone(p.recipes) });
    } catch (error) {
      const refused = associated.flatMap(({ g, cal }) => refusal(g[0], cal) ?? []);
      blocker = refused.length ? "Associations à revoir" : "Poses à revoir";
      for (const x of refused) warn(x.on, [x.text], "ask");
      if (!refused.length)
        lines.unshift({
          id: "recipe",
          state: "ask",
          title: "Ces poses ne peuvent pas être empilées ensemble",
          text: error instanceof Error ? error.message : String(error),
          more: [],
        });
    }
  }
  return { lights, nights: uniq(lights.map((f) => f.night)), questions: asked, lines, images: sets.length, lost, blocker };
}
/** Rend à l’application le choix des calibrations de la cible. */
export function proposeLinks(p: StackProject) {
  for (const g of batches(retained(p), groupKey)) Object.assign(choice(p, g[0]), { links: {}, confirmed: false, auto: true });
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
