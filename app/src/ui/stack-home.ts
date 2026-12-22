import { divider } from "./comparison.ts";
// Accueil de l’empilement (maquette 26) : une image, une action, puis de quoi reprendre.
import { fileName, type Kind } from "./stack-model.ts";
import { hours } from "./stack-summary.ts";

// `escapeHtml` du mini-wiki charge tout le catalogue, absent des tests.
const e = (v: string) => v.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const plural = (n: number, one: string, many = one + "s") => `${n} ${n > 1 ? many : one}`;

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
  if (gap === 0) return "aujourd’hui";
  if (gap === 1) return "hier";
  return d
    .toLocaleDateString("fr-FR", {
      day: "numeric",
      month: "long",
      ...(d.getFullYear() === today.getFullYear() ? {} : { year: "numeric" }),
    })
    .replace(/^1 /, "1er ");
}
const order: Kind[] = ["light", "dark", "flat", "darkFlat", "bias", "unknown", "result"];
const names: Record<Kind, [string, string]> = {
  light: ["brute", "brutes"],
  dark: ["dark", "darks"],
  flat: ["flat", "flats"],
  darkFlat: ["dark-flat", "dark-flats"],
  bias: ["bias", "bias"],
  unknown: ["à identifier", "à identifier"],
  result: ["déjà empilée", "déjà empilées"],
};
/** Les seuls types rencontrés, et toujours celui que l’on attend. */
export function tally(counts: string, expected: Kind = "light") {
  const values = counts.split(",").map(Number);
  return order
    .map((kind, i) => ({ kind, n: values[i] || 0 }))
    .filter(({ kind, n }) => n || kind === expected)
    .map(({ kind, n }) => `<div><b>${n}</b><small>${names[kind][n > 1 ? 1 : 0]}</small></div>`)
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
  if (open) return `Lâche pour ouvrir « ${fileName(open)} »`;
  return paths.length === 1 ? `Lâche pour importer « ${fileName(paths[0])} »` : `Lâche pour importer ${paths.length} éléments`;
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
  <img src="stack/iris-empilement.jpg" alt="Nébuleuse de l’Iris après empilement de 148 poses : fond lisse, poussières visibles">
  <img class="one" src="stack/iris-pose.jpg" alt="La même zone sur une seule pose de 3 minutes, couverte de grain">
  ${divider()}
  <button type="button" class="hero-toggle" data-comparison aria-pressed="true" title="Touche C">Avant / après</button>
  <span class="tag a">1 pose · 3 min</span><span class="tag b">148 poses · 7 h 24</span>
  <figcaption><strong>Chaque pose ajoute de la lumière. Le grain s’efface.</strong><p>Nébuleuse de l’Iris, NGC 7023 · même stretching des deux côtés</p></figcaption>
</figure>`;

function card({ path, index, card: c }: Recent) {
  const image = c && /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(c.image) ? `<img src="${c.image}" alt="">` : icons.stars;
  const title = c?.poses ? [c.object || "Cible inconnue", c.filter].filter(Boolean).join(" · ") : fileName(path);
  const text = c && !c.poses ? "Projet sans brute retenue" : c
    ? [
        plural(c.poses, "pose"),
        hours(c.seconds),
        c.nights > 1 ? plural(c.nights, "nuit") : "",
        c.stacked ? "bilan prêt" : "à empiler",
      ]
        .filter(Boolean)
        .join(" · ")
    : c === null
      ? "Introuvable ou illisible. Son disque est-il branché ?"
      : "Lecture…";
  return `<button type="button" class="sk-recent" data-do="recent:${index}" title="${e(path)}"><span class="pic">${image}</span><span><strong>${e(title)}</strong><small>${e(text)}</small></span>${c ? `<em>${e(day(c.modified))}</em>` : ""}</button>`;
}
export function recentHtml(items: Recent[]) {
  if (!items.length) return "";
  const shown = items.slice(0, 3),
    rest = items.slice(3);
  return `<h2>Reprendre</h2><div class="sk-recents">${shown.map(card).join("")}</div>${
    rest.length ? `<details><summary>Plus anciens · ${rest.length}</summary><div class="sk-recents">${rest.map(card).join("")}</div></details>` : ""
  }`;
}
/** Fichiers laissés de côté, quand aucun dossier n’a donné d’image. */
export function unreadHtml(all: { path: string; reason: string }[]) {
  const issues = all.filter((x) => x.reason !== "Doublon identique");
  if (!issues.length) return "";
  const why = (reason: string) => (reason.startsWith("Hors inventaire") ? "ce n’est pas un FITS" : reason);
  const more = issues.length - 12;
  return `<details><summary>${plural(issues.length, "élément non lu", "éléments non lus")}</summary>${issues
    .slice(0, 12)
    .map((x) => `<p title="${e(x.path)}">${e(fileName(x.path))} · ${e(why(x.reason))}</p>`)
    .join("")}${more > 0 ? `<p>Et ${plural(more, "autre")}.</p>` : ""}</details>`;
}
export interface Places {
  folder: string;
  free: string;
  reachable: boolean;
  library: string[];
  /** Calibrations déjà lues dans la bibliothèque. */
  known: number;
  open: boolean;
}
const button = (id: string, text: string, extra = "") =>
  `<button type="button" class="link" data-do="${id}" ${extra}>${e(text)}</button>`;
export function placesHtml(p: Places) {
  const n = p.library.length;
  const folder = !p.folder
    ? "Résultats · dossier à choisir plus tard"
    : p.reachable
      ? `Résultats dans ${e(p.folder.split(/[\\/]/).filter(Boolean).slice(-2).join("/"))}`
      : `Résultats · dossier inaccessible (${e(fileName(p.folder))})`;
  return `<div>${icons.out}<span title="${e(p.folder)}">${folder}</span>${p.folder && p.reachable && p.free ? `<small>${e(p.free)} libres</small>` : ""}${p.folder ? button("folder", "Changer…") : ""}</div>
    <div>${icons.library}<span>Bibliothèque de calibrations · ${n ? plural(n, "dossier") : "vide"}</span>${n ? button("line:library", p.open ? "Fermer" : "Gérer…", `aria-expanded="${p.open}"`) : button("library", "Ajouter…")}</div>
    ${
      p.open && n
        ? `<section><p>Tes darks, flats et bias servent à chaque nouvel empilement. Les fichiers restent à leur place.</p>
      ${p.library.map((path, i) => `<div><span title="${e(path)}">${e(path)}</span>${button("forget:" + i, "Retirer", `aria-label="Retirer ${e(path)}"`)}</div>`).join("")}
      <div>${button("library", "Ajouter un dossier…")}${p.known ? button("step:1", `Vérifier ${plural(p.known, "calibration")}`) : ""}</div></section>`
        : ""
    }`;
}
export function homeHtml(parts: { note: string; extra: string; recent: string; places: string }) {
  return `${hero}<section class="sk-start">
    <div><h1>Empile tes images</h1><p class="lead">Donne le dossier de ta nuit. HelloPhotons reconnaît les brutes et les calibrations, puis te propose la suite.</p></div>
    ${parts.note ? `<p role="alert" class="warn">${e(parts.note)}</p>` : ""}
    <div class="sk-drop">${icons.folder}<strong data-drop-text>Dépose ton dossier ici</strong><button type="button" class="primary" data-do="folders">Choisir un dossier…</button><button type="button" class="link" data-do="files">ou choisir des fichiers FITS</button></div>
    <div class="sk-safe">${icons.safe}<span>Plusieurs nuits ? Ajoute tous les dossiers. Tes fichiers restent intacts.</span></div>
    ${parts.extra}
    <div data-recent>${parts.recent}</div>
    <div class="sk-places" data-places>${parts.places}</div>
  </section>`;
}
/** Remplace la zone de dépôt pendant la lecture des fichiers. */
export const readingHtml = (kind: Kind) =>
  `<h2 role="status" tabindex="-1">Lecture de tes ${kind === "light" ? "images" : "calibrations"}…</h2><div class="sk-count">${tally("", kind)}</div><progress></progress><small>Recherche des fichiers…</small><button type="button" data-do="stop">Interrompre…</button>`;
