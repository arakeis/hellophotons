import { Channel, invoke } from "@tauri-apps/api/core";
import { confirm, message, open, save } from "@tauri-apps/plugin-dialog";
import { join } from "@tauri-apps/api/path";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { escapeHtml, termButton } from "../wiki/terms";
import { openWiki } from "../wiki/ui";
import {
  activeReport,
  originIndex,
  reportLights,
  reportNights,
  stackInput,
  lots,
  temperatures,
  batches,
  calibration,
  candidates,
  cautions,
  choice,
  DARK_FLAT_SECONDS,
  darkFlatLimit,
  defaults,
  emptyProject,
  fileName,
  groupKey,
  ignoredHeat,
  kinds,
  labels,
  sameLabels,
  limits,
  mainTarget,
  merge,
  rehash,
  forgetMissing,
  doubleBias,
  median,
  plans,
  quality,
  recipe,
  retained,
  roles,
  seconds,
  selected,
  targetKey,
  targetName,
  weights,
  withoutAsides,
  type Aside,
  type Frame,
  type Issue,
  type Kind,
  type Labels,
  type Origin,
  type Pair,
  type CalibrationView,
  flatCoverage,
  flatExclusion,
  type Plan,
  type Prep,
  type Report,
  type Role,
  type Settings,
  rejection,
  type StackProject,
  type Triage,
} from "./stack-model";
import {
  answer,
  carry,
  hours,
  nightOf,
  shots,
  ownTriage,
  proposeLinks,
  setTriage,
  sharpOnly,
  space,
  suggest,
  summarize,
  weak,
  type Line,
} from "./stack-summary";
import { bindComparison, divider } from "./comparison";
import { calibratedPile, framePile, part, day, tile, picture, sampled, summaryHtml, wanted, type Tiles } from "./stack-pile";
import { Live, liveHtml, Progress, stages, type Message, type View } from "./stack-live";
import {
  dropLabel,
  dropped,
  homeHtml,
  placesHtml,
  readingHtml,
  recentHtml,
  recents,
  remembered,
  tally,
  unreadHtml,
  within,
  type Card,
} from "./stack-home";
import {
  applyPick, askFilters, classify, darkOptions, forecast, discardedFlats, issueGroups, nightsOf, objects, unclassify, pendingPlans, pickFor,
  probableDarks, results, seriesKeys, suggestSeries, toggleDark, type DarkLot, type Mode, type Pick,
} from "./stack-route";
import { darkHtml, filtersHtml, nightsHtml, objectHtml, photo, example } from "./stack-steps";
import { reportActions, reportBack, reportHtml, reportPanel, type ReportView } from "./stack-report";
import type { ObjectMatch } from "../types";
import "./stacking.css";
import "./stack-report.css";

type Change = { path: string; hash: string; cards: [string, string, string][] };
type Preview = { plan: Plan; prep: Prep };
const steps = [
  "Importer les images",
  "Vérifier les fichiers",
  "Examiner les brutes",
  "Relier les calibrations",
  "Aligner les étoiles",
  "Préparer l’empilement",
  "Bilan",
];
/** Opérations que le moteur sait arrêter au prochain point de contrôle. */
const cancellable = (op: string) => ["scan", "prepare", "run", "calibration", "alignment"].includes(op);
/** Écran d’accueil d’un inventaire : une seule validation, sans les étapes. */
const SUMMARY = 7, OBJECTS = 8, NIGHTS = 9, FILTERS = 10, DARKS = 11;
const zones = ["Centre", "Haut gauche", "Haut droit", "Bas gauche", "Bas droit"];
const e = (v: unknown) => escapeHtml(String(v ?? ""));
const fmt = (n: number, d = 2) => (Number.isFinite(n) ? n.toLocaleString("fr-FR", { maximumFractionDigits: d }) : "—");
const size = (n: number | null) => (n == null ? "indisponible" : n < 1e9 ? fmt(n / 1e6) + " Mo" : fmt(n / 1e9) + " Go");
const duration = (n: number) =>
  [
    n >= 3600 ? Math.floor(n / 3600) + " h" : "",
    n % 3600 >= 60 ? Math.floor((n % 3600) / 60) + " min" : "",
    n % 60 || !n ? fmt(n % 60) + " s" : "",
  ]
    .filter(Boolean)
    .join(" ");
const label = (frames: Frame[]) => `${shots(frames)} · ${duration(seconds(frames))}`;
const iso = (f: Frame) => f.date?.slice(11, 19) || "—";
const time = (f: Frame) => Date.parse(f.date.slice(0, 19) + "Z") / 1000;
const unique = (v: string[]) => [...new Set(v)];
const h = (id: string, text: string, primary = false, disabled = false) =>
  `<button type="button" class="${primary ? "primary" : ""}" data-do="${e(id)}" ${disabled ? "disabled" : ""}>${e(text)}</button>`;
const check = (id: string, title: string, value: boolean) =>
  `<label class="sk-check"><input type="checkbox" data-field="${id}" ${value ? "checked" : ""}> ${e(title)}</label>`;
const select = (field: string, title: string, opts: [string, string][], value: string, disabled = false) =>
  `<label>${e(title)}<select data-field="${field}" ${disabled ? "disabled" : ""}>${opts.map(([k, v]) => `<option value="${e(k)}" ${value === k ? "selected" : ""}>${e(v)}</option>`).join("")}</select></label>`;
const list = (field: string, title: string, items: string[], i: number) =>
  select(
    field,
    title,
    items.map((v, k) => [String(k), v]),
    String(i),
  );
const img = (url: string, alt: string) =>
  /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(url) ? `<img src="${url}" alt="${e(alt)}">` : "Aperçu indisponible";
const heading = (title: string, text: string) =>
  `<div class="head"><h1>${e(title)}</h1><p>${e(text)}</p></div>`;
const count = (n: number, name: string) => n + " " + (n > 1 ? name.split(" ").map(word=>word+"s").join(" ") : name);
const compare = (pair: CalibrationView) => {
  const d = pair.detail;
  if (!d && pair.before === pair.after)
    return img(pair.before, "Aperçu") + "<p>Aucune différence visible à cette échelle.</p>";
  const layer = (images: Pair, side: "before" | "after", cls: string) =>
    `<div class="layer ${side} ${cls}">${img(images[side], side === "before" ? "Avant" : "Après")}</div>`;
  const scale = (mode: string, text: string) =>
    `<button data-scale="${mode}" aria-pressed="${mode === (d ? "zoom" : "fit")}">${text}</button>`;
  return `<div class="sk-compare" data-comparator ${d ? "data-detail" : ""}>
    <div data-viewport data-scale="${d ? "zoom" : "fit"}">
    ${layer(pair,"after","field")}${layer(pair,"before","field")}
    ${d ? layer(d,"after","detail") + layer(d,"before","detail") : ""}${divider()}</div>
    <div class="sk-line"><button data-comparison aria-pressed="true" title="Touche C">Avant / après</button>
    ${scale("fit","Ajuster")}${scale("native","100 %")}${d ? scale("zoom","600 %") : ""}</div></div>`;
};
const allLights = (plan: Plan) => plan.groups.flatMap((g) => g.lights);
const desc = (f: Frame) =>
  `${f.night || "Date inconnue"} · ${f.filter || "Filtre inconnu"} · ${fmt(f.exposure)} s · gain ${f.gain ?? "?"} · offset ${f.offset ?? "?"}`;
const physical = (f: Frame) =>
  `${f.camera || "Caméra inconnue"} · ${f.width} × ${f.height} · ${f.bayer || (f.channels === 3 ? "RVB" : "Mono")} · ${f.bin.join("×")} · ${f.temp ?? "?"} °C · ${f.focal ?? "?"} mm`;
const fitFilters = [{ name: "Images FITS", extensions: ["fit", "fits", "fts"] }];
const projectFilters = [{ name: "Projet d’empilement", extensions: ["hpstack"] }];
const savedFilters = [{ name: "Projet ou bilan d’empilement", extensions: ["hpstack", "json"] }];
const reportFilters = [{ name: "Bilan HelloPhotons", extensions: ["json"] }];
function paths(key: string): string[] {
  try {
    const a = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(a) ? a.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}
function order(frames: Frame[]) {
  return frames.sort((a, b) => a.date.localeCompare(b.date) || a.path.localeCompare(b.path));
}
function validateReport(r: Report) {
  if (
    !/^[a-f0-9]{64}$/.test(r.hash) ||
    !r.path ||
    !r.fits ||
    !r.comparison?.after ||
    !r.preparation?.frames.length ||
    allLights(r.plan).length !== r.preparation.frames.length
  )
    throw Error("Bilan incomplet.");
}
function validateProject(p: StackProject) {
  if (
    !Array.isArray(p?.frames) ||
    !Array.isArray(p.reports) ||
    !Array.isArray(p.paths) ||
    !Array.isArray(p.issues) ||
    !Array.isArray(p.excluded) ||
    !p.choices ||
    !p.recipes ||
    !p.originals ||
    p.frames.some((f) => !Object.hasOwn(kinds, f.kind) || !/^[a-f0-9]{64}$/.test(f.hash) || typeof f.path !== "string")
  )
    throw Error("Projet incomplet.");
  p.reports.forEach(validateReport);
  if (p.scope && (!Array.isArray(p.scope.hashes) || !["one","separate","together"].includes(p.scope.mode)))
    throw Error("Sélection de poses illisible.");
  if (!selected(p).length) p.target = seriesKeys(p).find((key) => selected({ ...p, target: key }).length) ?? mainTarget(p);
}

export class Stacking {
  private dialog = document.querySelector<HTMLDialogElement>("#stacking")!;
  private p = emptyProject();
  private path: string | null = null;
  private library = paths("hp.stack.library");
  private recent = paths("hp.stack.recent");
  private free: number | null = null;
  private reachable = true;
  private step = 0;
  private pick?: Pick;
  private darkLot?: DarkLot;
  private darkBack = SUMMARY;
  private darkIds = new Set<string>();
  private portraits = new Map<string, string | null>();
  private picturesLoading = false;
  private selectedIds = new Set<string>();
  private changes: Change[] = [];
  private inspecting = 0;
  private group = 0;
  private output = 0;
  private index = 0;
  private zone = 0;
  private version = 0;
  private thumb = "";
  private pair?: CalibrationView;
  private trace: string[] = [];
  private fileOrigin = 0;
  private prepared: Preview[] = [];
  /** Bilans du dernier calcul, quand il a produit plusieurs images. */
  private batch: number[] = [];
  /** Nuits du dernier calcul restées sans image, avec leur raison. */
  private failures: string[] = [];
  private backup?: { target: string; excluded: string[]; triage?: Triage };
  private previous?: { key: string; choice: string };
  private detached?: Origin;
  resetLink() {
    this.detached = undefined;
  }
  private note = "";
  private openLine = "";
  private dirty = false;
  private testing = false;
  /** Réglage saisi pendant un contrôle, sans toucher à celui de la personne. */
  private trial: string | null = null;
  private locked = false;
  private cancelled = false;
  private running = "";
  private cards = new Map<string, Card | null>();
  /** Petites images de la pile, par empreinte. `null` : fichier illisible. */
  private tiles: Tiles = new Map();
  private loading = false;
  private visibleTiles: Frame[] = [];
  /** Poses de la pile pendant un calcul. */
  private shown: Frame[] = [];
  /** Rang de l’image en cours, quand le calcul en produit plusieurs. */
  private turn = "";
  /** Dernier contenu écrit dans les blocs de l’accueil complétés après coup. */
  private filled = { recent: "", places: "" };
  /** Dossier de travail habituel, quand son disque est absent. */
  private lost = "";
  private get economic() {
    return this.testing || localStorage.getItem("hp.stack.economic") !== "off";
  }
  /** Durée jusqu’à laquelle la température des dark-flats est ignorée. */
  private get shortDarkFlat() {
    return darkFlatLimit(this.testing ? this.trial : localStorage.getItem("hp.stack.darkFlatSeconds")) ?? DARK_FLAT_SECONDS;
  }
  /** Les propositions affichées datent d’avant le dernier changement de réglage. */
  private get outdated() {
    return limits.darkFlatSeconds !== this.shortDarkFlat;
  }
  /** Un calcul ou une lecture est en cours. */
  get working() {
    return this.locked;
  }
  /** Accueil : aucune image du projet n’est encore importée. */
  private get first() {
    return this.step === 0 && !this.p.frames.some((f) => !f.library);
  }
  /** Rien à perdre : ni image, ni bilan, ni correction, ni fichier de projet. */
  private get blank() {
    const { reports, frames, originals } = this.p;
    return !this.path && !reports.length && !Object.keys(originals).length && !frames.some((f) => !f.library);
  }
  get pending() {
    return this.locked || this.dirty;
  }
  showOrigin() {
    this.step = 0;
    this.show();
    void this.guard(() => this.action("origin"));
  }
  constructor(
    private handoff: (path: string, origin: Origin, input: ReturnType<typeof stackInput>) => Promise<boolean>,
    private origin: () => Origin | null,
    private link: (value: Origin | null) => void,
    private recentTreatments: () => string[],
    private openTreatment: (path: string) => Promise<void>,
  ) {
    const eco = document.querySelector<HTMLInputElement>("#economic")!;
    eco.checked = this.economic;
    eco.onchange = () => localStorage.setItem("hp.stack.economic", eco.checked ? "on" : "off");
    const short = document.querySelector<HTMLInputElement>("#dark-flat-seconds")!;
    const status = document.querySelector("#dark-flat-status")!;
    limits.darkFlatSeconds = this.shortDarkFlat;
    short.value = String(this.shortDarkFlat);
    short.oninput = () => short.setAttribute("aria-invalid", String(darkFlatLimit(short.value) === undefined));
    // Une saisie en cours passe par des valeurs non voulues : « 90 » commence par « 9 ».
    short.onchange = () => {
      const n = darkFlatLimit(short.value);
      if (n !== undefined && this.testing) this.trial = String(n);
      else if (n !== undefined) localStorage.setItem("hp.stack.darkFlatSeconds", String(n));
      status.textContent =
        n === undefined ? `Choisis une durée de 0 à 60 secondes. La limite reste à ${this.shortDarkFlat.toLocaleString("fr-FR")} s.` : "";
      short.value = String(this.shortDarkFlat);
      short.removeAttribute("aria-invalid");
    };
    short.closest("dialog")!.addEventListener("close", () => {
      // Échap peut fermer la fenêtre sans quitter le champ.
      if (short.value !== String(this.shortDarkFlat)) short.onchange!(new Event("change"));
      status.textContent = "";
      if (this.locked || !this.outdated) return;
      if (this.step === SUMMARY || this.step === 3) this.suggest();
      if (this.dialog.open) this.render();
    });
    const escape = (ev: Event) => {
      ev.preventDefault();
      if (this.locked) return;
      // Le détail d’une carte se ferme avant l’espace d’empilement.
      const panel = this.dialog.querySelector<HTMLDialogElement>(".sk-report-panel[open]");
      const menu = this.dialog.querySelector<HTMLDetailsElement>(".sk-project[open]");
      if (panel) panel.close();
      else if (menu) menu.open = false;
      else if (this.dialog.querySelector(".sk-sheet")) void this.guard(() => this.action("line:" + this.openLine));
      else this.dialog.close();
    };
    this.dialog.oncancel = escape;
    // Sous Windows, un second Échap fermerait la fenêtre sans passer par
    // « cancel ». Une infobulle ou une fiche ouverte arrête la touche avant.
    window.addEventListener("keydown", (ev) => {
      if (ev.key !== "Escape" || ev.defaultPrevented || !this.dialog.open) return;
      if (ev.target !== document.body && !this.dialog.contains(ev.target as Node)) return;
      // La fenêtre fermée, l’écran de traitement prendrait la même touche pour lui.
      ev.stopImmediatePropagation();
      if (ev.repeat) ev.preventDefault();
      else escape(ev);
    });
    window.addEventListener("resize", () => this.below());
    this.dialog.onclick = (ev) => {
      const menu = this.dialog.querySelector<HTMLDetailsElement>(".sk-project[open]");
      if (menu && !(ev.target as Element).closest(".sk-project summary")) menu.open = false;
      const trace = (ev.target as HTMLElement).closest<HTMLElement>("[data-trace]");
      if (trace) {
        this.dialog.querySelectorAll<HTMLElement>("[data-trace]").forEach((b) => b.setAttribute("aria-pressed", String(b === trace)));
        this.dialog
          .querySelectorAll<HTMLElement>(".sk-trace img")
          .forEach((el, i) => (el.style.display = i === Number(trace.dataset.trace) ? "block" : "none"));
        return;
      }
      if (ev.target instanceof HTMLDialogElement && ev.target.classList.contains("sk-report-panel")) {
        const rect = ev.target.getBoundingClientRect();
        if (ev.clientX < rect.left || ev.clientX > rect.right || ev.clientY < rect.top || ev.clientY > rect.bottom) ev.target.close();
        return;
      }
      const id = (ev.target as Element).closest<HTMLElement>("[data-do]")?.dataset.do;
      if (id === "stop") {
        void this.stop();
        return;
      }
      if (id && !this.locked) void this.guard(() => this.action(id));
    };
    this.dialog.onchange = (ev) => {
      const el = ev.target as HTMLInputElement;
      if (el.dataset.field && !this.locked) void this.guard(() => this.change(el.dataset.field!, el));
    };
    void getCurrentWebview().onDragDropEvent(({ payload }) => this.dropping(payload.type, "paths" in payload ? payload.paths : []));
    this.dialog.onkeydown = (ev) => {
      if (
        !this.locked &&
        !ev.metaKey &&
        !ev.ctrlKey &&
        !ev.altKey &&
        ev.key.toLowerCase() === "c" &&
        !(ev.target as Element).closest("input,textarea,select")
      ) {
        const toggle = this.dialog.querySelector<HTMLButtonElement>("[data-comparison]");
        if (toggle) {
          ev.preventDefault();
          ev.stopPropagation();
          toggle.click();
        }
      }
      if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "s") {
        ev.preventDefault();
        if (!this.locked) void this.guard(() => this.saveProject());
      }
    };
  }
  show() {
    if (this.locked) {
      if (!this.dialog.open) this.dialog.showModal();
      return;
    }
    const opening = !this.dialog.open;
    if (opening) this.dialog.showModal();
    this.render();
    if (opening && this.first) this.focusStart();
    if (this.first) void this.refreshHome();
    else if (this.p.folder) void this.space();
  }
  /** Fichiers glissés depuis le système. Hors de l’import, ils sont ignorés. */
  private dropping(kind: "enter" | "over" | "leave" | "drop", paths: string[] = []) {
    if (kind === "over") return;
    const open = this.dialog.open && !this.locked && (this.step === 0 || this.step === SUMMARY);
    const text = this.dialog.querySelector("[data-drop-text]");
    const over = open && kind === "enter" && paths.length > 0;
    this.dialog.classList.toggle("sk-over", over);
    this.dialog.dataset.drop = over ? dropLabel(paths) : "";
    if (text) text.textContent = over ? dropLabel(paths) : "Dépose ton dossier ici";
    if (over) this.dialog.querySelector(".sk-drop")?.scrollIntoView({ block: "nearest" });
    if (!open || kind !== "drop" || !paths.length) return;
    const { open: file, add } = dropped(paths);
    void this.guard(async () => {
      if (file) return this.load(file);
      if (!add.length) throw Error("Dépose un seul projet ou bilan à la fois.");
      return this.scan(add);
    });
  }
  /** Compléter l’accueil sans le redessiner : dossier habituel, projets récents. */
  private async refreshHome() {
    // Un disque lent ne retient que sa propre carte.
    const fill = () => this.fillHome();
    fill();
    await Promise.allSettled([
      this.recall()
        .then(() => this.space())
        .then(fill),
      ...this.recent.map((path) =>
        invoke<Card | null>("stack_recent", { path }).then((card) => {
          this.cards.set(path, card);
          fill();
        }),
      ),
    ]);
  }
  private fillHome() {
    if (!this.first) return;
    const active = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.do : undefined;
    for (const [name, html] of [
      ["recent", this.recentPart()],
      ["places", this.placesPart()],
    ] as const) {
      const node = this.dialog.querySelector(`[data-${name}]`);
      if (!node || this.filled[name] === html) continue;
      const open = node.querySelector("details")?.open;
      node.innerHTML = this.filled[name] = html;
      const details = node.querySelector("details");
      if (details && open) details.open = true;
    }
    if (active && document.activeElement === document.body) this.refocus(active);
  }
  private recentPart() {
    return recentHtml(recents(this.recent, this.cards));
  }
  private placesPart() {
    return placesHtml({
      folder: this.p.folder || this.lost,
      free: this.free == null ? "" : size(this.free),
      reachable: !!this.p.folder && this.reachable,
      library: this.library,
      known: this.p.frames.filter((f) => f.library).length,
      open: this.openLine === "library",
    });
  }
  /** Reprendre le dernier dossier de travail s’il est encore accessible. */
  private async recall() {
    const p = this.p,
      last = localStorage.getItem("hp.stack.folder");
    if (p.folder || this.testing || !last) return;
    const found = await invoke<boolean>("stack_folder", { folder: last });
    this.lost = found ? "" : last;
    if (found) p.folder ||= last;
  }
  async canQuit() {
    if (this.locked) {
      // Le calcul reste maître de l’écran : proposer de l’interrompre.
      this.show();
      if (!cancellable(this.running)) await message("Une opération est en cours. Réessaie dans un instant.", { title: "Empilement" });
      else if (!this.cancelled) await this.stop();
      return false;
    }
    if (!this.dirty) return true;
    this.show();
    return this.canReplace();
  }
  private async canReplace() {
    if (!this.dirty) return true;
    return await confirm("Les modifications du projet d’empilement ne sont pas enregistrées.", {
      title: "Quitter ce projet ?",
      okLabel: "Abandonner les modifications",
      cancelLabel: "Revenir au projet",
      kind: "warning",
    });
  }
  private async guard(fn: () => Promise<unknown>) {
    this.note = "";
    try {
      await fn();
    } catch (err) {
      // Une autre opération a pris la main : ne pas effacer son avancement.
      if (this.locked) return;
      this.note = err instanceof Error ? err.message : String(err);
      this.render();
    }
  }
  private remember(path: string) {
    const inside = path.endsWith(".hpstack") ? this.p.reports.map((r) => r.path) : [];
    this.recent = remembered(path, this.recent, inside);
    if (!this.testing) localStorage.setItem("hp.stack.recent", JSON.stringify(this.recent));
    if (this.first) void this.refreshHome();
  }
  private async space() {
    const folder = this.p.folder;
    const free = folder ? await invoke<number | null>("stack_space", { folder }) : null;
    // Un volume non listé n’a pas d’espace connu, mais reste utilisable.
    const reachable = !folder || free != null || (await invoke<boolean>("stack_folder", { folder }));
    // Un disque lent peut répondre après le choix d’un autre dossier.
    if (folder !== this.p.folder) return;
    const before = JSON.stringify([this.free, this.reachable]);
    this.free = free;
    this.reachable = reachable;
    for (const node of this.dialog.querySelectorAll("[data-free]")) node.textContent = size(this.free);
    // Le récapitulatif en déduit une alerte, pas seulement un nombre.
    if (this.step === SUMMARY && !this.locked && before !== JSON.stringify([this.free, this.reachable])) this.render();
  }
  private async stop() {
    if (
      !this.locked ||
      !(await confirm(
        this.running === "scan"
          ? "Les images déjà lues ne seront pas gardées."
          : "Conserver les fichiers de travail et interrompre au prochain point de contrôle ?", {
        title: this.running === "scan" ? "Interrompre la lecture ?" : "Interrompre le calcul",
        okLabel: "Interrompre",
        cancelLabel: "Continuer",
      }))
    )
      return;
    this.cancelled = true;
    await invoke("stack_cancel");
    const btn = this.dialog.querySelector<HTMLButtonElement>('[data-do="stop"]');
    if (btn) {
      btn.disabled = true;
      btn.textContent = "Arrêt demandé…";
    }
  }
  private async task<T>(op: string, args: object = {}): Promise<T> {
    if (this.locked) throw Error("Une opération est déjà en cours.");
    this.locked = true;
    this.cancelled = false;
    this.running = op;
    const channel = new Channel<Message | { view: View }>();
    const start = performance.now();
    const overlay = document.createElement("section");
    overlay.className = "sk-wait";
    // Un calcul complet a son propre écran : la pile, l’aperçu et le journal.
    const plan = op === "run" || op === "prepare" ? (args as { plan: Plan }).plan : undefined;
    const poses = plan ? allLights(plan) : [];
    const live =
      plan &&
      new Progress(poses.map((f) => fileName(f.path)), start, { rejecting: plan.settings.reject !== "none", partial: op === "prepare" });
    this.shown = sampled(poses.length).map((i) => poses[i]);
    if (plan) {
      overlay.classList.add("sk-full");
      overlay.innerHTML = liveHtml({
        hashes: poses.map((f) => f.hash),
        tiles: this.tiles,
        subtitle: [poses[0].object || "Cible inconnue", this.turn, shots(poses), hours(seconds(poses))].filter(Boolean).join(" · "),
        steps: op === "run" ? 4 : 2,
        term: (label) => termButton(label, undefined, true),
      });
    } else
      overlay.innerHTML = `<article><small>${e(this.caption())}</small><h2 role="status">Opération en cours…</h2><progress></progress><p></p><small></small><details><summary>Journal du calcul</summary><pre></pre></details>${cancellable(op) ? h("stop", "Interrompre…") : ""}</article>`;
    const active = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.do : undefined;
    // À l’accueil, la lecture prend la place de la zone de dépôt, à côté de l’image.
    const drop = op === "scan" && this.first ? this.dialog.querySelector(".sk-drop") : null;
    const content = drop
      ? [...this.dialog.querySelectorAll<HTMLElement>("header, .sk-start > :not(.sk-drop)")]
      : [this.dialog.querySelector<HTMLElement>(".sk-layout")!];
    // Sans dossier d’images, seule la bibliothèque est lue.
    const expected = "paths" in args && !(args.paths as string[]).length ? "dark" : "light";
    if (drop) {
      overlay.className = "sk-drop";
      overlay.innerHTML = readingHtml(expected);
      drop.replaceWith(overlay);
      overlay.querySelector("h2")!.focus();
    } else this.dialog.append(overlay);
    for (const el of content) el.inert = true;
    if (plan) void this.loadTiles();
    const channels = poses[0]?.bayer ? 3 : (poses[0]?.channels ?? 1);
    const screen = live && new Live(overlay, live, channels, size);
    overlay.querySelector<HTMLElement>(".title")?.focus();
    let last = "",
      since = start;
    channel.onmessage = (event) => {
      if (live) {
        if ("view" in event) live.show(event.view);
        else live.receive(event, performance.now(), Date.now());
        screen!.update();
        return;
      }
      if ("view" in event) return;
      const { stage, n, total, message, free } = event;
      const now = performance.now();
      if (last !== stage) {
        last = stage;
        since = now;
      }
      const bar = overlay.querySelector("progress")!;
      if (total) {
        bar.max = total;
        bar.value = n;
      } else bar.removeAttribute("value");
      const [text, counts] = message.split("\t");
      const left = () => duration(Math.round(((now - since) * (total - n)) / n / 1000));
      if (drop) {
        if (counts) overlay.querySelector(".sk-count")!.innerHTML = tally(counts, expected);
        if (total)
          overlay.querySelector("progress + small")!.textContent =
            `${n} fichier${n > 1 ? "s" : ""} lu${n > 1 ? "s" : ""} sur ${total}${n > 4 && n < total ? ` · reste ≈ ${left()}` : ""}`;
        return;
      }
      const name = stages[stage]?.name ?? stage;
      overlay.querySelector("h2")!.textContent = name + (total ? ` · ${n} / ${total}` : "");
      overlay.querySelector("p")!.textContent = text;
      overlay.querySelector("p + small")!.textContent =
        `${duration(Math.round((now - start) / 1000))} écoulées · ${n && total ? "reste pour cette opération ≈ " + left() : "estimation en cours"}${free == null ? "" : " · espace libre " + size(free)}`;
      const log = overlay.querySelector("pre")!;
      log.append(`${new Date().toLocaleTimeString()}  ${name}  ${n}/${total}  ${text}\n`);
      log.scrollTop = log.scrollHeight;
    };
    try {
      const data = await invoke<T>("stack_task", { request: { op, ...args }, progress: channel });
      if (this.cancelled && op !== "run") throw Error("Opération interrompue.");
      return data;
    } catch (error) {
      if (this.cancelled && op === "scan") throw Error("Lecture interrompue. Aucune nouvelle image importée.");
      throw error;
    } finally {
      if (["prepare", "run", "calibration"].includes(op))
        await this.masters().catch(() => {
          this.note = "Le dossier des masters n’a pas pu être mémorisé.";
        });
      screen?.close();
      this.shown = [];
      this.locked = false;
      for (const el of content) el.inert = false;
      if (drop) overlay.replaceWith(drop);
      else overlay.remove();
      if (active) this.refocus(active);
    }
  }
  private caption() {
    const report = this.step === 6 && this.p.reports[this.version];
    const aligned = this.step === 4 || this.step === 5 ? this.prepared.flatMap((x) => allLights(x.plan)) : [];
    const keep = report ? reportLights(report) : aligned.length ? aligned : retained(this.p);
    return keep.length ? targetName(keep[0]) + " · " + label(keep) : "Empilement";
  }
  private invalidate() {
    this.dirty = !this.blank;
    this.prepared = [];
    this.pair = undefined;
    this.changes = [];
    this.output = 0;
    this.index = 0;
  }
  private navigate(step: number) {
    if (step === 3 && this.step !== 3) this.index = 0;
    if (step === 2 && this.step !== 2 && this.step !== 3)
      this.inspecting = Math.max(
        0,
        selected(this.p).findIndex((f) => f.metrics?.trail),
      );
    if (step === 4 && this.step !== 4) this.index = this.prepared[this.output]?.prep.reference === 0 ? 1 : 0;
    if (step === 1 && this.step !== 1) this.fileOrigin = [3, SUMMARY].includes(this.step) ? this.step : 0;
    this.step = step;
    this.trace = [];
    this.thumb = "";
    this.pair = undefined;
    this.changes = [];
    this.zone = 0;
    this.openLine = "";
    if (step === SUMMARY || step === 3) this.suggest();
    if (step === SUMMARY && this.p.scope) this.refreshPick();
    this.render(true);
    this.focusStart();
    if (this.first) void this.refreshHome();
  }
  /** Au clavier, reprendre au début du nouvel écran. */
  private focusStart() {
    const target = this.dialog.querySelector<HTMLElement>(this.first ? ".sk-drop .primary" : "h1");
    if (target?.tagName === "H1") target.tabIndex = -1;
    target?.focus({ preventScroll: true });
  }
  private suggest() {
    limits.darkFlatSeconds = this.shortDarkFlat;
    if (suggestSeries(this.p)) this.invalidate();
  }
  private setLibrary(folders: string[]) {
    this.library = unique(folders);
    if (!this.testing) localStorage.setItem("hp.stack.library", JSON.stringify(this.library));
  }
  private async masters() {
    const dir = await join(this.p.folder, "Masters HelloPhotons");
    if (!this.library.includes(dir) && (await invoke("stack_space", { folder: dir })) != null)
      this.setLibrary([...this.library, dir]);
  }
  /** Un disque rebranché rend ses images lisibles. */
  private forgetFailures() {
    this.portraits.clear();
    for (const [hash, image] of this.tiles) if (!image) this.tiles.delete(hash);
  }
  private async scan(add: string[]) {
    this.forgetFailures();
    const inputs = unique([...this.p.paths, ...add]);
    const active = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.do : undefined;
    const { frames, issues } = await this.task<{ frames: Frame[]; issues: Issue[] }>("scan", {
      paths: inputs,
      library: this.library,
    });
    const p = this.p,
      own = () => p.frames.filter((f) => !f.library),
      // Un fichier absent puis retrouvé compte comme une trouvaille.
      known = new Set(own().flatMap((f) => (f.missing ? [] : [f.hash])));
    p.paths = inputs;
    delete p.scope;
    this.pick = undefined;
    merge(p, frames, issues);
    validateProject(p);
    this.selectedIds.clear();
    this.invalidate();
    this.group = this.inspecting = 0;
    this.backup = undefined;
    // Les calibrations de la bibliothèque ne comptent pas comme des images trouvées.
    const found = own();
    if (inputs.length && !found.some((f) => !known.has(f.hash)) && (add.length || !found.length))
      this.note = `${found.length ? "Aucune nouvelle image FITS dans cette sélection" : "Aucune image FITS trouvée"}. L’empilement lit les fichiers .fits, .fit et .fts, pas les RAW d’appareil photo.`;
    // Un dossier sans image ne doit pas être relu à chaque import suivant.
    if (!found.length) p.paths = [];
    if (selected(p).length) this.begin();
    else this.navigate(found.length ? 1 : 0);
    if (this.first) {
      this.refocus(active ?? "folders");
      this.dialog.querySelector(".sk-start .warn")?.scrollIntoView({ block: "nearest" });
      return;
    }
    // Un disque lent peut répondre après d’autres choix.
    await this.recall();
    if (p !== this.p) return;
    await this.space();
    if (this.step === SUMMARY && !this.locked) this.render();
  }
  private async readLibrary(removed = false) {
    const p = this.p;
    if (!this.first) return this.scan([]);
    const inside = (f: Frame) => this.library.some((folder) => within(f.path, folder));
    if (removed) {
      // Rien à relire : la bibliothèque l’est à chaque import.
      for (const f of p.frames) if (!inside(f)) delete p.originals[f.hash];
      p.frames = p.frames.filter(inside);
      p.issues = [];
      this.invalidate();
      this.render();
    } else await this.scan([]);
    this.openLine = this.library.length ? "library" : "";
    this.showLibrary();
  }
  /** Garder la bibliothèque sous les yeux et sous le clavier, à l’accueil. */
  private showLibrary() {
    this.fillHome();
    this.refocus(this.library.length ? "line:library" : "library");
    this.dialog.querySelector("[data-places]")?.scrollIntoView({ block: "nearest" });
  }
  private render(reset = false) {
    const p = this.p,
      has = !!p.frames.length,
      chosen = !!selected(p).length && (!!p.scope || objects(p).length <= 1);
    const available = [
      true,
      has,
      chosen,
      chosen && retained(p).length >= 2,
      !!this.prepared.length,
      !!this.prepared.length,
      !!p.reports.length,
      chosen,
      has,
      !!this.pick,
      !!this.pick,
      !!this.darkLot,
    ];
    if (!available[this.step]) this.step = this.step === 3 && chosen ? 2 : 0;
    const active = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.do : undefined;
    const title = document.activeElement?.matches("#stacking h1");
    const top = reset ? 0 : (this.dialog.querySelector(".sk-body, .sk-start")?.scrollTop ?? 0);
    const body = [
      () => this.home(),
      () => this.identify(),
      () => this.review(),
      () => this.graph(),
      () => this.alignment(),
      () => this.integration(),
      () => reportHtml(this.reportView()),
      () => this.summary(),
      () => objectHtml(objects(p)),
      () => nightsHtml(this.pick!),
      () => filtersHtml(this.pick!),
      () => darkHtml(this.darkLot!, this.darkIds),
    ][this.step]();
    if (this.first) {
      this.visibleTiles = [];
      this.dialog.innerHTML = `<div class="sk-layout sk-first">
        <header><strong>Empilement</strong><span>${e(this.path ? fileName(this.path) : "")}</span><div class="sk-line">
        ${this.blank ? "" : h("new", "Nouveau") + h("save", "Enregistrer")}${p.reports.length ? h("versions", "Voir le bilan") : ""}${h("load", "Ouvrir un projet…")}${h("wiki", "Mini-wiki")}${h("close", "Fermer")}</div></header>
        <main>${body}</main></div>`;
      this.dialog.querySelectorAll<HTMLElement>("[data-comparator]").forEach(bindComparison);
      this.dialog.querySelector(".sk-start")!.scrollTop = top;
      if (!reset && active) this.refocus(active);
      return;
    }
    const menu =
      this.step < 6
        ? `<select aria-label="Étape" data-field="stage">${steps
            .map(
              (name, i) =>
                `<option value="${i}" ${available[i] ? "" : "disabled"} ${i === this.step ? "selected" : ""}>${i + 1} · ${name}</option>`,
            )
            .join("")}</select>`
        : "";
    const status = this.note || this.hint();
    const sheet = this.step < 6 && this.openLine ? this.detailSheet() : "";
    this.dialog.innerHTML = `<div class="sk-layout sk-simple">
      <header><strong>Empilement</strong><span>${e(this.path ? fileName(this.path) : "")}${this.dirty ? " •" : ""}</span>
      ${menu}${this.step < 6 && chosen ? h("step:" + SUMMARY, "Récapitulatif") : ""}
      <details class="sk-project"><summary>Projet</summary><div>
      ${h("new", "Nouveau")}${h("load", "Ouvrir…")}${h("save", "Enregistrer", false, !has && !p.reports.length)}${this.path ? h("saveAs", "Enregistrer sous…") : ""}${p.reports.length ? h("versions", "Voir les bilans") : ""}${h("wiki", "Mini-wiki")}</div></details>${h("close", "Fermer")}</header>
      <div class="sk-body"><main>${this.step > SUMMARY ? `<section class="sk-route">${body}</section>` : this.step < 6 ? `<div class="sk-sum sk-step" ${sheet ? "inert" : ""}>${body}</div>${sheet}` : body}</main></div>
      <footer><div class="sk-line">${this.back()}<span class="grow"></span>${this.next()}</div>
      ${status ? `<div role="status" class="${this.note ? "warn" : ""}">${e(status)}</div>` : ""}</footer>
      </div>`;
    this.dialog.querySelectorAll<HTMLElement>("[data-comparator]").forEach(bindComparison);
    this.dialog.querySelector(".sk-body")!.scrollTop = top;
    const visible = new Set([...this.dialog.querySelectorAll<HTMLElement>("[data-tile]")].map((el) => el.dataset.tile));
    this.visibleTiles = this.p.frames.filter((f) => visible.has(f.hash));
    if (visible.size) void this.loadTiles();
    if (this.step === 6) void this.finishReport();
    if (this.dialog.querySelector("[data-photo]")) void this.loadPhotos();
    this.dialog.querySelector<HTMLElement>(".sk-body")!.onscroll = () => this.below();
    this.below();
    if (this.dialog.querySelector(".sk-sheet"))
      for (const el of this.dialog.querySelectorAll<HTMLElement>("header, footer")) el.inert = true;
    if (sheet) {
      this.dialog.querySelector<HTMLElement>(".sk-sheet h2")?.focus();
      return;
    }
    if (!reset && title) this.focusStart();
    // Garder la position du clavier quand l’écran se redessine sur place.
    if (!reset && active) this.refocus(active);
  }
  /** Estompe le bas du récapitulatif quand il reste quelque chose à lire dessous. */
  private below() {
    const body = this.dialog.querySelector(".sk-simple .sk-body");
    // Le détail ouvert passe par-dessus tout l’écran : rien ne doit l’estomper.
    const covered = !!this.dialog.querySelector(".sk-sheet");
    body?.classList.toggle("below", !covered && body.scrollHeight - body.scrollTop - body.clientHeight > 12);
  }
  /** Remplit la pile image par image, sans bloquer l’écran. */
  private async loadTiles() {
    if (this.loading) return;
    this.loading = true;
    try {
      for (;;) {
        // La recette a pu changer entre deux images.
        const needed = this.shown.length ? this.shown : !this.dialog.open ? [] : this.step === SUMMARY ? wanted(this.p) : this.visibleTiles;
        const f = needed.find((x) => !x.missing && !this.tiles.has(x.hash));
        if (!f) return;
        const image = await invoke<string | null>("stack_tile", { frame: f }).catch(() => null);
        this.tiles.set(f.hash, image);
        if (!picture(image)) continue;
        for (const card of this.dialog.querySelectorAll<HTMLElement>(`[data-tile="${CSS.escape(f.hash)}"]`))
          if (!card.dataset.result) card.style.backgroundImage = `url(${image})`;
      }
    } finally {
      this.loading = false;
    }
  }
  private refocus(id: string) {
    // Une action peut faire disparaître son propre bouton. Celui qui l’annule passe
    // avant tout autre : un second appui ne doit pas lancer le calcul.
    const inverse = { sharpOnly: "softBack", softBack: "sharpOnly", keepAll: "proposeAgain", proposeAgain: "keepAll" }[id];
    for (const target of [
      `[data-do="${CSS.escape(id)}"]`,
      inverse && `[data-do="${inverse}"]`,
      this.openLine && `[data-do="line:${CSS.escape(this.openLine)}"]`,
      // Le détail refermé après une action laisse le focus sur le bouton qui l’ouvre.
      '.sk-part [data-do^="line:"]',
      ".sk-ask button",
      ".sk-line2 button:not(:disabled)",
      "footer .primary:not(:disabled)",
      ".sk-drop button",
      ".sk-body button:not(:disabled)",
    ]) {
      const el = target ? this.dialog.querySelector<HTMLButtonElement>(target) : null;
      if (el && !el.disabled && !el.closest("[inert]")) return el.focus();
    }
  }
  private refreshPick() {
    const current = selected(this.p)[0];
    const frames = current && this.p.scope && objects(this.p).find((g) => g.includes(current));
    this.pick = frames ? pickFor(this.p, frames) : undefined;
  }
  private begin() {
    const groups = objects(this.p);
    if (groups.length > 1) this.navigate(OBJECTS);
    else if (groups.length) this.chooseObject(groups[0]);
    else this.navigate(1);
  }
  private chooseObject(frames: Frame[]) {
    this.pick = pickFor(this.p, frames);
    if (nightsOf(this.pick).length > 1) this.navigate(NIGHTS);
    else this.afterNights();
  }
  private afterNights() {
    if (askFilters(this.pick!)) this.navigate(FILTERS);
    else this.commitPick();
  }
  private commitPick() {
    const p = this.p;
    applyPick(p,this.pick!);
    this.selectedIds.clear();
    this.settled();
    this.suggest();
    for (const target of seriesKeys(p)) {
      const lot = probableDarks({ ...p, target })[0];
      if (lot) {
        p.target = target;
        return this.checkDarks(lot, -1);
      }
    }
    this.navigate(SUMMARY);
  }
  private checkDarks(lot: DarkLot, back: number) {
    this.darkLot = lot;
    this.darkIds = new Set(lot.frames.map((f) => f.hash));
    this.darkBack = back;
    this.navigate(DARKS);
  }
  private previousChoice() {
    if (this.pick && this.step !== NIGHTS) {
      if (this.step !== FILTERS && askFilters(this.pick)) return FILTERS;
      if (nightsOf(this.pick).length > 1) return NIGHTS;
    }
    return objects(this.p).length > 1 ? OBJECTS : 0;
  }
  private async loadPhotos() {
    if (this.picturesLoading) return;
    this.picturesLoading = true;
    try {
      while (this.dialog.open) {
        const node = this.dialog.querySelector<HTMLElement>("[data-photo]:not([data-ready])");
        if (!node) break;
        const hash = node.dataset.photo!,
          sky = Number(node.dataset.sky) || null;
        const key = hash + "/" + sky;
        if (!this.portraits.has(key)) {
          const frame = this.p.frames.find((f) => f.hash === hash);
          const image =
            !frame || frame.missing ? null : await invoke<string | null>("stack_tile", { frame, portrait: true, sky }).catch(() => null);
          if (this.portraits.size >= 48) this.portraits.delete(this.portraits.keys().next().value!);
          this.portraits.set(key, image);
        }
        const url = this.portraits.get(key);
        if (picture(url)) node.style.backgroundImage = `url(${url})`;
        else {
          node.title = "Aperçu indisponible";
          node.textContent = node.closest("figure,.sk-objects") ? node.title : "—";
        }
        node.dataset.ready = "1";
      }
    } finally {
      this.picturesLoading = false;
    }
  }
  private back() {
    if (this.step === DARKS && this.darkBack >= 0) return h("step:" + this.darkBack, "← Retour");
    if (this.step === OBJECTS) return h("step:0", "← Images");
    if (this.step === SUMMARY) return h("line:settings", "Détails et réglages");
    if (this.step === 1) return this.fileOrigin ? "" : h("step:0", "← Retour");
    if (this.step === 2) return h("step:" + (issueGroups(this.p).length ? 1 : 0), "← Retour");
    if (this.step > SUMMARY) return h("step:" + this.previousChoice(), "← Retour");
    if (this.step === 6) return reportBack();
    return this.step ? h("step:" + (this.step - 1), "← Retour") : "";
  }
  private hint() {
    if (this.step === 2 && retained(this.p).length < 2) return "Garde au moins deux poses pour continuer.";
    return (
      (
        {
          [OBJECTS]: "Les autres cibles restent dans le projet.",
          [NIGHTS]: "Tu peux revenir sur ce choix avant le calcul.",
          [FILTERS]: "Aucun en-tête FITS ne sera réécrit.",
          [DARKS]: "Le classement concerne uniquement ce projet.",
        } as Record<number, string>
      )[this.step] ?? ""
    );
  }
  private next() {
    const p = this.p,
      keep = retained(p);
    switch (this.step) {
      case OBJECTS:
        return "";
      case NIGHTS:
        return h("afterNights", askFilters(this.pick!) ? "Vérifier les filtres →" : "Voir la synthèse →", true);
      case FILTERS: {
        const { frames, mixed } = forecast(this.pick!);
        return h("commitPick", "Voir la synthèse →", true, !frames.length || (mixed && !this.pick!.confirmed));
      }
      case DARKS:
        return (
          h("skipDark", "Continuer sans les classer") +
          h(
            "classify",
            `Classer ${this.darkIds.size} fichier${this.darkIds.size > 1 ? "s" : ""} comme dark${this.darkIds.size > 1 ? "s" : ""}`,
            true,
            !this.darkIds.size,
          )
        );
      case 0:
        if (p.scope && selected(p).length)
          return issueGroups(p).length ? h("identify", "Vérifier les fichiers →", true) : h("step:2", "Examiner les brutes →", true);
        return selected(p).length ? h("begin", "Choisir les poses →", true) : h("step:1", "Vérifier les types d’images →", true);
      case 1:
        if (this.fileOrigin && selected(p).length && (this.fileOrigin !== 3 || keep.length >= 2))
          return h("step:" + this.fileOrigin, this.fileOrigin === 3 ? "Retour aux calibrations" : "Retour au récapitulatif", true);
        if (!p.scope && objects(p).length > 1) return h("begin", "Choisir la cible →", true);
        return h("step:2", "Examiner les brutes →", true, !selected(p).length);
      case 2:
        return h("step:3", "Vérifier les associations →", true, keep.length < 2);
      case 3: {
        const left = this.groups().filter((g) => !choice(p, g[0]).confirmed);
        return left.length
          ? h("confirmGroup", "Valider ce groupe · " + this.currentGroup().length + " poses", true)
          : h("prepare", "Calibrer et aligner →", true, !p.folder || (!recipe(p).nights && batches(keep, (f) => f.night).length > 1));
      }
      case 4:
        return h("step:5", "Préparer l’empilement →", true);
      case 5:
        return h(
          "run",
          "▶  Empiler " +
            count(
              this.prepared.reduce((n, x) => n + x.prep.frames.length, 0),
              "pose",
            ),
          true,
          this.insufficient(),
        );
      case SUMMARY: {
        const all = results(p);
        const blocking = all.find((s) => s.summary.blocker);
        const images = all.reduce((n, s) => n + s.summary.images, 0);
        const stop = blocking?.summary.blocker || (this.reachable ? "" : "Dossier de travail inaccessible");
        return h("auto", stop || (images > 1 ? `▶  Lancer les ${images} empilements` : `▶  Empiler ${keep.length} poses`), true, !!stop);
      }
      default:
        return reportActions();
    }
  }
  private destination() {
    return `<article class="sk-line"><div class="grow"><strong>Volume de travail</strong><p>${e(this.p.folder || "Choisis où créer les masters et les résultats.")}</p>${this.p.folder ? `<small>Espace libre <b data-free>${size(this.free)}</b></small>` : ""}</div>${h("folder", this.p.folder ? "Changer…" : "Choisir le dossier…")}</article>`;
  }
  private seriesOverview(all: ReturnType<typeof results>) {
    const p = this.p;
    const darks = probableDarks(p);
    const options = darkOptions(p);
    const buttons =
      all.length > 1
        ? `<div class="sk-results">${all
            .map(({ first, series, summary }, i) => {
              const current = series.target === p.target;
              const issues = summary.lines.filter((l) => l.state !== "ok" || l.warnings?.length).map((l) => l.title);
              return `<button data-do="series:${i}" aria-pressed="${current}">${photo(example(selected(series)))}<span>
        <b>${e(first.filter || "Filtre inconnu")} · ${shots(summary.lights)} · ${hours(seconds(summary.lights))}</b>
        <small>${e(first.camera)} · ${summary.images} image${summary.images > 1 ? "s" : ""} · ${e(summary.nights.join(" + "))}</small>
        ${summary.blocker || issues.length ? `<small class="warn">${e(summary.blocker || issues.join(" · "))}</small>` : ""}
      </span></button>`;
            })
            .join("")}</div>`
        : "";
    const changes = this.correctedSeries();
    const actions = [
      ...darks.map((lot, i) => h("darkLot:" + i, `Vérifier ${lot.frames.length} darks possibles de ${fmt(lot.reference.exposure)} s`)),
      ...options.map(({ frames, linked, free }, i) => {
        const f = frames[0];
        const action = linked.length ? "Retirer" : free.length ? "Utiliser" : "Vérifier";
        const detail = [f.date.slice(0, 10), f.offset == null ? "offset inconnu" : "", temperatures(frames)].filter(Boolean).join(" · ");
        return `<span class="sk-dark-action">${h(linked.length || free.length ? "toggleDark:" + i : "step:3", `${action} les ${frames.length} darks de ${fmt(f.exposure)} s`)}<small>${e(detail)}</small></span>`;
      }),
      ...(changes.length
        ? [h("corrected", `Vérifier ${changes.length} en-tête${changes.length > 1 ? "s" : ""} corrigé${changes.length > 1 ? "s" : ""}…`)]
        : []),
    ];
    return buttons + (actions.length ? `<div class="sk-line sk-actions">${actions.join("")}</div>` : "");
  }
  private correctedSeries() {
    const p = this.p;
    const ids = new Set(p.scope?.hashes ?? selected(p).map((f) => f.hash));
    for (const target of seriesKeys(p)) {
      const series = { ...p, target };
      for (const lot of darkOptions(series)) for (const f of lot.frames) ids.add(f.hash);
      for (const [light] of batches(retained(series), groupKey)) {
        const links = choice(p, light).links;
        for (const role of roles) for (const hash of links[role] ?? []) ids.add(hash);
      }
    }
    return p.frames.filter((f)=>ids.has(f.hash) && p.originals[f.hash] && !f.master && !f.library);
  }
  private originPart() {
    const origin = this.origin();
    return `${origin ? `<article><strong>Empilement d’origine</strong><p>${e(origin.path)}</p><div class="sk-line">${h("origin", "Revoir le bilan")}${h("relink", "Retrouver le bilan…")}${h("unlink", "Retirer le lien")}</div></article>` : ""}
    ${this.detached && !origin ? h("reattach", "Rétablir le lien retiré") : ""}`;
  }
  private issuesPart() {
    const { issues } = this.p;
    return issues.length
      ? `<details><summary>Doublons, fichiers à vérifier ou hors inventaire · ${issues.length}</summary>${issues.map((x, i) => `<p>${e(x.path)} · ${e(x.creator || x.reason)} ${x.reason.startsWith("Hors inventaire") ? h("creator:" + i, "Provenance…") : ""}</p>`).join("")}</details>`
      : "";
  }
  private home() {
    const p = this.p;
    if (this.first) {
      this.filled = { recent: this.recentPart(), places: this.placesPart() };
      return homeHtml({ note: this.note, extra: unreadHtml(p.issues) + this.originPart(), ...this.filled });
    }
    const rejected = new Set(discardedFlats(p).flat());
    const local = p.frames.filter((f) => !f.library);
    const piles = Object.entries(kinds)
      .map(([k, name]) => {
        const group = local.filter((f) => f.kind === k);
        if (!group.length) return "";
        const bad = group.filter((f) => rejected.has(f)).length;
        const info = k === "light" ? hours(seconds(group)) + " avant le tri" : bad ? count(bad, "flat écarté") : temperatures(group);
        return part(
          k,
          framePile(this.tiles, group),
          group.length + " " + name.toLowerCase(),
          "<p>" + e(info) + "</p>",
          undefined,
          k === "light" ? "begin" : "identify",
        );
      })
      .join("");
    return `${heading(
      count(local.length, "image importée"),
      objects(p)
        .map((g) => g[0].object || "Cible inconnue")
        .join(" · "),
    )}
    <div class="sk-lots">${piles}</div>
    <div class="sk-line sk-center">${h("begin", "Changer de sélection")}${h("identify", "Voir les lots")}</div>
    <details><summary>Sources, bibliothèque et dossier de travail</summary>
    <div class="sk-line">${h("folders", "Ajouter des dossiers…")}${h("files", "Ajouter des FITS…")}${p.paths.length ? h("scan", "Actualiser l’inventaire") : ""}${h("report", "Ouvrir un bilan…")}</div>
    ${this.originPart()}
    ${this.destination()}
    <details><summary>Sources · ${p.paths.length} « projet » et ${this.library.length} « bibliothèque »</summary>
      ${p.paths.map((x) => `<p>${e(x)}</p>`).join("")}
      <h3>Bibliothèque permanente de calibrations</h3><p>Les fichiers restent à leur emplacement. Actualise l’inventaire après un changement.</p>
      ${this.library.map((x, i) => `<div class="sk-line"><span class="grow">${e(x)}</span>${h("forget:" + i, "Retirer le dossier")}</div>`).join("")}
      ${h("library", "Ajouter un dossier de calibrations…")}</details>
    </details>
    ${this.issuesPart()}
    ${this.recent.length ? `<details><summary>Projets et bilans récents</summary>${this.recent.map((path, i) => h("recent:" + i, path)).join("")}</details>` : ""}
    ${
      !this.testing && this.recentTreatments().length
        ? `<details><summary>Traitements récents</summary>${this.recentTreatments()
            .map((path, i) => h("post:" + i, path))
            .join("")}</details>`
        : ""
    }`;
  }
  private summary() {
    const p = this.p,
      { lights, nights, images } = summarize(p);
    const all = results(p);
    const need = Math.max(...all.map((s) => space(s.series))),
      tight = this.free != null && this.free < need;
    const folder: Line = {
      id: "folder",
      state: !p.folder || !this.reachable ? "ask" : tight ? "none" : "ok",
      title: !p.folder
        ? "Où enregistrer le résultat ?"
        : !this.reachable
          ? "Dossier de travail inaccessible"
          : `Résultat dans « ${fileName(p.folder.replace(/[\\/]+$/, "")) || p.folder} »${this.free == null ? "" : `, ${size(this.free)} libres`}`,
      text: !p.folder
        ? `Choisis un dossier avec environ ${size(need)} libres pendant le calcul.`
        : this.reachable
          ? `${p.folder} · environ ${size(need)} nécessaires pendant le calcul, ${this.free == null ? "espace libre inconnu" : size(this.free) + " libres"}.`
          : `${p.folder} · Rebranche le disque ou choisis un autre dossier.`,
      warnings: tight ? ["La place risque de manquer. Libère de l’espace ou choisis un autre disque."] : [],
      more: [],
      action: ["folder", p.folder ? "Changer…" : "Choisir le dossier…"],
      ...(p.folder && !this.reachable ? { also: ["space", "Vérifier à nouveau"] as [string, string] } : {}),
    };
    const f = lights[0] ?? selected(p)[0];
    const subtitle = [
      f.filter ? "Filtre " + f.filter : "",
      nights.length > 1 ? `${nights.length} nuits` : nights.length ? nightOf(nights[0]).replace("la ", "") : "",
      `${hours(seconds(lights))} de pose`,
      images > 1 ? `${images} images, une par nuit` : "",
    ];
    return summaryHtml(p, {
      folder,
      open: this.openLine,
      discarded: discardedFlats(p).flat().length,
      settings: `<div class="sk-line">${h("step:2", "Régler chaque étape")}${h("identify", "Vérifier les fichiers")}${h("step:0", "Images importées")}${h("step:" + this.previousChoice(), "Changer de sélection")}${p.reports.length ? h("versions", "Voir les bilans") : ""}</div>`,
      tiles: this.tiles,
      heading:
        all.length > 1
          ? `${all.reduce((n, x) => n + x.summary.lights.length, 0)} poses · ${hours(all.reduce((n, x) => n + seconds(x.summary.lights), 0))} · ${all.reduce((n, x) => n + x.summary.images, 0)} images`
          : undefined,
      subtitle:
        all.length > 1 ? `${f.object || "Cible inconnue"} · Choisis une série pour vérifier sa pile` : subtitle.filter(Boolean).join(" · "),
      targets: this.seriesOverview(all),
    });
  }
  private timeline(frames: Frame[]) {
    const groups = batches(frames, groupKey);
    const t = (f: Frame) => time(f) - Date.parse(f.night + "T12:00:00Z") / 1000;
    const start = Math.min(...frames.map(t)),
      end = Math.max(...frames.map((f) => t(f) + f.exposure));
    return (
      groups
        .map((g) => {
          const a = g[0],
            z = g.at(-1)!,
            span = time(z) + z.exposure - time(a);
          const bars = quality(g)
            .map(({ f, score }, i) => {
              const x = Number.isFinite(t(f)) && end > start ? (t(f) - start) / (end - start) : i / g.length;
              const w = Number.isFinite(t(f)) && end > start ? f.exposure / (end - start) : 1 / g.length;
              const info = `${fileName(f.path)} · ${iso(f)} UTC · ${score ?? "—"}/100`;
              return `<button aria-label="${e(info)}" title="${e(info)}" data-do="inspect:${frames.indexOf(f)}" class="${this.p.excluded.includes(f.hash) ? "removed" : ""}" style="left:${100 * x}%;width:${100 * w}%"><i style="height:${score ?? 0}%"></i></button>`;
            })
            .join("");
          return `<div class="sk-night"><div class="sk-line"><strong>${e(a.night || "Nuit inconnue")}</strong>${label(g)}<small>${e(iso(a))} – ${e(iso(z))} ${z.date.slice(0, 10) > a.night ? "+1" : ""} UTC · plage ${Number.isFinite(span) ? duration(span) : "inconnue"}</small></div><div class="sk-bars">${bars}</div></div>`;
        })
        .join("") + `<small>Bleu · présence de la pose　 Vert · note relative à son groupe　 Gris · écartée</small>`
    );
  }
  private nights() {
    const r = recipe(this.p);
    return batches(retained(this.p), (f) => f.night).length > 1
      ? select(
          "nights",
          "Filtre des différentes nuits",
          [
            ["", "Décision nécessaire"],
            ["together", "Je confirme le même filtre · un FITS"],
            ["separate", "Conserver un FITS par nuit"],
          ],
          r.nights,
        )
      : "";
  }
  private inventoryGroups() {
    const lights = new Set(selected(this.p));
    const groups = lots(this.p.frames.filter((f) => f.kind !== "light" || lights.has(f)));
    const rank = (f: Frame) => (f.kind === "unknown" ? 0 : f.kind === "flat" && !f.filter ? 1 : f.kind === "light" ? 2 : 3);
    return groups.sort((a, b) => rank(a[0]) - rank(b[0]));
  }
  private chosen() {
    return this.p.frames.filter((f) => this.selectedIds.has(f.hash));
  }
  private identify() {
    const p = this.p,
      picked = this.chosen(),
      first = picked[0],
      changes = this.changes;
    const groups = this.inventoryGroups();
    const proposals = probableDarks(p);
    const light = selected(p)[0];
    const actions = issueGroups(p).map((g) => {
      const f = g[0],
        flat = f.kind === "flat";
      const times = g.map((x) => x.exposure);
      const durationText = (v: number) => (v > 0 && v < 0.1 ? fmt(v * 1000, 3) + " ms" : fmt(v, 3) + " s");
      const range =
        Math.min(...times) === Math.max(...times)
          ? durationText(f.exposure)
          : durationText(Math.min(...times)) + " à " + durationText(Math.max(...times));
      const match = proposals.findIndex((l) => l.frames.some((x) => g.includes(x)));
      const reason = flat ? "Filtre des flats inconnu" : match >= 0 ? "Darks possibles" : "Type à identifier";
      return `<div class="sk-issue">${photo(f)}<div><b>${reason} · ${g.length} fichier${g.length > 1 ? "s" : ""}</b>
        <small>${e(f.night)} · ${range} · gain ${f.gain ?? "?"}${f.focal ? " · " + fmt(f.focal) + " mm" : ""}</small>
        </div>
        ${match >= 0 ? h("darkLot:" + match, "Comparer à une brute") : ""}${h("lot:" + p.frames.indexOf(f), flat ? "Indiquer le filtre" : "Examiner le lot")}</div>`;
    });
    const fields = [
      ["object", "Cible"],
      ["creator", "Logiciel de création"],
    ];
    const filterChoices = unique([
      "Sans filtre",
      "L",
      "L Pro",
      "R",
      "V",
      "B",
      "Ha",
      "OIII",
      "SII",
      ...p.frames.map((f) => f.filter).filter(Boolean),
    ]);
    const edit = first
      ? `<article class="sk-edit"><div class="sk-line"><h2 class="grow">${picked.length} fichier${picked.length > 1 ? "s" : ""} à vérifier</h2>${h("clear", "Fermer la sélection")}</div>
      <p>${e(fileName(first.path))}${picked.length > 1 ? " et " + (picked.length - 1) + " autre" + (picked.length > 2 ? "s" : "") : ""} · ${e(kinds[first.kind])} · ${e(first.filter || "Filtre inconnu")}</p>
      <div class="sk-line">
      ${select("kind", "Type", [["", "Conserver"], ...(Object.entries(kinds) as [string, string][])], "")}

      ${select("filterChoice", "Filtre", [["", "Conserver"], ["?", "Non renseigné"], ...filterChoices.map((x) => [x, x] as [string, string]), ["*", "Autre filtre…"]], "")}
      <input hidden data-filter-custom aria-label="Autre filtre" maxlength="66" placeholder="Modèle du filtre"></div>
      <details><summary>Cible et logiciel d’acquisition</summary><div class="sk-line">${fields.map(([id, text]) => `<label>${text}<input data-edit="${id}" placeholder="Conserver" maxlength="66"></label>`).join("")}</div></details>
      <div class="sk-line">${h("edit", "Appliquer au projet", true)}${picked.some((f) => p.originals[f.hash]) ? h("reset", "Annuler les corrections") : ""}</div>
      ${
        picked.some((f) => p.originals[f.hash] && !f.library && !f.master)
          ? `<details ${changes.length ? "open" : ""}><summary>Corriger les en-têtes des FITS originaux…</summary>
      <p>Les masters et la bibliothèque sont exclus. Une sauvegarde de chaque en-tête sera conservée près du FITS.</p>
      ${changes.length ? `<table><thead><tr><th>Fichier</th><th>Carte</th><th>Avant</th><th>Après</th></tr></thead><tbody>${changes.map((c) => c.cards.map(([k, a, b]) => `<tr><td>${e(c.path)}</td><td>${e(k)}</td><td>${e(a)}</td><td>${e(b)}</td></tr>`).join("")).join("")}</tbody></table>${h("apply", "Confirmer l’écriture…")}` : h("changes", "Prévisualiser les changements")}</details>`
          : ""
      }</article>`
      : "";
    const discarded = discardedFlats(p);
    const bad = discarded.flat().length;
    const excluded =
      light && bad
        ? `<div class="sk-lots">
      ${part("light", framePile(this.tiles, [light]), "Brute de référence", `<p>${light.focal ? fmt(light.focal) + " mm · " : ""}${e(light.filter || "Filtre inconnu")}</p>` + h("inspect:0", "Voir la brute"))}
      ${discarded
        .map((g) => {
          const f = g[0],
            saturated = flatExclusion(f, light) === "saturé";
          const text = saturated
            ? fmt(Math.min(...g.map((x) => x.metrics!.saturation)) * 100) + " % des pixels saturés au minimum."
            : "Focale de " + fmt(f.focal!) + " mm · brutes à " + unique(selected(p).map((x) => fmt(x.focal!))).join(" ou ") + " mm.";
          return part(
            "flat",
            framePile(this.tiles, g),
            count(g.length, "flat") + (saturated ? (g.length > 1 ? " saturés" : " saturé") : " hors plage"),
            `<p>${e(text)}</p>` + h("line:flat-" + discarded.indexOf(g), "Voir le lot"),
          );
        })
        .join("")}</div>`
        : "";
    const pending = actions.length || darkOptions(p).length || this.correctedSeries().length;
    return `${heading(actions.length ? "Vérifier les fichiers" : bad ? count(bad, "flat") + (bad > 1 ? " écartés" : " écarté") + " automatiquement" : "Inventaire des images", "Les fichiers d’origine restent intacts.")}
    ${edit}
    <article class="sk-issues" ${pending ? "" : "hidden"}><div class="sk-line"><h2 class="grow">${actions.length ? "À vérifier" : "Classement"}</h2>
      ${h("begin", "Changer de sélection")}</div>
      ${actions.join("")}
      ${darkOptions(p)
        .map(({ frames }, i) =>
          p.originals[frames[0].hash]?.kind === "unknown"
            ? `<div class="sk-issue">${photo(frames[0])}<div><b>${frames.length} darks classés dans ce projet</b>
        <small>${e(frames[0].night)} · ${fmt(frames[0].exposure)} s</small></div>${h("undoLot:" + i, "Annuler le classement")}</div>`
            : "",
        )
        .join("")}
      ${this.correctedSeries().length ? h("corrected", "Vérifier les en-têtes corrigés…") : ""}
    </article>
    ${excluded}
    <details class="sk-inventory"><summary>Tous les lots · ${groups.length} groupes · sélection par fichier ou par plage</summary>
    ${groups
      .map((g, i) => {
        const f = g[0];
        return `<details data-batch="${i}"><summary>${g.length} · ${f.master ? "Master · " : ""}${e(kinds[f.kind])} · ${e(f.kind === "result" ? f.creator || "À identifier" : desc(f))} ${g.some((x) => p.originals[x.hash]) ? " · corrigé" : ""}</summary>
      <p>${e(physical(f))} · ${e(temperatures(g))} · ${size(g.reduce((s, x) => s + x.bytes, 0))} · ${e(f.path.slice(0, -fileName(f.path).length))}</p>
      <div class="sk-line"><label>De <input type="number" min="1" max="${g.length}" value="1"></label><label>À <input type="number" min="1" max="${g.length}" value="${g.length}"></label>${h("batch:" + i, "Sélectionner la plage")}</div>
      ${g.map((x, j) => check("pick:" + x.hash, `${j + 1} · ${fileName(x.path)} · ${iso(x)} · ${x.temp ?? "?"} °C · ${x.creator}${x.kind === "flat" && x.metrics ? " · saturation " + fmt(x.metrics.saturation * 100) + " % · fond " + fmt(x.metrics.background) : ""}`, this.selectedIds.has(x.hash))).join("")}</details>`;
      })
      .join("")}</details>`;
  }
  private detailSheet() {
    const id = this.openLine;
    let title = "",
      body = "";
    if (id.startsWith("flat-")) {
      const group = discardedFlats(this.p)[Number(id.slice(5))];
      title = "Flats écartés";
      body = group
        .map((f) => `<p>${e(fileName(f.path))} · ${fmt(f.focal ?? NaN)} mm · saturation ${fmt((f.metrics?.saturation ?? NaN) * 100)} %</p>`)
        .join("");
    } else if (id === "trace") {
      const f = selected(this.p)[this.inspecting];
      title = "Traînée possible · " + fileName(f.path);
      body = `<div class="sk-trace">${this.trace.map((url, i) => img(url, "Détail " + (i + 1))).join("")}</div>
        <div class="sk-line">${["Début", "Milieu", "Fin"].map((label, i) => `<button data-trace="${i}" aria-pressed="${i === 1}">${label}</button>`).join("")}
        <span>100 %</span><span class="grow"></span>${h("toggle", this.p.excluded.includes(f.hash) ? "Réintégrer la pose" : "Écarter cette pose")}</div>`;
    } else if (id === "calibration" && this.pair) {
      const f = this.currentGroup()[this.index] ?? this.currentGroup()[0];
      const d = this.pair.detail;
      title = "Calibration · " + fileName(f.path);
      body =
        compare(this.pair) +
        `<p>Même stretching. ${d ? `Pixel (${d.x}, ${d.y})${f.channels > 1 ? " · canal " + (d.channel + 1) : ""} · ${fmt(d.raw, 5)} → ${fmt(d.corrected, 5)}${f.bits > 0 ? " ADU" : ""} avant dématriçage.` : ""}</p>`;
    }
    if (!title) return "";
    return `<div class="sk-veil" data-do="line:${e(id)}"></div><section class="sk-sheet sk-detail" role="dialog" aria-modal="true" aria-label="${e(title)}">
      <h2 tabindex="-1">${e(title)}</h2>${body}<div class="sk-line"><span class="grow"></span>${h("line:" + id, "Fermer")}</div></section>`;
  }
  private review() {
    const p = this.p,
      all = selected(p),
      keep = retained(p);
    if (!all[this.inspecting]) this.inspecting = 0;
    const f = all[this.inspecting],
      g = all.filter((x) => groupKey(x) === groupKey(f));
    const { score, items, alerts } = quality(g)[g.indexOf(f)],
      m = f.metrics;
    const removed = new Set(p.excluded),
      out = removed.has(f.hash),
      proposals = this.proposals();
    const marker = (x: number, y: number) => {
      const distances = [x, y, f.width - x, f.height - y];
      const edge = distances.indexOf(Math.min(...distances));
      const offset = edge % 2 ? (100 * x) / f.width : (100 * y) / f.height;
      return `<i class="edge edge-${["left", "top", "right", "bottom"][edge]}" style="${edge % 2 ? "left" : "top"}:${Math.max(0, Math.min(100, offset))}%" aria-hidden="true"></i>`;
    };
    const t = m?.trail;
    const indices = new Map(all.map((frame, i) => [frame, i]));
    const film = batches(all, (x) => x.night)
      .map(
        (night) => `<div><b>${e(day(night[0].night))}</b> · ${duration(seconds(night.filter((x) => !removed.has(x.hash))))}
      <div class="strip">${night
        .map(
          (
            x,
          ) => `<button data-do="inspect:${indices.get(x)}" class="${removed.has(x.hash) ? "removed" : ""}" aria-pressed="${x === f}" aria-label="${e(fileName(x.path))} · ${removed.has(x.hash) ? "à l’écart" : "retenue"}${x.metrics?.trail ? " · traînée possible" : ""}">
      <i ${tile(this.tiles, x.hash)}></i>${x.metrics?.trail ? "<b>!</b>" : ""}</button>`,
        )
        .join("")}</div></div>`,
      )
      .join("");
    return `${heading(
      count(keep.length, "pose") + (keep.length > 1 ? " retenues" : " retenue") + " · " + duration(seconds(keep)),
      [f.object, f.filter && "Filtre " + f.filter, all.length > keep.length ? all.length - keep.length + " à l’écart" : ""]
        .filter(Boolean)
        .join(" · "),
    )}
      <div class="sk-inspect">
      <div class="sk-frame" style="--ratio:${+f.width / +f.height}">${this.thumb ? img(this.thumb, "Brute examinée") : photo(f)}
      ${t ? marker(t[0], t[1]) + marker(t[2], t[3]) : ""}</div>
      <div class="sk-reading"><h2>${out ? "Pose à l’écart" : "Pose retenue"}</h2>
      <p>${e(fileName(f.path))}</p><p>${e(day(f.night))} · ${e(iso(f))} UTC · ${fmt(f.exposure)} s · ${fmt(f.temp ?? NaN)} °C</p>
      ${alerts.length ? `<div class="sk-line warn">${e(alerts.join(" · "))}${t ? h("trace", "Voir à 100 %") : ""}</div>` : ""}
      <p class="measure">Étoiles détectées <b>${fmt(m?.stars ?? NaN)}</b></p><p class="measure">Largeur des étoiles <b>${fmt(m?.width ?? NaN)} px</b></p>
      <div class="sk-line">${h("toggle", out ? "Réintégrer la pose" : "Écarter cette pose")}
      <details><summary>${score == null ? "Note indisponible" : "Note " + score + "/100"}</summary>
      <table><tr><th>Critère</th><th>Pose</th><th>Médiane</th><th>/100</th></tr>${items.map((x) => `<tr><td>${x.name}</td><td>${fmt(x.value)}</td><td>${fmt(x.ref)}</td><td>${fmt(x.points)}</td></tr>`).join("")}</table>
      <small>${g.length} poses comparables. ${score == null ? "Trop peu de mesures fiables." : "Le rapport le plus faible fixe la note."} Saturation ${fmt((m?.saturation ?? NaN) * 100)} %.</small></details></div></div></div>
      <div class="sk-film">${film}</div>
      <details><summary>Chronologie et tri${proposals.length ? " · " + count(proposals.length, "exclusion proposée") : ""}</summary>
      ${this.timeline(all)}${list(
        "inspect",
        "Brute",
        all.map((x) => fileName(x.path)),
        this.inspecting,
      )}
      <div class="sk-line">${h("propose", "Examiner les exclusions proposées…", false, !proposals.length)}${h("undo", "Annuler le dernier tri", false, !this.backup)}${h("keep", "Tout retenir")}</div>${this.nights()}</details>`;
  }
  private proposals() {
    return weak(this.p)
      .map((x) => x.f)
      .filter((f) => !this.p.excluded.includes(f.hash));
  }
  private groups() {
    return batches(retained(this.p), groupKey);
  }
  private currentGroup() {
    const groups = this.groups();
    if (!groups[this.group]) this.group = 0;
    return groups[this.group];
  }
  private graph() {
    const p = this.p,
      groups = this.groups(),
      g = this.currentGroup(),
      f = g[0],
      c = choice(p, f);
    const set = new Set<string>();
    let masters = 0;
    for (const group of groups) {
      const links = choice(p, group[0]).links;
      for (const role of roles) {
        const hashes = links[role];
        if (!hashes?.length) continue;
        const frame = p.frames.find((x) => x.hash === hashes[0]);
        const key = JSON.stringify([role, hashes, role === "flat" ? (links.darkFlat?.length ? links.darkFlat : links.bias) : null]);
        if (frame && !frame.master && !set.has(key)) {
          set.add(key);
          masters += frame.width * frame.height * frame.channels * 4;
        }
      }
    }
    const linked = (role: Role) => p.frames.filter((x) => c.links[role]?.includes(x.hash));
    const cal = { dark: linked("dark"), flat: linked("flat"), darkFlat: linked("darkFlat"), bias: linked("bias") };
    const notes = cautions(cal, g),
      ignored = ignoredHeat(cal);
    const columns = roles.map((role) => {
      const lots = candidates(p, f, role),
        links = c.links[role] ?? [];
      const current = lots.findIndex((l) => l.frames.length === links.length && l.frames.every((x) => links.includes(x.hash)));
      const names = lots.map(({ frames, errors, warnings }) => {
        const a = frames[0];
        return `${a.master ? "Master" : frames.length + " images"} · ${desc(a)} · ${temperatures(frames)} · ${a.library ? "Bibliothèque" : "Projet"}${errors.length ? " · incompatible (" + errors.join(", ") + ")" : ""}${warnings.length ? " · ⚠ " + warnings.join(", ") : ""}`;
      });
      return `<article class="sk-node ${links.length ? "linked" : ""}"><h3>${kinds[role]} ${links.length ? "→ " + links.length + " relié(s)" : ""}</h3>
      <select aria-label="${kinds[role]}" data-field="link:${role}"><option value="-1">Sans ${kinds[role].toLowerCase()}</option>
      ${current === -1 && links.length ? "<option selected disabled>Lot mémorisé à vérifier</option>" : ""}
      ${names.map((name, i) => `<option value="${i}" ${i === current ? "selected" : ""} ${lots[i].errors.length ? "disabled" : ""}>${e(name)}</option>`).join("")}</select>
      ${lots.length ? `<details><summary>${lots.length} lot(s) · compatibilité</summary>${lots.map(({ frames }, i) => `<p>${e(names[i])}<br>${e(physical(frames[0]))} · ${size(frames.reduce((s, x) => s + x.bytes, 0))}<br>${e(frames[0].path)}</p><details><summary>Mesures des ${frames.length} images</summary>${frames.map((x) => `<p>${e(fileName(x.path))} · ${e(x.temp ?? "?")} °C · fond ${fmt(x.metrics?.background ?? NaN)} · saturation ${fmt((x.metrics?.saturation ?? NaN) * 100)} %</p>`).join("")}</details>`).join("")}</details>` : `<small>${role === "darkFlat" ? "Choisis des flats bruts pour chercher les dark-flats de même durée." : "Aucun lot correspondant."}</small>`}</article>`;
    });
    const black = cal.dark.length ? cal.dark : cal.bias;
    const excluded = discardedFlats(p).flat().length;
    const sample = g[this.index] ?? f;
    const hasCorrection = black.length || cal.flat.length;
    const lot = (frames: Frame[], name: string) =>
      !frames.length ? "Sans " + name : frames[0].master ? "Master " + name : count(frames.length, name);
    const guide = (frames: Frame[]) => (frames.length ? fmt(frames[0].exposure) + " s · " + temperatures(frames) : "");
    const operator = (text: string) => `<span class="op">${text}</span>`;
    const view = this.pair ? calibratedPile(this.pair.after) : framePile(this.tiles, [sample]);
    const controls = list(
      "group",
      "Groupe à calibrer",
      groups.map(
        (set) => (choice(p, set[0]).confirmed ? "✓ " : "") + day(set[0].night) + " · " + label(set) + " · gain " + (set[0].gain ?? "?"),
      ),
      this.group,
    );
    return `${heading("Comment calibrer tes brutes ?", [f.object, label(retained(p))].filter(Boolean).join(" · "))}
    <div class="sk-line sk-center">${groups.length > 1 ? controls : e(day(f.night))}
    ${!recipe(p).nights ? this.nights() : ""}</div>
    ${!p.folder || !this.reachable ? this.destination() : ""}
    <div class="sk-eq">
    ${part("poses", framePile(this.tiles, g), count(g.length, "brute"), `<p>${e(guide(g))} · ${e(f.filter || "Filtre inconnu")}</p>`, undefined, "step:2")}
    ${operator("−")}
    ${part("dark", framePile(this.tiles, black), lot(black, cal.dark.length || !cal.bias.length ? "dark" : "bias"), `<p>${e(guide(black))}${cal.dark.length ? " · Offset inclus" : ""}</p>`, undefined, "links:dark")}
    ${operator("÷")}
    ${part("flat", framePile(this.tiles, cal.flat), lot(cal.flat, "flat"), `<p>${cal.flat.length ? e(f.filter) : "Vignettage et poussières non corrigés."}</p>${excluded ? h("identify", "Voir les flats écartés") : ""}`, undefined, "links:flat")}
    ${operator("=")}
    ${part("result", view, this.pair ? "Brute calibrée" : "Brute témoin", `<p>${e(fileName(sample.path))}</p>${hasCorrection ? h(this.pair ? "line:calibration" : "calibration", "Avant / après", false, !p.folder) : "<p>Sans calibration</p>"}`)}
    </div>
    ${notes.map((x) => `<p class="warn">${e(x.text)}</p>`).join("")}${ignored ? `<p>${e(ignored)}</p>` : ""}
    ${cal.flat.length && !c.confirmed ? '<p class="warn">Confirme le filtre et le montage optique à la validation.</p>' : ""}
    <details data-links><summary>Voir les associations · ${c.confirmed ? "groupe validé" : "groupe à vérifier"}</summary>
    ${p.folder && this.reachable ? this.destination() : ""}${recipe(p).nights ? this.nights() : ""}
    <small>Ensemble des groupes · ${set.size} master(s) à créer ou réutiliser · ${size(masters)} estimés hors temporaires</small>
    <article class="sk-root"><strong>${e(targetName(f))} · ${label(g)}</strong><p>${e(physical(f))} · ${size(g.reduce((sum, x) => sum + x.bytes, 0))} sur disque</p>
    <details><summary>Température des brutes · ${e(temperatures(g))}</summary>
    ${[g, selected(p).filter((x) => groupKey(x) === groupKey(f) && p.excluded.includes(x.hash))].map((set, i) => `<p>${i ? "Écartées" : "Retenues"} · ${set.length} · ${set.map((x) => e(fileName(x.path)) + " " + e(x.temp ?? "?") + " °C").join(" · ")}</p>`).join("")}</details></article>
    <div class="sk-grid">${columns.join("")}</div>
    <div class="sk-line">${list(
      "sample",
      "Brute témoin",
      g.map((x) => fileName(x.path)),
      Math.min(g.length - 1, this.index),
    )}${h("calibration", "Comparer la calibration", false, !p.folder)}${h("undoLinks", "Annuler le choix", false, !this.previous)}</div>
    </details>`;
  }
  private asides(list: Aside[] = []) {
    return list.length
      ? `<details open><summary class="warn">⚠ ${list.length} pose${list.length > 1 ? "s mises" : " mise"} de côté · alignement impossible</summary><p>Les fichiers sont intacts. Si une pose te semble bonne, essaie une autre référence à l’étape « Aligner les étoiles ».</p>${list.map((a) => `<p>${e(a.name)} · ${e(a.reason)}</p>`).join("")}</details>`
      : "";
  }
  private outputSelect() {
    return this.prepared.length > 1
      ? list(
          "output",
          "Résultat",
          this.prepared.map((x) => desc(allLights(x.plan)[0])),
          this.output,
        )
      : "";
  }
  private alignment() {
    const { plan, prep } = this.prepared[this.output],
      lights = allLights(plan);
    const frame = prep.frames[this.index],
      r = frame.registration,
      m = frame.metrics,
      t = r.transform,
      old = lights[this.index].metrics;
    const scores = quality(
      lights
        .filter((f) => groupKey(f) === groupKey(lights[this.index]))
        .map((f) => ({ ...f, metrics: prep.frames[lights.indexOf(f)].metrics })),
    );
    const residuals = prep.frames.filter((_, i) => i !== prep.reference).map((x) => x.registration.residual);
    const zone = r.zones[this.zone],
      before = r.zoneBefore?.[this.zone];
    const gap = zone == null ? "Non mesuré" : (before != null ? fmt(before) + " → " : "") + fmt(zone) + " px";
    return `${heading(count(lights.length, "pose") + " alignées", "Référence · " + fileName(lights[prep.reference].path) + " · Écart médian " + fmt(median(residuals)) + " px")}
    ${this.outputSelect()}${this.asides(prep.asides)}
    <div class="sk-inspect">
      <div>${this.pair ? compare(this.pair) : `<div class="sk-frame" style="--ratio:${lights[this.index].width / lights[this.index].height}">${photo(lights[this.index])}</div>`}</div>
      <div class="sk-reading">
        ${list(
          "aligned",
          "Comparer à la référence",
          lights.map((f) => fileName(f.path)),
          this.index,
        )}
        ${list("zone", "Secteur", zones, this.zone)}
        ${this.pair ? "<p>Bleu · référence　 Orange · pose examinée　 Blanc · superposition</p>" : h("overlay", "Superposer les étoiles")}
        <p class="measure">Écart du secteur <b>${gap}</b></p>
        <p class="measure">Champ maximal <b>${+prep.bounds.width} × ${+prep.bounds.height}</b></p>
      </div>
    </div>
    <details><summary>Mesures et choix de la référence</summary>
    <div class="sk-stats"><span>Écart du secteur<b>${r.zones[this.zone] == null ? "Non mesuré" : (r.zoneBefore?.[this.zone] != null ? fmt(r.zoneBefore[this.zone]!) + " → " : "") + fmt(r.zones[this.zone]!) + " px"}</b></span><span>Champ entier<b>${r.before == null ? "" : fmt(r.before) + " → "}${fmt(r.residual)} px</b></span><span>${r.checked ? "Contrôles indépendants" : "Étoiles utilisées"}<b>${r.zoneCounts?.[this.zone] ?? "—"} / ${fmt(r.checked || r.matched)}</b></span><span>Recouvrement<b>${fmt(r.overlap * 100)} %</b></span></div>

      <p>${fmt(r.matched)} étoiles associées · translation ${fmt(t.tx)} / ${fmt(t.ty)} px · rotation ${fmt((Math.atan2(t.b, t.a) * 180) / Math.PI)}°</p>
      <p>Largeur stellaire ${fmt(old?.width ?? NaN)} → ${fmt(m.width)} px · détections ${old?.stars ?? "—"} → ${m.stars} · note sur les poses retenues ${scores.find((x) => x.f.hash === frame.hash)?.score ?? "—"}/100. Le tri est conservé.</p>
      ${select("reference", "Recalculer avec", [["", "Référence automatique"], ...lights.map((f) => [f.hash, fileName(f.path)] as [string, string])], plan.reference ?? "")}
    </details>
    <details><summary>Masters utilisés · ${prep.masters.length}</summary>${prep.masters.map((m) => `<p>${e(m.frame.path)} · ${m.sources.length} sources</p>`).join("")}</details>`;
  }
  private estimate() {
    const drizzle = recipe(this.p).settings.drizzle;
    let occupied = 0,
      peak = 0;
    for (const { prep } of this.prepared) {
      const need = (prep.workspace * (drizzle ? 4 : 1)) / prep.bounds.scale ** 2;
      peak = Math.max(peak, occupied + need);
      occupied += this.economic ? need / (prep.frames.length + 1) : need;
    }
    return peak;
  }
  private insufficient() {
    // Les fichiers temporaires déjà présents sont revérifiés dans le moteur.
    return this.free != null && this.free < this.estimate() && !this.retry;
  }
  private retry = false;
  private integration() {
    const s = recipe(this.p).settings,
      { prep, plan } = this.prepared[this.output],
      all = allLights(plan);
    const w = weights(prep, s),
      max = Math.max(...w, 1.5),
      i = this.index,
      f = prep.frames[i];
    const factor = (s.drizzle ? 2 : 1) / prep.bounds.scale;
    const titles = { balanced: "Équilibrée", faint: "Signal faible", sharp: "Netteté" };
    const reject = rejection(s.reject, all.length);
    const nights = batches(all, (x) => x.night);
    const method =
      s.method === "weighted" ? "Pondération " + titles[s.priority].toLowerCase() : s.method === "mean" ? "Moyenne simple" : "Médiane";
    const stacks = nights.map((g) => {
      const trails = g.filter((x) => x.metrics?.trail).length;
      return part(
        "poses",
        framePile(this.tiles, g),
        day(g[0].night),
        `<p>${label(g)}</p>${trails ? `<p class="warn">${count(trails, "traînée possible")}</p>` : ""}`,
      );
    });
    const output = part(
      "result",
      framePile(this.tiles, all, true),
      "Ton image",
      `<p>${prep.bounds.width * factor} × ${prep.bounds.height * factor} · FITS ${prep.bounds.channels === 3 ? "RVB" : "Mono"} · 32 bits</p>`,
    );
    return `${heading("Prêt à empiler " + count(all.length, "pose"), [all[0].object, all[0].filter, duration(seconds(all)) + " de pose"].filter(Boolean).join(" · "))}
      ${this.outputSelect()}${this.asides(prep.asides)}
      <div class="sk-lots">${stacks.join("")}${output}</div>
      <div class="head"><p>${method} · ${reject}</p>
      <small>${this.prepared.length} FITS · ${size(this.estimate())} estimés · ${e(plan.folder)} · <b data-free>${size(this.free)}</b> libres</small>
      ${this.insufficient() ? '<p class="warn">Espace insuffisant pour un calcul neuf. Vérifie les fichiers réutilisables ou change de volume.</p>' + h("retry", "Reprendre avec vérification des fichiers") : ""}</div>
      <details data-options><summary>Options avancées</summary><div class="sk-grid">
      ${select(
        "normalize",
        "Normalisation",
        [
          ["global", "Globale"],
          ["local", "Locale"],
          ["none", "Aucune"],
        ],
        s.normalize,
      )}
      ${select(
        "method",
        "Combinaison",
        [
          ["weighted", "Moyenne pondérée"],
          ["mean", "Moyenne simple"],
          ["median", "Médiane"],
        ],
        s.method,
      )}
      ${select(
        "reject",
        "Rejet statistique",
        [
          ["auto", "Automatique"],
          ["sigma", "Sigma robuste"],
          ["winsor", "Sigma winsorisé"],
          ["none", "Aucun"],
        ],
        s.reject,
      )}
      ${check("cosmetic", "Corriger les pixels défectueux", s.cosmetic !== false)}
      ${check("drizzle", "Drizzle × 2", s.drizzle)}
      ${s.reject !== "none" ? ["low", "high"].map((k, i) => `<label>Seuil ${i ? "haut" : "bas"} (σ)<input type="number" min="1.5" max="10" step=".1" data-field="${k}" value="${i ? s.high : s.low}"></label>`).join("") : ""}</div>
      <h3>Pondérer les brutes</h3>${select("priority", "Priorité", Object.entries(titles), s.priority, s.method !== "weighted")}
      ${s.method === "weighted" ? `<div class="sk-weights" style="--mean:${100 / max}%">${w.map((v, j) => `<button aria-label="${e(fileName(all[j].path))} · ${fmt(v)}" data-do="weight:${j}" class="${i === j ? "active" : ""}" style="height:${(100 * v) / max}%"></button>`).join("")}</div><p>${e(fileName(all[i].path))} · poids ${fmt(w[i])} (moyenne 1) · largeur ${fmt(f.metrics.width)} px · bruit corrigé ${fmt(f.metrics.noise * f.registration.gain, 5)}</p>` : "<p>Poids identiques pour cette méthode.</p>"}
      <div class="sk-line">${h("optionsReset", "Rétablir les propositions")}${h("optionsUndo", "Annuler les réglages", false, !this.oldSettings)}</div></details>`;
  }
  private oldSettings?: Settings;
  private reportView(): ReportView {
    return {
      reports: this.p.reports,
      index: this.version,
      origin: this.origin(),
      batch: this.batch,
      failures: this.failures,
    };
  }
  private async finishReport() {
    const view = this.dialog.querySelector<HTMLElement>(".sk-report")!;
    // Une seule image pour toutes les tranches. Aucun accès aux poses d’origine.
    const src = view.querySelector<HTMLImageElement>(".photo img")?.src;
    if (src) view.querySelector<HTMLElement>(".stack")!.style.setProperty("--im", `url(${src})`);
    const text = reportLights(this.p.reports[this.version])[0].object;
    if (!text) return;
    const match = await invoke<ObjectMatch | null>("lookup_object", { text }).catch(() => null);
    if (!view.isConnected || !match?.name || match.name === text) return;
    view.querySelector("h1")!.textContent = match.name;
    view.querySelector<HTMLElement>("[data-designation]")!.hidden = false;
  }
  private showReportPanel(id: string) {
    const panel = document.createElement("dialog");
    panel.className = "sk-report-panel";
    panel.dataset.panel = id;
    panel.setAttribute("aria-labelledby", "sk-report-title");
    panel.innerHTML = reportPanel(this.reportView(), id, zones);
    panel.onclose = () => panel.remove();
    this.dialog.append(panel);
    panel.showModal();
  }
  private async prepare() {
    const ready: Preview[] = [];
    for (const plan of plans(this.p, this.economic)) {
      const prep = await this.task<Prep>("prepare", { plan });
      ready.push({ plan: withoutAsides(plan, prep), prep });
      this.free = prep.free;
    }
    this.prepared = ready;
    this.output = Math.min(this.output, ready.length - 1);
    this.oldSettings = undefined;
    this.retry = false;
    this.index = ready[this.output].prep.reference === 0 ? 1 : 0;
    this.navigate(4);
  }
  private async run(auto = false) {
    const pending = auto ? pendingPlans(this.p, this.economic) : plans(this.p, this.economic);
    if (!auto && pending.length !== this.prepared.length) throw Error("Vérifie à nouveau les associations.");
    const first = this.p.reports.length;
    const failures: string[] = [];
    // Nuits faites à la suite : chaque plan garde l’indice de son propre bilan.
    const done: number[] = [];
    const failed = new Set<number>();
    this.failures = [];
    try {
      for (const [i, plan] of pending.entries()) {
        this.turn =
          pending.length > 1
            ? `image ${i + 1} sur ${pending.length} · ${allLights(plan)[0].filter || "Filtre inconnu"} · ${unique(allLights(plan).map((f) => f.night)).join(" + ")}`
            : "";
        try {
          const report = await this.task<Report>("run", { plan });
          validateReport(report);
          done[i] = this.p.reports.push(report) - 1;
          this.dirty = true;
          this.remember(report.path);
        } catch (error) {
          // Une nuit inutilisable ne doit pas empêcher d’empiler les autres.
          if (pending.length < 2 || (this.cancelled && !done.length)) throw error;
          if (this.cancelled) break;
          failed.add(i);
          failures.push(`${allLights(plan)[0].night} · ${error}`);
        }
        if (this.cancelled) break;
      }
      if (this.p.reports.length === first) throw Error(failures.join(" — "));
    } finally {
      this.turn = "";
      // Même si une nuit échoue, garder les bilans terminés accessibles.
      if (this.p.reports.length > first) this.version = (auto ? undefined : done[this.output]) ?? done.find((n) => n !== undefined)!;
    }
    this.batch = done.filter((n) => n !== undefined);
    if (this.cancelled)
      failures.push(
        ...pending.filter((_, i) => done[i] === undefined && !failed.has(i)).map((plan) => `${allLights(plan)[0].night} · interrompu`),
      );
    this.failures = failures;
    this.navigate(6);
    await this.space();
  }
  private async saveProject(asNew = false, path?: string) {
    path ??= (!asNew && this.path) || (await save({ defaultPath: "Empilement.hpstack", filters: projectFilters })) || undefined;
    if (!path) return;
    if (!path.endsWith(".hpstack")) path += ".hpstack";
    await this.task("save", { path, project: { ...this.p, activeReport: this.version } });
    this.path = path;
    this.remember(path);
    this.dirty = false;
    const origin = this.origin();
    if (origin && !origin.project && this.p.reports.some((r) => r.hash === origin.hash)) this.link({ ...origin, project: path });
    this.render();
  }
  private replace(p: StackProject, path: string | null) {
    this.forgetFailures();
    validateProject(p);
    this.p = p;
    this.refreshPick();
    this.darkLot = undefined;
    this.path = path;
    this.selectedIds.clear();
    this.previous = undefined;
    this.invalidate();
    this.dirty = false;
    this.backup = undefined;
    this.group = this.inspecting = 0;
    this.version = activeReport(p);
    this.batch = [];
    this.failures = [];
    this.free = null;
    this.navigate(p.reports.length ? 6 : 0);
  }
  private async load(path: string) {
    if (path.endsWith(".hpstack")) {
      if (!(await this.canReplace())) return;
      const p = await this.task<StackProject>("load", { path });
      this.replace(p, path);
      this.remember(path);
      await this.space();
    } else await this.openReport(path);
  }
  private async openReport(path: string, hash?: string) {
    const r = await this.task<Report>("report", { path });
    validateReport(r);
    if (hash && hash !== r.hash) throw Error("Ce bilan est celui d’un autre empilement.");
    const j = this.p.reports.findIndex((x) => x.path === r.path && x.hash === r.hash);
    // Des calibrations déjà lues dans la bibliothèque ne font pas un projet.
    const empty = !this.p.frames.some((f) => !f.library),
      blank = this.blank;
    if (j < 0) {
      this.version = this.p.reports.push(r) - 1;
      if (empty) {
        this.restorePlan(r);
        this.dirty = !blank;
      } else this.dirty = true;
    } else {
      this.version = j;
      this.p.reports[j] = r;
    }
    this.remember(path);
    this.navigate(6);
    return r;
  }
  private restorePlan(r: Report) {
    const p = this.p,
      { plan } = r;
    const frames = new Map(p.frames.map((f) => [f.hash, f]));
    for (const g of plan.groups) {
      for (const f of [...g.lights, ...roles.flatMap((k) => g.calibration[k])]) if (!frames.has(f.hash)) frames.set(f.hash, f);
      const c = choice(p, g.lights[0]);
      for (const role of roles) c.links[role] = g.calibration[role].map((x) => x.hash);
      c.confirmed = true;
      c.auto = false;
    }
    p.frames = order([...frames.values()]);
    p.folder = plan.folder;
    if (!p.paths.length)
      p.paths = unique(
        plan.groups
          .flatMap((g) => [g.lights, ...roles.map((k) => g.calibration[k])])
          .flat()
          .map((f) => f.path),
      );
    const lights = allLights(plan);
    p.scope = { mode: plan.confirmedFilter ? "together" : "separate", hashes: lights.map((f) => f.hash) };
    p.target = targetKey(lights[0]);
    this.refreshPick();
    const used = new Set(lights.map((x) => x.hash));
    p.excluded = unique([
      ...p.excluded.filter((x) => !used.has(x)),
      ...selected(p)
        .filter((x) => !used.has(x.hash))
        .map((x) => x.hash),
    ]);
    ownTriage(p);
    p.recipes[p.target] = {
      nights: plan.confirmedFilter ? "together" : "separate",
      settings: { ...plan.settings },
      references: plan.reference ? { [lights[0].night]: plan.reference } : {},
    };
    this.group = this.index = this.inspecting = 0;
    this.previous = undefined;
    this.invalidate();
  }
  private async process() {
    const r = this.p.reports[this.version];
    this.locked = true;
    this.running = "process";
    this.cancelled = false;
    const layout = this.dialog.querySelector<HTMLElement>(".sk-layout")!;
    layout.inert = true;
    const info = document.createElement("section");
    info.className = "sk-wait";
    info.innerHTML = "<article><h2>Ouverture et analyse du FITS…</h2><progress></progress></article>";
    this.dialog.append(info);
    try {
      const origin: Origin = { path: r.path, hash: r.hash, project: this.path, flatCoverage: flatCoverage(r) };
      if (await this.handoff(r.fits, origin, stackInput(r))) this.dialog.close();
    } finally {
      this.locked = false;
      layout.inert = false;
      info.remove();
    }
  }
  private corrected() {
    return this.chosen().filter(
      (f) => !f.master && !f.library && this.p.originals[f.hash] && this.p.originals[f.hash].kind !== "result",
    );
  }
  private edit(reset: boolean) {
    const p = this.p;
    let reselect = false;
    const kind = this.dialog.querySelector<HTMLSelectElement>('[data-field="kind"]')?.value as Kind;
    for (const f of this.chosen()) {
      const old = labels(f),
        target = targetKey(f),
        group = groupKey(f);
      if (reset) {
        if (p.originals[f.hash]) Object.assign(f, p.originals[f.hash]);
      } else {
        const edits: Partial<Labels> = {};
        for (const el of this.dialog.querySelectorAll<HTMLInputElement>("[data-edit]")) {
          const key = el.dataset.edit! as "filter" | "object" | "creator";
          if (el.value.trim()) edits[key] = el.value.trim();
        }
        const filter = this.dialog.querySelector<HTMLSelectElement>('[data-field="filterChoice"]')!.value;
        const custom = this.dialog.querySelector<HTMLInputElement>("[data-filter-custom]")!.value.trim();
        if (filter === "*" && !custom) throw Error("Précise le modèle du filtre.");
        if (filter) edits.filter = filter === "?" ? "" : filter === "*" ? custom : filter;
        if (kind && !f.master && f.kind !== "result") edits.kind = kind;
        Object.assign(f, edits);
      }
      if (JSON.stringify(old) !== JSON.stringify(labels(f))) {
        if (old.kind !== f.kind) unclassify(p, f);
        if ((old.kind === "light" || f.kind === "light") && (old.kind !== f.kind || old.object !== f.object))
          reselect = true;
        if (reset || sameLabels(p.originals[f.hash], f)) delete p.originals[f.hash];
        else p.originals[f.hash] ??= old;
        for (const c of Object.values(p.choices))
          if (Object.values(c.links).some((items) => items.includes(f.hash))) c.confirmed = false;
        if (f.kind === "light") {
          carry(p, f, target, group);
          p.target = targetKey(f);
          choice(p, f).confirmed = false;
          recipe(p).nights = "";
        }
      }
    }
    if (reselect) delete p.scope;
    validateProject(p);
    this.selectedIds.clear();
    this.settled();
    this.refreshPick();
    if (reselect) return this.begin();
    this.suggest();
    this.render(true);
  }
  private async applyHeaders() {
    if (
      !this.changes.length ||
      !(await confirm(
        `Modifier les en-têtes de ${this.changes.length} FITS originaux selon cet aperçu ? Les pixels resteront inchangés. Une sauvegarde de chaque en-tête sera créée.`,
        {
          title: "Écriture dans les originaux",
          kind: "warning",
          okLabel: "Écrire dans les FITS",
          cancelLabel: "Annuler",
        },
      ))
    )
      return;
    const { updated, failure } = await this.task<{ updated: Frame[]; failure: string | null }>("apply", {
      frames: this.corrected(),
      changes: this.changes,
    });
    const p = this.p;
    for (const f of updated) {
      const i = p.frames.findIndex((x) => x.path === f.path),
        prior = p.frames[i];
      if (!prior) continue;
      rehash(p, new Map<string, string>().set(prior.hash, f.hash));
      delete p.originals[prior.hash];
      if (prior.creator !== f.creator) {
        p.originals[f.hash] = labels(f);
        f.creator = prior.creator;
      }
      p.frames[i] = f;
    }
    this.selectedIds.clear();
    this.refreshPick();
    // Les annulations gardent les anciennes empreintes.
    this.backup = this.previous = undefined;
    this.invalidate();
    this.note = `${updated.length} FITS corrigés. ${failure ?? ""}`;
    this.render();
  }
  private async overlay() {
    const view = this.prepared[this.output];
    this.pair = undefined;
    this.pair = await this.task<Pair>("alignment", { ...view, index: this.index, zone: this.zone });
    this.render();
  }
  private async change(id: string, el: HTMLInputElement) {
    const p = this.p,
      v = el.value,
      [key, arg] = id.split(":");
    if (key === "pick") {
      if (el.checked) this.selectedIds.add(arg);
      else this.selectedIds.delete(arg);
      this.changes = [];
      const details = [...this.dialog.querySelectorAll<HTMLDetailsElement>("[data-batch]")].map((x) => x.open);
      this.render();
      this.dialog.querySelector<HTMLDetailsElement>(".sk-inventory")!.open = true;
      this.dialog.querySelectorAll<HTMLDetailsElement>("[data-batch]").forEach((x, i) => (x.open = details[i]));
      return;
    }
    if (["mode", "night", "include", "filter", "same"].includes(key)) {
      const pick = this.pick!;
      pick.confirmed = false;
      if (key === "mode") pick.mode = v as Mode;
      if (key === "night") pick.night = nightsOf(pick)[+arg][0].night;
      if (key === "include") pick.rows[+arg].include = el.checked;
      if (key === "filter") pick.rows[+arg].filter = v;
      if (key === "same") pick.confirmed = el.checked;
      this.render();
      this.dialog.querySelector<HTMLElement>(`[data-field="${id}"]`)?.focus({ preventScroll: true });
      return;
    }
    if (key === "darkFile" || key === "darkAll") {
      const frames = this.darkLot!.frames;
      for (const f of key === "darkAll" ? frames : [frames[+arg]]) {
        if (el.checked) this.darkIds.add(f.hash);
        else this.darkIds.delete(f.hash);
      }
      const all = this.dialog.querySelector<HTMLInputElement>('[data-field="darkAll"]')!;
      all.checked = this.darkIds.size === frames.length;
      all.indeterminate = this.darkIds.size > 0 && !all.checked;
      if (key === "darkAll")
        for (const node of this.dialog.querySelectorAll<HTMLInputElement>('[data-field^="darkFile:"]')) node.checked = el.checked;
      this.dialog.querySelector("footer .sk-line")!.innerHTML = this.back() + '<span class="grow"></span>' + this.next();
      return;
    }
    switch (key) {
      case "stage":
        return this.action("step:" + v);
      case "kind":
        return;
      case "filterChoice":
        this.dialog.querySelector<HTMLInputElement>("[data-filter-custom]")!.hidden = v !== "*";
        return;
      case "nights":
        recipe(p).nights = v as "" | "together" | "separate";
        this.invalidate();
        break;
      case "inspect":
        return this.action("inspect:" + v);
      case "group":
        this.group = +v;
        this.previous = undefined;
        this.index = 0;
        this.pair = undefined;
        break;
      case "sample":
        this.index = +v;
        this.pair = undefined;
        break;
      case "link": {
        const role = arg as Role,
          g = this.currentGroup(),
          f = g[0],
          c = choice(p, f),
          lot = candidates(p, f, role)[+v];
        if (lot?.errors.length) throw Error("Lot incompatible.");
        this.previous = { key: groupKey(f), choice: JSON.stringify(c) };
        c.auto = false;
        c.links[role] = lot?.frames.map((x) => x.hash) ?? [];
        if (role === "flat") c.links.darkFlat = [];
        const linked = (k: Role) => p.frames.filter((x) => c.links[k]?.includes(x.hash));
        const all = { dark: linked("dark"), flat: linked("flat"), darkFlat: linked("darkFlat"), bias: linked("bias") };
        if (doubleBias(all)) {
          // Le dernier choix l’emporte sur celui qu’il rend inutile.
          const other = role !== "bias" ? "bias" : all.darkFlat.length ? "darkFlat" : "dark";
          c.links[other] = [];
          this.note = `${kinds[other]} retirés : ils corrigeaient deux fois le même niveau.`;
        }
        c.confirmed = false;
        this.invalidate();
        break;
      }
      case "output":
        this.output = +v;
        this.index = this.prepared[+v].prep.reference === 0 ? 1 : 0;
        this.pair = undefined;
        break;
      case "aligned":
        this.index = +v;
        return this.overlay();
      case "zone":
        this.zone = +v;
        if (this.step === 4) return this.overlay();
        break;
      case "reference": {
        // Clé de la recette complète : une nuit entière peut avoir été mise de côté.
        const key = allLights(plans(p, this.economic)[this.output])[0].night;
        const refs = recipe(p).references,
          old = refs[key];
        if (v) refs[key] = v;
        else delete refs[key];
        try {
          await this.prepare();
          this.dirty = true;
        } catch (error) {
          if (old) refs[key] = old;
          else delete refs[key];
          throw error;
        }
        return;
      }
      case "reportZone": {
        const image = el.closest("dialog")?.querySelector("figure img");
        const src = p.reports[this.version].comparison.stars[+v]?.after;
        if (image instanceof HTMLImageElement && picture(src)) image.src = src;
        return;
      }
      default: {
        const s = recipe(p).settings;
        this.oldSettings ??= { ...s };
        if (key === "low" || key === "high") s[key] = Math.max(1.5, Math.min(10, +v || 3.5));
        else if (key === "drizzle") {
          if (el.checked && this.prepared.some((x) => x.prep.frames.length < 3))
            throw Error("Drizzle indisponible avec moins de trois poses.");
          s.drizzle = el.checked;
        } else if (key === "cosmetic") s.cosmetic = el.checked;
        else if (["method", "normalize", "reject", "priority"].includes(key)) Object.assign(s, { [key]: v });
        this.dirty = true;
        this.options();
        return;
      }
    }
    this.render();
    if (key === "link" || key === "sample") this.dialog.querySelector<HTMLDetailsElement>("[data-links]")!.open = true;
  }
  private options() {
    this.render();
    this.dialog.querySelector<HTMLDetailsElement>("[data-options]")!.open = true;
  }
  private async action(id: string): Promise<void> {
    const p = this.p,
      [op, arg] = id.split(":"),
      i = +arg;
    const panel = this.dialog.querySelector<HTMLDialogElement>(".sk-report-panel[open]");
    if (panel) panel.close();
    // Une action choisie dans le détail d’une carte le referme.
    if (op !== "line") this.openLine = "";
    switch (op) {
      case "begin":
        return this.begin();
      case "object":
        return this.chooseObject(objects(p)[i]);
      case "afterNights":
        return this.afterNights();
      case "split":
        this.pick!.mode = "separate";
        this.pick!.confirmed = false;
        return this.render();
      case "commitPick":
        return this.commitPick();
      case "darkLot":
        return this.checkDarks(probableDarks(p)[i], this.step);
      case "classify":
        classify(
          p,
          this.darkLot!.frames.filter((f) => this.darkIds.has(f.hash)),
        );
        this.settled();
        this.selectedIds.clear();
        return this.navigate(SUMMARY);
      case "skipDark":
        return this.navigate(this.darkBack < 0 ? SUMMARY : this.darkBack);
      case "toggleDark":
        toggleDark(p, i);
        this.settled();
        this.suggest();
        break;
      case "identify":
        this.selectedIds.clear();
        return this.navigate(1);
      case "undoLot":
        for (const f of darkOptions(p)[i].frames) {
          if (p.originals[f.hash]?.kind !== "unknown") continue;
          unclassify(p, f);
          f.kind = "unknown";
          if (sameLabels(p.originals[f.hash], f)) delete p.originals[f.hash];
        }
        this.selectedIds.clear();
        this.settled();
        this.suggest();
        return this.render(true);
      case "corrected":
        this.selectedIds = new Set(this.correctedSeries().map((f) => f.hash));
        return this.navigate(1);
      case "lot": {
        const f = p.frames[i];
        const frames = issueGroups(p).find((g) => g.includes(f));
        if (!frames) return this.render();
        this.selectedIds = new Set(frames.map((x) => x.hash));
        this.changes = [];
        this.render(true);
        this.dialog.querySelector<HTMLElement>(f.kind === "flat" ? '[data-field="filterChoice"]' : '[data-field="kind"]')?.focus();
        return;
      }
      case "series":
        p.target = seriesKeys(p)[i];
        this.selectedIds.clear();
        this.settled();
        this.navigate(SUMMARY);
        return;
      case "close":
        this.dialog.close();
        return;
      case "wiki":
        this.dialog.close();
        openWiki("empilement", undefined, () => this.show());
        return;
      case "step":
        this.navigate(i);
        if (i === 5 || i === SUMMARY) await this.space();
        return;
      case "new":
        if (await this.canReplace()) this.replace(emptyProject(), null);
        return;
      case "load":
      case "report":
      case "relink": {
        const path = await open({
          filters: op !== "load" ? reportFilters : this.first ? savedFilters : projectFilters,
        });
        if (typeof path !== "string") return;
        if (op === "relink") {
          const origin = this.origin()!;
          const report = await this.openReport(path, origin.hash);
          this.link({ ...origin, path, flatCoverage: flatCoverage(report) });
        } else await this.load(path);
        return;
      }
      case "recent":
        return this.load(this.recent[i]);
      case "post":
        this.dialog.close();
        return this.openTreatment(this.recentTreatments()[i]);
      case "unlink":
        this.detached = this.origin() ?? undefined;
        this.link(null);
        break;
      case "reattach":
        if (this.detached) {
          this.link(this.detached);
          this.detached = undefined;
        }
        break;
      case "origin": {
        const origin = this.origin()!;
        // Un ancien projet peut retrouver l'information à l'ouverture explicite du bilan.
        const recoverFlats = (r: Report) => {
          if (!origin.flatCoverage) this.link({ ...origin, flatCoverage: flatCoverage(r) });
        };
        const idx = originIndex(p.reports, origin);
        if (idx >= 0) {
          recoverFlats(p.reports[idx]);
          this.version = idx;
          this.navigate(6);
          return;
        }
        if (origin.project && !this.dirty) {
          try {
            const project = await this.task<StackProject>("load", { path: origin.project });
            const j = originIndex(project.reports, origin);
            if (j >= 0) {
              recoverFlats(project.reports[j]);
              this.replace(project, origin.project);
              this.version = j;
              this.render();
              return;
            }
          } catch {
            /* Le bilan autonome reste utilisable. */
          }
        }
        recoverFlats(await this.openReport(origin.path, origin.hash));
        return;
      }
      case "save":
      case "saveAs":
        return this.saveProject(op === "saveAs");
      case "files":
      case "folders":
      case "library": {
        const items = await open({
          multiple: true,
          directory: op !== "files",
          filters: op === "files" ? fitFilters : [],
        });
        if (!items?.length) return;
        if (op !== "library") return this.scan(items);
        this.setLibrary([...this.library, ...items]);
        return this.readLibrary();
      }
      case "scan":
        return this.scan([]);
      case "forget":
        this.setLibrary(this.library.filter((_, k) => i !== k));
        return this.readLibrary(true);
      case "folder": {
        const folder = await open({ directory: true });
        if (typeof folder !== "string") return;
        p.folder = folder;
        if (!this.testing) localStorage.setItem("hp.stack.folder", folder);
        this.invalidate();
        await this.space();
        // Une lecture a pu commencer pendant qu’un disque lent répondait.
        if (this.locked) return;
        break;
      }
      case "creator": {
        this.dialog.querySelector("main")!.innerHTML =
          `<h2>Logiciel de création</h2><p>${e(p.issues[i].path)} · ${e(p.issues[i].reason)}</p><input data-creator placeholder="Nom ou origine inconnue" value="${e(p.issues[i].creator)}"><p>Un champ vide rétablit la détection.</p>${h("setCreator:" + i, "Appliquer au projet")}${h("step:0", "Annuler")}`;
        return;
      }
      case "setCreator":
        p.issues[i].creator = this.dialog.querySelector<HTMLInputElement>("[data-creator]")!.value.trim();
        this.dirty = true;
        break;
      case "batch": {
        const inputs = this.dialog.querySelectorAll<HTMLInputElement>(`[data-batch="${i}"] input[type=number]`);
        const a = +inputs[0].value,
          b = +inputs[1].value;
        if (a < 1 || a > b || b > +inputs[1].max) throw Error("Plage invalide.");
        this.inventoryGroups()
          [i].slice(a - 1, b)
          .forEach((f) => this.selectedIds.add(f.hash));
        this.changes = [];
        this.render(true);
        return;
      }
      case "clear":
        this.selectedIds.clear();
        this.changes = [];
        break;
      case "edit":
      case "reset":
        this.edit(op === "reset");
        return;
      case "changes":
        this.changes = await this.task("changes", { frames: this.corrected() });
        if (!this.changes.length) this.note = "Aucune carte FITS à modifier.";
        break;
      case "apply":
        return this.applyHeaders();
      case "trace":
        this.trace = await this.task<string[]>("trail", { frame: selected(p)[this.inspecting] });
        this.openLine = "trace";
        break;
      case "inspect": {
        if (this.step !== 2) this.navigate(2);
        this.inspecting = i;
        this.thumb = "";
        this.thumb = await this.task("thumbnail", { frame: selected(p)[i] });
        break;
      }
      case "propose":
      case "toggle":
      case "keep": {
        const ids = op === "propose" ? this.proposals() : op === "keep" ? selected(p) : [selected(p)[this.inspecting]];
        if (
          op === "propose" &&
          !(await confirm(
            ids.map((x) => fileName(x.path)).join("\n") +
              "\nNote inférieure à 60/100 ou presque aucune étoile. Aucune autre pose ne sera écartée.",
            { title: "Écarter " + label(ids) + " ?", okLabel: "Écarter ces poses", cancelLabel: "Conserver" },
          ))
        )
          return;
        this.backup = { target: p.target, excluded: [...p.excluded], triage: structuredClone(p.triage?.[p.target]) };
        ownTriage(p);
        for (const f of ids)
          p.excluded = op === "keep" || p.excluded.includes(f.hash) ? p.excluded.filter((x) => x !== f.hash) : [...p.excluded, f.hash];
        this.invalidate();
        this.previous = undefined;
        this.group = 0;
        break;
      }
      case "undo":
        if (this.backup?.target === p.target) {
          p.excluded = this.backup.excluded;
          if (this.backup.triage) (p.triage ??= {})[p.target] = this.backup.triage;
          else delete p.triage?.[p.target];
          this.backup = undefined;
          this.invalidate();
          this.previous = undefined;
          this.group = 0;
        }
        break;
      case "links": {
        this.dialog.querySelector<HTMLDetailsElement>("[data-links]")!.open = true;
        this.dialog.querySelector<HTMLElement>(`[data-field="link:${arg}"]`)?.focus();
        return;
      }
      case "undoLinks":
        if (this.previous) {
          p.choices[this.previous.key] = JSON.parse(this.previous.choice);
          this.previous = undefined;
          this.invalidate();
        }
        break;
      case "calibration": {
        const g = this.currentGroup(),
          frame = g[this.index] ?? g[0],
          cal = calibration(p, frame);
        if (
          cal.flat.length &&
          !cal.confirmSetup &&
          !(await confirm("Le filtre et le montage optique des flats correspondent-ils à cette brute ?", {
            okLabel: "Confirmer pour cet aperçu",
            cancelLabel: "Annuler",
          }))
        )
          return;
        this.pair = undefined;
        this.pair = await this.task("calibration", {
          frame,
          calibration: { ...cal, confirmSetup: true },
          folder: p.folder,
        });
        this.openLine = "calibration";
        break;
      }
      case "confirmGroup": {
        const g = this.currentGroup(),
          f = g[0],
          cal = calibration(p, f);
        if (cal.dark.length && cal.bias.length && (!cal.flat.length || cal.flat[0].master || cal.darkFlat.length))
          throw Error("Le dark inclut le bias. Retire le bias inutilisé.");
        const summary = roles
          .map((k) => kinds[k] + " · " + (cal[k].length ? cal[k].length + " (" + desc(cal[k][0]) + ")" : "aucun"))
          .join("\n");
        if (
          !(await confirm(
            `${desc(f)}\n${summary}\n${cal.flat.length ? "Je confirme le même filtre et le même montage optique." : "Sans flat, le vignettage et les poussières restent à contrôler."}${cautions(
              cal,
              g,
            )
              .map((x) => "\n⚠ " + x.text)
              .join("")}`,
            { title: "Valider pour " + label(g) + " ?", okLabel: "Valider ce groupe", cancelLabel: "Revoir" },
          ))
        )
          return;
        this.confirmGroup();
        return;
      }
      case "prepare":
        return this.prepare();
      case "overlay":
        return this.overlay();
      case "weight":
        this.index = i;
        this.options();
        return;
      case "optionsReset":
      case "optionsUndo":
        recipe(p).settings = op === "optionsReset" ? defaults() : this.oldSettings!;
        this.oldSettings = undefined;
        this.dirty = true;
        this.options();
        return;
      case "retry":
        this.retry = true;
        break;
      case "run":
        return this.run();
      case "auto":
        return this.run(true);
      case "space":
        await this.space();
        // Une lecture a pu commencer pendant qu’un disque lent répondait.
        if (this.locked) return;
        this.forgetFailures();
        break;
      case "line":
        this.openLine = this.openLine === arg ? "" : arg;
        if (this.first) return this.showLibrary();
        this.render();
        // Un clic ne donne pas toujours le focus au bouton : le placer ici.
        this.dialog.querySelector<HTMLElement>(this.openLine ? ".sk-sheet h2" : `[data-do="line:${CSS.escape(arg)}"]`)?.focus();
        return;
      case "keepAll":
      case "proposeAgain":
        setTriage(p, op === "proposeAgain");
        this.settled();
        break;
      case "sharpOnly":
      case "softBack":
        sharpOnly(p, op === "sharpOnly");
        this.settled();
        break;
      case "forgetMissing":
        forgetMissing(p, summarize(p).lost);
        validateProject(p);
        this.refreshPick();
        suggest(p);
        this.settled();
        break;
      case "dropTimeless":
        p.excluded = unique([
          ...p.excluded,
          ...retained(p)
            .filter((f) => !(f.exposure > 0))
            .map((f) => f.hash),
        ]);
        suggest(p);
        this.settled();
        break;
      case "noDrizzle":
        recipe(p).settings.drizzle = false;
        this.settled();
        break;
      case "proposeLinks":
        proposeLinks(p);
        this.settled();
        break;
      case "answer": {
        const [question, option] = arg.split("/");
        const q = summarize(p).questions.find((x) => (x.night ? `${x.id} ${x.night}` : x.id) === question)!;
        answer(p, q.id, q.options[+option][0], q.night);
        this.settled();
        break;
      }
      case "newer":
        this.version = i;
        this.dirty = true;
        this.navigate(6);
        return;
      case "versions":
        this.navigate(6);
        return;
      case "bilan":
        return this.showReportPanel(arg);
      case "closePanel":
        return;
      case "reviewReport": {
        // Retrouver la série affichée sans perdre les autres résultats de la sélection.
        const first = reportLights(p.reports[this.version])[0];
        const target = targetKey(first);
        if (selected({ ...p, target }).some((f) => f.hash === first.hash) && (p.scope || objects(p).length === 1)) {
          if (p.target !== target) {
            p.target = target;
            this.settled();
          }
          this.navigate(SUMMARY);
          return this.space();
        }
        return this.action("revisit");
      }
      case "process":
        return this.process();
      case "revisit":
        this.restorePlan(p.reports[this.version]);
        this.navigate(3);
        await this.space();
        return;
      case "reveal":
        await revealItemInDir(p.reports[this.version].fits);
        return;
      case "locate": {
        const r = p.reports[this.version],
          path = await open({ filters: fitFilters });
        if (typeof path === "string") {
          await this.task("verify", { path, hash: r.hash });
          r.fits = path;
          this.dirty = true;
        }
        break;
      }
      case "export": {
        const r = p.reports[this.version],
          path = await save({ defaultPath: fileName(r.fits), filters: fitFilters });
        if (path) {
          await this.task("export", { path, source: r.fits, hash: r.hash });
          this.note = "Copie vérifiée · " + path;
        }
        break;
      }
    }
    this.render();
  }
  /** Après un choix du récapitulatif, oublier les annulations devenues sans objet. */
  private settled() {
    this.backup = this.previous = undefined;
    this.group = this.inspecting = 0;
    this.invalidate();
  }
  private confirmGroup() {
    Object.assign(choice(this.p, this.currentGroup()[0]), { confirmed: true, auto: false });
    this.previous = undefined;
    this.invalidate();
    const next = this.groups().findIndex((g) => !choice(this.p, g[0]).confirmed);
    if (next >= 0) this.group = next;
    this.render(true);
  }
  /** De l’import au bilan avec les seuls boutons du récapitulatif. */
  private async smokeSummary(file: string, folder: string, separate: boolean) {
    const press = async (id: string) => {
      const button = this.dialog.querySelector<HTMLButtonElement>(`[data-do="${id}"]`);
      if (!button || button.disabled) throw Error(`Bouton absent ou inactif : ${id}. ${this.note}`);
      button.click();
      do await new Promise((resolve) => setTimeout(resolve, 25));
      while (this.locked);
    };
    // Le dossier arrive comme depuis le Finder, par les événements de la fenêtre.
    const view = getCurrentWebview();
    const drag = async (kind: string, paths: string[]) => {
      await view.emitTo({ kind: "Webview", label: view.label }, "tauri://drag-" + kind, { paths, position: { x: 9, y: 9 } });
      do await new Promise((resolve) => setTimeout(resolve, 25));
      while (this.locked);
    };
    const zone = () => this.dialog.querySelector("[data-drop-text]")?.textContent;
    await drag("enter", [file]);
    if (zone() !== dropLabel([file])) throw Error("Dossier survolé non reconnu.");
    await drag("leave", []);
    if (zone() !== "Dépose ton dossier ici") throw Error("Zone de dépôt non rétablie.");
    await drag("drop", [file]);
    // Passer par les vrais choix de l’import, y compris les assemblages multi-filtres.
    const screen = () => this.step;
    const checkScreen = async () => {
      while (this.picturesLoading) await new Promise((resolve) => setTimeout(resolve, 25));
      const body = this.dialog.querySelector<HTMLElement>(".sk-body")!;
      const button = this.dialog.querySelector<HTMLElement>("footer .primary")?.getBoundingClientRect();
      if (
        body.scrollWidth > body.clientWidth + 1 ||
        (button && (!button.width || button.right > window.innerWidth + 1 || button.bottom > window.innerHeight + 1))
      )
        throw Error(`Écran d’empilement tronqué à l’étape ${screen()}.`);
      for (const photo of body.querySelectorAll<HTMLElement>("[data-photo]")) {
        if (photo.clientWidth && !photo.style.backgroundImage) throw Error(`Aperçu absent à l’étape ${screen()}.`);
      }
    };
    if (screen() === OBJECTS) {
      await checkScreen();
      await press("object:0");
    }
    if (screen() === NIGHTS) {
      await checkScreen();
      if (separate) this.dialog.querySelector<HTMLInputElement>('[data-field="mode:separate"]')!.click();
      await press("afterNights");
    }
    if (screen() === FILTERS) {
      await checkScreen();
      const same = this.dialog.querySelector<HTMLInputElement>('[data-field="same"]');
      if (same && !same.checked) same.click();
      await press("commitPick");
    }
    if (screen() === DARKS) {
      await checkScreen();
      await press("classify");
      if (this.dialog.querySelector('[data-do="toggleDark:0"]')) await press("toggleDark:0");
    }
    if (this.step !== SUMMARY) throw Error("Récapitulatif absent après l’import. " + this.note);
    if (separate && this.p.scope?.mode !== "separate") throw Error("Nuits non séparées.");
    await press("line:settings");
    await press("identify");
    await checkScreen();
    await press("step:" + SUMMARY);
    await checkScreen();
    const go = () => this.dialog.querySelector<HTMLButtonElement>('[data-do="auto"]');
    if (!go()?.disabled) throw Error("Calcul proposé sans dossier de travail.");
    this.p.folder = folder;
    this.render();
    // Une réponse peut faire apparaître la question suivante.
    for (let q; (q = summarize(this.p).questions.find((x) => !x.value)); ) await press(`answer:${q.id}${q.night ? " " + q.night : ""}/0`);
    if (this.dialog.querySelector('[data-do="line:dark"]')) {
      await press("line:dark");
      if (!this.dialog.querySelector(".sk-sheet")) throw Error("Détail de la calibration absent.");
      await press("line:dark");
    }
    const linked = (role: Role) => {
      const ids = choice(this.p, retained(this.p)[0]).links[role];
      return this.p.frames.filter((f) => ids?.includes(f.hash));
    };
    // Dark-flats courts à une autre température : le réglage agit dès la fermeture des Réglages.
    if (ignoredHeat({ dark: [], bias: [], flat: linked("flat"), darkFlat: linked("darkFlat") })) {
      const before = linked("darkFlat").length,
        field = document.querySelector<HTMLInputElement>("#dark-flat-seconds")!,
        settings = field.closest("dialog")!;
      for (const [value, expected] of [
        ["90", before],
        ["0", 0],
        ["", 0],
        ["10", before],
      ] as const) {
        settings.showModal();
        field.value = value;
        field.dispatchEvent(new Event("input"));
        if (value) field.dispatchEvent(new Event("change"));
        await new Promise((resolve) => setTimeout(resolve, 400));
        settings.close();
        await new Promise((resolve) => setTimeout(resolve, 400));
        if (linked("darkFlat").length !== expected || !field.value) throw Error(`Réglage des dark-flats sans effet : « ${value} ».`);
        const warned = /à vérifier.*d’écart de température/.test(this.dialog.querySelector(".sk-part.flat")?.textContent ?? "");
        if (warned !== !linked("flat").length) throw Error("Le récapitulatif ne suit pas le réglage des dark-flats.");
      }
      await press("line:flat");
      if (!/ignoré car une pose aussi courte/.test(this.dialog.querySelector(".sk-sheet")?.textContent ?? ""))
        throw Error("Écart ignoré non expliqué.");
      await press("line:flat");
    }
    while (this.loading) await new Promise((resolve) => setTimeout(resolve, 25));
    const cards = [...this.dialog.querySelectorAll<HTMLElement>(".poses .sk-pile [data-tile]")];
    if (!cards.length || cards.some((x) => !x.style.backgroundImage)) throw Error("Pile de poses incomplète.");
    // Sur une série dont la netteté change, le calcul se fait sans les poses floues.
    if (this.dialog.querySelector('[data-do="sharpOnly"]')) {
      const all = retained(this.p).length;
      await press("sharpOnly");
      const kept = retained(this.p).length;
      await press("softBack");
      if (kept >= all || retained(this.p).length !== all) throw Error("Choix des poses nettes non réversible.");
      await press("sharpOnly");
    }
    // L’écran de calcul doit montrer l’image et la pile, pas seulement un journal.
    const expected = results(this.p).reduce((n, r) => n + r.summary.images, 0);
    const seen = { image: false, joined: 0, lines: 0 };
    const watch = window.setInterval(() => {
      seen.image ||= !!this.dialog.querySelector(".sk-live img.new[src]");
      seen.joined = Math.max(seen.joined, this.dialog.querySelectorAll(".sk-live .lit").length);
      seen.lines = Math.max(seen.lines, this.dialog.querySelectorAll(".sk-live .log div").length);
    }, 40);
    await press("auto").finally(() => window.clearInterval(watch));
    if (!document.hidden && (!seen.image || !seen.joined || !seen.lines)) throw Error("Écran de calcul incomplet. " + JSON.stringify(seen));
    while (this.step === SUMMARY && !this.note) await new Promise((resolve) => setTimeout(resolve, 25));
    if ((this.step as number) !== 6) throw Error("Bilan absent. " + this.note);
    if (this.p.reports.length !== expected) throw Error("Bilan manquant. " + this.failures.join(" "));
  }
  /** Vérifie le bilan autonome dans la vraie fenêtre, après sauvegarde et réouverture. */
  private async smokeReport() {
    const view = this.dialog.querySelector<HTMLElement>(".sk-report");
    const result = view?.querySelector<HTMLImageElement>(".photo img");
    if (!view || !result || view.querySelector("[data-split]")) throw Error("Image du bilan absente.");
    await result.decode();
    const r = this.p.reports[this.version];
    const c = r.comparison;
    const cta = this.dialog.querySelector<HTMLElement>('footer [data-do="process"]')!.getBoundingClientRect();
    if (
      result.src !== c.after ||
      !result.clientWidth ||
      view.scrollWidth > view.clientWidth + 1 ||
      !cta.width ||
      cta.bottom > innerHeight + 1 ||
      cta.right > innerWidth + 1
    )
      throw Error("Résultat ou bouton du bilan tronqué.");
    const sections = ["full", "more", "sky", "stars"];
    if (c.trail) sections.push("trail");
    if (r.preparation.asides?.length) sections.push("aside");
    if (this.p.reports.length > 1) sections.push("versions");
    for (const id of sections) {
      view.querySelector<HTMLButtonElement>(`[data-do="bilan:${id}"]`)?.click();
      const panel = this.dialog.querySelector<HTMLDialogElement>(".sk-report-panel[open]");
      if (panel?.dataset.panel !== id) throw Error("Détail indisponible · " + id);
      if (id === "stars") {
        const sector = panel.querySelector("select")!;
        sector.value = "4";
        sector.dispatchEvent(new Event("change", { bubbles: true }));
        if (panel.querySelector("img")?.src !== c.stars[4].after) throw Error("Secteur non actualisé.");
      }
      await Promise.all([...panel.querySelectorAll("img")].map((x) => x.decode()));
      panel.querySelector<HTMLButtonElement>('[data-do="closePanel"]')!.click();
      if (panel.open || !this.dialog.open) throw Error("Fermeture du détail impossible.");
    }
  }
  /** Scénario HP_UI_STACK=review, sur une série avec traînée, darks et deux lots de flats exclus. */
  private async smokeReview() {
    const all = selected(this.p);
    const index = all.findIndex((f) => f.metrics?.trail);
    if (index < 0 || !discardedFlats(this.p).length || issueGroups(this.p).length)
      throw Error("Jeu de contrôle incomplet ou question inutile sur les flats.");
    await this.action("inspect:" + index);
    if (this.dialog.querySelectorAll(".sk-frame .edge").length !== 2) throw Error("Traînée mal repérée.");
    await this.action("trace");
    const crops = [...this.dialog.querySelectorAll<HTMLImageElement>(".sk-trace img")];
    await Promise.all(crops.map((x) => x.decode()));
    if (crops.length !== 3) throw Error("Extraits de la traînée absents.");
    await this.action("toggle");
    const next = this.dialog.querySelector<HTMLButtonElement>("footer .primary");
    if (next?.dataset.do !== "step:3" || next.disabled || !next.textContent?.includes("Vérifier les associations"))
      throw Error("Bouton de poursuite perdu après le tri.");
    next.click();
    if (this.step !== 3) throw Error("Associations inaccessibles.");
    await this.action("step:2");
    if (retained(this.p).length !== all.length - 1 || !this.p.excluded.includes(all[index].hash)) throw Error("Tri perdu au retour.");
    await this.action("step:7");
    if (!this.dialog.querySelector("footer .primary")?.textContent?.includes(String(all.length - 1)))
      throw Error("Décompte du récapitulatif incorrect.");
  }

  private async smokeComparison(detail: boolean) {
    const box = this.dialog.querySelector<HTMLElement>(".sk-compare")!;
    const split = box.querySelector<HTMLElement>(".split")!;
    if (detail && !this.pair?.detail) throw Error("Détail de calibration absent.");
    await Promise.all([...box.querySelectorAll("img")].map((x) => x.decode()));
    split.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true }));
    if (split.getAttribute("aria-valuenow") !== "100") throw Error("Séparation immobile.");
    split.dispatchEvent(new KeyboardEvent("keydown", { key: "c", bubbles: true }));
    if (!split.hidden) throw Error("Comparaison toujours active.");
    box.querySelector<HTMLButtonElement>("[data-comparison]")!.click();
    box.querySelector<HTMLButtonElement>("button[data-scale=native]")!.click();
    if (split.hidden || !box.querySelector("[data-viewport][data-scale=native]")) throw Error("Zoom natif absent.");
    if (detail) await this.action("line:calibration");
  }

  async smoke(file: string, folder: string, separate: boolean, auto = false, review = false) {
    this.testing = true;
    this.library = [];
    this.recent = [];
    document.querySelector<HTMLButtonElement>("[data-stack-start]")?.click();
    if (!this.dialog.open) throw Error("Entrée de l’empilement absente de l’accueil.");
    const pictures = [...this.dialog.querySelectorAll<HTMLImageElement>(".sk-hero img")];
    await Promise.all(pictures.map((x) => x.decode()));
    if (pictures.length !== 2 || this.pending) throw Error("Accueil de l’empilement incomplet.");
    if (file.endsWith(".json")) await this.openReport(file);
    else if (auto) await this.smokeSummary(file, folder, separate);
    else {
      this.p.folder = folder;
      await this.scan([file]);
      // Le parcours par étapes est contrôlé sans le tri proposé.
      setTriage(this.p, false);
      const all = selected(this.p);
      if (all.length < 2) throw Error("Inventaire vide");
      this.navigate(1);
      if (review) {
        const pick = pickFor(this.p, all);
        pick.confirmed = true;
        applyPick(this.p, pick);
        await this.smokeReview();
      }
      await this.action("inspect:0");
      if (!this.thumb) throw Error("Aperçu absent");
      recipe(this.p).nights = separate ? "separate" : "together";
      this.navigate(3);
      for (const g of this.groups()) {
        const lots = candidates(this.p, g[0], "dark").filter((x) => !x.errors.length);
        const { links } = choice(this.p, g[0]);
        if (lots.length === 1) links.dark = lots[0].frames.map((x) => x.hash);
        if (links.dark?.length && (!links.flat?.length || links.darkFlat?.length)) links.bias = [];
        this.confirmGroup();
      }
      await this.action("calibration");
      if (review) await this.smokeComparison(true);
      await this.prepare();
      await this.overlay();
      if (review) await this.smokeComparison(false);
      this.navigate(5);
      await this.run();
    }
    const r = this.p.reports[this.version];
    if (separate && (this.p.reports.length < 2 || this.version !== 0 || reportNights(r).length !== 1))
      throw Error("La première nuit sélectionnée n’est pas affichée.");
    const input = stackInput(r);
    for (const invalid of [{ hash: "0".repeat(64) }, { poses: input.poses + 1 }]) {
      let rejected = false;
      try {
        await invoke("open_image", { path: r.fits, stackInput: { ...input, ...invalid } });
      } catch (error) {
        rejected = String(error).includes("bilan");
      }
      if (!rejected) throw Error("Le FITS et le bilan incohérents ont été acceptés.");
    }
    // Clic direct depuis le bilan, avant toute sauvegarde ou réouverture.
    const button = this.dialog.querySelector<HTMLButtonElement>('footer [data-do="process"]');
    if (!button || button.disabled) throw Error("Action de traitement absente.");
    button.click();
    while (this.locked) await new Promise((resolve) => setTimeout(resolve, 25));
    if (this.dialog.open || this.origin()?.hash !== r.hash || this.origin()?.project !== null)
      throw Error("Passage au traitement interrompu. " + this.note);
    this.showOrigin();
    if (this.step !== 6) throw Error("Retour au bilan indisponible.");
    const path = await join(folder, "Projet.hpstack");
    await this.saveProject(false, path);
    if (this.origin()?.project !== path) throw Error("Lien vers le projet non enregistré.");
    const selection = () =>
      JSON.stringify([this.p.scope?.mode, this.p.scope?.hashes, this.p.inferredDarks, this.p.target, this.p.excluded]);
    const before = selection();
    this.replace(emptyProject(), null);
    await this.load(path);
    if (selection() !== before) throw Error("Sélection perdue à la réouverture.");
    await this.smokeReport();
    if (!this.dialog.querySelector("img") || this.p.reports[this.version]?.path !== r.path) throw Error("Bilan non restauré");
    // Un traitement ouvert et non enregistré doit pouvoir rester intact.
    const pending = this.action("process");
    const warning = document.querySelector<HTMLDialogElement>("#unsaved-dialog");
    if (!warning?.open) throw Error("Remplacement sans avertissement.");
    warning.querySelector<HTMLButtonElement>('button[value="cancel"]')!.click();
    await pending;
    if (!this.dialog.open || this.origin()?.hash !== r.hash) throw Error("Annulation du transfert ignorée.");
    await this.action("step:0");
    await this.action("unlink");
    if (this.origin()) throw Error("Lien non retiré.");
    await this.action("reattach");
    if (this.origin()?.hash !== r.hash) throw Error("Lien non rétabli.");
    this.dialog.close();
    return {
      path,
      hash: r.hash,
      fits: r.fits,
      poses: r.preparation.frames.length,
      seconds: r.preparation.seconds,
      masters: r.preparation.masters.length,
      nights: reportNights(r),
      outputs: this.p.reports.map((report) => ({ nights: reportNights(report), hash: report.hash })),
      direct: true,
      cancellation: true,
      issues: this.p.issues.length,
      bounds: r.preparation.bounds,
    };
  }
}
