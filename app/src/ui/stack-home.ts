import { scienceButton } from "../wiki/science/topics.ts";
import { st, sh, reasonText, reasonDetail, stackCount, stackNumber, filterLabel } from "../i18n/stack-messages.ts";
import { sessionLanguage } from "../i18n/session.ts";
import { locales } from "../i18n/language.ts";
import { divider } from "./comparison.ts";
// Accueil de l’empilement (maquette 26) : une image, une action, puis de quoi reprendre.
import { fileName, issueKind, type Issue, type Kind } from "./stack-model.ts";
import { hours } from "./stack-summary.ts";

// `escapeHtml` du mini-wiki charge tout le catalogue, absent des tests.
const e = (v: string) => v.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** Résumé d’un projet ou d’un bilan récent, lu sur le disque par `stack_recent`. */
export interface Card {
  object: string;
  filter: string;
  poses: number;
  seconds: number;
  nights: number;
  stacked: boolean;
  results: string[];
  image: string;
  modified: number;
}
export interface Recent {
  path: string;
  /** Position dans la liste mémorisée. */
  index: number;
  /** `undefined` : lecture en cours. `null` : fichier absent ou illisible. */
  card?: Card | null;
}
/** Un projet enregistré contient déjà ses bilans : ne pas proposer les deux. */
export function recents(paths: string[], cards: Map<string, Card | null>): Recent[] {
  const all = paths.map((path, index) => ({ path, index, card: cards.get(path) }));
  const saved = new Set(all.flatMap((r) => (r.path.endsWith(".hpstack") ? (r.card?.results ?? []) : [])));
  return all
    .filter((r) => r.path.endsWith(".hpstack") || !r.card?.results.some((hash) => saved.has(hash)));
}
export function within(path: string, folder: string) {
  const root = folder.replace(/[\\/]+$/, "");
  return path.startsWith(root) && /^[\\/]/.test(path.slice(root.length));
}
/** Six projets et six bilans : une série de nuits ne chasse pas les projets. */
export function remembered(path: string, old: string[], inside: string[] = []) {
  const all = [path, ...old.filter((x) => x !== path && !inside.includes(x))];
  const rank = (x: string, i: number) => all.slice(0, i).filter((y) => y.endsWith(".hpstack") === x.endsWith(".hpstack")).length;
  return all.filter((x, i) => rank(x, i) < 6);
}
export function day(ms: number, now = Date.now()) {
  const d = new Date(ms),
    today = new Date(now),
    midnight = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const gap = Math.round((midnight(today) - midnight(d)) / 864e5);
  if (gap === 0) return st("stack.home.today");
  if (gap === 1) return st("stack.home.yesterday");
  return d
    .toLocaleDateString(locales[sessionLanguage], {
      day: "numeric",
      month: "long",
      ...(d.getFullYear() === today.getFullYear() ? {} : { year: "numeric" }),
    })
    .replace(/^1 /, st("stack.date.firstDay") + " ");
}
const order: Kind[] = ["light", "dark", "flat", "darkFlat", "bias", "unknown", "result"];
const names: Record<Kind, [string, string]> = {
  light: [st("stack.home.lightOne"), st("stack.home.lightMany")],
  dark: [st("stack.home.darkOne"), st("stack.home.darkMany")],
  flat: [st("stack.home.flatOne"), st("stack.home.flatMany")],
  darkFlat: [st("stack.home.darkFlatOne"), st("stack.home.darkFlatMany")],
  bias: [st("stack.home.biasOne"), st("stack.home.biasMany")],
  unknown: [st("stack.home.unidentifiedLabel"), st("stack.home.unidentifiedLabel")],
  result: [st("stack.home.alreadyStackedOne"), st("stack.home.alreadyStackedMany")],
};
/** Les seuls types rencontrés, et toujours celui que l’on attend. */
export function tally(counts: string | number[], expected: Kind = "light") {
  const values = typeof counts === "string" ? counts.split(",").map(Number) : counts;
  return order
    .map((kind, i) => ({ kind, n: values[i] || 0 }))
    .filter(({ kind, n }) => n || kind === expected)
    .map(({ kind, n }) => `<div><b>${stackNumber(n)}</b><small>${names[kind][n > 1 ? 1 : 0]}</small></div>`)
    .join("");
}
const saved = (path: string) => /\.(hpstack|json)$/i.test(path);
/** Un projet ou un bilan déposé seul s’ouvre. Sinon, seules les images comptent. */
export function dropped(paths: string[]): { open?: string; add: string[] } {
  if (paths.length === 1 && saved(paths[0])) return { open: paths[0], add: [] };
  return { add: paths.filter((x) => !saved(x)) };
}
export function dropLabel(paths: string[]) {
  const { open } = dropped(paths);
  if (open) return st("stack.home.dropToOpen", { file: fileName(open) });
  return paths.length === 1 ? st("stack.home.dropToImport", { file: fileName(paths[0]) }) : st("stack.home.dropToImportItems", { count: paths.length });
}

const icons = {
  folder:
    '<svg class="big" viewBox="0 0 48 48" aria-hidden="true"><path d="M5 14v24a3 3 0 0 0 3 3h32a3 3 0 0 0 3-3V17a3 3 0 0 0-3-3H24l-4-5H8a3 3 0 0 0-3 3z"/><path d="M24 35V22m-6 6 6-6 6 6"/></svg>',
  safe: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3 5 6v5c0 5 3 8 7 10 4-2 7-5 7-10V6z"/><path d="m9 12 2 2 4-4"/></svg>',
  out: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-3H6a2 2 0 0 0-2 2z"/></svg>',
  library: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 4h4v16H5zM9 4h4v16H9zM14 5l4-1 3 15-4 1z"/></svg>',
  stars: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v6m-3-3h6M6 15v4m-2-2h4M17 13v4m-2-2h4"/></svg>',
};
const hero = `<figure class="sk-hero" data-comparator data-viewport>
  <img src="stack/iris-empilement.jpg" alt="${sh("stack.home.irisStackAlt")}">
  <img class="one" src="stack/iris-pose.jpg" alt="${sh("stack.home.irisExposureAlt")}">
  ${divider()}
  <button type="button" class="hero-toggle" data-comparison aria-pressed="true" title="${sh("stack.home.cKey")}">${sh("stack.home.beforeAfter")}</button>
  <span class="tag a">${sh("stack.home.irisExposureTime")}</span><span class="tag b">${sh("stack.home.irisStackExposureTime")}</span>
  <figcaption><strong>${sh("stack.home.irisExplanation")}</strong><p>${sh("stack.home.irisCaption")}</p></figcaption>
</figure>`;

function card({ path, index, card: c }: Recent) {
  const image = c && /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(c.image) ? `<img src="${c.image}" alt="">` : icons.stars;
  const title = c?.poses ? [c.object || st("stack.home.unknownTarget"), filterLabel(c.filter)].filter(Boolean).join(" · ") : fileName(path);
  const text = c && !c.poses ? st("stack.home.projectWithNoRetainedLights") : c
    ? [
        stackCount("stack.count.pose", c.poses),
        hours(c.seconds),
        c.nights > 1 ? stackCount("stack.count.night", c.nights) : "",
        c.stacked ? st("stack.home.reportReady") : st("stack.home.readyToStack"),
      ]
        .filter(Boolean)
        .join(" · ")
    : c === null
      ? st("stack.home.missingOrUnreadableIsItsDriveConnected")
      : st("stack.home.reading");
  return `<button type="button" class="sk-recent" data-do="recent:${index}" title="${e(path)}"><span class="pic">${image}</span><span><strong>${e(title)}</strong><small>${e(text)}</small></span>${c ? `<em>${e(day(c.modified))}</em>` : ""}</button>`;
}
export function recentHtml(items: Recent[]) {
  if (!items.length) return "";
  const shown = items.slice(0, 3),
    rest = items.slice(3);
  return `<h2>${sh("stack.home.resume")}</h2><div class="sk-recents">${shown.map(card).join("")}</div>${
    rest.length ? `<details><summary>${sh("stack.home.olderItems", { count: rest.length })}</summary><div class="sk-recents">${rest.map(card).join("")}</div></details>` : ""
  }`;
}
/** Fichiers laissés de côté, quand aucun dossier n’a donné d’image. */
export function unreadHtml(all: Issue[]) {
  const issues = all.filter((x) => issueKind(x) !== "duplicate");
  if (!issues.length) return "";
  const why = (issue: Issue) => issueKind(issue) === "nonFits" ? st("stack.home.notAFitsFile") : reasonText(issue).text;
  const more = issues.length - 12;
  return `<details><summary>${st("stack.home.unread", { count: issues.length })}</summary>${issues
    .slice(0, 12)
    .map((x) => `<p title="${e([x.path, reasonDetail(x)].filter(Boolean).join(" · "))}">${e(fileName(x.path))} · ${e(why(x))}</p>`)
    .join("")}${more > 0 ? `<p>${st("stack.home.moreUnread", { count: more })}</p>` : ""}</details>`;
}
export interface Places {
  folder: string;
  free: string;
  reachable: boolean;
  library: string[];
  unavailable: ReadonlySet<string>;
  /** Calibrations déjà lues dans la bibliothèque. */
  known: number;
  open: boolean;
}
const button = (id: string, text: string, extra = "") =>
  `<button type="button" class="link" data-do="${id}" ${extra}>${e(text)}</button>`;

export function libraryWarning(library: string[], unavailable: ReadonlySet<string>) {
  const count = library.filter(path => unavailable.has(path)).length;
  if (!count) return "";
  const contents = library.length === 1 ? st("stack.home.unavailable")
    : st("stack.home.unavailableFolders", { count, total: library.length });
  return st("stack.home.calibrationLibrary", { contents });
}

export function libraryPath(path: string, unavailable: ReadonlySet<string>) {
  return `<span class="sk-library-path grow" title="${e(path)}">${e(path)}</span>${unavailable.has(path) ? `<strong class="warn">${sh("stack.home.unavailable")}</strong>` : ""}`;
}

export function placesHtml(p: Places) {
  const n = p.library.length;
  const warning = libraryWarning(p.library, p.unavailable);
  const library = warning || st("stack.home.calibrationLibrary", { contents: n ? stackCount("stack.count.folder", n) : st("stack.home.emptyLibrary") });
  const folder = !p.folder
    ? st("stack.home.resultsChooseAFolderLater")
    : p.reachable
      ? st("stack.home.resultsInFolder", { folder: e(p.folder.split(/[\\/]/).filter(Boolean).slice(-2).join("/")) })
      : st("stack.home.unreachableFolder", { folder: e(fileName(p.folder)) });
  return `<div>${icons.out}<span title="${e(p.folder)}">${folder}</span>${p.folder && p.reachable && p.free ? `<small>${sh("stack.home.free", { space: p.free })}</small>` : ""}${p.folder ? button("folder", st("stack.home.change")) : ""}</div>
    <div>${icons.library}<span role="status" class="sk-library-label${warning ? " warn" : ""}">${e(library)}</span>${scienceButton("calibration")}${n ? button("line:library", p.open ? st("stack.home.close") : st("stack.home.manage"), `aria-expanded="${p.open}"`) : button("library", st("stack.home.add"))}</div>
    ${
      p.open && n
        ? `<section><p>${sh("stack.home.yourDarksFlatsAndBiasesAreAvailable")}</p>
      ${p.library.map((path, i) => `<div>${libraryPath(path, p.unavailable)}${button("forget:" + i, st("stack.home.remove"), `aria-label="${sh("stack.home.removeFolderAccessible", { path: path })}"`)}</div>`).join("")}
      ${warning ? `<div><span class="sk-library-label">${sh("stack.home.reconnectLibrary")}</span>${button("checkLibrary", st("stack.workflow.checkAgain"))}</div>` : ""}
      <div>${button("library", st("stack.home.addAFolder"))}${p.known ? button("step:1", st("stack.home.review", { calibrations: stackCount("stack.count.calibration", p.known) })) : ""}</div></section>`
        : ""
    }`;
}
export function homeHtml(parts: { note: string; detail?: string; extra: string; recent: string; places: string }) {
  return `${hero}<section class="sk-start">
    <div><h1>${sh("stack.home.stackYourImages")}</h1><p class="lead">${sh("stack.home.chooseAFolderForYourNightHellophotons")}</p></div>
    ${parts.note ? `<p role="alert" class="warn">${e(parts.note)}</p>` : ""}
    <div class="sk-drop">${icons.folder}<strong data-drop-text>${sh("stack.home.dropYourFolderHere")}</strong><button type="button" class="primary" data-do="folders">${sh("stack.home.chooseAFolder")}</button><button type="button" class="link" data-do="files">${sh("stack.home.orChooseFitsFiles")}</button></div>
    <div class="sk-safe">${icons.safe}<span>${sh("stack.home.severalNightsAddAllTheirFoldersYour")}</span></div>
    ${parts.detail ? `<details><summary>${sh("stack.calibration.originalReason")}</summary><p>${e(parts.detail)}</p></details>` : ""}
    ${parts.extra}
    <div data-recent>${parts.recent}</div>
    <div class="sk-places" data-places>${parts.places}</div>
  </section>`;
}
/** Remplace la zone de dépôt pendant la lecture des fichiers. */
export const readingHtml = (kind: Kind) =>
  `<h2 role="status" tabindex="-1">${kind === "light" ? sh("stack.home.readingImages") : sh("stack.home.readingCalibrations")}</h2><div class="sk-count">${tally("", kind)}</div><progress></progress><small>${sh("stack.home.findingFiles")}</small><button type="button" data-do="stop">${sh("stack.home.stop")}</button>`;
