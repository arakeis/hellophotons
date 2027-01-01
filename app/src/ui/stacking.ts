import { compactPlan, compactProject, restorePlan, restoreSpectra } from "./stack-spectra.ts";
import { stackCheck as check } from "./stack-controls.ts";
import { gainActions, gainOptions, gainSheet, type GainStage } from "./stack-gain";
import { FilterForm } from "./filter-form.ts";
import { isPersonal, sameFilterChoice, validFilterChoice } from "./filter-model.ts";
import { st, sh, errorText, reasonText, reasonDetail, nightDate, nightTitle, stackCount, stackNumber, filterLabel } from "../i18n/stack-messages.ts";
import { catalogueObjectLabel } from "../wiki/sky-names.ts";
import { native, display, sessionLanguage, t } from "../i18n/session.ts";
import { nativeInvokeOptions } from "../i18n/native.ts";
import { parseDecimal } from "../i18n/format.ts";
import { locales } from "../i18n/language.ts";
import { Channel } from "@tauri-apps/api/core";
import { invoke } from "../i18n/ipc.ts";
import { SaveRequests, confirmChanges, whenIdle } from "./project-commands.ts";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { join } from "@tauri-apps/api/path";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { escapeHtml, termButton } from "../wiki/terms";
import { scienceButton } from "../wiki/science/topics.ts";
import { openWiki } from "../wiki/ui";
import {
  activeReport,
  approveGain,
  clearDark,
  gainMatches,
  bindFrameFilters,
  reportFilterChoice,
  handoffFilterChoice,
  originIndex,
  reportLights,
  reportNights,
  stackInput,
  lots,
  temperatures,
  batches,
  calibration,
  calibrationName,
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
  compatibilityLabel,
  issueKind,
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
  assignFilter,
  hours,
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
import { Live, liveHtml, Progress, progressEvent, stages, type Message, type View } from "./stack-live";
import { ScanScreen, type ScanPreview } from "./stack-scan";
import {
  dropLabel,
  dropped,
  homeHtml,
  libraryPath,
  libraryWarning,
  placesHtml,
  recentHtml,
  recents,
  remembered,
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
import "./stack-calibration.css";
import { calibrationEditor, calibrationPath } from "./stack-calibration-view.ts";
import { addCalibrationFrames, calibrationGroups, calibrationImages, declareFlatFilter, recalibrationOptions, recalibrationReview,
  reportCalibrationProject, scopedGroups, selectRecalibration } from "./stack-recalibration.ts";

type Change = { path: string; hash: string; cards: [string, string, string][] };
type Preview = { plan: Plan; prep: Prep };
const steps = [
  st("stack.workflow.importImages"),
  st("stack.workflow.checkFiles"),
  st("stack.workflow.examineLights"),
  st("stack.workflow.linkCalibrationFrames"),
  st("stack.workflow.alignTheStars"),
  st("stack.workflow.prepareToStack"),
  native.stage("report", "Bilan"),
];
/** Opérations que le moteur sait arrêter au prochain point de contrôle. */
const cancellable = (op: string) => ["scan", "prepare", "run", "calibration", "alignment"].includes(op);
/** Écran d’accueil d’un inventaire : une seule validation, sans les étapes. */
const SUMMARY = 7, OBJECTS = 8, NIGHTS = 9, FILTERS = 10, DARKS = 11, CALIBRATION = 12;
const zones = [st("stack.workflow.centre"), st("stack.workflow.topLeft"), st("stack.workflow.topRight"), st("stack.workflow.bottomLeft"), st("stack.workflow.bottomRight")];
const e = (v: unknown) => escapeHtml(String(v ?? ""));
const fmt = (n: number, d = 2) => (Number.isFinite(n) ? n.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: d, ...(d === 20 ? { useGrouping: false } : {}) }) : "—");
const size = (n: number | null) => (n == null ? st("stack.workflow.unavailable") : n < 1e9 ? fmt(n / 1e6) + st("stack.report.megabytes") : fmt(n / 1e9) + st("stack.report.gigabytes"));
const stackCache = (folder: string, token: string | null = null) =>
  invoke<{ bytes: number; token: string; released: number }>("stack_cache", { folder, token });
const cacheSize = (bytes: number) => bytes < 100_000
  ? bytes.toLocaleString(locales[sessionLanguage], { style: "unit", unit: "byte", unitDisplay: "short" })
  : size(bytes);
const duration = (n: number) =>
  [
    n >= 3600 ? Math.floor(n / 3600) + st("stack.workflow.h") : "",
    n % 3600 >= 60 ? Math.floor((n % 3600) / 60) + st("stack.workflow.min") : "",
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
const select = (field: string, title: string, opts: [string, string][], value: string, disabled = false) =>
  `<label>${e(title)}<select data-field="${e(field)}" ${disabled ? "disabled" : ""}>${opts.map(([k, v]) => `<option value="${e(k)}" ${value === k ? "selected" : ""}>${e(v)}</option>`).join("")}</select></label>`;
const list = (field: string, title: string, items: string[], i: number) =>
  select(
    field,
    title,
    items.map((v, k) => [String(k), v]),
    String(i),
  );
const img = (url: string, alt: string) =>
  /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(url) ? `<img src="${url}" alt="${e(alt)}">` : st("stack.report.previewUnavailable");
const heading = (title: string, text: string) =>
  `<div class="head"><h1>${e(title)}</h1><p>${e(text)}</p></div>`;
const compare = (pair: CalibrationView) => {
  const d = pair.detail;
  if (!d && pair.before === pair.after)
    return img(pair.before, st("stack.workflow.preview")) + `<p>${sh("stack.workflow.noDifferenceVisibleAtThisScale")}</p>`;
  const layer = (images: Pair, side: "before" | "after", cls: string) =>
    `<div class="layer ${side} ${cls}">${img(images[side], side === "before" ? st("stack.workflow.before") : st("stack.workflow.after"))}</div>`;
  const scale = (mode: string, text: string) =>
    `<button data-scale="${mode}" aria-pressed="${mode === (d ? "zoom" : "fit")}">${text}</button>`;
  return `<div class="sk-compare" data-comparator ${d ? "data-detail" : ""}>
    <div data-viewport data-scale="${d ? "zoom" : "fit"}">
    ${layer(pair,"after","field")}${layer(pair,"before","field")}
    ${d ? layer(d,"after","detail") + layer(d,"before","detail") : ""}${divider()}</div>
    <div class="sk-line"><button data-comparison aria-pressed="true" title="${sh("stack.home.cKey")}">${sh("stack.home.beforeAfter")}</button>
    ${scale("fit",st("stack.workflow.fit"))}${scale("native", display.percent(1))}${d ? scale("zoom", display.percent(6)) : ""}</div></div>`;
};
const allLights = (plan: Plan) => plan.groups.flatMap((g) => g.lights);
const desc = (f: Frame) =>
  st("stack.workflow.captureDetails", { night: nightDate(f.night), filter: filterLabel(f.filter) || st("stack.calibration.unknownFilter"), exposure: fmt(f.exposure), gain: String(f.gain ?? "?"), offset: String(f.offset ?? "?") });
const physical = (f: Frame) =>
  st("stack.workflow.sensorDetails", { camera: f.camera || st("stack.calibration.unknownCamera"), width: f.width, height: f.height, colour: f.bayer || (f.channels === 3 ? st("stack.pile.rgb") : st("stack.pile.mono")), bin: f.bin.join("×"), temperature: f.temp == null ? "?" : fmt(f.temp, 20), focalLength: String(f.focal ?? "?") });
const fitFilters = [{ name: st("stack.workflow.fitsImages"), extensions: ["fit", "fits", "fts"] }];
const acquisitionFilters = [{ name: st("stack.workflow.acquisitionImages"), extensions: [...fitFilters[0].extensions, "xisf"] }];
function chooseInputs(kind: "files" | "folders" | "library") {
  return open({ multiple: true, directory: kind !== "files", filters: kind === "files" ? acquisitionFilters : [] });
}
const projectFilters = [{ name: st("stack.workflow.stackingProject"), extensions: ["hpstack"] }];
const savedFilters = [{ name: st("stack.workflow.stackingProjectOrReport"), extensions: ["hpstack", "json"] }];
const reportFilters = [{ name: st("stack.workflow.hellophotonsReport"), extensions: ["json"] }];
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
    !r.plan || !restorePlan(r.plan) ||
    !/^[a-f0-9]{64}$/.test(r.hash) ||
    !r.path ||
    !r.fits ||
    !r.comparison?.after ||
    r.plan?.groups.some(g => g.calibration.darkGainOverride &&
      !gainMatches(g.calibration.darkGainOverride, g.lights, g.calibration.dark)) ||
    r.plan?.groups.some(g => [...g.lights, ...roles.flatMap(k => g.calibration[k])].some(f => f.filterChoice && !validFilterChoice(f.filterChoice))) ||
    !r.preparation?.frames.length ||
    allLights(r.plan).length !== r.preparation.frames.length
  )
    throw Error(st("stack.workflow.incompleteReport"));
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
    throw Error(st("stack.workflow.incompleteProject"));
  if (!restoreSpectra(p, Object.values(p.filterChoices ?? {}))) throw Error(st("stack.workflow.incompleteProject"));
  if (p.filterChoices && (typeof p.filterChoices !== "object" || Array.isArray(p.filterChoices) || Object.values(p.filterChoices).some(c => !validFilterChoice(c))))
    throw Error(st("stack.workflow.incompleteProject"));
  bindFrameFilters(p);
  p.reports.forEach(validateReport);
  if (p.scope && (!Array.isArray(p.scope.hashes) || !["one","separate","together"].includes(p.scope.mode)))
    throw Error(st("stack.workflow.unreadableExposureSelection"));
  if (!selected(p).length) p.target = seriesKeys(p).find((key) => selected({ ...p, target: key }).length) ?? mainTarget(p);
}

export class Stacking {
  private dialog = document.querySelector<HTMLDialogElement>("#stacking")!;
  private p = emptyProject();
  private filterForm = new FilterForm();
  private path: string | null = null;
  private library = paths("hp.stack.library");
  private unavailable = new Set<string>();
  private libraryCheck = 0;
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
  private recalibration?: { project: StackProject; dirty: boolean; prepared: Preview[]; version: number; source: Report; scope: number };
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
  private noteDetail = "";
  private openLine = "";
  private gainStage: GainStage = "offer";
  private gainPending = "";
  private dirty = false;
  private testing = false;
  /** Réglage saisi pendant un contrôle, sans toucher à celui de la personne. */
  private trial: string | null = null;
  private locked = false;
  private activeActions = 0;
  private saves = new SaveRequests(
    () => this.locked || this.activeActions > 0,
    async asNew => {
      if (this.blank) return false;
      let saved = false;
      await this.guard(async () => { saved = await this.saveProject(asNew); });
      return saved;
    },
    () => {
      const stop = this.dialog.querySelector('[data-do="stop"]');
      if (!stop) return;
      const notice = document.createElement("small");
      notice.setAttribute("role", "status");
      notice.textContent = t("ui.app.savePending");
      stop.before(notice);
    },
  );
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
    const saved = this.testing ? this.trial : localStorage.getItem("hp.stack.darkFlatSeconds");
    return darkFlatLimit(saved, "en") ?? DARK_FLAT_SECONDS;
  }
  /** Les propositions affichées datent d’avant le dernier changement de réglage. */
  private get outdated() {
    return limits.darkFlatSeconds !== this.shortDarkFlat;
  }
  /** Un calcul ou une lecture est en cours. */
  get working() {
    return this.locked || this.activeActions > 0 || !!this.saves.current;
  }
  get visible() {
    return this.dialog.open;
  }
  requestSave(asNew = false): Promise<boolean> {
    if (!this.locked && this.blank) return Promise.resolve(false);
    return this.saves.request(asNew);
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
    const clear = document.querySelector<HTMLButtonElement>("#stack-cache")!;
    const feedback = document.querySelector<HTMLElement>("#stack-cache-status")!;
    clear.textContent = st("stack.cache.open");
    clear.onclick = async () => {
      clear.disabled = true;
      feedback.textContent = "";
      try {
        const folder = await open({ directory: true, title: st("stack.cache.choose"),
          defaultPath: this.p.folder || localStorage.getItem("hp.stack.folder") || undefined });
        if (!folder) return;
        feedback.textContent = st("stack.cache.measuring");
        const info = await stackCache(folder);
        feedback.textContent = info.bytes ? "" : st("stack.cache.empty", { folder });
        if (!info.bytes || !await confirm(st("stack.cache.confirm", { size: cacheSize(info.bytes), folder }), {
          title: st("stack.cache.open"), okLabel: st("stack.cache.release"), cancelLabel: st("stack.cache.cancel"),
        })) return;
        feedback.textContent = st("stack.cache.clearing");
        const result = await stackCache(folder, info.token);
        feedback.textContent = st("stack.cache.done", { size: cacheSize(result.released), folder });
        if (this.p.folder === folder && this.visible) await this.space();
      } catch (error) {
        feedback.textContent = errorText(error);
      } finally {
        clear.disabled = false;
      }
    };
    const short = document.querySelector<HTMLInputElement>("#dark-flat-seconds")!;
    const status = document.querySelector("#dark-flat-status")!;
    limits.darkFlatSeconds = this.shortDarkFlat;
    short.type = "text";
    short.inputMode = "decimal";
    const shortValue = () => display.number(this.shortDarkFlat, { useGrouping: false, maximumFractionDigits: 20 });
    short.value = shortValue();
    short.oninput = () => short.setAttribute("aria-invalid", String(darkFlatLimit(short.value) === undefined));
    // Une saisie en cours passe par des valeurs non voulues : « 90 » commence par « 9 ».
    short.onchange = () => {
      const n = darkFlatLimit(short.value);
      if (n !== undefined && this.testing) this.trial = String(n);
      else if (n !== undefined) localStorage.setItem("hp.stack.darkFlatSeconds", String(n));
      status.textContent =
        n === undefined ? st("stack.workflow.chooseADurationBetween0And60", { limit: this.shortDarkFlat.toLocaleString(locales[sessionLanguage]) }) : "";
      short.value = shortValue();
      short.removeAttribute("aria-invalid");
    };
    short.closest("dialog")!.addEventListener("close", () => {
      // Échap peut fermer la fenêtre sans quitter le champ.
      if (short.value !== shortValue()) short.onchange!(new Event("change"));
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
      else if (this.recalibration) this.cancelCalibration();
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
        if (!ev.repeat) void this.requestSave(ev.shiftKey);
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
    else {
      if (this.step === 0) void this.checkLibrary();
      if (this.p.folder) void this.space();
    }
  }
  async startFromWelcome(kind: "files" | "folders") {
    const items = await chooseInputs(kind);
    if (!items?.length || this.visible || this.working) return;
    this.show();
    await this.guard(async () => {
      // Ici on commence une série. Seul l’import dans le projet courant ajoute des poses.
      if (!(await this.canReplace())) return;
      this.replace(emptyProject(), null);
      await this.scan(items);
    });
  }
  async openSavedProject(path: string) {
    if (this.working) return;
    this.show();
    await this.guard(() => this.load(path));
  }
  /** Fichiers glissés depuis le système. Hors de l’import, ils sont ignorés. */
  private dropping(kind: "enter" | "over" | "leave" | "drop", paths: string[] = []) {
    if (kind === "over") return;
    const open = this.dialog.open && !this.locked && (this.step === 0 || this.step === SUMMARY);
    const text = this.dialog.querySelector("[data-drop-text]");
    const over = open && kind === "enter" && paths.length > 0;
    this.dialog.classList.toggle("sk-over", over);
    this.dialog.dataset.drop = over ? dropLabel(paths) : "";
    if (text) text.textContent = over ? dropLabel(paths) : st("stack.home.dropYourFolderHere");
    if (over) this.dialog.querySelector(".sk-drop")?.scrollIntoView({ block: "nearest" });
    if (!open || kind !== "drop" || !paths.length) return;
    const { open: file, add } = dropped(paths);
    void this.guard(async () => {
      if (file) return this.load(file);
      if (!add.length) throw Error(st("stack.workflow.dropOneProjectOrReportAtA"));
      return this.scan(add);
    });
  }
  /** Compléter l’accueil sans le redessiner : dossier habituel, projets récents. */
  private async refreshHome() {
    // Un disque lent ne retient que sa propre carte.
    const fill = () => this.fillHome();
    fill();
    await Promise.allSettled([
      this.checkLibrary(),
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
    const accessible = this.library.filter(dir => !this.unavailable.has(dir));
    return placesHtml({
      folder: this.p.folder || this.lost,
      free: this.free == null ? "" : size(this.free),
      reachable: !!this.p.folder && this.reachable,
      library: this.library,
      unavailable: this.unavailable,
      known: this.p.frames.filter(f => f.library && !f.missing && accessible.some(dir => within(f.path, dir))).length,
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
  async canQuit(choose: () => Promise<string>): Promise<boolean> {
    const saving = this.saves.current;
    if (this.locked && cancellable(this.running) && !this.cancelled) {
      this.show();
      if (!await this.stop()) return false;
    }
    if (saving && !await saving) return false;
    // Le bilan et l’état modifié sont mis à jour après le retour de stack_task.
    await whenIdle(() => this.working);
    if (!this.dirty && !this.recalibration) return true;
    if (!this.visible) this.show();
    return confirmChanges(choose, () => this.requestSave());
  }
  private async canReplace() {
    if (this.saves.current) return false;
    if (!this.dirty) return true;
    return await confirm(st("stack.workflow.changesToTheStackingProjectHaveNot"), {
      title: st("stack.workflow.leaveThisProject"),
      okLabel: st("stack.workflow.discardChanges"),
      cancelLabel: st("stack.workflow.returnToTheProject"),
      kind: "warning",
    });
  }
  private async guard(fn: () => Promise<unknown>) {
    this.note = this.noteDetail = "";
    this.activeActions++;
    try {
      await fn();
    } catch (err) {
      // Une autre opération a pris la main : ne pas effacer son avancement.
      if (this.locked) return;
      const error = err instanceof Error ? { text: err.message, detail: "" } : native.error(err);
      this.note = error.text;
      this.noteDetail = error.detail ?? "";
      this.render();
    } finally {
      this.activeActions--;
    }
  }
  private remember(path: string) {
    const inside = path.toLowerCase().endsWith(".hpstack") ? this.p.reports.map((r) => r.path) : [];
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
  private async stop(): Promise<boolean> {
    if (
      !this.locked ||
      !(await confirm(
        this.running === "scan"
          ? st("stack.workflow.imagesAlreadyReadWillBeDiscarded")
          : st("stack.workflow.keepTheWorkingFilesAndStopAt"), {
        title: this.running === "scan" ? st("stack.workflow.stopReading") : st("stack.workflow.stopStacking"),
        okLabel: st("stack.workflow.stop"),
        cancelLabel: st("stack.workflow.continue"),
      }))
    )
      return false;
    // L’opération peut avoir fini pendant la confirmation.
    if (!this.locked || !cancellable(this.running)) return true;
    this.cancelled = true;
    await invoke("stack_cancel");
    const btn = this.dialog.querySelector<HTMLButtonElement>('[data-do="stop"]');
    if (btn) {
      btn.disabled = true;
      btn.textContent = st("stack.workflow.stopping");
    }
    return true;
  }
  private async task<T>(op: string, args: object = {}): Promise<T> {
    if (this.locked) throw Error(st("stack.workflow.anOperationIsAlreadyInProgress"));
    this.locked = true;
    this.cancelled = false;
    this.running = op;
    const channel = new Channel<Message | { view: View } | { scanPreview: ScanPreview }>();
    const start = performance.now();
    const overlay = document.createElement("section");
    overlay.className = "sk-wait";
    // Un calcul complet a son propre écran : la pile, l’aperçu et le journal.
    const plan = op === "run" || op === "prepare" ? (args as { plan: Plan }).plan : undefined;
    const poses = plan ? allLights(plan) : [];
    const live =
      plan &&
      new Progress(poses.map((f) => fileName(f.path)), start, { rejecting: plan.settings.reject !== "none", partial: op === "prepare", hashes: poses.map((f) => f.hash) });
    this.shown = sampled(poses.length).map((i) => poses[i]);
    const scanning = op === "scan";
    const scanScreen = scanning ? new ScanScreen(overlay, {
      caption: this.caption(),
      libraryOnly: "paths" in args && !(args.paths as string[]).length,
      hasLibrary: "library" in args && !!(args.library as string[]).length,
    }, start, duration) : undefined;
    if (scanning) overlay.classList.add("sk-full");
    else if (plan) {
      overlay.classList.add("sk-full");
      overlay.innerHTML = liveHtml({
        hashes: poses.map((f) => f.hash),
        tiles: this.tiles,
        subtitle: [poses[0].object || st("stack.home.unknownTarget"), this.turn, shots(poses), hours(seconds(poses))].filter(Boolean).join(" · "),
        steps: op === "run" ? 4 : 2,
        term: (label, id) => id ? termButton(label, id, true) : e(label),
      });
    } else
      overlay.innerHTML = `<article><small>${e(this.caption())}</small><h2 role="status">${sh("stack.workflow.operationInProgress")}</h2><progress></progress><p></p><small></small><details><summary>${sh("stack.progress.processingLog")}</summary><pre></pre></details>${cancellable(op) ? h("stop", st("stack.home.stop")) : ""}</article>`;
    const active = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.do : undefined;
    const content = [this.dialog.querySelector<HTMLElement>(".sk-layout")!];
    this.dialog.append(overlay);
    for (const el of content) el.inert = true;
    if (plan) void this.loadTiles();
    const channels = poses[0]?.bayer ? 3 : (poses[0]?.channels ?? 1);
    const screen = live && new Live(overlay, live, channels, size);
    overlay.querySelector<HTMLElement>(".title")?.focus();
    let last = "",
      since = start;
    channel.onmessage = (event) => {
      if ("scanPreview" in event) {
        scanScreen?.show(event.scanPreview);
        return;
      }
      if (scanScreen) {
        if (!("view" in event)) scanScreen.receive(event, performance.now());
        return;
      }
      if (live) {
        if ("view" in event) live.show(event.view);
        else live.receive(event, performance.now(), Date.now());
        screen!.update();
        return;
      }
      if ("view" in event) return;
      const { n, total, free } = event;
      const { code, name: phase, text, detail } = progressEvent(event);
      const stage = code ?? event.stage;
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
      const left = () => duration(Math.round(((now - since) * (total - n)) / n / 1000));
      const name = stages[stage]?.name ?? phase;
      overlay.querySelector("h2")!.textContent = name + (total ? ` · ${stackNumber(n)} / ${stackNumber(total)}` : "");
      overlay.querySelector("p")!.textContent = text;
      overlay.querySelector("p + small")!.textContent =
        st("stack.workflow.taskElapsed", { elapsed: duration(Math.round((now - start) / 1000)), remaining: n && total ? st("stack.workflow.timeLeftForThisOperation") + left() : st("stack.workflow.estimatingTimeLeft"), space: free == null ? "" : st("stack.workflow.spaceSuffix") + size(free) });
      const log = overlay.querySelector("pre")!;
      log.append(`${display.time(Date.now())}  ${name}  ${n}/${total}  ${text}${detail ? " · " + detail : ""}\n`);
      log.scrollTop = log.scrollHeight;
    };
    try {
      const data = await invoke<T>("stack_task", { request: { op, ...args }, progress: channel }, nativeInvokeOptions);
      if (this.cancelled && op !== "run") throw Error(st("stack.workflow.operationStopped"));
      return data;
    } catch (error) {
      if (this.cancelled && op === "scan") throw Error(st("stack.workflow.readingStoppedNoNewImagesWereImported"));
      throw error;
    } finally {
      if (["prepare", "run", "calibration"].includes(op))
        await this.masters().catch(() => {
          this.note = st("stack.workflow.theMastersFolderCouldNotBeRemembered");
        });
      screen?.close();
      scanScreen?.close();
      this.shown = [];
      this.locked = false;
      for (const el of content) el.inert = false;
      overlay.remove();
      if (active) this.refocus(active);
    }
  }
  private caption() {
    const report = this.step === 6 && this.p.reports[this.version];
    const aligned = this.step === 4 || this.step === 5 ? this.prepared.flatMap((x) => allLights(x.plan)) : [];
    const keep = report ? reportLights(report) : aligned.length ? aligned : retained(this.p);
    return keep.length ? targetName(keep[0]) + " · " + label(keep) : st("stack.progress.trackStacking");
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
    else if (this.step === 0) void this.checkLibrary();
  }
  /** Au clavier, reprendre au début du nouvel écran. */
  private focusStart() {
    const target = this.dialog.querySelector<HTMLElement>(this.first ? ".sk-drop .primary" : "h1");
    if (target?.tagName === "H1") target.tabIndex = -1;
    target?.focus({ preventScroll: true });
  }
  private suggest() {
    limits.darkFlatSeconds = this.shortDarkFlat;
    const approved = Object.values(this.p.choices).filter(c => c.darkGainOverride);
    if (suggestSeries(this.p)) this.invalidate();
    if (approved.some(c => !c.darkGainOverride)) this.note = st("stack.gain.changed");
  }
  private setLibrary(folders: string[]) {
    this.libraryCheck++;
    this.library = unique(folders);
    this.unavailable = new Set(this.library.filter(path => this.unavailable.has(path)));
    if (!this.testing) localStorage.setItem("hp.stack.library", JSON.stringify(this.library));
  }
  /** Ne lire aucune image ici. Chaque volume peut répondre à son rythme. */
  private async checkLibrary() {
    const check = ++this.libraryCheck;
    await Promise.all(this.library.map(async (folder, i) => {
      const readable = await invoke<boolean>("stack_folder", { folder, readable: true }).catch(() => false);
      if (check !== this.libraryCheck || this.unavailable.has(folder) === !readable) return;
      if (readable) this.unavailable.delete(folder);
      else this.unavailable.add(folder);
      if (this.first) this.fillHome();
      else if (this.step === 0) {
        // Garder les détails ouverts et le focus sur le bouton de la ligne.
        const status = this.dialog.querySelector("[data-library-warning]");
        if (status) status.textContent = libraryWarning(this.library, this.unavailable);
        const row = this.dialog.querySelector(`[data-library-path="${i}"]`);
        if (row) row.innerHTML = libraryPath(folder, this.unavailable);
      }
    }));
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
    // L’inventaire est plus récent qu’une réponse tardive de l’accueil.
    this.libraryCheck++;
    this.unavailable = new Set(this.library.filter(path => issues.some(issue => issue.path === path)));
    const p = this.p,
      own = () => p.frames.filter((f) => !f.library),
      // Un fichier absent puis retrouvé compte comme une trouvaille.
      known = new Set(own().flatMap((f) => (f.missing ? [] : [f.hash])));
    p.paths = inputs;
    delete p.scope;
    this.pick = undefined;
    const previous = new Set(p.frames.map(f => f.hash));
    const fresh = new Set(frames.filter(f => !previous.has(f.hash)).map(f => f.hash));
    merge(p, frames, issues);
    bindFrameFilters(p, fresh);
    validateProject(p);
    this.selectedIds.clear();
    this.invalidate();
    this.group = this.inspecting = 0;
    this.backup = undefined;
    // Les calibrations de la bibliothèque ne comptent pas comme des images trouvées.
    const found = own();
    if (inputs.length && !found.some((f) => !known.has(f.hash)) && (add.length || !found.length))
      this.note = st("stack.workflow.stackingReadsFitsFitAndFtsFiles", { result: found.length ? st("stack.workflow.noNewFitsImagesInThisSelection") : st("stack.workflow.noFitsImagesFound") });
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
      void this.checkLibrary();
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
      !!this.recalibration,
    ];
    if (!available[this.step]) this.step = this.step === 3 && chosen ? 2 : 0;
    const active = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.do : undefined;
    const title = document.activeElement?.matches("#stacking h1");
    const top = reset ? 0 : (this.dialog.querySelector(".sk-body, .sk-start")?.scrollTop ?? 0);
    const summaries = this.step === SUMMARY ? results(p) : undefined;
    const body = [
      () => this.home(),
      () => this.identify(),
      () => this.review(),
      () => this.graph(),
      () => this.alignment(),
      () => this.integration(),
      () => reportHtml(this.reportView(), `<div class="sc-editor">${calibrationPath(reportCalibrationProject(p.reports[this.version]), p.reports[this.version], this.tiles, -1, false)}</div>`),
      () => this.summary(summaries!),
      () => objectHtml(objects(p)),
      () => nightsHtml(this.pick!),
      () => filtersHtml(this.pick!),
      () => darkHtml(this.darkLot!, this.darkIds),
      () => calibrationEditor(p, this.recalibration!.source, this.recalibration!.version, this.tiles, this.recalibration!.scope),
    ][this.step]();
    if (this.first) {
      this.visibleTiles = [];
      this.dialog.innerHTML = `<div class="sk-layout sk-first">
        <header><strong>${sh("stack.progress.trackStacking")}</strong>${scienceButton("empilement")}<span>${e(this.path ? fileName(this.path) : "")}</span><div class="sk-line">
        ${this.blank ? "" : h("new", st("stack.workflow.new")) + h("save", st("stack.workflow.save"))}${p.reports.length ? h("versions", st("stack.workflow.viewReport")) : ""}${h("load", st("stack.workflow.openAProject"))}${h("wiki", st("stack.workflow.miniWiki"))}${h("close", st("stack.home.close"))}</div></header>
        <main>${body}</main></div>`;
      this.dialog.querySelectorAll<HTMLElement>("[data-comparator]").forEach(bindComparison);
      this.dialog.querySelector(".sk-start")!.scrollTop = top;
      if (!reset && active) this.refocus(active);
      return;
    }
    const menu =
      this.step < 6
        ? `<select aria-label="${sh("stack.workflow.step")}" data-field="stage">${steps
            .map(
              (name, i) =>
                `<option value="${i}" ${available[i] ? "" : "disabled"} ${i === this.step ? "selected" : ""}>${i + 1} · ${name}</option>`,
            )
            .join("")}</select>`
        : "";
    const status = this.note || this.hint();
    const gain = this.openLine.startsWith("gain-") ? this.gainPair() : undefined;
    const sheet = gain ? gainSheet(p, gain, this.openLine, this.gainStage, this.tiles)
      : this.step < 6 && this.openLine ? this.detailSheet() : "";
    this.dialog.innerHTML = `<div class="sk-layout sk-simple">
      <header><strong>${sh("stack.progress.trackStacking")}</strong>
      ${scienceButton([3, DARKS, CALIBRATION].includes(this.step) ? "calibration" : "empilement")}
      <span>${e(this.path ? fileName(this.path) : "")}${this.dirty ? " •" : ""}</span>
      ${menu}${this.step < 6 && chosen ? h("step:" + SUMMARY, st("stack.workflow.summaryHeading")) : ""}
      ${this.recalibration ? "" : `<details class="sk-project"><summary>${sh("stack.workflow.project")}</summary><div>
      ${h("new", st("stack.workflow.new"))}${h("load", st("stack.workflow.open"))}${h("save", st("stack.workflow.save"), false, !has && !p.reports.length)}${this.path ? h("saveAs", st("stack.workflow.saveAs")) : ""}${p.reports.length ? h("versions", st("stack.workflow.viewReports")) : ""}${h("wiki", st("stack.workflow.miniWiki"))}</div></details>`}${h("close", st("stack.home.close"))}</header>
      <div class="sk-body"><main>${this.step > SUMMARY ? `<section class="sk-route">${body}</section>` : this.step < 6 ? `<div class="sk-sum sk-step" ${sheet ? "inert" : ""}>${body}</div>${sheet}` : sheet ? `<div inert>${body}</div>${sheet}` : body}</main></div>
      <footer><div class="sk-line">${this.back()}<span class="grow"></span>${this.next(summaries)}</div>
      ${status ? `<div role="status" class="${this.note ? "warn" : ""}">${e(status)}</div>${this.noteDetail ? `<details><summary>${sh("stack.calibration.originalReason")}</summary><p>${e(this.noteDetail)}</p></details>` : ""}` : ""}</footer>
      </div>`;
    this.dialog.querySelectorAll<HTMLElement>("[data-comparator]").forEach(bindComparison);
    this.filterForm.bind(this.dialog);
    this.dialog.querySelector(".sk-body")!.scrollTop = top;
    const visible = new Set([...this.dialog.querySelectorAll<HTMLElement>("[data-tile]")].map((el) => el.dataset.tile));
    const report = this.p.reports[this.version];
    const images = report && [6, CALIBRATION].includes(this.step) ? calibrationImages(reportCalibrationProject(report), report) : this.p.frames;
    this.visibleTiles = [...this.p.frames, ...images].filter((f) => visible.has(f.hash));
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
        const needed = this.shown.length ? this.shown : !this.dialog.open ? [] : this.step === SUMMARY && !this.openLine.startsWith("gain-") ? wanted(this.p) : this.visibleTiles;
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
          node.title = st("stack.report.previewUnavailable");
          node.textContent = node.closest("figure,.sk-objects") ? node.title : "—";
        }
        node.dataset.ready = "1";
      }
    } finally {
      this.picturesLoading = false;
    }
  }
  private back() {
    if (this.step === CALIBRATION) return h("cancelCalibration", st("stack.resume.cancel"));
    if (this.step === DARKS && this.darkBack >= 0) return h("step:" + this.darkBack, st("stack.workflow.back"));
    if (this.step === OBJECTS) return h("step:0", st("stack.workflow.images"));
    if (this.step === SUMMARY) return h("line:settings", st("stack.pile.detailsAndSettings"));
    if (this.step === 1) return this.fileOrigin ? "" : h("step:0", st("stack.workflow.back"));
    if (this.step === 2) return h("step:" + (issueGroups(this.p).length ? 1 : 0), st("stack.workflow.back"));
    if (this.step > SUMMARY) return h("step:" + this.previousChoice(), st("stack.workflow.back"));
    if (this.step === 6) return reportBack();
    return this.step ? h("step:" + (this.step - 1), st("stack.workflow.back")) : "";
  }
  private hint() {
    if (this.step === 2 && retained(this.p).length < 2) return st("stack.workflow.keepAtLeastTwoExposuresToContinue");
    return (
      (
        {
          [OBJECTS]: st("stack.workflow.otherTargetsStayInTheProject"),
          [NIGHTS]: st("stack.workflow.youCanChangeThisChoiceBeforeStacking"),
          [FILTERS]: st("stack.workflow.fitsHeadersStayUnchanged"),
          [DARKS]: st("stack.workflow.classificationAppliesToThisProjectOnly"),
        } as Record<number, string>
      )[this.step] ?? ""
    );
  }
  private next(summaries?: ReturnType<typeof results>) {
    const p = this.p,
      keep = retained(p);
    switch (this.step) {
      case CALIBRATION: {
        const review = recalibrationReview(p, this.recalibration!.source, this.economic);
        return h("runCalibration", st("stack.resume.run"), true, !review.plans.length || !!review.errors.length);
      }
      case OBJECTS:
        return "";
      case NIGHTS:
        return h("afterNights", askFilters(this.pick!) ? st("stack.workflow.checkFilters") : st("stack.workflow.viewSummary"), true);
      case FILTERS: {
        const { frames, mixed } = forecast(this.pick!);
        return h("commitPick", st("stack.workflow.viewSummary"), true, !frames.length || (mixed && !this.pick!.confirmed));
      }
      case DARKS:
        return (
          h("skipDark", st("stack.workflow.continueWithoutClassifying")) +
          h(
            "classify",
            st("stack.workflow.classifyDarkFiles", { count: this.darkIds.size }),
            true,
            !this.darkIds.size,
          )
        );
      case 0:
        if (p.scope && selected(p).length)
          return issueGroups(p).length ? h("identify", st("stack.workflow.checkFiles2"), true) : h("step:2", st("stack.workflow.examineLights2"), true);
        return selected(p).length ? h("begin", st("stack.workflow.chooseExposures"), true) : h("step:1", st("stack.workflow.checkImageTypes"), true);
      case 1:
        if (this.fileOrigin && selected(p).length && (this.fileOrigin !== 3 || keep.length >= 2))
          return h("step:" + this.fileOrigin, this.fileOrigin === 3 ? st("stack.workflow.backToCalibrations") : st("stack.workflow.backToSummary"), true);
        if (!p.scope && objects(p).length > 1) return h("begin", st("stack.workflow.chooseTarget"), true);
        return h("step:2", st("stack.workflow.examineLights2"), true, !selected(p).length);
      case 2:
        return h("step:3", st("stack.workflow.checkLinks"), true, keep.length < 2);
      case 3: {
        const left = this.groups().filter((g) => !choice(p, g[0]).confirmed);
        return left.length
          ? h("confirmGroup", st("stack.workflow.confirmGroupCount", { exposures: stackCount("stack.count.pose", this.currentGroup().length) }), true)
          : h("prepare", st("stack.workflow.calibrateAndAlign"), true, !p.folder || (!recipe(p).nights && batches(keep, (f) => f.night).length > 1));
      }
      case 4:
        return h("step:5", st("stack.workflow.prepareToStack2"), true);
      case 5:
        return h(
          "run",
          st("stack.workflow.stackExposures", { count: this.prepared.reduce((n, x) => n + x.prep.frames.length, 0) }),
          true,
          this.insufficient(),
        );
      case SUMMARY: {
        const all = summaries ?? results(p);
        const blocking = all.find((s) => s.summary.blocker);
        const images = all.reduce((n, s) => n + s.summary.images, 0);
        const stop = blocking?.summary.blocker || (this.reachable ? "" : st("stack.workflow.workingFolderUnavailable"));
        return h("auto", stop || (images > 1 ? st("stack.workflow.startStacks", { count: images }) : st("stack.workflow.stackExposures", { count: keep.length })), true, !!stop);
      }
      default:
        return reportActions();
    }
  }
  private destination() {
    return `<article class="sk-line"><div class="grow"><strong>${sh("stack.workflow.workingVolume")}</strong><p>${e(this.p.folder || st("stack.workflow.chooseWhereToCreateMastersAndResults"))}</p>${this.p.folder ? `<small>${sh("stack.workflow.freeSpace")} <b data-free>${size(this.free)}</b></small>` : ""}</div>${h("folder", this.p.folder ? st("stack.home.change") : st("stack.workflow.chooseFolder"))}</article>`;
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
        <b>${e(filterLabel(first.filter) || st("stack.calibration.unknownFilter"))} · ${shots(summary.lights)} · ${hours(seconds(summary.lights))}</b>
        <small>${e(first.camera)} · ${stackCount("stack.count.image", summary.images)} · ${e(summary.nights.map(night => nightDate(night)).join(" + "))}</small>
        ${summary.blocker || issues.length ? `<small class="warn">${e(summary.blocker || issues.join(" · "))}</small>` : ""}
      </span></button>`;
            })
            .join("")}</div>`
        : "";
    const changes = this.correctedSeries();
    const actions = [
      ...darks.map((lot, i) => h("darkLot:" + i, st("stack.workflow.checkPossibleDarksOfS", { count: lot.frames.length, duration: fmt(lot.reference.exposure) }))),
      ...options.map(({ frames, linked, free }, i) => {
        const f = frames[0];
        const action = linked.length ? st("stack.home.remove") : free.length ? st("stack.workflow.use") : st("stack.workflow.check");
        const detail = [f.date.slice(0, 10), f.offset == null ? st("stack.workflow.unknownOffset") : "", temperatures(frames)].filter(Boolean).join(" · ");
        return `<span class="sk-dark-action">${h(linked.length || free.length ? "toggleDark:" + i : "step:3", st("stack.workflow.darkSetAction", { action: action, count: frames.length, duration: fmt(f.exposure) }))}<small>${e(detail)}</small></span>`;
      }),
      ...(changes.length
        ? [h("corrected", st("stack.workflow.reviewChangedHeaders", { count: changes.length }))]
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
    return `${origin ? `<article><strong>${sh("stack.workflow.origin")}</strong><p>${e(origin.path)}</p><div class="sk-line">${h("origin", st("stack.workflow.reviewReport"))}${h("relink", st("stack.workflow.locateReport"))}${h("unlink", st("stack.workflow.removeLink"))}</div></article>` : ""}
    ${this.detached && !origin ? h("reattach", st("stack.workflow.restoreRemovedLink")) : ""}`;
  }
  private issuesPart() {
    const { issues } = this.p;
    return issues.length
      ? `<details><summary>${sh("stack.workflow.inventoryIssues", { count: issues.length })}</summary>${issues.map((x, i) => `<p title="${e(reasonDetail(x))}">${e(x.path)} · ${e(x.creator || reasonText(x).text)} ${issueKind(x) === "nonFits" ? h("creator:" + i, st("stack.workflow.source")) : ""}</p>`).join("")}</details>`
      : "";
  }
  private home() {
    const p = this.p;
    if (this.first) {
      this.filled = { recent: this.recentPart(), places: this.placesPart() };
      return homeHtml({ note: this.note, detail: this.noteDetail, extra: unreadHtml(p.issues) + this.originPart(), ...this.filled });
    }
    const rejected = new Set(discardedFlats(p).flat());
    const local = p.frames.filter((f) => !f.library);
    const piles = Object.entries(kinds)
      .map(([k, name]) => {
        const group = local.filter((f) => f.kind === k);
        if (!group.length) return "";
        const bad = group.filter((f) => rejected.has(f)).length;
        const info = k === "light" ? hours(seconds(group)) + st("stack.workflow.beforeSorting") : bad ? stackCount("stack.count.excludedFlat", bad) : temperatures(group);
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
      stackCount("stack.count.importedImage", local.length),
      objects(p)
        .map((g) => g[0].object || st("stack.home.unknownTarget"))
        .join(" · "),
    )}
    <div class="sk-lots">${piles}</div>
    <div class="sk-line sk-center">${h("begin", st("stack.workflow.changeSelection"))}${h("identify", st("stack.workflow.viewSets"))}</div>
    <details><summary>${sh("stack.workflow.sourcesLibraryAndWorkingFolder")} <span class="warn" role="status" data-library-warning>${e(libraryWarning(this.library, this.unavailable))}</span></summary>
    <div class="sk-line">${h("folders", st("stack.workflow.addFolders"))}${h("files", st("stack.workflow.addFitsFiles"))}${p.paths.length ? h("scan", st("stack.summary.refreshInventory")) : ""}${h("report", st("stack.workflow.openAReport"))}</div>
    ${this.originPart()}
    ${this.destination()}
    <details><summary>${sh("stack.workflow.sourcesProjectAndLibrary", { projects: p.paths.length, library: this.library.length })}</summary>
      ${p.paths.map((x) => `<p>${e(x)}</p>`).join("")}
      <h3>${sh("stack.workflow.permanentCalibrationLibrary")}</h3><p>${sh("stack.workflow.filesStayWhereTheyAreRefreshThe")}</p>
      ${this.library.map((x, i) => `<div class="sk-line"><div class="grow sk-line" data-library-path="${i}">${libraryPath(x, this.unavailable)}</div>${h("forget:" + i, st("stack.workflow.removeFolder"))}</div>`).join("")}
      ${h("library", st("stack.workflow.addACalibrationFolder"))}</details>
    </details>
    ${this.issuesPart()}
    ${this.recent.length ? `<details><summary>${sh("stack.workflow.recentProjectsAndReports")}</summary>${this.recent.map((path, i) => h("recent:" + i, path)).join("")}</details>` : ""}
    ${
      !this.testing && this.recentTreatments().length
        ? `<details><summary>${sh("stack.workflow.recentProcessingProjects")}</summary>${this.recentTreatments()
            .map((path, i) => h("post:" + i, path))
            .join("")}</details>`
        : ""
    }`;
  }
  private summary(all: ReturnType<typeof results>) {
    const p = this.p;
    const current = all.find((s) => s.series.target === p.target)?.summary ?? summarize(p);
    const { lights, nights, images } = current;
    const need = Math.max(...all.map((s) => space(s.series))),
      tight = this.free != null && this.free < need;
    const folder: Line = {
      id: "folder",
      state: !p.folder || !this.reachable ? "ask" : tight ? "none" : "ok",
      title: !p.folder
        ? st("stack.workflow.whereShouldTheResultBeSaved")
        : !this.reachable
          ? st("stack.workflow.workingFolderUnavailable")
          : st("stack.workflow.resultIn", { folder: fileName(p.folder.replace(/[\\/]+$/, "")) || p.folder, space: this.free == null ? "" : st("stack.workflow.free", { space: size(this.free) }) }),
      text: !p.folder
        ? st("stack.workflow.chooseAFolderWithAboutFreeDuring", { space: size(need) })
        : this.reachable
          ? st("stack.workflow.aboutNeededDuringStacking", { path: p.folder, required: size(need), available: this.free == null ? st("stack.workflow.freeSpaceUnknown") : size(this.free) + st("stack.workflow.free2") })
          : st("stack.workflow.reconnectTheDriveOrChooseAnotherFolder", { path: p.folder }),
      warnings: tight ? [st("stack.workflow.spaceMayRunOutFreeSomeSpace")] : [],
      more: [],
      action: ["folder", p.folder ? st("stack.home.change") : st("stack.workflow.chooseFolder")],
      ...(p.folder && !this.reachable ? { also: ["space", st("stack.workflow.checkAgain")] as [string, string] } : {}),
    };
    const f = lights[0] ?? selected(p)[0];
    const subtitle = [
      f.filter ? st("stack.report.filter") + filterLabel(f.filter) : "",
      nights.length > 1 ? stackCount("stack.count.night", nights.length) : nights.length ? nightTitle(nights[0]) : "",
      st("stack.workflow.ofExposureTime", { duration: hours(seconds(lights)) }),
      images > 1 ? st("stack.workflow.imagesOnePerNight", { count: images }) : "",
    ];
    const groups = this.groups();
    return summaryHtml(p, {
      summary: current,
      libraryWarning: libraryWarning(this.library, this.unavailable),
      darkActions: groups.map((group,i) => gainActions(p,group,i,groups.length > 1)).join(""),
      folder,
      open: this.openLine,
      discarded: discardedFlats(p).flat().length,
      settings: `<div class="sk-line">${h("step:2", st("stack.workflow.adjustEachStep"))}${h("identify", st("stack.workflow.checkFiles"))}${h("step:0", st("stack.workflow.importedImages"))}${h("step:" + this.previousChoice(), st("stack.workflow.changeSelection"))}${p.reports.length ? h("versions", st("stack.workflow.viewReports")) : ""}</div>`,
      tiles: this.tiles,
      heading:
        all.length > 1
          ? st("stack.workflow.multiTargetSummary", { exposures: all.reduce((n, x) => n + x.summary.lights.length, 0), duration: hours(all.reduce((n, x) => n + seconds(x.summary.lights), 0)), images: all.reduce((n, x) => n + x.summary.images, 0) })
          : undefined,
      subtitle:
        all.length > 1 ? st("stack.workflow.chooseASeriesToCheckItsStack", { target: f.object || st("stack.home.unknownTarget") }) : subtitle.filter(Boolean).join(" · "),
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
              const info = st("stack.workflow.utc100", { file: fileName(f.path), utc: iso(f), score: String(score ?? "—") });
              return `<button aria-label="${e(info)}" title="${e(info)}" data-do="inspect:${frames.indexOf(f)}" class="${this.p.excluded.includes(f.hash) ? "removed" : ""}" style="left:${100 * x}%;width:${100 * w}%"><i style="height:${score ?? 0}%"></i></button>`;
            })
            .join("");
          return `<div class="sk-night"><div class="sk-line"><strong>${e(a.night || st("stack.workflow.unknownNight"))}</strong>${label(g)}<small>${sh("stack.workflow.utcSpan", { start: iso(a), end: iso(z), nextDay: z.date.slice(0, 10) > a.night ? "+1" : "", span: Number.isFinite(span) ? duration(span) : st("stack.workflow.unknown") })}</small></div><div class="sk-bars">${bars}</div></div>`;
        })
        .join("") + `<small>${sh("stack.workflow.blueExposurePresentGreenScoreRelativeTo")}</small>`
    );
  }
  private nights() {
    const r = recipe(this.p);
    return batches(retained(this.p), (f) => f.night).length > 1
      ? select(
          "nights",
          st("stack.workflow.filterAcrossNights"),
          [
            ["", st("stack.workflow.decisionNeeded")],
            ["together", st("stack.workflow.confirmSameFilterOneFits")],
            ["separate", st("stack.workflow.keepOneFitsPerNight")],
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
    const raw = (f: Frame) => p.originals[f.hash]?.filter ?? f.filter;
    const saved = first && p.filterChoices?.[first.hash];
    const mixed = picked.some(f => raw(f) !== raw(first) || !sameFilterChoice(saved, p.filterChoices?.[f.hash]));
    this.filterForm.load("stack:" + picked.map(f => f.hash).join(":"), first && !mixed ? raw(first) : "",
      mixed ? null : saved, picked.length === 1 ? t("steps.filter.scopeFrame") : t("steps.filter.scopeFrames", { count: picked.length }),
      mixed);
    this.filterForm.onChange = () => this.render();
    this.filterForm.onSave = c => {
      assignFilter(p, this.chosen(), c);
      this.settled();
      this.refreshPick();
      this.render();
    };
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
      const reason = flat ? st("stack.workflow.unknownFlatFilter") : match >= 0 ? st("stack.import.possibleDarks") : st("stack.workflow.typeToIdentify");
      return `<div class="sk-issue">${photo(f)}<div><b>${e(reason)} · ${stackCount("stack.count.file", g.length)}</b>
        <small>${sh("stack.workflow.inventoryFrameDetails", { night: nightDate(f.night), duration: range, gain: String(f.gain ?? "?"), focalLength: f.focal ? " · " + fmt(f.focal) + " mm" : "" })}</small>
        </div>
        ${match >= 0 ? h("darkLot:" + match, st("stack.workflow.compareWithALight")) : ""}${h("lot:" + p.frames.indexOf(f), flat ? st("stack.workflow.specifyTheFilter") : st("stack.workflow.examineTheSet"))}</div>`;
    });
    const fields = [
      ["object", st("stack.workflow.target")],
      ["creator", st("stack.workflow.creatingSoftware")],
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
      ? `<article class="sk-edit"><div class="sk-line"><h2 class="grow">${sh("stack.workflow.filesToCheck", { count: picked.length })}</h2>${h("clear", st("stack.workflow.closeSelection"))}</div>
      <p>${e(fileName(first.path))}${picked.length > 1 ? st("stack.workflow.moreFiles", { count: picked.length - 1 }) : ""} · ${e(kinds[first.kind])} · ${e(filterLabel(first.filter) || st("stack.calibration.unknownFilter"))}</p>
      <div class="sk-line">
      ${select("kind", st("stack.workflow.type"), [["", st("stack.workflow.keep")], ...(Object.entries(kinds) as [string, string][])], "")}

      ${select("filterChoice", t("steps.filter.groupLabel"), [["", st("stack.workflow.keep")], ["?", st("stack.import.unspecified")], ...filterChoices.map((x) => [x, filterLabel(x)] as [string, string]), ["*", st("stack.workflow.otherFilter2")]], "")}
      <input hidden data-filter-custom aria-label="${sh("stack.workflow.otherFilter")}" maxlength="66" placeholder="${sh("stack.workflow.filterModel")}"></div>
      <details><summary>${sh("stack.workflow.targetAndCaptureSoftware")}</summary><div class="sk-line">${fields.map(([id, text]) => `<label>${text}<input data-edit="${id}" placeholder="${sh("stack.workflow.keep")}" maxlength="66"></label>`).join("")}</div></details>
      <div class="sk-line">${h("edit", st("stack.workflow.applyToProject"), true)}${picked.some((f) => p.originals[f.hash]) ? h("reset", st("stack.workflow.undoCorrections")) : ""}</div>
      ${
        this.corrected().length
          ? `<details ${changes.length ? "open" : ""}><summary>${sh("stack.workflow.correctOriginalFitsHeaders")}</summary>
      <p>${sh("stack.workflow.mastersAndTheLibraryAreExcludedA")}</p>
      ${changes.length ? `<table><thead><tr><th>${sh("stack.workflow.file")}</th><th>${sh("stack.workflow.keyword")}</th><th>${sh("stack.workflow.before")}</th><th>${sh("stack.workflow.after")}</th></tr></thead><tbody>${changes.map((c) => c.cards.map(([k, a, b]) => `<tr><td>${e(c.path)}</td><td>${e(k)}</td><td>${e(a)}</td><td>${e(b)}</td></tr>`).join("")).join("")}</tbody></table>${h("apply", st("stack.workflow.confirmWriting"))}` : h("changes", st("stack.workflow.previewChanges"))}</details>`
          : ""
      }
      ${this.filterForm.html()}</article>`
      : "";
    const discarded = discardedFlats(p);
    const bad = discarded.flat().length;
    const excluded =
      light && bad
        ? `<div class="sk-lots">
      ${part("light", framePile(this.tiles, [light]), st("stack.workflow.referenceLight"), `<p>${light.focal ? fmt(light.focal) + " mm · " : ""}${e(filterLabel(light.filter) || st("stack.calibration.unknownFilter"))}</p>` + h("inspect:0", st("stack.workflow.viewLight")))}
      ${discarded
        .map((g) => {
          const f = g[0],
            saturated = flatExclusion(f, light) === "saturated";
          const text = saturated
            ? fmt(Math.min(...g.map((x) => x.metrics!.saturation)) * 100) + st("stack.workflow.ofPixelsSaturatedAtLeast")
            : st("stack.workflow.focalLength") + fmt(f.focal!) + st("stack.workflow.mmLightsAt") + unique(selected(p).map((x) => fmt(x.focal!))).join(st("stack.workflow.or")) + " mm.";
          return part(
            "flat",
            framePile(this.tiles, g),
            st(saturated ? "stack.summary.saturatedFlats" : "stack.summary.flatsOutsideRange", { count: g.length }),
            `<p>${e(text)}</p>` + h("line:flat-" + discarded.indexOf(g), st("stack.workflow.viewSet")),
          );
        })
        .join("")}</div>`
        : "";
    const pending = actions.length || darkOptions(p).length || this.correctedSeries().length;
    return `${heading(actions.length ? st("stack.workflow.checkFiles") : bad ? st("stack.workflow.automaticallyExcludedFlats", { count: bad }) : st("stack.workflow.imageInventory"), st("stack.workflow.originalHeaderWriteRequiresConfirmation"))}
    ${edit}
    <article class="sk-issues" ${pending ? "" : "hidden"}><div class="sk-line"><h2 class="grow">${actions.length ? st("stack.workflow.needsChecking") : st("stack.workflow.classification")}</h2>
      ${h("begin", st("stack.workflow.changeSelection"))}</div>
      ${actions.join("")}
      ${darkOptions(p)
        .map(({ frames }, i) =>
          p.originals[frames[0].hash]?.kind === "unknown"
            ? `<div class="sk-issue">${photo(frames[0])}<div><b>${sh("stack.workflow.darksClassifiedInThisProject", { count: frames.length })}</b>
        <small>${sh("stack.import.exposureCaption", { label: frames[0].night, seconds: fmt(frames[0].exposure) })}</small></div>${h("undoLot:" + i, st("stack.workflow.undoClassification"))}</div>`
            : "",
        )
        .join("")}
      ${this.correctedSeries().length ? h("corrected", st("stack.workflow.reviewCorrectedHeaders")) : ""}
    </article>
    ${excluded}
    <details class="sk-inventory"><summary>${sh("stack.workflow.allSetsGroupsSelectFilesOrA", { groups: groups.length })}</summary>
    ${groups
      .map((g, i) => {
        const f = g[0];
        return `<details data-batch="${i}"><summary>${stackNumber(g.length)} · ${f.master ? st("stack.workflow.master") : ""}${e(kinds[f.kind])} · ${e(f.kind === "result" ? f.creator || st("stack.calibration.unknownKind") : desc(f))} ${g.some((x) => p.originals[x.hash]) ? st("stack.workflow.corrected") : ""}</summary>
      <p>${e(physical(f))} · ${e(temperatures(g))} · ${size(g.reduce((s, x) => s + x.bytes, 0))} · ${e(f.path.slice(0, -fileName(f.path).length))}</p>
      <div class="sk-line"><label>${sh("stack.workflow.from")} <input type="number" min="1" max="${g.length}" value="1"></label><label>${sh("stack.workflow.to")} <input type="number" min="1" max="${g.length}" value="${g.length}"></label>${h("batch:" + i, st("stack.workflow.selectRange"))}</div>
      ${g.map((x, j) => check("pick:" + x.hash, st("stack.workflow.inventoryFile", { index: j + 1, file: fileName(x.path), utc: iso(x), temperature: x.temp == null ? "?" : fmt(x.temp, 20), creator: x.creator, metrics: x.kind === "flat" && x.metrics ? st("stack.workflow.saturation") + fmt(x.metrics.saturation * 100) + st("stack.workflow.background") + fmt(x.metrics.background) : "" }), this.selectedIds.has(x.hash))).join("")}</details>`;
      })
      .join("")}</details>`;
  }
  private detailSheet() {
    const id = this.openLine;
    let title = "",
      body = "";
    if (id.startsWith("flat-")) {
      const group = discardedFlats(this.p)[Number(id.slice(5))];
      title = st("stack.workflow.excludedFlats");
      body = group
        .map((f) => `<p>${sh("stack.workflow.mmSaturation", { file: fileName(f.path), focalLength: fmt(f.focal ?? NaN), saturation: fmt((f.metrics?.saturation ?? NaN) * 100) })}</p>`)
        .join("");
    } else if (id === "trace") {
      const f = selected(this.p)[this.inspecting];
      title = st("stack.workflow.possibleTrail") + fileName(f.path);
      body = `<div class="sk-trace">${this.trace.map((url, i) => img(url, st("stack.workflow.detail") + (i + 1))).join("")}</div>
        <div class="sk-line">${[st("stack.workflow.start"), st("stack.workflow.middle"), st("stack.workflow.end")].map((label, i) => `<button data-trace="${i}" aria-pressed="${i === 1}">${label}</button>`).join("")}
        <span>${display.percent(1)}</span><span class="grow"></span>${h("toggle", this.p.excluded.includes(f.hash) ? st("stack.workflow.bringThisExposureBack") : st("stack.workflow.setThisExposureAside"))}</div>`;
    } else if (id === "calibration" && this.pair) {
      const f = this.currentGroup()[this.index] ?? this.currentGroup()[0];
      const d = this.pair.detail;
      title = st("stack.workflow.calibration") + fileName(f.path);
      body =
        compare(this.pair) +
        `<p>${sh("stack.workflow.sameStretch", { pixelComparison: d ? st("stack.workflow.pixelBeforeDemosaicing", { x: d.x, y: d.y, channel: f.channels > 1 ? st("stack.workflow.channel") + (d.channel + 1) : "", raw: fmt(d.raw, 5), corrected: fmt(d.corrected, 5), unit: f.bits > 0 ? " ADU" : "" }) : "" })}</p>`;
    }
    if (!title) return "";
    return `<div class="sk-veil" data-do="line:${e(id)}"></div><section class="sk-sheet sk-detail" role="dialog" aria-modal="true" aria-label="${e(title)}">
      <div class="science-pair"><h2 tabindex="-1">${e(title)}</h2>${id === "calibration" ? scienceButton("calibration") : ""}</div>
      ${body}<div class="sk-line"><span class="grow"></span>${h("line:" + id, st("stack.home.close"))}</div></section>`;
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
          ) => `<button data-do="inspect:${indices.get(x)}" class="${removed.has(x.hash) ? "removed" : ""}" aria-pressed="${x === f}" aria-label="${e(fileName(x.path))} · ${removed.has(x.hash) ? st("stack.workflow.setAside") : "retenue"}${x.metrics?.trail ? st("stack.workflow.possibleTrail2") : ""}">
      <i ${tile(this.tiles, x.hash)}></i>${x.metrics?.trail ? "<b>!</b>" : ""}</button>`,
        )
        .join("")}</div></div>`,
      )
      .join("");
    return `${heading(
      st("stack.workflow.retainedExposures", { count: keep.length }) + " · " + duration(seconds(keep)),
      [f.object, f.filter && st("stack.report.filter") + filterLabel(f.filter), all.length > keep.length ? all.length - keep.length + st("stack.pile.setAside2") : ""]
        .filter(Boolean)
        .join(" · "),
    )}
      <div class="sk-inspect">
      <div class="sk-frame" style="--ratio:${+f.width / +f.height}">${this.thumb ? img(this.thumb, st("stack.workflow.lightUnderInspection")) : photo(f)}
      ${t ? marker(t[0], t[1]) + marker(t[2], t[3]) : ""}</div>
      <div class="sk-reading"><h2>${out ? st("stack.workflow.exposureSetAside") : st("stack.workflow.exposureRetained")}</h2>
      <p>${e(fileName(f.path))}</p><p>${sh("stack.workflow.exposureDetails", { night: day(f.night), utc: iso(f), exposure: fmt(f.exposure), temperature: fmt(f.temp ?? NaN) })}</p>
      ${alerts.length ? `<div class="sk-line warn">${e(alerts.join(" · "))}${t ? h("trace", st("stack.workflow.viewAt100")) : ""}</div>` : ""}
      <p class="measure">${sh("stack.workflow.detectedStars")} <b>${fmt(m?.stars ?? NaN)}</b></p><p class="measure">${sh("stack.workflow.starWidth")} <b>${sh("stack.workflow.px", { width: fmt(m?.width ?? NaN) })}</b></p>
      <div class="sk-line">${h("toggle", out ? st("stack.workflow.bringThisExposureBack") : st("stack.workflow.setThisExposureAside"))}
      <details><summary>${score == null ? st("stack.calibration.scoreUnavailable") : st("stack.workflow.score") + score + "/100"}</summary>
      <table><tr><th>${sh("stack.workflow.criterion")}</th><th>${sh("stack.workflow.exposure")}</th><th>${sh("stack.workflow.median")}</th><th>/100</th></tr>${items.map((x) => `<tr><td>${x.name}</td><td>${fmt(x.value)}</td><td>${fmt(x.ref)}</td><td>${fmt(x.points)}</td></tr>`).join("")}</table>
      <small>${sh("stack.workflow.comparableExposuresSaturation", { count: g.length, explanation: score == null ? st("stack.workflow.tooFewReliableMeasurements") : st("stack.workflow.theLowestRatioSetsTheScore"), saturation: fmt((m?.saturation ?? NaN) * 100) })}</small></details></div></div></div>
      <div class="sk-film">${film}</div>
      <details><summary>${sh("stack.workflow.timelineAndSelection", { exclusions: proposals.length ? " · " + stackCount("stack.count.proposal", proposals.length) : "" })}</summary>
      ${this.timeline(all)}${list(
        "inspect",
        st("stack.import.light"),
        all.map((x) => fileName(x.path)),
        this.inspecting,
      )}
      <div class="sk-line">${h("propose", st("stack.workflow.reviewSuggestedExclusions"), false, !proposals.length)}${h("undo", st("stack.workflow.undoLastSelection"), false, !this.backup)}${h("keep", st("stack.workflow.keepAll"))}</div>${this.nights()}</details>`;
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
    const cal = { darkGainOverride: c.darkGainOverride, dark: linked("dark"), flat: linked("flat"), darkFlat: linked("darkFlat"), bias: linked("bias") };
    const notes = cautions(cal, g),
      ignored = ignoredHeat(cal);
    const columns = roles.map((role) => {
      const lots = candidates(p, f, role),
        links = c.links[role] ?? [];
      const current = lots.findIndex((l) => l.frames.length === links.length && l.frames.every((x) => links.includes(x.hash)));
      const names = lots.map(({ frames, errors, warnings }, i) => {
        const a = frames[0];
        return `${a.master ? [st("stack.workflow.masterLabel"), a.creator].filter(Boolean).join(" · ") : stackCount("stack.count.image", frames.length)} · ${desc(a)} · ${temperatures(frames)} · ${a.library ? st("stack.workflow.library") : st("stack.workflow.project")}${role === "dark" && i === current && c.darkGainOverride ? " · " + st("stack.gain.active") : errors.length ? st("stack.workflow.incompatible") + errors.map(compatibilityLabel).join(", ") + ")" : ""}${warnings.length ? " · ⚠ " + warnings.join(", ") : ""}`;
      });
      return `<article class="sk-node ${links.length ? "linked" : ""}"><h3>${kinds[role]} ${links.length ? st("stack.workflow.linked", { count: links.length }) : ""}</h3>
      <select aria-label="${kinds[role]}" data-field="link:${role}"><option value="-1">${sh("stack.summary.withoutCalibration", { calibration: kinds[role].toLowerCase() })}</option>
      ${current === -1 && links.length ? `<option selected disabled>${sh("stack.workflow.checkSavedSet")}</option>` : ""}
      ${names.map((name, i) => `<option value="${i}" ${i === current ? "selected" : ""} ${lots[i].errors.length ? "disabled" : ""}>${e(name)}</option>`).join("")}</select>
      ${lots.length ? `<details><summary>${sh("stack.workflow.setsCompatibility", { count: lots.length })}</summary>${lots.map(({ frames }, i) => `<p>${e(names[i])}<br>${e(physical(frames[0]))} · ${size(frames.reduce((s, x) => s + x.bytes, 0))}<br>${e(frames[0].path)}</p><details><summary>${sh("stack.workflow.measurementsForImages", { count: frames.length })}</summary>${frames.map((x) => `<p>${sh("stack.workflow.calibrationMeasurements", { file: fileName(x.path), temperature: x.temp == null ? "?" : fmt(x.temp, 20), background: fmt(x.metrics?.background ?? NaN), saturation: fmt((x.metrics?.saturation ?? NaN) * 100) })}</p>`).join("")}</details>`).join("")}</details>` : `<small>${role === "darkFlat" ? st("stack.workflow.chooseUnprocessedFlatsToFindDarkFlats") : st("stack.workflow.noMatchingSet")}</small>`}</article>`;
    });
    const black = cal.dark.length ? cal.dark : cal.bias;
    const excluded = discardedFlats(p).flat().length;
    const sample = g[this.index] ?? f;
    const hasCorrection = black.length || cal.flat.length;
    const lot = (frames: Frame[], role: Role) => {
      const calibration = kinds[role].toLocaleLowerCase(locales[sessionLanguage]);
      if (!frames.length) return st("stack.summary.withoutCalibration", { calibration });
      if (frames[0].master) return st("stack.summary.master", { calibration: calibrationName(role) });
      return stackCount(`stack.count.${role}`, frames.length);
    };
    const guide = (frames: Frame[]) => (frames.length ? fmt(frames[0].exposure) + " s · " + temperatures(frames) : "");
    const operator = (text: string) => `<span class="op">${text}</span>`;
    const view = this.pair ? calibratedPile(this.pair.after) : framePile(this.tiles, [sample]);
    const controls = list(
      "group",
      st("stack.workflow.groupToCalibrate"),
      groups.map(
        (set) => (choice(p, set[0]).confirmed ? "✓ " : "") + day(set[0].night) + " · " + label(set) + st("stack.workflow.gain") + (set[0].gain ?? "?"),
      ),
      this.group,
    );
    return `${heading(st("stack.workflow.howShouldYourLightsBeCalibrated"), [f.object, label(retained(p))].filter(Boolean).join(" · "))}
    <div class="sk-line sk-center">${groups.length > 1 ? controls : e(day(f.night))}
    ${!recipe(p).nights ? this.nights() : ""}</div>
    ${!p.folder || !this.reachable ? this.destination() : ""}
    <div class="sk-eq">
    ${part("poses", framePile(this.tiles, g), stackCount("stack.count.light", g.length), `<p>${e(guide(g))} · ${e(filterLabel(f.filter) || st("stack.calibration.unknownFilter"))}</p>`, undefined, "step:2")}
    ${operator("−")}
    ${part("dark", framePile(this.tiles, black), lot(black, cal.dark.length || !cal.bias.length ? "dark" : "bias"), `<p>${e(guide(black))}${cal.dark.length ? st("stack.workflow.includesOffset") : ""}</p>${gainActions(p,g,this.group,groups.length > 1)}`, undefined, "links:dark")}
    ${operator("÷")}
    ${part("flat", framePile(this.tiles, cal.flat), lot(cal.flat, "flat"), `<p>${cal.flat.length ? e(filterLabel(f.filter)) : st("stack.workflow.vignettingAndDustShadowsRemain")}</p>${excluded ? h("identify", st("stack.pile.viewExcludedFlats")) : ""}`, undefined, "links:flat")}
    ${operator("=")}
    ${part("result", view, this.pair ? st("stack.progress.calibratedLight") : st("stack.workflow.witnessLight"), `<p>${e(fileName(sample.path))}</p>${hasCorrection ? h(this.pair ? "line:calibration" : "calibration", st("stack.home.beforeAfter"), false, !p.folder) : `<p>${sh("stack.workflow.withoutCalibration")}</p>`}`)}
    </div>
    ${notes.map((x) => `<p class="warn">${e(x.text)}</p>`).join("")}${ignored ? `<p>${e(ignored)}</p>` : ""}
    ${cal.flat.length && !c.confirmed ? `<p class="warn">${sh("stack.workflow.confirmTheFilterAndOpticalSetupWhen")}</p>` : ""}
    <details data-links><summary>${sh("stack.workflow.viewLinks", { status: c.confirmed ? st("stack.workflow.groupConfirmed") : st("stack.workflow.checkThisGroup") })}</summary>
    ${p.folder && this.reachable ? this.destination() : ""}${recipe(p).nights ? this.nights() : ""}
    <small>${sh("stack.workflow.masterWorkspace", { count: set.size, size: size(masters) })}</small>
    <article class="sk-root"><strong>${e(targetName(f))} · ${label(g)}</strong><p>${sh("stack.workflow.onDisk", { details: physical(f), size: size(g.reduce((sum, x) => sum + x.bytes, 0)) })}</p>
    <details><summary>${sh("stack.workflow.lightTemperatures", { temperatures: temperatures(g) })}</summary>
    ${[g, selected(p).filter((x) => groupKey(x) === groupKey(f) && p.excluded.includes(x.hash))].map((set, i) => `<p>${i ? st("stack.workflow.setAside2") : st("stack.workflow.retained3")} · ${stackNumber(set.length)} · ${set.map((x) => e(fileName(x.path)) + " " + e(x.temp == null ? "?" : fmt(x.temp, 20)) + " °C").join(" · ")}</p>`).join("")}</details></article>
    <div class="sk-grid">${columns.join("")}</div>
    <div class="sk-line">${list(
      "sample",
      st("stack.workflow.witnessLight"),
      g.map((x) => fileName(x.path)),
      Math.min(g.length - 1, this.index),
    )}${h("calibration", st("stack.workflow.compareCalibration"), false, !p.folder)}${h("undoLinks", st("stack.workflow.undoSelection"), false, !this.previous)}</div>
    </details>`;
  }
  private asides(list: Aside[] = []) {
    return list.length
      ? `<details open><summary class="warn">${sh("stack.workflow.alignmentAsides", { count: list.length })}</summary><p>${sh("stack.workflow.yourFilesStayIntactIfAnExposure")}</p>${list.map((a) => `<p title="${e(reasonDetail(a))}">${e(a.name)} · ${e(reasonText(a).text)}</p>`).join("")}</details>`
      : "";
  }
  private outputSelect() {
    return this.prepared.length > 1
      ? list(
          "output",
          st("stack.workflow.result"),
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
    const gap = zone == null ? st("stack.workflow.unmeasured") : (before != null ? fmt(before) + " → " : "") + fmt(zone) + " px";
    return `${heading(st("stack.workflow.exposuresAligned", { count: lights.length }), st("stack.workflow.reference") + fileName(lights[prep.reference].path) + st("stack.workflow.medianOffset") + fmt(median(residuals)) + " px")}
    ${this.outputSelect()}${this.asides(prep.asides)}
    <div class="sk-inspect">
      <div>${this.pair ? compare(this.pair) : `<div class="sk-frame" style="--ratio:${lights[this.index].width / lights[this.index].height}">${photo(lights[this.index])}</div>`}</div>
      <div class="sk-reading">
        ${list(
          "aligned",
          st("stack.workflow.compareWithReference"),
          lights.map((f) => fileName(f.path)),
          this.index,
        )}
        ${list("zone", st("stack.workflow.sector"), zones, this.zone)}
        ${this.pair ? `<p>${sh("stack.workflow.blueReferenceOrangeInspectedExposureWhiteOverlap")}</p>` : h("overlay", st("stack.workflow.overlayStars"))}
        <p class="measure">${sh("stack.workflow.sectorOffset")} <b>${gap}</b></p>
        <p class="measure">${sh("stack.report.maximumField")} <b>${+prep.bounds.width} × ${+prep.bounds.height}</b></p>
      </div>
    </div>
    <details><summary>${sh("stack.workflow.measurementsAndReferenceSelection")}</summary>
    <div class="sk-stats"><span>${sh("stack.workflow.sectorOffset")}<b>${r.zones[this.zone] == null ? st("stack.workflow.unmeasured") : (r.zoneBefore?.[this.zone] != null ? fmt(r.zoneBefore[this.zone]!) + " → " : "") + fmt(r.zones[this.zone]!) + " px"}</b></span><span>${sh("stack.workflow.fullField")}<b>${sh("stack.workflow.residualComparison", { before: r.before == null ? "" : fmt(r.before) + " → ", residual: fmt(r.residual) })}</b></span><span>${r.checked ? st("stack.workflow.independentChecks") : st("stack.workflow.starsUsed")}<b>${r.zoneCounts?.[this.zone] ?? "—"} / ${fmt(r.checked || r.matched)}</b></span><span>${sh("stack.workflow.overlap")}<b>${display.percent(r.overlap, 2)}</b></span></div>

      <p>${sh("stack.workflow.matchedStarsTranslationPxRotation", { stars: fmt(r.matched), x: fmt(t.tx), y: fmt(t.ty), rotation: fmt((Math.atan2(t.b, t.a) * 180) / Math.PI) })}</p>
      <p>${sh("stack.workflow.starWidthPxDetectionsScoreAmongRetained", { beforeWidth: fmt(old?.width ?? NaN), afterWidth: fmt(m.width), beforeStars: String(old?.stars ?? "—"), afterStars: String(m.stars), score: String(scores.find((x) => x.f.hash === frame.hash)?.score ?? "—") })}</p>
      ${select("reference", st("stack.workflow.recalculateWith"), [["", st("stack.workflow.automaticReference")], ...lights.map((f) => [f.hash, fileName(f.path)] as [string, string])], plan.reference ?? "")}
    </details>
    <details><summary>${sh("stack.workflow.mastersUsed", { count: prep.masters.length })}</summary>${prep.masters.map((m) => `<p>${sh("stack.workflow.sources", { file: m.frame.path, count: m.sources.length })}</p>`).join("")}</details>`;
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
    const titles = { balanced: st("stack.workflow.balanced"), faint: st("stack.workflow.faintSignal"), sharp: st("stack.workflow.sharpness") };
    const reject = rejection(s.reject, all.length);
    const nights = batches(all, (x) => x.night);
    const method =
      s.method === "weighted" ? st("stack.workflow.weighting") + titles[s.priority].toLowerCase() : s.method === "mean" ? st("stack.report.simpleMean") : st("stack.workflow.median");
    const stacks = nights.map((g) => {
      const trails = g.filter((x) => x.metrics?.trail).length;
      return part(
        "poses",
        framePile(this.tiles, g),
        day(g[0].night),
        `<p>${label(g)}</p>${trails ? `<p class="warn">${stackCount("stack.count.possibleTrail", trails)}</p>` : ""}`,
      );
    });
    const output = part(
      "result",
      framePile(this.tiles, all, true),
      st("stack.pile.yourImage"),
      `<p>${sh("stack.workflow.fitsDimensions", { width: prep.bounds.width * factor, height: prep.bounds.height * factor, colour: prep.bounds.channels === 3 ? st("stack.pile.rgb") : st("stack.pile.mono") })}</p>`,
    );
    return `${heading(st("stack.workflow.readyToStackExposures", { count: all.length }), [all[0].object, filterLabel(all[0].filter), duration(seconds(all)) + st("stack.workflow.exposureTimeSuffix")].filter(Boolean).join(" · "))}
      ${this.outputSelect()}${this.asides(prep.asides)}
      <div class="sk-lots">${stacks.join("")}${output}</div>
      <div class="head"><p>${method} · ${reject}</p>
      <small>${sh("stack.workflow.estimatedWorkspace", { count: this.prepared.length, size: size(this.estimate()), folder: plan.folder })} <b data-free>${size(this.free)}</b> ${sh("stack.workflow.free3")}</small>
      ${this.insufficient() ? `<p class="warn">${sh("stack.workflow.tooLittleSpaceForAFreshStack")}</p>` + h("retry", st("stack.workflow.resumeAndCheckWorkingFiles")) : ""}</div>
      <details data-options><summary>${sh("stack.workflow.advancedOptions")}</summary><div class="sk-grid">
      ${select(
        "normalize",
        st("stack.workflow.normalisation"),
        [
          ["global", st("stack.report.global")],
          ["local", st("stack.report.local")],
          ["none", st("stack.report.none")],
        ],
        s.normalize,
      )}
      ${select(
        "method",
        st("stack.workflow.combination"),
        [
          ["weighted", st("stack.report.weightedMean")],
          ["mean", st("stack.report.simpleMean")],
          ["median", st("stack.workflow.median")],
        ],
        s.method,
      )}
      ${select(
        "reject",
        st("stack.workflow.statisticalRejection"),
        [
          ["auto", st("stack.workflow.automatic")],
          ["sigma", st("stack.workflow.robustSigma")],
          ["winsor", st("stack.workflow.winsorisedSigma")],
          ["none", st("stack.workflow.none")],
        ],
        s.reject,
      )}
      ${check("cosmetic", st("stack.workflow.correctDefectivePixels"), s.cosmetic !== false)}
      <div class="science-pair">${check("drizzle", st("stack.workflow.drizzle2"), s.drizzle)}${scienceButton("drizzle")}</div>
      ${s.reject !== "none" ? ["low", "high"].map((k, i) => `<label>${i ? sh("stack.workflow.highThreshold") : sh("stack.workflow.lowThreshold")}<input type="text" inputmode="decimal" data-field="${k}" value="${fmt(i ? s.high : s.low, 20)}"></label>`).join("") : ""}</div>
      <h3>${sh("stack.workflow.weightTheLights")}</h3>${select("priority", st("stack.workflow.priority"), Object.entries(titles), s.priority, s.method !== "weighted")}
      ${s.method === "weighted" ? `<div class="sk-weights" style="--mean:${100 / max}%">${w.map((v, j) => `<button aria-label="${e(fileName(all[j].path))} · ${fmt(v)}" data-do="weight:${j}" class="${i === j ? "active" : ""}" style="height:${(100 * v) / max}%"></button>`).join("")}</div><p>${sh("stack.workflow.weightMean1WidthPxCorrectedNoise", { file: fileName(all[i].path), weight: fmt(w[i]), width: fmt(f.metrics.width), noise: fmt(f.metrics.noise * f.registration.gain, 5) })}</p>` : `<p>${sh("stack.workflow.thisMethodGivesExposuresEqualWeights")}</p>`}
      <div class="sk-line">${h("optionsReset", st("stack.workflow.restoreSuggestedSettings"))}${h("optionsUndo", st("stack.workflow.undoSettings"), false, !this.oldSettings)}</div></details>`;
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
    view.querySelector("h1")!.textContent = catalogueObjectLabel(match.name, sessionLanguage);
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
      const prep = await this.task<Prep>("prepare", { plan: compactPlan(plan) });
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
  private completeCalibration() {
    const source = this.p.reports[this.version];
    if (!source || this.recalibration) return;
    const snapshot = { project: this.p, dirty: this.dirty, prepared: this.prepared, version: this.version, source, scope: -1 };
    const sameInputs = JSON.stringify(retained(this.p).map(f=>f.hash).sort()) === JSON.stringify(allLights(source.plan).map(f=>f.hash).sort());
    this.p = structuredClone(this.p);
    // Repartir des métadonnées archivées, y compris si l'inventaire a été édité depuis.
    const sourceHashes = new Set(source.plan.groups.flatMap(g=>[...g.lights,...roles.flatMap(role=>g.calibration[role])].map(f=>f.hash)));
    this.p.frames = this.p.frames.filter(f=>!sourceHashes.has(f.hash));
    this.restorePlan(source);
    if (sameInputs && snapshot.project.scope) {
      this.p.scope = structuredClone(snapshot.project.scope);
      this.p.excluded = structuredClone(snapshot.project.excluded);
      this.refreshPick();
    }
    this.recalibration = snapshot;
    // Les choix de l'ancien bilan forment la base. Aucun choix automatique après l'import.
    this.navigate(CALIBRATION);
  }
  private cancelCalibration() {
    const saved = this.recalibration;
    if (!saved) return;
    this.recalibration = undefined;
    this.p = saved.project;
    this.dirty = saved.dirty;
    this.prepared = saved.prepared;
    this.version = saved.version;
    this.refreshPick();
    this.navigate(6);
  }
  private async importCalibration(paths: string[], role: Role, master: boolean) {
    const session = this.recalibration;
    if (!session) return;
    const inventory = await this.task<{ frames: Frame[]; issues: Issue[] }>("scan", { paths, library: [] });
    const imported = addCalibrationFrames(this.p, inventory.frames, inventory.issues, role, master);
    bindFrameFilters(this.p, new Set(imported.added.map(f => f.hash)));
    // Un seul lot compatible peut être proposé, mais aucune ambiguïté n'est tranchée.
    const ids = new Set(imported.accepted.map(f => f.hash));
    const lots = recalibrationOptions(this.p, role, session.scope);
    const eligible = lots.map((lot, index) => ({lot,index})).filter(({lot}) => !lot.errors.length && lot.frames.every(f => ids.has(f.hash)));
    if (eligible.length === 1) selectRecalibration(this.p, role, session.scope, eligible[0].index);
    this.invalidate();
    this.note = st("stack.resume.imported", { accepted: imported.accepted.length, ignored: imported.ignored.length + inventory.issues.length });
    this.noteDetail = [...imported.ignored.map(f=>`${f.path} · ${kinds[f.kind]}`),
      ...inventory.issues.map(issue=>`${issue.path} · ${reasonText(issue).text}`)].join("\n");
    this.render();
  }
  private async runCalibration() {
    const session = this.recalibration;
    if (!session) return;
    const review = recalibrationReview(this.p, session.source, this.economic);
    if (review.errors.length) throw Error(review.errors.join(" · "));
    if (!review.plans.length) return;
    this.recalibration = undefined;
    try { await this.run(true, review.plans); }
    catch(error) {
      this.recalibration = session;
      this.navigate(CALIBRATION);
      throw error;
    }
  }
  private async run(auto = false, requested?: Plan[]) {
    const pending = requested ?? (auto ? pendingPlans(this.p, this.economic) : plans(this.p, this.economic));
    if (!auto && !requested && pending.length !== this.prepared.length) throw Error(st("stack.workflow.checkTheLinksAgain"));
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
            ? st("stack.workflow.currentBatch", { index: i + 1, total: pending.length, filter: filterLabel(allLights(plan)[0].filter) || st("stack.calibration.unknownFilter"), nights: unique(allLights(plan).map((f) => f.night)).map(night => nightDate(night)).join(" + ") })
            : "";
        try {
          const report = await this.task<Report>("run", { plan: compactPlan(plan) });
          validateReport(report);
          done[i] = this.p.reports.push(report) - 1;
          this.dirty = true;
          this.remember(report.path);
        } catch (error) {
          // Une nuit inutilisable ne doit pas empêcher d’empiler les autres.
          if (pending.length < 2 || (this.cancelled && !done.length)) throw error;
          if (this.cancelled) break;
          failed.add(i);
          failures.push(`${nightDate(allLights(plan)[0].night)} · ${errorText(error)}`);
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
        ...pending.filter((_, i) => done[i] === undefined && !failed.has(i)).map((plan) => st("stack.workflow.stopped", { night: nightDate(allLights(plan)[0].night) })),
      );
    this.failures = failures;
    this.navigate(6);
    await this.space();
  }
  private async saveProject(asNew = false, path?: string) {
    if (this.recalibration) throw Error(st("stack.resume.finishDraft"));
    path ??= (!asNew && this.path) || (await save({ defaultPath: "Empilement.hpstack", filters: projectFilters })) || undefined;
    if (!path) return false;
    if (!path.endsWith(".hpstack")) path += ".hpstack";
    // Une seule copie par empreinte dans l’inventaire. Chaque bilan garde sa propre version.
    const frames = this.p.frames.map(({ filterChoice: _, ...frame }) => frame);
    await this.task("save", { path, project: { ...compactProject(this.p), frames, activeReport: this.version } });
    this.path = path;
    this.remember(path);
    this.dirty = false;
    const origin = this.origin();
    if (origin && !origin.project && this.p.reports.some((r) => r.hash === origin.hash)) this.link({ ...origin, project: path });
    this.render();
    return true;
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
    if (path.toLowerCase().endsWith(".hpstack")) {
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
    if (hash && hash !== r.hash) throw Error(st("stack.workflow.thisReportBelongsToADifferentStack"));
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
      for (const f of [...g.lights, ...roles.flatMap((k) => g.calibration[k])]) if (!frames.has(f.hash)) {
        const copy = structuredClone(f);
        frames.set(f.hash, copy);
        if (copy.filterChoice) (p.filterChoices ??= {})[f.hash] = copy.filterChoice;
      }
      const c = choice(p, g.lights[0]);
      for (const role of roles) c.links[role] = g.calibration[role].map((x) => x.hash);
      c.darkGainOverride = structuredClone(g.calibration.darkGainOverride);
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
    info.innerHTML = `<article><h2>${sh("stack.workflow.openingAndAnalysingTheFits")}</h2><progress></progress></article>`;
    this.dialog.append(info);
    try {
      const filterChoice = handoffFilterChoice(this.p, r);
      const filterSources = unique(reportLights(r).map(f => f.filterChoice?.raw ?? f.filter));
      const origin: Origin = { path: r.path, hash: r.hash, project: this.path, flatCoverage: flatCoverage(r), filterChoice, filterSources };
      if (await this.handoff(r.fits, origin, stackInput(r))) this.dialog.close();
    } finally {
      this.locked = false;
      layout.inert = false;
      info.remove();
    }
  }
  private corrected() {
    return this.chosen().filter(
      (f) => /\.(?:fits?|fts)$/i.test(f.path) && !f.master && !f.library && this.p.originals[f.hash] && this.p.originals[f.hash].kind !== "result",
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
        // Le nom de regroupement est indépendant de la fiche physique.
        if (p.originals[f.hash]) Object.assign(f, p.originals[f.hash]);
      } else {
        const edits: Partial<Labels> = {};
        for (const el of this.dialog.querySelectorAll<HTMLInputElement>("[data-edit]")) {
          const key = el.dataset.edit! as "filter" | "object" | "creator";
          if (el.value.trim()) edits[key] = el.value.trim();
        }
        const filter = this.dialog.querySelector<HTMLSelectElement>('[data-field="filterChoice"]')!.value;
        const custom = this.dialog.querySelector<HTMLInputElement>("[data-filter-custom]")!.value.trim();
        if (filter === "*" && !custom) throw Error(st("stack.workflow.specifyTheFilterModel"));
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
        st("stack.workflow.updateTheHeadersOfOriginalFitsFiles", { count: this.changes.length }),
        {
          title: st("stack.workflow.writingToOriginalFiles"),
          kind: "warning",
          okLabel: st("stack.workflow.writeToFitsFiles"),
          cancelLabel: st("stack.workflow.cancel"),
        },
      ))
    )
      return;
    const { updated, failure, failureMessage } = await this.task<{ updated: Frame[]; failure: string | null; failureMessage?: unknown }>("apply", {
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
      f.filterChoice = p.filterChoices?.[f.hash];
      p.frames[i] = f;
    }
    this.selectedIds.clear();
    this.refreshPick();
    // Les annulations gardent les anciennes empreintes.
    this.backup = this.previous = undefined;
    this.invalidate();
    const warning = failure ? reasonText({ reason: failure, reasonMessage: failureMessage }) : undefined;
    this.note = st("stack.workflow.headersCorrected", { count: updated.length, failure: warning?.text ?? "" });
    this.noteDetail = warning?.detail ?? "";
    this.render();
  }
  private async overlay() {
    const view = this.prepared[this.output];
    this.pair = undefined;
    this.pair = await this.task<Pair>("alignment", { ...view, plan: compactPlan(view.plan), index: this.index, zone: this.zone });
    this.render();
  }
  private async change(id: string, el: HTMLInputElement) {
    const p = this.p,
      v = el.value,
      [key, arg] = id.split(":");
    if (this.recalibration && key.startsWith("cal")) {
      if (key === "calScope") {
        const n = Number(v);
        if (Number.isInteger(n) && n >= -1 && n < calibrationGroups(p).length) this.recalibration.scope = n;
      }
      if (key === "calLink" && roles.includes(arg as Role) && Number.isInteger(Number(v))) {
        if (!selectRecalibration(p, arg as Role, this.recalibration.scope, Number(v))) throw Error(st("stack.workflow.incompatibleSet"));
        this.invalidate();
      }
      if (key === "calConfirm") {
        for (const g of scopedGroups(p, this.recalibration.scope)) choice(p,g[0]).confirmed = el.checked;
        this.invalidate();
      }
      this.render();
      this.dialog.querySelector<HTMLElement>(`[data-field="${CSS.escape(id)}"]`)?.focus({preventScroll:true});
      return;
    }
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
        if (lot?.errors.length) throw Error(st("stack.workflow.incompatibleSet"));
        this.previous = { key: groupKey(f), choice: JSON.stringify(c) };
        c.auto = false;
        if (role === "dark") delete c.darkGainOverride;
        c.links[role] = lot?.frames.map((x) => x.hash) ?? [];
        if (role === "flat") c.links.darkFlat = [];
        const linked = (k: Role) => p.frames.filter((x) => c.links[k]?.includes(x.hash));
        const all = { dark: linked("dark"), flat: linked("flat"), darkFlat: linked("darkFlat"), bias: linked("bias") };
        if (doubleBias(all)) {
          // Le dernier choix l’emporte sur celui qu’il rend inutile.
          const other = role !== "bias" ? "bias" : all.darkFlat.length ? "darkFlat" : "dark";
          if (other === "dark") delete c.darkGainOverride;
          c.links[other] = [];
          this.note = st("stack.workflow.removedTheyWereCorrectingTheSameBlack", { removed: kinds[other] });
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
        if (key === "low" || key === "high") s[key] = Math.max(1.5, Math.min(10, parseDecimal(v, sessionLanguage) || 3.5));
        else if (key === "drizzle") {
          if (el.checked && this.prepared.some((x) => x.prep.frames.length < 3))
            throw Error(st("stack.workflow.drizzleIsUnavailableWithFewerThanThree"));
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
  private gainPair() {
    const [, group, index] = this.openLine.split("-");
    const lights = this.groups()[Number(group)];
    return lights && gainOptions(this.p, lights)[Number(index)];
  }

  private async gainAction(action: string) {
    const pair = this.gainPair();
    if (!pair) throw Error(st("stack.gain.changed"));
    const { lights, darks, active, blocked } = pair;
    const c = choice(this.p, lights[0]);
    const key = JSON.stringify([groupKey(lights[0]), lights.map(f => f.hash), darks.map(f => [f.hash, f.gain])]);
    if (action === "confirm" || action === "skip" || action === "back") {
      this.gainPending = key;
      this.gainStage = action === "back" ? "offer" : action;
      return this.render();
    }
    if (action === "choose") {
      const items = await open({multiple:true,filters:acquisitionFilters});
      if (items?.length) {
        this.openLine = "";
        await this.scan(items);
      }
      return;
    }
    if (action === "summary") return this.navigate(SUMMARY);
    if (action === "accept" && !blocked && !active && this.gainStage === "confirm" && this.gainPending === key) {
      approveGain(this.p, lights, darks);
      this.gainStage = "offer";
      this.openLine = "gain-" + this.openLine.split("-")[1] + "-0";
    } else if ((action === "remove" && active) ||
               (action === "without" && this.gainStage === "skip" && this.gainPending === key)) {
      if (action === "remove") clearDark(c);
      this.openLine = "";
      if (action === "without") this.note = st("stack.gain.skipRisk");
    } else throw Error(st("stack.gain.changed"));
    this.gainPending = "";
    this.previous = undefined;
    this.invalidate();
    this.render();
  }

  private async action(id: string): Promise<void> {
    const p = this.p,
      [op, arg] = id.split(":"),
      i = +arg;
    const panel = this.dialog.querySelector<HTMLDialogElement>(".sk-report-panel[open]");
    if (panel) panel.close();
    // Une action choisie dans le détail d’une carte le referme.
    if (op === "gain") return this.gainAction(arg);
    if (op !== "line") this.openLine = "";
    switch (op) {
      case "completeCalibration":
        this.completeCalibration();
        await this.space();
        return;
      case "cancelCalibration":
        return this.cancelCalibration();
      case "runCalibration":
        return this.runCalibration();
      case "calFlatFilter":
        if (this.recalibration && declareFlatFilter(p,this.recalibration.scope,i)) {
          this.invalidate();
          this.render();
        }
        return;
      case "calFiles":
      case "calFolder": {
        const [role, mode] = arg.split("/");
        if (!this.recalibration || !roles.includes(role as Role)) return;
        const paths = await open({multiple:true,directory:op === "calFolder",filters:op === "calFolder"?[]:acquisitionFilters});
        if (!paths?.length) return;
        return this.importCalibration(typeof paths === "string"?[paths]:paths, role as Role, mode === "master");
      }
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
        if (this.recalibration) this.cancelCalibration();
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
        await this.saveProject(op === "saveAs");
        return;
      case "files":
      case "folders":
      case "library": {
        const items = await chooseInputs(op);
        if (!items?.length) return;
        if (op !== "library") return this.scan(items);
        this.setLibrary([...this.library, ...items]);
        return this.readLibrary();
      }
      case "checkLibrary": {
        this.openLine = "library";
        const button = this.dialog.querySelector<HTMLButtonElement>('[data-do="checkLibrary"]');
        if (button) button.textContent = st("stack.home.reading");
        await this.checkLibrary();
        if (button?.isConnected) button.textContent = st("stack.workflow.checkAgain");
        if (this.first && this.openLine === "library" && document.activeElement === document.body)
          this.refocus(this.unavailable.size ? "checkLibrary" : "line:library");
        return;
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
          `<h2>${sh("stack.workflow.creatingSoftware")}</h2><p>${e(p.issues[i].path)} · ${e(reasonText(p.issues[i]).text)}</p><input data-creator placeholder="${sh("stack.workflow.unknownNameOrSource")}" value="${e(p.issues[i].creator)}"><p>${sh("stack.workflow.clearTheFieldToRestoreAutomaticDetection")}</p>${h("setCreator:" + i, st("stack.workflow.applyToProject"))}${h("step:0", st("stack.workflow.cancel"))}`;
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
        if (a < 1 || a > b || b > +inputs[1].max) throw Error(st("stack.workflow.invalidRange"));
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
        if (!this.changes.length) this.note = st("stack.workflow.noFitsKeywordsToChange");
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
              st("stack.workflow.exclusionConsent"),
            { title: st("stack.workflow.setAside3") + label(ids) + " ?", okLabel: st("stack.workflow.setTheseExposuresAside"), cancelLabel: st("stack.workflow.keep") },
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
      case "reviewFlatFilter": {
        const flat = p.frames.find(f => f.hash === id.split(":")[2] && f.kind === "flat" && f.master);
        const lights = this.groups()[i];
        if (!flat || !lights) return;
        const key = groupKey(lights[0]);
        const group = selected(p).filter(f => groupKey(f) === key);
        this.selectedIds = new Set([...group, flat].map(f => f.hash));
        this.navigate(1);
        const filter = this.dialog.querySelector<HTMLSelectElement>('[data-field="filterChoice"]')!;
        // Simple proposition. Le projet reste intact jusqu’à « Appliquer au projet ».
        filter.value = flat.filter || lights[0].filter;
        filter.focus();
        return;
      }
      case "reviewMaster":
      case "links": {
        if (op === "reviewMaster") {
          this.group = Number(id.split(":")[2]);
          this.navigate(3);
        }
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
          !(await confirm(st("stack.workflow.doTheseFlatsUseTheSameFilter"), {
            okLabel: st("stack.workflow.confirmForThisPreview"),
            cancelLabel: st("stack.workflow.cancel"),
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
          throw Error(st("stack.workflow.theDarkIncludesTheBiasRemoveThe"));
        const summary = roles
          .map((k) => kinds[k] + " · " + (cal[k].length ? cal[k].length + " (" + desc(cal[k][0]) + ")" : st("stack.report.none")))
          .join("\n");
        if (
          !(await confirm(
            `${desc(f)}\n${summary}\n${cal.flat.length ? st("stack.workflow.iConfirmTheFilterAndOpticalSetup") : st("stack.workflow.withoutAFlatCheckVignettingAndDust")}${cautions(
              cal,
              g,
            )
              .map((x) => "\n⚠ " + x.text)
              .join("")}`,
            { title: st("stack.workflow.confirmFor") + label(g) + " ?", okLabel: st("stack.workflow.confirmThisGroup"), cancelLabel: st("stack.workflow.review") },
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
        this.gainStage = "offer";
        this.gainPending = "";
        this.openLine = this.openLine === arg ? "" : arg;
        if (this.openLine === "library") void this.checkLibrary();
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
          this.note = st("stack.workflow.verifiedCopy") + path;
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
    if (zone() !== st("stack.home.dropYourFolderHere")) throw Error("Zone de dépôt non rétablie.");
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
    // Un master à vérifier doit ouvrir le bon réglage sans valider le choix.
    for (const prefix of ["reviewFlatFilter:", "reviewMaster:dark:", "reviewMaster:flat:"]) {
      const action = this.dialog.querySelector<HTMLButtonElement>(`[data-do^="${prefix}"]`)?.dataset.do;
      if (!action) continue;
      const before = JSON.stringify(this.p.choices);
      await press(action);
      const field = prefix === "reviewFlatFilter:" ? "filterChoice" : "link:" + action.split(":")[1];
      if (document.activeElement?.getAttribute("data-field") !== field)
        throw Error("Le master proposé n’ouvre pas le réglage attendu.");
      await press("step:" + SUMMARY);
      if (before !== JSON.stringify(this.p.choices)) throw Error("Vérifier le master a modifié les associations.");
    }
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
        const warned = summarize(this.p).lines.some(line => line.id === "flat" && line.state !== "ok");
        if (warned !== !linked("flat").length) throw Error("Le récapitulatif ne suit pas le réglage des dark-flats.");
      }
      await press("line:flat");
      if (!this.dialog.querySelector(".sk-sheet")?.textContent?.includes(st("stack.calibration.becauseAnExposureThisShortCollectsVery")))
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
  /** Contrôle du formulaire et de sa persistance sans lancer d’empilement. */
  async smokeFilters(file: string, folder: string, personalId?:string) {
    this.testing = true;
    this.library = [];
    this.p = emptyProject();
    this.recent = [];
    this.show();
    this.p.folder = folder;
    await this.scan([file]);
    if (!this.p.frames.length) throw Error("Aucune image dans le scénario filtre.");
    this.selectedIds = new Set(this.p.frames.map(f => f.hash));
    this.navigate(1);
    const original = JSON.stringify(this.p.frames.map(f=>[f.hash,f.filter]));
    const raw = /\.xisf$/i.test(file) ? "ANTLIA_tri band" : "Antlia Tri-Band", name = personalId ? "Jardin II" : "Antlia Triband RGB Ultra";
    if (this.p.frames.some(f => f.filter !== raw)) throw Error("Nom Antlia absent de l’inventaire.");
    this.dialog.querySelector<HTMLButtonElement>("[data-filter-edit]")!.click();
    const picker = document.querySelector<HTMLDialogElement>(".filter-picker[open]")!;
    picker.querySelector<HTMLButtonElement>('[data-id="antlia-triband-rgb-ultra"]')!.click();
    if (picker.querySelectorAll(".fc-groups > span").length !== 3 || !picker.querySelector(".fc-meta"))
      throw Error("Fiche Antlia absente de l’inventaire.");
    picker.querySelector<HTMLButtonElement>('[data-variant="antlia-triband-rgb-ultra-ii"]')!.click();
    if (!picker.querySelector(".fc-groups")?.textContent?.includes("Hβ") || this.p.frames.some(f => f.filterChoice?.confirmed))
      throw Error("Comparaison des deux générations Antlia dans l’inventaire.");
    picker.querySelector<HTMLButtonElement>('[data-picker="back"]')!.click();
    if (personalId) {
      document.querySelector<HTMLButtonElement>(`.filter-picker [data-id="${personalId}"]`)!.click();
      document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="edit"]')!.click();
      if (document.querySelectorAll(".filter-picker [data-band]").length !== 2 ||
          document.querySelector(".filter-picker .sp-graph")?.getAttribute("aria-valuemax") !== "5")
        throw Error("Spectre absent de l’éditeur d’empilement.");
      document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="back"]')!.click();
      document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="use"]')!.click();
    } else {
      document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="manual"]')!.click();
      const input=this.dialog.querySelector<HTMLInputElement>("[data-filter-name]")!;
      if (input.value !== raw || this.dialog.querySelector<HTMLSelectElement>("[data-filter-kind]")?.value !== "multiband")
        throw Error("Le choix du projet de traitement a été repris dans l’inventaire.");
      input.value = name;
      input.dispatchEvent(new Event("input"));
      this.dialog.querySelector<HTMLButtonElement>("[data-filter-save]")!.click();
    }
    if(JSON.stringify(this.p.frames.map(f=>[f.hash,f.filter]))!==original)throw Error("Nom de regroupement modifié.");
    const path=await join(folder,"Filtre.hpstack");
    await this.saveProject(false,path);
    const reopened=await this.task<StackProject>("load",{path});
    validateProject(reopened);
    for (const {hash} of this.p.frames) {
      const choice = reopened.filterChoices?.[hash];
      const definition = choice?.snapshot?.definition;
      if (personalId && (!definition || !isPersonal(definition) || definition.spectrum?.curve?.points[2][1] !== 0.955))
        throw Error("Spectre perdu après réouverture de la pile.");
      if (!choice?.confirmed || choice.kind !== (personalId?"unknown":"light-pollution") || choice.name !== name ||
          (personalId ? choice.record?.id !== personalId : !choice.snapshot?.definition) ||
          choice.raw !== raw || !sameFilterChoice(choice, this.p.filterChoices?.[hash]))
        throw Error("Choix du filtre d’empilement perdu.");
    }
    this.dialog.close();
    return {path,choices:reopened.filterChoices,original};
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
    if (next?.dataset.do !== "step:3" || next.disabled || next.textContent !== st("stack.workflow.checkLinks"))
      throw Error("Bouton de poursuite perdu après le tri.");
    next.click();
    if (this.step !== 3) throw Error("Associations inaccessibles.");
    await this.action("step:2");
    if (retained(this.p).length !== all.length - 1 || !this.p.excluded.includes(all[index].hash)) throw Error("Tri perdu au retour.");
    await this.action("step:7");
    if (!this.dialog.querySelector("footer .primary")?.textContent?.includes(stackNumber(all.length - 1)))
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

  /** HP_UI_STACK=gain · deux lots de référence sur des copies FITS 304 / 302. */
  async smokeDarkGain(file: string, folder: string) {
    this.testing = true;
    this.library = [];
    this.recent = [];
    this.p = emptyProject();
    this.show();
    this.p.folder = folder;
    await this.scan([file]);
    setTriage(this.p, false);
    this.navigate(SUMMARY);
    const click = (id: string) => {
      const button = this.dialog.querySelector<HTMLButtonElement>(`[data-do="${id}"]`);
      if (!button || button.disabled || button.closest("[inert]") || !button.getClientRects().length)
        throw Error("Commande indisponible · " + id);
      button.click();
    };
    const current = () => choice(this.p, this.currentGroup()[0]);
    const manual = () => current().darkGainOverride;
    const strict = () => {
      if (manual() || current().links.dark?.length) throw Error("Association sans accord");
    };
    strict();
    click("line:gain-0-0");
    while (this.loading) await new Promise((resolve) => setTimeout(resolve, 25));
    const sheet = this.dialog.querySelector<HTMLElement>(".sk-gain")!;
    const tiles = [...sheet.querySelectorAll<HTMLElement>("[data-tile]")];
    if (tiles.length !== 2 || tiles.some(t => !t.style.backgroundImage || !t.clientWidth || !t.clientHeight))
      throw Error("Vignettes de calibration absentes");
    if (sheet.scrollWidth > sheet.clientWidth + 1) throw Error("Débordement du volet de gain");
    click("gain:skip");
    click("gain:without");
    strict();
    click("line:gain-0-0");
    click("gain:confirm");
    strict();
    click("gain:back");
    strict();
    click("gain:confirm");
    click("gain:accept");
    if (manual()?.lightGain !== 304 || manual()?.darkGain !== 302) throw Error("Accord perdu");
    click("gain:remove");
    strict();
    this.navigate(3);
    click("line:gain-0-0");
    click("gain:confirm");
    click("gain:accept");
    click("gain:summary");
    if (!this.dialog.querySelector(".sk-gain-open") || this.dialog.querySelector(".sk-sheet")) throw Error("Récapitulatif incomplet");
    const path = await join(folder, "Gain.hpstack");
    await this.saveProject(false, path);
    this.replace(emptyProject(), null);
    await this.load(path);
    this.navigate(3);
    if (!manual()) throw Error("Accord perdu à la réouverture");
    await this.action("calibration");
    if (!this.pair) throw Error("Aperçu absent");
    this.navigate(SUMMARY);
    await this.run(true);
    const r = this.p.reports[this.version];
    const a = r.plan.groups[0].calibration.darkGainOverride;
    if (!a || !this.dialog.querySelector(".sk-report .warn")?.textContent?.includes("302"))
      throw Error("Exception absente du bilan");
    await this.saveProject(false, path);
    this.dialog.close();
    return { language: sessionLanguage, path, report: r.path, poses: r.preparation.frames.length, approval: a };
  }

  async smokeSavedFilter(path: string) {
    this.testing = true;
    this.library = [];
    this.recent = [];
    this.show();
    await this.load(path);
    const report = this.p.reports[this.version];
    const c = report ? reportFilterChoice(this.p, report) : this.p.filterChoices?.[this.p.frames[0].hash];
    if (!c || !sameFilterChoice(c, this.p.filterChoices?.[this.p.frames[0].hash])) throw Error("Fiche absente de la pile");
    this.dialog.close();
    return c;
  }

  /** HP_UI_FILTERS=scan-library : un import par lancement, même index local. */
  async smokeLibraryScan(root: string) {
    const { observeScan } = await import("./stack-scan-autotest");
    this.testing = true;
    this.library = [await join(root, "library")];
    this.recent = [];
    this.p = emptyProject();
    this.show();
    const paths = [await join(root, "project")];
    const start = performance.now();
    const scan = await observeScan(this.dialog, () => this.task<{ frames: Frame[]; issues: Issue[] }>(
      "scan", { paths, library: this.library },
    ), true);
    if (!scan.result.frames.some(f => f.kind === "light")) throw Error("Aucune brute reconnue.");
    return {
      passed: true, elapsedMs: performance.now() - start, ...scan.checks,
      files: scan.result.frames.map(({ path, hash, kind, library }) => ({ path, hash, kind, library })),
      issues: scan.result.issues,
    };
  }

  /** HP_UI_FILTERS=scan-progress : vraie lecture, premier import puis actualisation. */
  async smokeScan(file: string, folder: string) {
    const { observeScan } = await import("./stack-scan-autotest");
    this.testing = true;
    this.library = [];
    this.recent = [];
    this.p = emptyProject();
    this.show();
    const read = () => this.task<{ frames: Frame[]; issues: Issue[] }>("scan", { paths: [file], library: [] });
    const first = await observeScan(this.dialog, read, true);
    if (!first.result.frames.length) throw Error("Aucune acquisition réelle reconnue.");
    this.p.frames = first.result.frames;
    this.p.paths = [file];
    this.p.target = targetKey(first.result.frames[0]);
    this.navigate(1);
    const refresh = await observeScan(this.dialog, read, true);
    if (JSON.stringify(first.result) !== JSON.stringify(refresh.result)) throw Error("L’aperçu change l’inventaire.");
    const empty = await observeScan(this.dialog, () => this.task("scan", { paths: [folder], library: [] }), false);
    const library = await observeScan(this.dialog, () => this.task("scan", { paths: [], library: [file] }), false, true);
    return { passed: true, first: first.checks, refresh: refresh.checks, empty: empty.checks, library: library.checks, files: first.result.frames.map(f => ({ path: f.path, hash: f.hash })), unchangedInventory: true };
  }

  /** HP_UI_FILTERS=stack-calibration : calculs natifs, sources de test intactes. */
  async smokeCalibration(file: string, folder: string, visual = false) {
    this.testing = true;
    this.library = [];
    this.recent = [];
    this.p = emptyProject();
    this.show();
    const inventory = await this.task<{frames:Frame[];issues:Issue[]}>("scan", {paths:[await join(file,"lights")],library:[]});
    this.p.frames = inventory.frames;
    const lights = this.p.frames.filter(f=>f.kind === "light");
    if (lights.length < 3) throw Error("Le contrôle exige au moins trois lights réelles.");
    this.p.paths = lights.map(f=>f.path);
    this.p.scope = {mode:"together",hashes:lights.map(f=>f.hash)};
    this.p.target = targetKey(lights[0]);
    this.p.folder = folder;
    this.p.excluded = [lights.at(-1)!.hash];
    bindFrameFilters(this.p,new Set(lights.map(f=>f.hash)));
    recipe(this.p).nights = "together";
    for (const group of calibrationGroups(this.p)) choice(this.p,group[0]).confirmed = true;
    await this.run(true);
    const source = this.p.reports[this.version];
    const original = JSON.stringify(source), project = JSON.stringify(this.p);
    const selection = JSON.stringify([this.p.scope,this.p.excluded]);
    const enter = async () => {
      if (!this.dialog.querySelector('[data-do="completeCalibration"]')) throw Error("Accès à la calibration absent du bilan.");
      await this.action("completeCalibration");
      if (JSON.stringify([this.p.scope,this.p.excluded]) !== selection) throw Error("Sélection ou exclusion perdue.");
    };
    await enter();
    await this.importCalibration([await join(file,"bad")],"dark",false);
    if (recalibrationReview(this.p,source).affected) throw Error("Master incompatible associé.");
    await this.action("cancelCalibration");
    if (JSON.stringify(this.p) !== project) throw Error("Annulation incomplète du brouillon.");
    await enter();
    await this.importCalibration([await join(file,"darks")],"dark",false);
    if (!recalibrationReview(this.p,source).affected) throw Error("Darks non associés. " + this.note);
    await this.importCalibration([await join(file,"flats")],"flat",false);
    if (this.dialog.querySelector('[data-do="calFlatFilter:0"]')) await this.action("calFlatFilter:0");
    const option = recalibrationOptions(this.p,"flat",-1).findIndex(o=>!o.errors.length);
    if (option < 0) throw Error("Aucun lot de flats compatible.");
    const select = this.dialog.querySelector<HTMLInputElement>('[data-field="calLink:flat"]')!;
    select.value = String(option);
    await this.change("calLink:flat",select);
    if (recalibrationReview(this.p,source).plans.length) throw Error("Montage des flats non confirmé accepté.");
    const check = this.dialog.querySelector<HTMLInputElement>('[data-field="calConfirm"]')!;
    check.checked = true;
    await this.change("calConfirm",check);
    const review = recalibrationReview(this.p,source);
    if (!review.plans.length || review.errors.length) throw Error("Recalcul non disponible. " + review.errors.join(" · "));
    while (this.loading) await new Promise(resolve=>setTimeout(resolve,25));
    const page = this.dialog.querySelector<HTMLElement>(".sc-editor")!;
    const run = this.dialog.querySelector<HTMLButtonElement>('[data-do="runCalibration"]')!;
    if (page.scrollWidth > page.clientWidth+1 || run.disabled || run.getBoundingClientRect().bottom > innerHeight+1) throw Error("Parcours de calibration tronqué.");
    const loaded = this.dialog.querySelectorAll('.sc-editor [data-tile][style*="background-image"]').length;
    if (!loaded) throw Error("Vraies vignettes absentes.");
    if (visual) return {passed:true,ready:true,loaded,folder};
    await this.action("runCalibration");
    const updated = this.p.reports[this.version];
    if (this.p.reports.length !== 2 || JSON.stringify(this.p.reports[0]) !== original) throw Error("Premier bilan remplacé.");
    if (updated.preparation.masters.length < 2) throw Error("Masters non créés.");
    await this.task("verify",{path:source.fits,hash:source.hash});
    await enter();
    const master = updated.preparation.masters.find(m=>m.frame.kind === "dark")!;
    await this.importCalibration([master.frame.path],"dark",true);
    if (!this.dialog.querySelector('.sc-master [data-tile]')) throw Error("Master disponible non représenté.");
    await this.action("cancelCalibration");
    const saved = await join(folder,"Calibration.hpstack");
    await this.saveProject(true,saved);
    this.replace(emptyProject(),null);
    await this.load(saved);
    if (this.p.reports.length !== 2 || JSON.stringify(this.p.reports[0]) !== original) throw Error("Bilans perdus à la réouverture.");
    return {passed:true,language:sessionLanguage,source:source.fits,updated:updated.fits,oldHash:source.hash,newHash:updated.hash,
      masters:updated.preparation.masters.map(m=>({kind:m.frame.kind,sources:m.sources.length})),loaded,saved,selectionPreserved:true,cancelled:true,incompatibleBlocked:true};
  }
  async smoke(file: string, folder: string, separate: boolean, auto = false, review = false, filterId?: string) {
    this.testing = true;
    this.library = [];
    this.recent = [];
    this.show();
    if (!this.dialog.open) throw Error("Ouverture de l’empilement impossible.");
    if (this.dialog.querySelector(".sk-start h1")?.textContent !== st("stack.home.stackYourImages"))
      throw Error("Langue de l’accueil d’empilement incohérente.");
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
      if (filterId) this.selectedIds = new Set(all.map(f => f.hash));
      this.navigate(1);
      if (filterId) {
        this.dialog.querySelector<HTMLButtonElement>("[data-filter-edit]")!.click();
        document.querySelector<HTMLButtonElement>('.filter-picker [data-tab="mine"]')!.click();
        document.querySelector<HTMLButtonElement>(`.filter-picker [data-id="${filterId}"]`)!.click();
        document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="use"]')!.click();
        if (selected(this.p).length !== all.length || all.some(f => f.filterChoice?.record?.id !== filterId))
          throw Error("Choix de la pile incomplet");
        this.selectedIds.clear();
      }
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
        await invoke("open_image", { path: r.fits, stackInput: { ...input, ...invalid } }, nativeInvokeOptions);
      } catch (error) {
        rejected = typeof error === "object" && error !== null && "code" in error && ["error.stack.handoff.fitsVersion", "error.stack.handoff.fitsMetadata"].includes(String(error.code));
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
    if (auto && !file.endsWith(".json") && this.p.folder === folder) {
      // Uniquement dans le dossier neuf créé par autotest_config pour ce scénario.
      const cache = await stackCache(folder);
      if (!cache.bytes || !cache.token) throw Error("Mesures du calcul introuvables.");
      const cleanup = await stackCache(folder, cache.token);
      if (cleanup.released !== cache.bytes || (await stackCache(folder)).bytes)
        throw Error("Libération des fichiers de travail incomplète.");
    }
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
      language: sessionLanguage,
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
