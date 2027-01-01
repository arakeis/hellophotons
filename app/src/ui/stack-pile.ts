import { st, sh, nightDate, stackCount } from "../i18n/stack-messages.ts";
import { sessionLanguage } from "../i18n/session.ts";
import { locales } from "../i18n/language.ts";
// Récapitulatif d’un empilement (maquette 27) : poses − darks ÷ flats = image.
// Chaque élément est posé là où il agit, avec les images de la personne.
import {
  batches,
  choice,
  seconds,
  fileName,
  groupKey,
  retained,
  selected,
  type Frame,
  type Role,
  type StackProject,
} from "./stack-model.ts";
import { blurred, hours, shots, summarize, weak, type Line, type Question } from "./stack-summary.ts";

import { scienceButton } from "../wiki/science/topics.ts";
// `escapeHtml` du mini-wiki charge tout le catalogue, absent des tests.
const attr = (v: string) => v.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
/** Texte à lire : aucune ponctuation double ne commence une ligne. */
const e = (v: string) => attr(sessionLanguage === "fr" ? v.replace(/ (?=[:;?!»%])/g, "\u00a0").replace(/« /g, "«\u00a0") : v);
const button = (id: string, text: string, cls = "", extra = "") =>
  `<button type="button" class="${cls}" data-do="${attr(id)}" ${extra}>${e(text)}</button>`;

/** Une pile plus haute n’apprend rien de plus et ralentit l’affichage. */
export const CARDS = 50;
/** Indices répartis sur toute la série, première et dernière comprises. */
export function sampled(n: number, max = CARDS): number[] {
  if (n <= max) return Array.from({ length: n }, (_, i) => i);
  return Array.from({ length: max }, (_, i) => Math.round((i * (n - 1)) / (max - 1)));
}
export const picture = (url?: string | null) => !!url && /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(url);
export type Tiles = Map<string, string | null>;
/** Fond d’une carte. Une vignette absente laisse une carte sombre, complétée plus tard. */
export const tile = (tiles: Tiles, hash: string, height = 0) => {
  const url = tiles.get(hash);
  return `data-tile="${attr(hash)}" style="--n:${height};${picture(url) ? `background-image:url(${url})` : ""}"`;
};

const linked = (p: StackProject, role: Role) => {
  const ids = new Set(batches(retained(p), groupKey).flatMap((g) => choice(p, g[0]).links[role] ?? []));
  return p.frames.filter((f) => ids.has(f.hash));
};
/** Calibrations montrées sous le signe « moins » : le bias remplace un dark absent. */
const black = (p: StackProject) => {
  const dark = linked(p, "dark");
  return dark.length ? dark : linked(p, "bias");
};
/** Poses à l’écart : toutes, ou celles d’une seule ligne du récapitulatif. */
function apart(p: StackProject, line?: string) {
  const soft = new Set(p.triage?.[p.target]?.soft);
  return selected(p).filter((f) => p.excluded.includes(f.hash) && (!line || soft.has(f.hash) === (line === "sharp")));
}
/** Un master prêt et des images encore à combiner se distinguent dans la même pile. */
const samples = (frames: Frame[]) => [frames.find((f) => f.master), frames.find((f) => !f.master)];
/** Images utiles à l’écran, les plus visibles d’abord. */
export function wanted(p: StackProject): Frame[] {
  const keep = retained(p);
  const shown = sampled(keep.length).map((i) => keep[i]);
  const all = [
    shown.at(-1),
    ...samples(black(p)),
    ...samples(linked(p, "flat")),
    ...["triage", "sharp"].flatMap((id) => apart(p, id).slice(0, 3)),
    ...shown.reverse(),
  ];
  return [...new Set(all.filter((f): f is Frame => !!f && !f.missing))];
}

const states = { ok: st("stack.pile.ready"), none: st("stack.pile.worthChecking"), ask: st("stack.pile.chooseAnOption") };
const dot = (state: Line["state"]) =>
  `<span class="sk-ic ${state}" role="img" aria-label="${states[state]}">${{ ok: "✓", none: "<i></i>", ask: "?" }[state]}</span>`;
const look = (line: Line) => button("line:" + line.id, st("stack.pile.view"), "link", `aria-label="${sh("stack.pile.openDetails", { line: line.title })}"`);
const see = (line?: Line) => (line?.more.length ? look(line) : "");
const warn = (line?: Line) => (line?.warnings ?? []).map((w) => `<p class="warn">⚠ ${e(w)}</p>`).join("");

const pile = (cards: string[], cls = "", top = cards.length) =>
  `<div class="sk-pile ${cls}" style="--c:${top}" aria-hidden="true"><i class="floor"></i>${cards.join("")}</div>`;
const missing = (state: Line["state"]) => `<div class="sk-pile" aria-hidden="true"><i class="miss ${state}"></i></div>`;

/** Fichiers parcourus ou restants : cartes neutres, aperçu réel sur le dessus. */
export function filePile(count: number, image?: string) {
  const cards = sampled(Math.max(0, Math.floor(count)), 16);
  return pile(cards.map((_, i) => `<i style="--n:${i};${i === cards.length - 1 && picture(image) ? `background-image:url(${image})` : ""}"></i>`));
}

function poses(p: StackProject, tiles: Tiles) {
  const keep = retained(p),
    soft = blurred(p);
  let night = "",
    gap = -3;
  const cards = sampled(keep.length).map((i, j, all) => {
    const f = keep[i];
    // Un vide sépare deux nuits.
    if (f.night !== night) gap += 3;
    night = f.night;
    return `<i ${tile(tiles, f.hash, j + gap)} class="${soft.has(f.hash) ? "soft" : ""}${j === all.length - 1 ? " top" : ""}"></i>`;
  });
  return pile(cards, "big", cards.length + Math.max(0, gap));
}
function calibration(tiles: Tiles, frames: Frame[], line: Line | undefined, kind: "dark" | "flat") {
  if (!frames.length) return missing(line?.state === "ask" ? "ask" : "none");
  const [master, raw] = samples(frames);
  const raws = frames.filter((f) => !f.master).length,
    set = [...Array(Math.min(raws, 24)).fill(raw), ...Array(frames.length - raws).fill(master)] as Frame[];
  return pile(set.map((f, j) => `<i ${tile(tiles, f.hash, j)} class="${kind}${f.master ? " master" : ""}"></i>`));
}
/** Une seule représentation des poses sur toutes les étapes. */
export function framePile(tiles: Tiles, frames: Frame[], future = false) {
  if (!frames.length) return missing("none");
  if (future) return pile(['<i class="im"><i ' + tile(tiles, frames.at(-1)!.hash) + "></i></i>"], "big", 8);
  return pile(sampled(frames.length).map((i, j) => "<i " + tile(tiles, frames[i].hash, j) + "></i>"));
}

/** L’aperçu calculé ne doit pas être remplacé par la vignette de la brute. */
export function calibratedPile(url: string) {
  return picture(url) ? pile([`<i style="background-image:url(${url})"></i>`]) : missing("none");
}

export const part = (cls: string, stage: string, title: string, body: string, line?: Line, action?: string) =>
  `<section class="sk-part ${cls}"><div class="stage">${stage}${action ? button(action, "", "hit", 'aria-label="' + attr(title) + '"') : ""}</div><div class="more"><h2>${line ? dot(line.state) : ""}<span>${e(title)}</span></h2>${body}</div></section>`;

export const askHtml = (q: Question) =>
  `<section class="sk-ask" role="group" aria-label="${e(q.title)}"><span><strong>${e(q.title)}</strong><br>${e(q.text)}</span>${q.options
    .map(([value, text], i) =>
      button(`answer:${q.id}${q.night ? " " + q.night : ""}/${i}`, text, "", `aria-pressed="${q.value === value}"`),
    )
    .join("")}</section>`;
/** Ligne complète, pour ce qui demande un choix ou mérite d’être su. */
export const rowHtml = (x: Line) =>
  `<section class="sk-line2">${dot(x.state)}<div><strong>${e(x.title)}</strong><p>${e(x.text)}</p>${warn(x)}</div>
    <div class="sk-line">${x.also ? button(...x.also) : ""}${x.action && (!x.more.length || x.state === "ask") ? button(...x.action) : ""}${see(x)}</div></section>`;

export const day = (night: string) => nightDate(night, false);
/** Le grain d’une moyenne suit la racine du nombre de poses. */
export const gain = (n: number) => {
  const x = Math.sqrt(n);
  return x.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: x < 3 ? 1 : 0 });
};

function sheet(p: StackProject, line: Line, tiles: Tiles, extra: string) {
  const out = apart(p, line.id);
  const reasons = new Map(weak(p).map((x) => [x.f.hash, x.reason]));
  const view = (f: Frame, title: string, text: string) =>
    `<figure><i ${tile(tiles, f.hash)}></i><figcaption><b>${e(title)}</b><br>${e(text)}</figcaption></figure>`;
  const clock = (f: Frame) => (f.date.length >= 16 ? st("stack.pile.utc", { hour: String(+f.date.slice(11, 13)), minute: f.date.slice(14, 16) }) : fileName(f.path));
  const stars = (f: Frame) => (f.metrics ? st("stack.pile.detectedStars", { count: f.metrics.stars }) : "");
  let views = "";
  if (["triage", "sharp"].includes(line.id) && out.length) {
    // Parmi les poses de la pile, dont l’image est déjà chargée.
    const all = retained(p),
      keep = sampled(all.length)
        .map((i) => all[i])
        .filter((f) => !f.missing),
      usual = [...keep].sort((a, b) => (a.metrics?.stars ?? 0) - (b.metrics?.stars ?? 0))[keep.length >> 1];
    views = out
      .slice(0, 3)
      .map((f) => view(f, clock(f) + st("stack.pile.setAside"), [reasons.get(f.hash), stars(f)].filter(Boolean).join(" · ")))
      .join("");
    if (usual) views += view(usual, st("stack.pile.aTypicalExposure"), stars(usual));
  }
  const frames = line.id === "dark" ? black(p) : line.id === "flat" ? linked(p, "flat") : [];
  if (frames.length) views = view(frames[0], fileName(frames[0].path), st("stack.pile.theFirstImageInTheSet"));
  return `<div class="sk-veil" data-do="line:${e(line.id)}"></div><section class="sk-sheet" role="dialog" aria-modal="true" aria-label="${e(line.title)}">
    <div class="science-pair"><h2 tabindex="-1">${e(line.title)}</h2>${["dark", "flat", "calibration"].includes(line.id) ? scienceButton("calibration") : ""}</div><p>${e(line.text)}</p>${warn(line)}${views ? `<div class="views">${views}</div>` : ""}
    ${line.more.map((m) => `<p>${e(m)}</p>`).join("")}
    ${extra}<div class="sk-line">${line.action ? button(...line.action) : ""}${line.also ? button(...line.also) : ""}${button("line:" + line.id, st("stack.home.close"))}</div></section>`;
}

export interface Extra {
  summary?: ReturnType<typeof summarize>;
  /** Où écrire le résultat. */
  folder: Line;
  /** Choix de la cible, quand le projet en contient plusieurs. */
  targets: string;
  darkActions?: string;
  libraryWarning?: string;
  open: string;
  tiles: Tiles;
  subtitle: string;
  heading?: string;
  settings?: string;
  discarded?: number;
}
export function summaryHtml(p: StackProject, { summary, folder, targets, darkActions = "", libraryWarning, open, tiles, subtitle, heading, settings = "", discarded = 0 }: Extra) {
  const { lights, questions, lines, images } = summary ?? summarize(p);
  const all = [...lines, folder];
  const get = (id: string) => all.find((l) => l.id === id);
  const [triage, dark, flat] = ["triage", "dark", "flat"].map(get);
  const about = questions.find((q) => q.id === "flats");
  // Une baisse de netteté se tranche avant de valider : elle ne doit pas se
  // trouver sous le bas de la fenêtre.
  const focus = get("focus");
  const rest = all.filter((l) => l !== triage && l !== dark && l !== flat && l !== focus);
  // Ce qui bloque passe avant la pile. Le reste vient après.
  const before = rest.filter((l) => l.state === "ask");
  const chips = rest.filter((l) => l.state === "ok" && !l.warnings?.length && l.id !== "sharp");
  const after = rest.filter((l) => !before.includes(l) && !chips.includes(l));
  const out = apart(p);
  const calendar = batches(lights, (f) => f.night).map((g) => day(g[0].night) + " · " + shots(g) + " · " + hours(seconds(g)));
  const details: Line = {
    id: "settings",
    state: "ok",
    title: st("stack.pile.detailsAndSettings"),
    text: shots(lights),
    more: [...calendar, ...chips.filter((l) => l.id === "folder").map((l) => l.title), st("stack.pile.originalFilesStayIntact")],
  };
  const time = (frames: Frame[]) =>
    frames.length && frames[0].exposure && frames.every((f) => f.exposure === frames[0].exposure)
      ? frames[0].exposure.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: 4 }) + " s"
      : "";
  const caption = out.length ? st("stack.pile.exposuresSetAside", { count: out.length }) : time(lights) || shots(lights);
  const calibrated = (l: Line | undefined, kind: "dark" | "flat", name: string) => {
    const frames = kind === "dark" ? black(p) : linked(p, "flat");
    const q = kind === "flat" ? about : undefined;
    const asking = !!q && !q.value;
    const line: Line | undefined = asking && l ? { ...l, state: "ask" } : l;
    const action = !asking && line?.action ? button(...line.action, line.state === "ask" ? "" : "link") : "";
    const caption = kind === "flat" && !frames.length && discarded ? st("stack.pile.excluded", { count: discarded }) : time(frames);
    const text = line && !asking && (line.state === "ask" || (frames.length && line.state !== "ok")) ? line.text : caption;
    return part(
      kind,
      calibration(tiles, frames, line, kind),
      asking ? st("stack.pile.anyFlats") : line?.shortTitle ?? line?.title ?? name,
      (text ? "<p>" + e(text) + "</p>" : "") + (line ? warn(line) : "") + (q ? askHtml(q) : "") + action + (kind === "dark" ? darkActions : ""),
      line?.state === "ask" || line?.warnings?.length ? line : undefined,
      line ? "line:" + line.id : undefined,
    );
  };
  const few = images > 1 && batches(lights, (f) => f.night).some((g) => g.length < 2);
  const last = lights.at(-1);
  const result = last
    ? `<div class="sk-pile big res" style="--c:${8 * Math.min(images, 3)}" aria-hidden="true"><i class="floor"></i>${Array.from({ length: Math.min(images, 3) }, (_, j) => `<i class="im" style="--n:${j}"><i ${tile(tiles, last.hash)}></i></i>`).join("")}</div>`
    : missing("none");
  const opened = [details, ...all].find((l) => l.id === open);
  const library = libraryWarning && (open === "settings" || (open === "dark" && !black(p).length) || (open === "flat" && !linked(p, "flat").length))
    ? `<p class="warn">${e(libraryWarning)}</p>` : "";
  const extra =
    open === "settings"
      ? settings +
        button("line:folder", st("stack.pile.workingFolder")) +
        chips
          .filter((l) => l.id !== "folder")
          .map((l) => button("line:" + l.id, l.title))
          .join("")
      : open === "flat" && discarded
        ? button("identify", st("stack.pile.viewExcludedFlats"))
        : "";
  const others = questions.filter((q) => q !== about);
  // Une question ou un choix à lire prend un peu de hauteur à la pile.
  const tight = targets || before.length || others.length || focus || (about && !about.value);
  return `${opened ? sheet(p, opened, tiles, library + extra) : ""}<div class="sk-sum${tight ? " tight" : ""}" ${opened ? "inert" : ""}>
    <div class="head"><h1>${heading ? e(heading) : lights.length > 1 ? e(lights[0].object || st("stack.home.unknownTarget")) : st("stack.pile.tooFewExposuresToStack")}</h1><p>${e(subtitle)}</p>${targets}</div>
    ${before.length || others.length || focus ? `<div class="rows">${before.map(rowHtml).join("")}${others.map(askHtml).join("")}${focus ? rowHtml(focus) : ""}</div>` : ""}
    <div class="sk-eq">
      ${part(
        "poses",
        poses(p, tiles),
        stackCount("stack.count.pose", lights.length),
        (out.length && triage?.more.length ? button("line:" + triage.id, caption, "link") : "<p>" + e(caption) + "</p>") +
          (triage?.state === "none" ? rowHtml(triage) : ""),
        undefined,
        "step:2",
      )}
      <span class="op" role="img" aria-label="${sh("stack.pile.minus")}">−</span>
      ${calibrated(dark, "dark", st("stack.calibration.darks"))}
      <span class="op" role="img" aria-label="${sh("stack.pile.dividedBy")}">÷</span>
      ${calibrated(flat, "flat", st("stack.calibration.flats"))}
      <span class="op" role="img" aria-label="${sh("stack.pile.gives")}">=</span>
      ${part(
        "result",
        result,
        images > 1 ? st("stack.pile.yourImages", { count: images }) : st("stack.pile.yourImage"),
        "<p>" +
          (few
            ? st("stack.pile.eachNightNeedsAtLeastTwoExposures")
            : images > 1
              ? st("stack.pile.onePerNight")
              : lights.length
                ? "FITS · " + (lights[0].bayer || lights[0].channels === 3 ? st("stack.pile.rgb") : st("stack.pile.mono"))
                : "") +
          "</p>",
        undefined,
        "line:folder",
      )}
    </div>
    ${after.length ? `<div class="rows">${after.map(rowHtml).join("")}</div>` : ""}
  </div>`;
}
