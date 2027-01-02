import { SaveRequests, confirmChanges, dismissPlanetary, guardClose, whenIdle } from "./ui/project-commands.ts";
import { ProjectRecovery, type RecoveryCopy, workState } from "./ui/project-recovery.ts";
import { installVersionNotice } from "./ui/version-notice-view.ts";
import { signedUpdate } from "./ui/signed-update.ts";
import { multizoneSetting } from "./ui/planetary/experimental-setting";
import { settingsTabs } from "./ui/settings-tabs";
import { applicationLanguageEnabled, display, displayPercent, errorText, languageSelection, native, nativeText, sessionLanguage, t } from "./i18n/session.ts";
import { invoke } from "./i18n/ipc.ts";
import { nativeCancelled } from "./i18n/native.ts";
import { stepName } from "./ui/step-text.ts";
import { translateWindow } from "./i18n/window-text.ts";
import { PreviewCancellation } from "./ui/preview-cancellation";
import { comparisonPresentation } from "./ui/step-comparison";
import { bindDivider, divider, position } from "./ui/comparison";
import { installRecipeViewer } from "./ui/recipe-viewer";
import { installLanguageSetting } from "./ui/language-setting";
import { Planetary } from "./ui/planetary/controller";
import { Stacking } from "./ui/stacking";
import { filterCatalogue, isPersonal, changeFilter, sameFilterChoice, loadFilters, library, matchFilters, type FilterChoice } from "./ui/filter-model";
import type { Origin } from "./ui/stack-model";
import { installNaming, suggestedStem } from "./ui/project-name";
import { listen } from "@tauri-apps/api/event";
import { appliedColor } from "./ui/color-method";
import { variantPlan } from "./ui/variant-plan";
import { askRecordedResume, hasFollowingResults } from "./ui/recorded-resume";
import { ProjectVersions, type VersionFamily, type ProjectVersion } from "./ui/project-versions";
import { askDraftNavigation } from "./ui/draft-navigation";
// HelloPhotons : le chef d'orchestre de l'interface.
// Il relie les composants (tuiles, panneau d'étape, historique, visionneuse) aux commandes du moteur.
// Parallèle PHP : le contrôleur frontal qui reçoit les clics et appelle les services.

import { Channel } from "@tauri-apps/api/core";
import { completedTransition, stepNumber } from "./ui/step-navigation";
import { installAppMenu, type AppMenu } from "./ui/app-menu";
import { getVersion } from "@tauri-apps/api/app";
import { dirname, join } from "@tauri-apps/api/path";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm as confirmDialog, message, open, save } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { FrameMeter, Series, fmt } from "./metrics";
import type { Identity, Opened, ProjectView, StepView } from "./types";
import "./ui/action-button";
import type { History } from "./ui/history";
import "./ui/history";
import type { BoostParams, BoostPreparation } from "./ui/boost-form";
import { ReferenceOverlay, type ColorView } from "./ui/color-form";
import type { DustDisplay, DustEdit, DustNotice, DustSearch, DustView } from "./ui/dust-form";
import { dustAt, DustOverlay } from "./ui/dust-overlay";
import { answered, type ShareAction, type ShareReply } from "./ui/dust-share";
import { EditQueue } from "./ui/edit-queue";
import { CropOverlay } from "./ui/crop-overlay";
import { DetailLoupe } from "./ui/detail-loupe";
import type { NoiseParams, NoisePreparation, NoiseWarning } from "./ui/noise-form";
import { ExternalTools } from "./ui/external-tools";
import { StarNetSettings } from "./ui/starnet-settings";
import type { Frame } from "./ui/crop-form";
import type { GradientTab, GradientView, SkyPoint, SkyTool } from "./ui/gradient-form";
import type { CornerGaps } from "./ui/graxpert-gradient";
import { GradientOverlay } from "./ui/gradient-overlay";
import { ViewTabs } from "./ui/view-tabs";
import { installSprite } from "./ui/icons";
import type { ExportOptions, ExportWorkspace } from "./ui/export-form";
import { FinishLabels, type FinishLabel } from "./ui/finish-labels";
import { nextPendingStep, stepOrder, type PanelEvent, type SharpPreparation, type StepPanel } from "./ui/step-panel";
import { installWelcome } from "./ui/welcome";
import { articlesById } from "./wiki/catalogue";
import { closeFiche, initWiki } from "./wiki/ui";
import { publishNoisePreview } from "./wiki/noise/preview";
import type { StepTile } from "./ui/step-tile";
import "./ui/step-tile";
import { Viewer, type Rect, type Side, type ViewPosition } from "./viewer";

const filtersReady = loadFilters();
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
translateWindow(document);
installSprite();
if (applicationLanguageEnabled) installLanguageSetting($("language-setting"), languageSelection);
installRecipeViewer(() => !!project, sessionLanguage);
let appMenu: AppMenu | undefined;

const viewer = new Viewer($<HTMLCanvasElement>("view"));
const displayMode = $("display-mode");
if (viewer.mode !== "webgl2") {
  displayMode.hidden = false;
  displayMode.textContent = viewer.mode === "canvas2d"
    ? t("ui.app.fallbackDisplayModeActive")
    : t("ui.app.imageDisplayUnavailableOnThisDevice");
}
const cropOverlay = new CropOverlay($("img"));
const finishLabels = new FinishLabels($("img"));
const gradientOverlay = new GradientOverlay($("view-panel"));
const gradientTabs = new ViewTabs<GradientTab>([
  ["image", t("ui.app.image")], ["model", t("ui.app.removedGradient")], ["sky", t("ui.app.detectedSky")],
], $("view-panel"), t("ui.app.gradientViews"));
$("view-controls").prepend(gradientTabs.element);
const gradientLegend = document.createElement("p");
gradientLegend.className = "gradient-legend";
gradientLegend.hidden = true;
$("view-controls").append(gradientLegend);
const skyStatus = document.createElement("p");
skyStatus.className = "gradient-legend";
skyStatus.setAttribute("role", "status");
$("view-controls").append(skyStatus);
type ColorTab = "image" | "stars";
const colorTabs = new ViewTabs<ColorTab>([
  ["image", t("ui.app.image")], ["stars", t("ui.app.referenceStars")],
], $("view-panel"), t("ui.app.colourViews"), "color");
$("view-controls").prepend(colorTabs.element);
const referenceOverlay = new ReferenceOverlay($("view-panel"), $("view-controls"), viewer.canvas);
const dustOverlay = new DustOverlay($("view-panel"));
const dustTabs = new ViewTabs<DustDisplay>([
  ["color", t("dust.view.colour")], ["mono", t("dust.step.mono")], ["sky", t("dust.view.sky")],
], $("view-panel"), t("dust.step.views"), "dust");
const dustControls = document.createElement("div");
dustControls.className = "dust-views";
dustControls.innerHTML = `<div class="view-tabs"><button type="button" id="dust-guides" aria-pressed="true">${t("dust.view.guides")}</button></div>`;
dustControls.hidden = true;
dustControls.prepend(dustTabs.element);
$("view-controls").prepend(dustControls);
const imageBadge = document.createElement("p");
imageBadge.className = "gradient-legend";
imageBadge.hidden = true;
$("view-controls").append(imageBadge);
const panel = document.querySelector<StepPanel>("hp-step-panel")!;
const noiseLoupe = new DetailLoupe($("img"));
noiseLoupe.onMove = scheduleNoisePreview;
noiseLoupe.onLocate = (frame) => {
  const { x, y, w, h } = viewer.visibleRect();
  const centerX = frame.x + frame.width / 2;
  const centerY = frame.y + frame.height / 2;
  if (centerX >= x && centerX < x + w && centerY >= y && centerY < y + h) return;
  const { center, scale } = viewer.position();
  viewer.pan((center[0] - centerX) * scale, (center[1] - centerY) * scale);
  scheduleDetail();
};
let opticsPreview = false;
let graxpertGradientPreview = false;
let graxpertAdjusted = false;
let gaiaPreview = false;
let finishPreview = false;
let finishPreviewRequest = 0;
let finishPreviewTimer: number | undefined;
let pendingFinishPreview: ExportOptions | undefined;
let exportWaiting = false;
let previewingFinish = false;
let noiseRevision = 0;
let noiseTimer = 0;
let noisePainting = false;
let noiseCheckRevision = 0;
let noiseCheckTimer = 0;
let noiseChecking = false;
let nxtPreviewIntensity: number | null = null;
let noiseComparisonTimer = 0;
const history = document.querySelector<History>("hp-history")!;
const meter = new FrameMeter();
const stepMs = new Series(); // clic sur l'étape → nouvelle image à l'écran
const detailMs = new Series(); // arrêt du mouvement → zone nette à l'écran

let project: ProjectView | null = null;
let projectPath: string | null = null;
interface RecordedSettings {
  project: ProjectView;
  params: Record<string, unknown>;
  index: number;
  dust: DustView | null;
}
let recordedSettings: (RecordedSettings & {step: number; revision: number}) | null = null;
let reviewingRecordedStep = false;
const projectVersions = new ProjectVersions($("project-versions"), version => { void switchProjectVersion(version); });
let savedProjectState = "";
let revisionVariantProtected=false;
const recovery = new ProjectRecovery();
let opening = false;

let current = 1; // étape affichée à droite
let activeStep = 1; // le parcours garde sa place pendant la consultation d'une ancienne étape
let timings: { readMs: number; prepareMs: number; analyzeMs: number; openMs?: number } | null = null;
let memMb: number | undefined;
let busy = false;
/** Vrai : on montre l'image réelle, sans l'éclaircissement d'écran (phase 1 seulement). */
let raw = false;
/** Vrai : l'écran montre l'image d'avant le recadrage, pour ajuster le cadre (étape 2 faite). */
let sourceMode = false;
let colorTab: ColorTab = "image";
let colorRequest = 0;
let gradientTab: GradientTab = "image";
let gradientRequest = 0;
let gradientTimer = 0;
let skyCursor: SkyPoint | null = null;
let skyCorner: SkyPoint | null = null;
let dustDisplay: DustDisplay = "sky";
let dustGuides = true;
let dustCursor: SkyPoint | null = null;
let dustNudged = false;
/** La demande de partage se fait une fois, quand la sélection vient d’être appliquée. */
let dustShareDue = false;
let renderGeneration = 0;
let stepSelection = 0;
let starPreview=false;
let greenDraft: number | null = null;
let compareGreenResult = false;
let greenTimer = 0;
let boostFrame = 0;
let boostPainting = false;
let boostRevision = 0;

/** Les 10 étapes, telles qu'affichées avant toute ouverture (miroir du catalogue Rust). */
const BLANK: StepView[] = ["load", "crop", "grad", "color", "sharp", "noise", "stretch", "stars", "boost", "export"].map((key, i) => ({
  number: i + 1,
  key,
  name: native.step(i + 1, "name"),
  action: i === 0 ? native.step(1, "action") : "",
  lead: i === 0 ? native.step(1, "lead") : "",
  phase: i < 6 ? 1 : 2,
  optional: [5, 6, 8].includes(i + 1),
  skippable: i > 0 && i < 9,
  state: "todo",
  adjustable: false,
  advice: { level: "unavailable", title: "", sentence: "" },
}));

const steps = () => project?.steps ?? BLANK;

function showImageDimensions(name: string, width: number, height: number) {
  $("file").textContent = t("ui.app.projectDimensions", {
    name,
    width: sessionLanguage === "fr" ? String(width) : display.number(width),
    height: sessionLanguage === "fr" ? String(height) : display.number(height),
  });
}

// ---------- Affichage de l'image ----------

/** Taille maximale de la couche de base (plus grand côté, en pixels). */
const BASE_SIDE = viewer.mode === "canvas2d" ? 1280 : 2048;

/** Lire un résultat antérieur ne restaure jamais le curseur de l’historique. */
function recordedStep() {
  const step = project?.steps.find(s => s.number === current);
  if (step && recordedSettings?.step === current) {
    const saved = recordedSettings.project;
    return {...step,frame:step.frame ?? {width:saved.width,height:saved.height,stretched:saved.stretched,
      canCompare:saved.canCompare,stretchResultCustom:saved.stretchResultCustom}};
  }
  return step && step.state !== "todo" && (!step.adjustable || reviewingRecordedStep) && current !== 10 ? step : null;
}

function displayedStretch() {
  if (reviewingRecordedStep && !recordedStep()?.frame) return project?.stretched;
  if (current === 6 && project?.noiseReplaysLater) return false;
  return recordedStep()?.frame?.stretched ?? project?.stretched;
}

/** Demande à Rust les pixels d'une zone, et les envoie à la carte graphique. */
async function fetchLayer(side: Side, kind: "base" | "detail", rect: Rect, outW: number, outH: number) {
  if (viewer.mode === "unavailable") return;
  const generation = renderGeneration;
  const detail = detailGen;
  const saved = recordedStep();
  const outdated = () => generation !== renderGeneration || (kind === "detail" && detail !== detailGen);
  const graxpertStep = current === 3 || current === 6 ? current : null;
  const onDisplay = graxpertStep && side === "after" && kind === "base" && !raw
    ? new Channel<boolean>() : null;
  let adjusted = false;
  let uploaded = false;
  if (onDisplay) onDisplay.onmessage = value => {
    adjusted = value;
    if (uploaded && !outdated()) showDisplayAdjustment(adjusted);
  };
  const buf = await invoke<ArrayBuffer>("render_view", reviewingRecordedStep ? {
    // Un zoom ou un déplacement ne doit pas envoyer les réglages du brouillon
    // au moteur avant la confirmation, y compris pour le débruitage rejouable.
    recordedStep: saved?.frame ? current : null,
    graxpertStep: saved?.frame ? graxpertStep : null,
    onDisplay,
    sharedStretch: viewer.split !== null && current !== 4 && current !== 7,
    after: side === "after", raw,
    starLayer: current === 8 ? panel.starLayer : null,
    ...rect, outW, outH,
  } : {
    graxpertStep, onDisplay,
    recordedStep: saved?.frame ? current : null,
    sharedStretch: viewer.split !== null && current !== 4 && current !== 7
      && steps().find(step => step.number === current)?.state === "done",
    after: side === "after", raw, gradientSky: gradientTab === "sky", displayPreview: sourceMode,
    integratedColorPreview: integratedColorPreview() ? panel.color.params : null,
    dustView: dustShown() ? dustDisplay : null,
    colorReferences: current === 4 && colorTab === "stars",
    gradientPreview: manualGradientPreview() ? panel.gradient.params : null,
    stretchComparison: viewer.split !== null || !raw && panel.stretchPreviewReady && current === 7 && panel.stretchComparisonDraft ? stretchComparison() : null,
    stretchGreen: panel.stretchComparisonDraft ? panel.stretchGreen : null,
    boostPreview: boostPreview(),
    boostMask: current===9 ? panel.boost.mask : null,
    boostStars: current===9 && project?.hasStarLayers ? panel.starMix : null,
    finishPreview, gaiaPreview, starPreview:current===8 && starPreview?panel.starEngine:null, starLayer: current === 8 && (project?.hasStarLayers || starPreview) ? panel.starLayer : null,
    opticsOptions: panel.opticsOptions, nativeOptics: panel.nativeOptics,
    nxtPreview: nxtPreviewIntensity, opticsPreview, sharpPreview: opticsPreview && current === 5 ? panel.bxtSettings : null, graxpertGradientPreview, graxpertNoisePreview: panel.noise.params?.engine === "graxpert",
    noiseComparison: noiseComparison(),
    greenPreview: greenDraft ?? (viewer.split !== null ? greenComparison() : null),
    ...rect, outW, outH,
  }).catch(error => {
    // Le refus d’une vue déjà quittée n’apprend rien.
    if (!outdated()) throw error;
    return null;
  });
  if (!buf || outdated()) return;
  viewer.upload(side, kind, rect, outW, outH, new Uint8Array(buf));
  uploaded = true;
  if (kind === "base" && side === "after") showDisplayAdjustment(adjusted);
}

const sides = (): Side[] => (viewer.split === null ? ["after"] : ["before", "after"]);

async function fetchBase(only: Side[] = ["before", "after"]) {
  if (!project) return;
  // La taille affichée : celle de l'image courante, ou de l'image d'avant quand on ajuste un recadrage.
  const [W, H] = [viewer.imgW, viewer.imgH];
  const k = Math.min(1, (boostPreview() ? 896 : BASE_SIDE) / Math.max(W, H));
  const full = { x: 0, y: 0, w: W, h: H };
  const [w, h] = [Math.max(1, Math.round(W * k)), Math.max(1, Math.round(H * k))];
  await Promise.all(only.map((s) => fetchLayer(s, "base", full, w, h)));
}

/** Après un mouvement : si on est zoomé au-delà de la couche de base, on demande la zone visible en net. */
let detailGen = 0;
let detailTimer = 0;
function scheduleDetail() {
  clearTimeout(detailTimer);
  if (viewer.mode === "canvas2d") {
    detailGen++;
    viewer.drop("before", "detail");
    viewer.drop("after", "detail");
  }
  detailTimer = window.setTimeout(() => void fetchDetail().catch(showViewError), 120);
}
async function fetchDetail() {
  if (!project || gradientTab === "model") return;
  const gen = ++detailGen;
  const r = viewer.visibleRect();
  if (viewer.view.scale <= viewer.baseScale("after") * 1.05 || r.w < 1 || r.h < 1) {
    for (const s of ["before", "after"] as Side[]) viewer.drop(s, "detail");
    return;
  }
  const k = Math.min(viewer.view.scale, 1, boostPreview() ? 1400 / Math.max(r.w, r.h) : 1);
  const [outW, outH] = [Math.max(1, Math.round(r.w * k)), Math.max(1, Math.round(r.h * k))];
  const t0 = performance.now();
  await Promise.all(sides().map((s) => fetchLayer(s, "detail", r, outW, outH)));
  if (gen !== detailGen) return;
  // La mesure attend le rendu, qui peut être suspendu si la fenêtre n’est pas visible.
  requestAnimationFrame(() => {
    if (gen === detailGen) detailMs.add(performance.now() - t0);
  });
}

// Une fenêtre masquée peut suspendre requestAnimationFrame sur macOS : un traitement
// terminé doit tout de même pouvoir valider son état et rendre la main.
const nextFrame = () => new Promise<number>(resolve => {
  const frame=requestAnimationFrame(time=>{clearTimeout(fallback);resolve(time);});
  const fallback=window.setTimeout(()=>{cancelAnimationFrame(frame);resolve(performance.now());},100);
});

/** Après chaque action : on redemande les images (base + zone nette) sans changer le cadrage. */
async function refreshImage() {
  renderGeneration++;
  detailGen++;
  for (const side of ["before", "after"] as const) viewer.drop(side, "detail");
  await fetchBase();
  await fetchDetail();
}

// ---------- Rendu de l'interface ----------

function renderSteps() {
  for (const phase of [1, 2] as const) {
    const box = $(`p${phase}`);
    const list = steps().filter((s) => s.phase === phase).sort((a, b) => stepOrder(a.number) - stepOrder(b.number));
    while (box.children.length > list.length) box.lastElementChild?.remove();
    while (box.children.length < list.length) box.append(document.createElement("hp-step-tile"));
    list.forEach((s, i) => {
      const tile = box.children[i] as StepTile;
      tile.step = s;
      tile.current = s.number === current;
      tile.active = s.number === activeStep;
    });
    $(`ph${phase}`).classList.toggle("cur", (stepOrder(current) <= 6 ? 1 : 2) === phase);
  }
  history.project = project;
}

async function showStep(n: number, previewStretch = true, discard = false) {
  if (automaticPreview) await stopAutomatic();
  else clearAutomaticSchedule();
  const wasDust = dustShown();
  if (current === 12) await dustEdits.idle();
  const wasRecorded = !!recordedStep() || (current === 6 && project?.noiseReplaysLater);
  if (discard) panel.discardDraft();
  else panel.leaveStep();
  const selection = ++stepSelection;
  const leavingOptics = current === 11 && n !== 11;
  starPreview=false;
  hideNoiseLoupe();
  const wasOpticsPreview = opticsPreview || gaiaPreview || finishPreview || graxpertGradientPreview || (current === 8 && !!project?.hasStarLayers);
  gaiaPreview = false;
  finishPreview = false;
  finishPreviewRequest++;
  finishLabels.setLabels([]);
  window.clearTimeout(finishPreviewTimer);
  pendingFinishPreview = undefined;
  graxpertGradientPreview = false;
  opticsPreview = false;
  const wasNxtPreview = nxtPreviewIntensity !== null;
  nxtPreviewIntensity = null;
  const wasBoost = clearBoostPreview() || (current===9 && !!project?.hasStarLayers);
  const wasColor = current === 4;
  const wasStars = colorTab === "stars";
  colorTab = "image";
  colorRequest++;
  colorTabs.show(false, colorTab);
  referenceOverlay.show([]);
  const wasGreen = greenDraft !== null;
  clearGreenPreview();
  const wasSky = gradientTab === "sky" || manualGradientPreview();
  clearTimeout(gradientTimer);
  gradientRequest++;
  gradientTab = "image";
  renderGeneration++;
  updateGradientViews(false);
  // En quittant l'étape 7, l'aperçu de l'étirement disparaît de l'écran.
  const leavingStretch = current === 7 && (n !== 7 || discard) && !!project;
  if (leavingStretch) {
    if (discard) panel.stopStretchPreview();
    await invoke("clear_preview").catch(showViewError);
  }
  if (selection !== stepSelection) return;
  if (current === 12 && n !== 12) {
    clearDustCursor();
    clearTimeout(detailTimer);
    dustShareDue = false;
    await invoke("dust_close").catch(error => setNote(errorText(error)));
    if (selection !== stepSelection) return;
  }
  graxpertAdjusted = false;
  recordedSettings = null;
  reviewingRecordedStep = false;
  current = n;
  renderSteps();
  updateGreenSuggestion();
  const s = steps().find(step => step.number === n);
  if (!s) return;
  reviewingRecordedStep = !!project && s.state === "done" && n !== 1 && n !== 10 && hasFollowingResults(project.history, n);
  if (project && reviewingRecordedStep) {
    const revision = project.revision;
    const recorded = await invoke<RecordedSettings>("recorded_step_settings", {step:n}).catch(() => null);
    if (selection !== stepSelection) return;
    if (recorded) recordedSettings = {...recorded, step:n, revision};
  }
  const saved = recordedStep();
  if (isPendingOpticsStep(s)) setCompare(false, false);
  let params: Record<string, unknown> | null = recordedSettings?.params ?? null;
  // Seuls les traitements du registre ont des réglages proposés par le moteur.
  let settingsError = "";
  if (!saved && project && [2, 3, 4, 5, 6, 7, 9].includes(n) && s.advice.level !== "unavailable") {
    try {
      params = await invoke<Record<string, unknown>>("default_params", { step: n });
    } catch (error) {
      settingsError = t("ui.app.settingsUnavailable", {detail: errorText(error)});
    }
  }
  if (selection !== stepSelection) return;
  const sourceKey = recordedSettings ? `recorded:${recordedSettings.revision}:${n}`
    : project && (!saved || n===1) ? await invoke<string>("draft_source_key",{step:n}).catch(error => {
      if (selection === stepSelection) setNote(t("ui.app.settingsUnavailable", {detail: errorText(error)}));
      return "";
    }) : "";
  if(selection!==stepSelection)return;
  // Deux interprétations du même fichier ne partagent pas leurs brouillons couleur.
  const draftKey = n === 4 && sourceKey && project?.identity
    ? JSON.stringify([sourceKey, project.identity.imageType, project.identity.filterChoice])
    : sourceKey;
  const recordedView = recordedSettings?.project;
  const editingStep = recordedView?.steps.find(step => step.number === n);
  panel.show(recordedView ?? project, editingStep ? {...editingStep, adjustable:true} : reviewingRecordedStep ? {...s,adjustable:false} : s, params, previewStretch, draftKey, reviewingRecordedStep);
  if (recordedSettings?.dust) panel.loadRecordedDust(recordedSettings.dust);
  if (reviewingRecordedStep && !recordedSettings) panel.error = t("ui.review.unavailable");
  else if (settingsError) panel.error = settingsError;
  if (!reviewingRecordedStep) activeStep = n;
  renderSteps();
  updateDustViews();
  if(n===7){greenDraft=panel.greenComparisonDraft;updateGreenSuggestion();}
  if (!canCompare()) setCompare(false, false);
  renderPreviewBadge();
  await syncCrop();
  if (selection !== stepSelection) return;
  if (project && !sourceMode) {
    const { width, height } = saved?.frame ?? project;
    if (viewer.imgW !== width || viewer.imgH !== height) viewer.setImage(width, height);
    showImageDimensions(project.name, width, height);
  }
  if (viewer.split !== null) renderCompareLabels();
  if (discard || saved || wasRecorded || leavingStretch || leavingOptics || viewer.split !== null || ((n === 3 || n === 6) && s.adjustable)
      || wasOpticsPreview || wasDust || wasNxtPreview || wasSky || wasGreen || greenDraft !== null || wasStars || wasBoost || (wasColor !== (n === 4) && !project?.lastColor && project)) await refreshImage();
  if (saved || selection !== stepSelection) return;
  if (n === 5 && panel.sharpParams && project && selection === stepSelection) {
    syncSharpLoupe();
    if (panel.bxtSettings) void restoreOpticsPreview();
    void invoke<SharpPreparation>("prepare_sharp").then(data => {
      if (selection !== stepSelection || current !== 5) return;
      panel.sharp = data;
      if (!panel.bxtSettings) panel.refreshAnalysis();
      syncSharpLoupe();
    }).catch(error => {
      if (selection === stepSelection) panel.error = t("ui.app.sharpnessMeasurementFailed", { detail: errorText(error) });
    });
  }
  if (n === 6 && panel.noise.params && project && selection === stepSelection) {
    void prepareNoise(selection, project, s.adjustable);
  }
  if (n === 9 && panel.boost.params && selection === stepSelection) {
    if (panel.boost.dirty || project?.hasStarLayers) scheduleBoostPreview();
    void invoke<BoostPreparation>("prepare_boost").then((data) => {
      if (selection === stepSelection && current === 9) panel.boost.setPreparation(data);
    }).catch((error) => {
      if (selection === stepSelection && current === 9) {
        setNote(t("ui.app.stretchPreparationFailed", { detail: errorText(error) }));
      }
    });
  }
  if (n === 3 && project && (panel.gradient.params || s.state === "done")) {
    updateGradientViews(true);
    void measureGradient(s.state === "done");
  }
  if (n === 4 && project && panel.color.pending && selection === stepSelection) {
    updateColorViews();
    void measureColors(s.state === "done" && !panel.color.dirty);
  }
  if(n===8)void restoreStarPreview();
  if (n === 4 && panel.colorUsesGaia && panel.pendingChanges) void restoreAlternativePreview(4);
  if (n === 10 && project && selection === stepSelection) scheduleFinishPreview(panel.finishOptions);
  if (selection === stepSelection && isPendingOpticsStep(s)) {
    void restoreOpticsPreview();
  }
  if (selection === stepSelection && dustOpen()) {
    scheduleAutomatic(dustOpen, cancellation => searchDust({type: discard ? "discard" : "open"}, cancellation));
  }
}

function updateColorViews() {
  const view = panel.color.view;
  const stars = panel.color.pending ? [] : view?.stars ?? [];
  const visible = current === 4 && !!project && (!!panel.color.params || project.lastColor);
  colorTabs.show(visible, colorTab, stars.length ? [] : ["stars"]);
  referenceOverlay.show(visible && colorTab === "stars" ? stars : [], view?.gaiaColors);
  renderPreviewBadge();
}

async function selectColorTab(tab: ColorTab) {
  if (current !== 4 || tab === colorTab) return;
  colorTab = tab;
  if (tab === "stars") setCompare(false, false);
  updateColorViews();
  await reloadCompareLayers();
}

colorTabs.onSelect = (tab) => { void selectColorTab(tab).catch((e) => setNote(errorText(e))); };

async function measureColors(applied: boolean) {
  const id = ++colorRequest;
  try {
    const view = await invoke<ColorView>("color_view", { params: applied ? null : panel.color.params });
    if (id !== colorRequest || current !== 4) return;
    panel.color.view = view;
  } catch (e) {
    if (id !== colorRequest || current !== 4) return;
    panel.color.view = null;
    panel.error = t("ui.app.colourAnalysisFailed", { detail: errorText(e) });
  }
  panel.color.pending = false;
  panel.refreshAnalysis();
  updateColorViews();
  renderPreviewBadge();
  await reloadCompareLayers();
}


function manualGradientPreview(): boolean {
  const view = panel.gradient.view;
  return current === 3 && !panel.graxpertGradient && gradientTab === "image" && !!view
    && !panel.gradient.pending && view.analysis.degree !== null && (steps()[2].state !== "done" || panel.gradient.dirty);
}

function updateGradientViews(visible = current === 3 && !!project
  && (!!panel.gradient.params || steps()[2].state === "done")) {
  visible &&= !panel.graxpertGradient && !recordedStep();
  const { view, params } = panel.gradient;
  const disabled: GradientTab[] = [];
  if (!view?.preview.length) disabled.push("model");
  if (!params) disabled.push("sky");
  gradientTabs.show(visible, gradientTab, disabled);
  gradientOverlay.show(visible ? gradientTab : "image", view, params, panel.gradient.polygonDraft);
  if ((!visible || gradientTab !== "sky" || !panel.gradient.tool) && skyCursor) clearSkyKeyboard();
  updateGreenSuggestion();
  gradientLegend.hidden = !visible || gradientTab === "image";
  gradientLegend.textContent = gradientTab === "sky"
    ? params?.mode === "manual" ? t("ui.app.blueManualSamplesHatchingExcludedAreas")
      : !view ? t("ui.app.lookingForSkySampleAreas")
      : view.analysis.degree === null
        ? t("ui.app.lightGreyCirclesCandidateAreasHatching", { count: String(view.analysis.samples.filter(sample => sample.accepted).length) })
        : t("ui.app.greenAcceptedSamplesHatchingExcludedAreas")
    : t("ui.app.gradientModelLegend", { prefix: String(panel.gradient.dirty || steps()[2].state !== "done" ? t("ui.app.gradientPreviewPrefix") + " " : "") });
  renderPreviewBadge();
}

async function selectGradientTab(tab: GradientTab) {
  if (tab === gradientTab || current !== 3) return;
  const refresh = tab !== "model";
  gradientTab = tab;
  if (tab !== "image") setCompare(false, false);
  if (refresh) {
    renderGeneration++;
    viewer.drop("after", "detail");
  }
  updateGradientViews();
  if (refresh) await refreshImage();
}

gradientTabs.onSelect = (tab) => { void selectGradientTab(tab).catch((e) => setNote(errorText(e))); };

async function measureGradient(applied: boolean) {
  const id = ++gradientRequest;
  const wasPreviewing = manualGradientPreview();
  try {
    const view = await invoke<GradientView>("gradient_view", { params: applied && !panel.graxpertGradient ? null : panel.gradient.params });
    if (id !== gradientRequest || current !== 3) return;
    panel.gradient.view = view;
  } catch (e) {
    if (id !== gradientRequest || current !== 3) return;
    panel.gradient.view = null;
    panel.error = t("ui.app.couldNotMeasureTheSkyBackground", { detail: errorText(e) });
  }
  panel.gradient.pending = false;
  panel.updateGradientSuggestion();
  if (panel.graxpertGradient) {
    await restoreAlternativePreview(3);
    return;
  }
  if (gradientTab === "model" && !panel.gradient.view?.preview.length) await selectGradientTab("image");
  else updateGradientViews();
  if (wasPreviewing || manualGradientPreview()) {
    renderGeneration++;
    viewer.drop("after", "detail");
    await refreshImage();
  }
}

function scheduleGradient() {
  gradientRequest++;
  updateGradientViews();
  clearTimeout(gradientTimer);
  gradientTimer = window.setTimeout(() => { void measureGradient(false); }, 100);
}

/** Étape 2 : montre ou cache le cadre sur l'image. Pour ajuster un recadrage déjà fait,
 *  l'écran repasse sur l'image d'avant le recadrage (le cadre est en pixels de celle-ci). */
async function syncCrop() {
  if (recordedStep()) { cropOverlay.show(null); return; }
  const v = panel.cropView;
  if (v?.adjusting && !sourceMode) {
    const [w, h] = await invoke<[number, number]>("show_source", { step: 2 });
    sourceMode = true;
    viewer.setImage(w, h);
    await refreshImage();
  } else if (!v?.adjusting && sourceMode) {
    await invoke("clear_preview").catch(showViewError);
    sourceMode = false;
    if (project) viewer.setImage(project.width, project.height);
    await refreshImage();
  }
  // Pendant l'ajustement du cadre, il n'y a rien à comparer : l'écran montre l'image d'avant.
  renderPreviewBadge();
  if (v) {
    setCompare(false);
    cropOverlay.ratio = v.ratio;
    cropOverlay.show(v.frame, viewer.imgW, viewer.imgH, v.sides);
  } else cropOverlay.show(null);
}

function showNextStep(after = 0): Promise<void> {
  const next = nextPendingStep(steps(), after);
  return next ? showStep(next.number, false) : showStep(Math.max(1, after));
}

/** Conserve les traitements à l’écran ; annonce la suite des validations sans traitement. */
async function completeStep(number: number, warning: NoiseWarning | null = null): Promise<void> {
  const active = project;
  panel.applied();
  await showStep(number, false);
  if (project !== active || current !== number) return;
  const transition = completedTransition(steps(), number);
  if (warning && number === 6) panel.showNoiseFeedback(warning);
  if (!transition?.automatic) return;
  const dialog = $<HTMLDialogElement>("step-transition");
  if (document.querySelector("dialog[open]")) return;
  $("transition-title").textContent = t("ui.app.movingToStep", { step: stepNumber(transition.next.number), name: stepName(transition.next) });
  $("transition-description").textContent = t("ui.window.continuesAutomaticallyInSeconds");
  $("transition-result-label").textContent = transition.completed.state === "skipped" ? t("ui.app.stepSkipped") : t("ui.window.identificationConfirmed");
  $("transition-result").classList.toggle("skipped", transition.completed.state === "skipped");
  document.getElementById("transition-result-icon")!.setAttribute("href", transition.completed.state === "skipped" ? "#i-skip" : "#i-ok");
  const preventCancel = (event: Event) => event.preventDefault();
  dialog.addEventListener("cancel", preventCancel);
  dialog.showModal();
  try {
    await nextFrame();
    await new Promise(resolve => window.setTimeout(resolve, 2000));
  } finally {
    dialog.removeEventListener("cancel", preventCancel);
    dialog.close();
  }
  if (project === active && current === number) {
    const next = nextPendingStep(steps(), number);
    if (next) await showStep(next.number, false);
  }
}

function setProject(p: ProjectView) {
  if (savedNote) setNote("");
  // La visionneuse doit retrouver ses dimensions avant le premier ajustement.
  if (!project) {
    $("welcome").hidden = true;
    document.querySelector(".app")!.classList.remove("at-home");
  }
  project = p;
  // Le recadrage change la taille de l'image : la visionneuse repart de l'image entière.
  if (!sourceMode && (viewer.imgW !== p.width || viewer.imgH !== p.height)) viewer.setImage(p.width, p.height);
  if (p.stretched) raw = false;
  renderPreviewBadge();
  updateGreenSuggestion();
  showImageDimensions(p.name, p.width, p.height);
  refreshAppMenu();
  closeFiche();
  void invoke<string>("recipe_json", { includePreviews: false }).then((j) => { if (p === project) $("recipe").textContent = j; });
}

const comparisonButton = () => $<HTMLButtonElement>("compare");

function integratedColorPreview(): boolean {
  return current === 4 && !panel.colorUsesGaia && !panel.color.pending
    && !!panel.color.view?.canApply && panel.pendingChanges;
}

function noiseComparison() {
  const params = panel.noise.params;
  if (current !== 6 || !params || nxtPreviewIntensity !== null) return null;
  if (viewer.split !== null && panel.pendingChanges && params.engine === "integrated" && noiseLoupeReady) {
    return { params, applied: false };
  }
  return project?.noiseReplaysLater ? { params, applied: true } : null;
}

function stretchComparison() {
  if (current !== 7 || recordedStep() || greenComparison() !== null) return null;
  const draft = panel.stretchPreviewReady ? panel.stretchComparisonDraft : null;
  if (draft) return { custom: draft.custom === true, draft };
  const custom = project?.stretchResultCustom;
  return typeof custom === "boolean" ? { custom, draft: null } : null;
}

function comparisonState() {
  const step = steps().find(item => item.number === current);
  const saved = recordedStep();
  const nativeNoise = current === 6 && panel.noise.params?.engine === "integrated" && noiseLoupeReady && panel.pendingChanges;
  const stretch = stretchComparison();
  const engine = saved ? null
    : dustShown() && panel.pendingChanges && (panel.dust.count > 0 || step?.state === "done") ? "ByeByeDonut"
    : opticsPreview ? current === 5 ? "BlurXTerminator" : panel.opticsName
    : graxpertGradientPreview ? "GraXpert"
    : gaiaPreview ? "Gaia DR3"
    : starPreview ? panel.starEngineName
    : nxtPreviewIntensity !== null || nativeNoise ? panel.noise.engineName
    : greenDraft !== null || stretch?.draft || manualGradientPreview() || integratedColorPreview()
      || current === 9 && !!boostPreview() && boostDrawn || current === 10 && finishPreview ? "HelloPhotons"
    : null;
  const unavailable = !project ? t("ui.app.openAnImageToCompare")
    : sourceMode || current === 2 && step?.state === "todo" ? t("ui.app.availableAfterCropping")
    : gradientTab !== "image" || colorTab === "stars" || current === 9 && panel.boost.mask !== null
      ? t("ui.app.returnToTheImageViewTo")
    : current === 8 && panel.starLayer === "original" ? t("ui.app.chooseAProcessedLayerToCompare")
    : current === 5 && !!panel.sharp?.reliable && !panel.bxtSettings && panel.pendingChanges
      ? t("ui.app.compareTheHellophotonsPreviewInThe")
    : undefined;
  const presentation = comparisonPresentation({
    title: step ? stepName(step) : "",
    state: current === 10 ? "todo" : step?.state ?? "todo",
    appliedAvailable: saved ? saved.frame?.canCompare === true
      : !!step?.adjustable && (current === 6 || project?.canCompare === true),
    previewEngine: engine,
    stretchCustom: saved?.frame?.stretchResultCustom ?? stretch?.custom,
    unavailable,
  });
  const auxiliaryView = sourceMode || colorTab === "stars" || gradientTab !== "image"
    || current === 8 && panel.starLayer === "original";
  return {
    ...presentation,
    previewReady: engine !== null,
    badge: auxiliaryView || nativeNoise || current === 7 && raw ? null : presentation.badge,
  };
}

function canCompare(): boolean {
  return comparisonState().labels !== null;
}

function showDisplayAdjustment(adjusted: boolean) {
  if (graxpertAdjusted === adjusted) return;
  graxpertAdjusted = adjusted;
  renderPreviewBadge();
}

function renderPreviewBadge() {
  const state = comparisonState();
  const nativeLoupe = current === 5 && noiseLoupeReady && !!panel.sharp?.reliable && !panel.bxtSettings
    || current === 6 && noiseLoupeReady && panel.noise.params?.engine === "integrated";
  panel.setPreviewStatus(state.previewReady || nativeLoupe, nativeLoupe);
  const button = comparisonButton();
  button.disabled = !state.labels;
  $("compare-control").title = state.reason || t("ui.app.cKey");
  $("compare-reason").textContent = state.reason || t("ui.app.cKey");
  if (!state.labels && viewer.split !== null) {
    viewer.split = null;
    $("split").hidden = true;
    button.setAttribute("aria-pressed", "false");
    if (document.activeElement === $("split")) $("fit").focus();
  }
  renderCompareLabels();
  const saved = recordedStep();
  const notice = saved && !saved.frame ? t("ui.app.stepImageUnavailableShowingTheLatest")
    : current === 9 && panel.boost.mask !== null ? t("ui.app.diagnosticViewExcludedFromExport")
    : dustShown() && panel.dust.marking ? t("dust.step.markBadge")
    : state.badge ?? (dustShown() && dustDisplay === "sky" ? t("dust.step.skyBadge") : null);
  imageBadge.hidden = !notice || viewer.split !== null;
  imageBadge.textContent = notice ?? "";
  const b = $("preview");
  b.hidden = !project || displayedStretch() === true || gradientTab === "model"
    || dustShown() && dustDisplay === "sky" || (viewer.split !== null && stretchComparison() !== null);
  b.setAttribute("aria-pressed", String(!raw));
  if (graxpertAdjusted && !raw && (current === 3 || current === 6)) {
    $("pvTitle").textContent = t("ui.app.displayAdjusted");
    $("pvSub").textContent = viewer.split !== null ? t("ui.app.sameDisplayBothSides") : t("ui.app.fileUnchanged");
    return;
  }
  $("pvTitle").textContent = raw ? t("ui.app.actualImageLinear") : t("ui.app.stretchedDisplay");
  $("pvSub").textContent = raw
    ? t("ui.app.theImageIsAlmostBlackBefore")
    : t("ui.app.displayStretchOnlyClickToSee");
}

function isPendingOpticsStep(step = steps().find(item => item.number === 11)): boolean {
  return current === 11 && step?.number === 11 && step.state === "todo" && step.advice.level === "available";
}

let boostDrawn = false;

function boostDraft(): BoostParams | null {
  return current === 9 && panel.boost.dirty ? panel.boost.params : null;
}

function boostPreview(): BoostParams | null {
  if (current===9 && panel.boost.mask!==null) return panel.boost.params;
  const draft = boostDraft();
  if (draft) return draft;
  return current === 9 && viewer.split !== null && steps()[8].state !== "done"
    ? panel.boost.params : null;
}

function clearBoostPreview(): boolean {
  const active = boostPreview() !== null;
  panel.boost.dirty = false;
  panel.boost.mask = null;
  cancelAnimationFrame(boostFrame);
  boostFrame = 0;
  boostRevision++;
  imageBadge.hidden = true;
  boostDrawn = false;
  return active;
}

function scheduleBoostPreview() {
  renderGeneration++;
  boostRevision++;
  viewer.drop("after", "detail");
  if (viewer.split !== null) viewer.drop("before", "detail");
  renderPreviewBadge();
  if (!boostPainting && !boostFrame) boostFrame = requestAnimationFrame(() => { void paintBoostPreview(); });
}

async function paintBoostPreview() {
  boostFrame = 0;
  if (current!==9) return;
  const revision = boostRevision;
  boostPainting = true;
  const [W, H] = [viewer.imgW, viewer.imgH];
  const k = Math.min(1, 896 / Math.max(W, H));
  const rect = { x: 0, y: 0, w: W, h: H };
  const dims = [Math.max(1, Math.round(W * k)), Math.max(1, Math.round(H * k))] as const;
  try {
    await Promise.all(sides().map((side) => fetchLayer(side, "base", rect, ...dims)));
    if (revision === boostRevision) {
      boostDrawn = !!boostPreview();
      renderPreviewBadge();
      scheduleDetail();
    }
  } catch (e) {
    if (revision === boostRevision) setNote(t("ui.app.couldNotDisplayThePreview", { detail: errorText(e) }));
  } finally {
    boostPainting = false;
    if (current===9 && revision !== boostRevision && !boostFrame) {
      boostFrame = requestAnimationFrame(() => { void paintBoostPreview(); });
    }
  }
}

function greenComparison(): number | null {
  if (current !== 7) return null;
  return current === 7 ? greenDraft ?? (compareGreenResult ? project?.greenIntensity ?? null : null) : null;
}

function clearGreenPreview() {
  clearTimeout(greenTimer);
  greenDraft = null;
  compareGreenResult = false;
}

function updateGreenSuggestion() {
  $("green-suggestion").hidden = !project?.greenSuggested || greenDraft !== null
    || current === 7 && !!panel.stretchGreen
    || gradientTab !== "image";
}

$("green-suggestion").addEventListener("click", async () => {
  if (busy) return;
  await showStep(7, false);
  panel.openGreenCorrection();
});

function renderCompareLabels() {
  const labels = comparisonState().labels;
  $("lblBefore").textContent = labels?.[0] ?? "";
  $("lblAfter").textContent = labels?.[1] ?? "";
}

const externalDialog = $<HTMLDialogElement>("external-tools");
const settingsNavigation = settingsTabs(externalDialog);
multizoneSetting(externalDialog);
const externalTools = new ExternalTools(externalDialog, status => {
  panel.noise.rc = status.noise;
  const hadPreview = clearNxtPreview();
  if (current === 6) {
    panel.refreshAnalysis();
    if (hadPreview) void reloadCompareLayers().catch(showViewError);
    scheduleNoisePreview();
    scheduleNoiseCheck();
  }
  void syncOpticsStep();
  panel.starEngines = { ...panel.starEngines, sxt: status.stars.available };
  void syncStarsStep();
}, () => busy, status => {
  panel.graxpertAvailable = status.gradient;
  panel.noise.graxpertAvailable = status.noise;
  if (current === 3 || current === 6) panel.refreshAnalysis();
});

const starNetSettings = new StarNetSettings(externalDialog.querySelector(".starnet-settings")!, available => {
  panel.starEngines = { ...panel.starEngines, starnet: available };
  void syncStarsStep();
}, () => busy);

async function syncStarsStep(): Promise<void> {
  const active = project;
  if (!active) return;
  const stars = await invoke<StepView | null>("external_stars_step").catch(error => {
    if (active === project) setNote(t("ui.app.starSeparationUnavailable", {detail: errorText(error)}));
    return null;
  });
  if (!stars || active !== project) return;
  const index = active.steps.findIndex(step => step.number === 8);
  if (index < 0) return;
  stars.frame = active.steps[index].frame;
  active.steps[index] = stars;
  renderSteps();
  if (current === 8 && !busy) await showStep(8);
}

async function syncOpticsStep(): Promise<void> {
  const active = project;
  if (!active) return;
  const optics = await invoke<StepView | null>("external_optics_step").catch(error => {
    if (active === project) setNote(t("ui.app.settingsUnavailable", {detail: errorText(error)}));
    return undefined;
  });
  if (optics === undefined || active !== project) return;
  if (optics) optics.frame = active.steps.find(step => step.number === 11)?.frame;
  active.steps = active.steps.filter(step => step.number !== 11);
  if (optics) active.steps.push(optics);
  renderSteps();
  if (current === 11 && !busy) void showStep(optics ? 11 : 3);
  else if (current === 5 && panel.bxtSettings && !busy) { changeSharpSettings(); panel.opticsPreviewState = "idle"; panel.refreshAnalysis(); }
  else if (!busy) panel.refreshAnalysis();
}

function showExternalDiagnostic(): void {
  void invoke<unknown>("external_diagnostic").then(diagnostic => {
    const output = $("external-diagnostic");
    output.textContent = diagnostic === null ? "" : typeof diagnostic === "string" ? diagnostic : nativeText(native.message(diagnostic));
    output.hidden = !diagnostic;
  }).catch(error => {
    const output = $("external-diagnostic");
    output.textContent = errorText(error);
    output.hidden = false;
  });
}

async function prepareNoise(selection: number, image: ProjectView, applied: boolean): Promise<void> {
  try {
    const data = await invoke<NoisePreparation>("prepare_noise");
    if (selection !== stepSelection || current !== 6) return;
    panel.prepareNoise(data, applied);
    syncNoiseLoupe(image);
    void restoreNoisePreview();
    scheduleNoiseComparison();
    scheduleNoiseCheck();
  } catch (error) {
    if (selection === stepSelection && current === 6) {
      panel.showNoiseFeedback("unavailable");
      panel.error = t("ui.app.noiseMeasurementUnavailable", { detail: errorText(error) });
    }
  }
}

let noiseLoupeReady = false;

function hideNoiseLoupe(): void {
  publishNoisePreview(null);
  noiseLoupeReady = false;
  noiseRevision++;
  clearTimeout(noiseTimer);
  noiseLoupe.hide();
  noiseCheckRevision++;
  clearTimeout(noiseCheckTimer);
  clearTimeout(noiseComparisonTimer);
}

function syncNoiseLoupe(image: ProjectView): void {
  if (panel.noise.params?.engine === "graxpert") {
    hideNoiseLoupe();
  } else if (panel.noise.preparation && !noiseLoupe.frame) {
    noiseLoupe.show(image.width, image.height, panel.noise.preparation.sky);
  }
}

function syncSharpLoupe(): void {
  if (current !== 5 || !project) return;
  if (!panel.bxtSettings && !panel.sharp?.reliable) {
    hideNoiseLoupe();
    return;
  }
  if (!noiseLoupe.frame) noiseLoupe.show(project.width, project.height, {
    x: Math.floor(project.width / 2), y: Math.floor(project.height / 2), width: 1, height: 1,
  });
  scheduleNoisePreview();
}

function changeSharpSettings(): void {
  const refresh = opticsPreview || viewer.split !== null;
  opticsPreview = false;
  setCompare(false, false);
  renderPreviewBadge();
  if (refresh) void reloadCompareLayers().catch(showViewError);
  syncSharpLoupe();
  if (panel.bxtSettings) void restoreOpticsPreview();
}

function scheduleNoisePreview(): void {
  if (current === 6 && panel.noise.params?.engine === "graxpert") return;
  publishNoisePreview(null);
  noiseRevision++;
  clearTimeout(noiseTimer);
  if (!noisePainting) noiseTimer = window.setTimeout(() => { void paintNoisePreview(); }, 45);
}

async function paintNoisePreview(): Promise<void> {
  const frame = noiseLoupe.frame;
  const sharp = current === 5;
  const params = sharp ? panel.sharpParams : panel.noise.params;
  if (!frame || !params || (current !== 6 && !sharp) || noisePainting) return;
  const revision = noiseRevision;
  noisePainting = true;
  try {
    const applied = sharp ? project?.steps[4]?.adjustable === true && !panel.sharpDirty
      : project?.steps[5]?.adjustable === true && !panel.noise.dirty;
    const size = noiseLoupe.rasterSize(frame);
    const pixels = await invoke<ArrayBuffer>(sharp ? "render_sharp" : "render_noise", {
      frame, params, preview: sharp && opticsPreview, applied: applied && nxtPreviewIntensity === null, raw, outWidth: size.width, outHeight: size.height,
    });
    if (revision !== noiseRevision) return;
    const pair = noiseLoupe.paint(size, pixels);
    if (!sharp) publishNoisePreview(pair);
    noiseLoupeReady = true;
    renderPreviewBadge();
    if (sharp) {
      noiseLoupe.message(applied ? t("ui.app.sharpeningApplied") : !panel.bxtSettings ? t("ui.app.deconvolutionPreview")
        : opticsPreview ? t("ui.app.blurxterminatorPreview") : t("ui.app.runTheBlurxterminatorPreviewToCompare"));
      return;
    }
    noiseLoupe.message(panel.noise.previewing ? t("ui.app.isProcessingTheFullImage", { engine: String(panel.noise.engineName) })
      : nxtPreviewIntensity !== null ? t("ui.app.preview", { engine: String(panel.noise.engineName) })
      : applied ? t("ui.app.comparingTheAppliedResult")
      : panel.noise.params?.engine !== "integrated" && pixels.byteLength === size.width * size.height * 4 ? t("ui.app.clickPreviewToCompare", { engine: String(panel.noise.engineName) })
      : t("ui.app.settingsPreview"));
  } catch (error) {
    if (revision === noiseRevision) noiseLoupe.clear(t("ui.app.previewUnavailable", { detail: errorText(error) }));
  } finally {
    noisePainting = false;
    if (revision !== noiseRevision && noiseLoupe.frame) scheduleNoisePreview();
  }
}

function scheduleNoiseCheck(): void {
  noiseCheckRevision++;
  panel.showNoiseFeedback("pending");
  clearTimeout(noiseCheckTimer);
  if (!noiseChecking) noiseCheckTimer = window.setTimeout(() => { void checkNoise(); }, 230);
}

async function checkNoise(): Promise<void> {
  const params = panel.noise.params;
  if (current !== 6 || !params || panel.noise.previewing || noiseChecking) return;
  const revision = noiseCheckRevision;
  noiseChecking = true;
  try {
    const applied = project?.steps[5]?.adjustable === true && !panel.noise.dirty;
    if (params.engine !== "integrated" && !applied && !panel.noise.previewReady) {
      panel.showNoiseFeedback("preview");
      return;
    }
    if (panel.noise.preparation?.reliable === false) {
      panel.showNoiseFeedback("unavailable");
      return;
    }
    const warning = await invoke<NoiseWarning | null>("assess_noise", { params, applied: applied && nxtPreviewIntensity === null });
    if (revision === noiseCheckRevision) panel.showNoiseFeedback(warning);
  } catch (error) {
    if (revision === noiseCheckRevision) panel.showNoiseFeedback("unavailable");
    console.warn(t("ui.app.smoothingCheckUnavailable"), error);
  } finally {
    noiseChecking = false;
    if (revision !== noiseCheckRevision && current === 6) scheduleNoiseCheck();
  }
}

let noiseCacheRequest = 0;

async function restoreNoisePreview(): Promise<void> {
  noiseLoupeReady = false;
  const request = ++noiseCacheRequest;
  const params = panel.noise.params && { ...panel.noise.params };
  const image = project;
  const selection = stepSelection;
  panel.noise.previewReady = false;
  const cleared = clearNxtPreview();
  if (cleared) void reloadCompareLayers().catch(showViewError);
  else scheduleNoiseComparison();
  if (current !== 6 || !params) return;
  try {
    const ready = await invoke<boolean>("noise_preview_ready", { params });
    if (request !== noiseCacheRequest || image !== project || selection !== stepSelection || current !== 6
      || JSON.stringify(params) !== JSON.stringify(panel.noise.params)) return;
    panel.noise.previewReady = ready;
    nxtPreviewIntensity = ready && panel.pendingChanges && params.engine !== "integrated" ? params.intensity : null;
    panel.updateButton();
    renderPreviewBadge();
    if (ready && params.engine !== "integrated") scheduleNoiseCheck();
    await reloadCompareLayers();
    scheduleNoisePreview();
  } catch (error) { setNote(t("ui.app.savedPreviewUnavailable", { detail: errorText(error) })); }
}

function clearNxtPreview(): boolean {
  if (nxtPreviewIntensity === null) return false;
  nxtPreviewIntensity = null;
  renderPreviewBadge();
  return true;
}

function scheduleNoiseComparison(): void {
  if (!noiseComparison()) return;
  renderCompareLabels();
  renderGeneration++;
  clearTimeout(noiseComparisonTimer);
  noiseComparisonTimer = window.setTimeout(() => {
    if (noiseComparison()) void reloadCompareLayers().catch(error => setNote(t("ui.app.comparisonUnavailable", { detail: errorText(error) })));
  }, 160);
}

function tryGentler(warning: NoiseWarning): void {
  const params = panel.noise.params;
  const input = panel.querySelector<HTMLInputElement>("#noise-intensity");
  if (!params || !input || busy) return;
  input.focus({ preventScroll: true });
  panel.noise.setSlider(input, warning.intensity);
  panel.updateButton();
  if (noiseLoupe.frame) noiseLoupe.move(warning.frame.x + warning.frame.width / 2, warning.frame.y + warning.frame.height / 2);
  scheduleNoisePreview();
  scheduleNoiseCheck();
  if (clearNxtPreview()) void reloadCompareLayers().catch(showViewError);
  else scheduleNoiseComparison();
  if (params.engine !== "integrated") {
    panel.markPreviewRequested();
    void previewNxt();
  }
}

async function previewNxt(): Promise<void> {
  const params = panel.noise.params;
  if (busy || !params || !panel.noise.engineAvailable) return;
  busy = true;
  panel.noise.previewing = true;
  const generation = panel.startCalculation("preview", true);
  scheduleNoiseCheck();
  if (noiseLoupe.frame) noiseLoupe.message(t("ui.app.isProcessingTheFullImage", { engine: String(panel.noise.engineName) }));
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => panel.reportProgress(progress, generation);
  try {
    await invokeCancellable("preview_noise", { params, onProgress }, generation);
    panel.noise.previewReady = true;
    nxtPreviewIntensity = params.engine === "integrated" ? null : params.intensity;
    if (params.engine !== "integrated") setCompare(true, false);
    renderPreviewBadge();
    await reloadCompareLayers();
    scheduleNoisePreview();
  } catch (error) {
    panel.noise.previewing = false;
    clearNxtPreview();
    if (reportCancellation(error)) noiseLoupe.message(t("ui.app.settingsKept"));
    else {
      const message = errorText(error);
      panel.error = message.startsWith(`${panel.noise.engineName} ·`) ? message : `${panel.noise.engineName} · ${message}`;
      noiseLoupe.message(t("ui.app.previewFailedTheImageIsUnchanged", { engine: String(panel.noise.engineName) }));
      showExternalDiagnostic();
    }
  } finally {
    onProgress.onmessage = () => {};
    panel.noise.previewing = false;
    busy = false;
    panel.finishCalculation();
    scheduleNoiseCheck();
  }
}

function showViewError(error: unknown): void {
  setNote(t("ui.app.couldNotDisplayThePreview", { detail: errorText(error) }));
}

async function reloadCompareLayers() {
  renderGeneration++;
  for (const side of ["before", "after"] as const) viewer.drop(side, "detail");
  await refreshImage();
}

$("preview").addEventListener("click", async () => {
  raw = !raw;
  if (noiseLoupe.frame) scheduleNoisePreview();
  renderPreviewBadge();
  await refreshImage();
});

let noteTimer: number | undefined;
let savedNote: AbortController | undefined;
function setNote(text: string, transient = false) {
  clearTimeout(noteTimer);
  savedNote?.abort();
  savedNote = undefined;
  const n = $("note");
  n.textContent = text;
  n.hidden = !text;
  if (transient) noteTimer = window.setTimeout(() => setNote(""), 4000);
}

function showSavedNote() {
  setNote(t("ui.app.projectSaved"), true);
  // Retirer la confirmation dès la prochaine interaction, sans recalculer
  // en boucle l’empreinte du projet et de tous ses brouillons.
  savedNote = new AbortController();
  for (const event of ["pointerdown", "keydown", "input", "wheel", "panel"]) {
    window.addEventListener(event, () => setNote(""), {capture: true, passive: true, signal: savedNote.signal});
  }
}

// ---------- Actions ----------

let stackOrigin: Origin | null = null;
const updateNamePreview = installNaming(() => project, () => stackOrigin);
function setStackOrigin(origin: Origin | null) {
  const changed = origin?.flatCoverage !== stackOrigin?.flatCoverage;
  stackOrigin = origin;
  panel.flatCoverage = origin?.flatCoverage;
  if (changed && !busy && current === 3) panel.updateGradientSuggestion();
  if (changed && !busy && current === 12) panel.refreshAnalysis();
  $("stack-origin").hidden = !origin;
}
const stack = new Stacking(
  (path, origin, stackInput) => openWith("open_image", {path, stackInput: {...stackInput, filterChoice: origin.filterChoice}}, origin),
  () => stackOrigin, setStackOrigin, recentProjects, openProject,
);
new MutationObserver(refreshAppMenu).observe($("stacking"), {attributes: true, attributeFilter: ["open"]});
const planetary = new Planetary();
function showPlanetary() { if (!busy) void planetary.show(); }
function showStacking() { if (!busy) stack.show(); }
installWelcome({
  available: () => !project && !busy && !stack.visible && !stack.working,
  folder: () => stack.startFromWelcome("folders"),
  files: () => stack.startFromWelcome("files"),
  image: openFile,
  planetary: () => planetary.show(),
  project: chooseProject,
  error: error => setNote(errorText(error)),
});
$("stack-origin").onclick = () => { if (!busy) stack.showOrigin(); };

async function openWith(cmd: "open_image", args: Record<string, unknown> = {}, origin:Origin|null=null):Promise<boolean> {
  if (busy || !await confirmProjectReplacement()) return false;
  busy = opening = true;
  refreshAppMenu();
  setNote(t("ui.app.openingAndAnalysingTheImage"));
  const t0 = performance.now();
  let solveOnOpen = false;
  try {
    await filtersReady;
    const o = await invoke<Opened>(cmd, args);
    // Le moteur a changé de document. Même si l'affichage échoue ensuite,
    // sa prochaine sauvegarde ne doit jamais réutiliser l'ancienne session.
    await replaceRecovery();
    await forgetDust();
    stack.resetLink();
    setStackOrigin(origin);
    projectPath = null;
    projectVersions.family = null;
    projectVersions.render();
    savedProjectState = "";
    raw = false;
    sourceMode = false;
    gradientTab = "image";
    clearBoostPreview();
    colorTab = "image";
    colorRequest++;
    colorTabs.show(false, colorTab);
    referenceOverlay.show([]);
    renderGeneration++;
    gradientRequest++;
    updateGradientViews(false);
    opticsPreview = false;
    panel.exportWorkspace = null;
    panel.resetIdentification();
    panel.resetDrafts();revisionVariantProtected=false;
    panel.starsAmount = 100;
    panel.starsSize = 100;
    panel.starsV2={brightness:100,saturation:100};
    setProject(o.project);
    void syncOpticsStep();
    viewer.setImage(o.project.width, o.project.height);
    await fetchBase();
    await nextFrame();
    timings = { readMs: o.readMs, prepareMs: o.prepareMs, analyzeMs: o.analyzeMs, openMs: performance.now() - t0 };
    clearMeasures();
    setNote("");
    if (origin) await showStep(1, false);
    else await showNextStep();
    savedProjectState = projectFingerprint();
    if (viewer.mode === "canvas2d") scheduleDetail();
    solveOnOpen = o.solveOnOpen;
  } catch (e) {
    setNote(t("ui.app.couldNotOpenTheImage", { detail: errorText(e) }));
    if (origin) throw e;
    return false;
  } finally {
    busy = opening = false;
    refreshAppMenu();
  }
  if (origin) $<HTMLDialogElement>("stacking").close();
  if (solveOnOpen && current === 1) {
    const initial = workspace();
    await skyOperation("solve", undefined, false);
    // La résolution automatique termine l'ouverture. Garder les réglages
    // capturés avant le calcul pour ne masquer aucune modification entre-temps.
    savedProjectState = projectFingerprint(initial);
  }
  return true;
}

const projectFilters = [{name: t("ui.app.hellophotonsProject"), extensions: ["hellophotons"]}];

interface Workspace extends ViewPosition {
  recoveryTitle?: string;
  versions?: VersionFamily | null;
  drafts?: unknown[];
  stackOrigin?: Origin | null;
  split: number | null;
  raw: boolean;
  starsAmount: number;
  starsSize: number;
  starsV2?: import("./ui/star-controls").StarFinish | null;
  export?: ExportWorkspace | null;
}

function workspace(): Workspace {
  return {
    versions: projectVersions.family,
    drafts: panel.savedDrafts(),
    ...viewer.position(),
    stackOrigin,
    split: viewer.split,
    raw,
    ...panel.starMix,
    export: panel.exportWorkspace,
  };
}

function projectFingerprint(view?: Workspace): string {
  return project ? workState(project, view ?? workspace()) : "";
}

function recentProjects(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem("hp.recentProjects") ?? "[]");
    return Array.isArray(saved) ? saved.filter((path): path is string => typeof path === "string").slice(0, 6) : [];
  } catch { return []; }
}

function refreshAppMenu(): void {
  void appMenu?.update({
    hasProject: !!project, canSave: !opening && (!!project || stack.visible),
    canRedo: !!project?.canRedo, recentProjects: recentProjects(),
  })
    .catch(error => setNote(t("ui.app.couldNotUpdateTheMenu", { detail: errorText(error) })));
}

function addRecent(path: string) {
  localStorage.setItem("hp.recentProjects", JSON.stringify([path, ...recentProjects().filter(value => value !== path)].slice(0, 6)));
  refreshAppMenu();
}

// Le dossier retenu et le nom choisi priment sur les propositions du modèle.
async function suggestPath(p: ProjectView, kind: "project" | "image" | ExportOptions) {
  const name = suggestedStem(p, projectPath, stackOrigin);
  const folder = (kind !== "project" && localStorage.getItem("hp.exportFolder")) ||
    (projectPath ? await dirname(projectPath) : localStorage.getItem("hp.projectFolder"));
  const base = folder ? await join(folder, name) : name;
  // Un ancien dossier sur un disque débranché ne doit pas bloquer le sélecteur.
  return freeBase(base, kind).catch(error => {
    if (folder) return freeBase(name, kind);
    throw error;
  });
}

function freeBase(base: string, kind: "project" | "image" | ExportOptions) {
  const exportOptions = typeof kind === "object" ? kind : null;
  return invoke<string>("available_name", {
    base,
    formats: exportOptions?.formats ?? (kind === "image" ? ["xisf"] : []),
    recipe: exportOptions?.recipe ?? false,
    clean: !!exportOptions?.annotation?.cleanCopy && !exportOptions?.annotation?.cleanOnly,
  });
}

/** Seule une écriture du projet actif peut remplacer le secours. Les copies
 * intermédiaires préparées lors de la création d'une variante ne suffisent pas. */
async function writeCurrentProject(path: string, step: number, view: Workspace): Promise<void> {
  const state = projectFingerprint(view);
  await invoke("save_project", {path, step, workspace: view});
  savedProjectState = state;
  if (state === projectFingerprint()) await replaceRecovery();
}

async function saveProject(asNew = false): Promise<boolean> {
  if (!project || busy) return false;
  busy = true;
  try {
    setNote(t("ui.app.saving"));
    const path = !asNew && projectPath ? projectPath : await save({
      title: t("ui.app.saveHellophotonsProject"),
      defaultPath: await suggestPath(project, "project") + ".hellophotons",
      filters: projectFilters,
    });
    if (!path) {
      setNote("");
      return false;
    }
    await recovery.pending;
    const view = workspace();
    if (view.versions && path !== projectPath) {
      const family = structuredClone(projectVersions.family);
      family!.members.find(member => member.id === family!.current)!.path = path;
      view.versions = family;
    }
    await writeCurrentProject(path, current, view);
    projectPath = path;
    projectVersions.family = view.versions ?? null;
    projectVersions.remember();
    addRecent(path);
    localStorage.setItem("hp.projectFolder", await dirname(path));
    if (savedProjectState !== projectFingerprint()) {
      setNote(t("ui.app.projectChanged"));
      return false;
    }
    showSavedNote();
    return true;
  } catch (error) {
    setNote(errorText(error));
    return false;
  } finally { busy = false; }
}

async function openProject(source: string | RecoveryCopy): Promise<void> {
  if (busy) return;
  // Une copie de secours vient toujours du traitement du ciel profond.
  if (typeof source === "string" && await invoke<boolean>("planetary_project", {path: source})) {
    if (!busy) await planetary.show(source);
    return;
  }
  if (busy || !await confirmProjectReplacement()) return;
  busy = opening = true;
  refreshAppMenu();
  try {
    const copy = typeof source === "string" ? undefined : source;
    const [opened, step, savedView] = await invoke<[ProjectView, number, Workspace | null]>(
      copy ? "open_recovery" : "open_project", copy ? {id: copy.id} : {path: source},
    );
    await replaceRecovery(copy);
    savedProjectState = "";
    await forgetDust();
    raw = false;
    sourceMode = false;
    projectPath = typeof source === "string" ? source : null;
    projectVersions.load(savedView?.versions, projectPath);
    stack.resetLink();
    setStackOrigin(savedView?.stackOrigin ?? null);
    panel.resetIdentification();
    panel.resetDrafts();revisionVariantProtected=false;
    setProject(opened);
    activeStep = [...opened.history].reverse().find(entry => entry.action === "applied" && entry.step !== 1 && entry.step !== 10)?.step ?? 1;
    panel.restoreDrafts(savedView?.drafts);
    panel.starsAmount = Math.min(100, savedView?.starsAmount ?? 100);
    panel.starsSize = Math.min(100, savedView?.starsSize ?? 100);
    panel.starsV2 = savedView?.starsV2 ?? (opened.hasStarLayers ? null : {brightness:100,saturation:100});
    panel.exportWorkspace = savedView?.export ?? null;
    setCompare(false, false);
    await showStep(opened.steps.some(item => item.number === step) ? step : 1, false);
    if (savedView) {
      viewer.restorePosition(savedView);
      raw = savedView.raw && !displayedStretch();
      renderPreviewBadge();
    } else {
      viewer.fit();
    }
    const restoredFinish = panel.finishOptions;
    let labels: FinishLabel[] = [];
    if (current === 10 &&
        (restoredFinish.annotation?.catalog || restoredFinish.annotation?.signature.trim() || opened.hasStarLayers || savedView?.split != null)) {
      window.clearTimeout(finishPreviewTimer);
      pendingFinishPreview = undefined;
      finishPreviewRequest++;
      try {
        labels = await prepareFinishLayer(restoredFinish);
        finishPreview = true;
      } catch {
        setNote(t("ui.app.finishingPreviewUnavailable"));
      }
    }
    if (typeof savedView?.split === "number" && Number.isFinite(savedView.split)) {
      // À l’étape 7, le comparateur n’est disponible qu’après le calcul de l’aperçu.
      const selection = stepSelection;
      if (current === 7 && panel.stretchComparisonDraft && !panel.stretchPreviewReady) {
        await panel.initialStretchPreview;
      }
      if (selection === stepSelection && project === opened && canCompare()) {
        setCompare(true, false);
        moveSplit(savedView.split);
      }
    }
    renderPreviewBadge();
    await reloadCompareLayers();
    finishLabels.setLabels(labels);
    if (copy) recovery.restored(projectFingerprint());
    else savedProjectState = projectFingerprint();
    if (projectPath) addRecent(projectPath);
    setNote(copy ? t("ui.app.recoveryBackupRestored") : "");
  } catch (error) { setNote(errorText(error)); }
  finally {
    busy = opening = false;
    refreshAppMenu();
  }
}

async function restoreHistory(index?: number, previous = false, reopenStep?: number): Promise<void> {
  if (busy || !project) return;
  busy = true;
  try {
    const restored = await invoke<ProjectView>("restore_history", {index, previous});
    await forgetDust();
    raw = false;
    sourceMode = false;
    setProject(restored);
    setCompare(false, false);
    if (reopenStep !== undefined) await showStep(reopenStep, false);
    else await showNextStep();
    await reloadCompareLayers();
    if (index !== undefined && reopenStep === undefined) history.focusHeading();
  } catch (error) { setNote(errorText(error)); }
  finally { busy = false; }
}

async function chooseProject(path?: string): Promise<void> {
  const selected = path ?? await open({
    title: t("ui.app.openAHellophotonsProject"), multiple: false,
    filters: [{name: t("ui.app.hellophotonsProject"), extensions: ["hellophotons", "hpstack"]}],
  }).catch(error => { setNote(t("ui.app.filePickerFailed", {detail: errorText(error)})); return null; });
  if (typeof selected !== "string") return;
  if (selected.toLowerCase().endsWith(".hpstack")) await stack.openSavedProject(selected);
  else await openProject(selected);
}

function recoveryDate(modified: number): string {
  return new Date(modified).toLocaleString(sessionLanguage, {dateStyle: "medium", timeStyle: "short"});
}

async function replaceRecovery(copy?: RecoveryCopy): Promise<void> {
  try {
    await recovery.replace(id => invoke("finish_recovery", {id}), copy);
  } catch (error) {
    await message(t("ui.app.recoveryCleanupFailed", {detail: errorText(error)}), {kind: "warning"});
  }
}

let choosingRecovery = false;
async function recoverProject(startup = false): Promise<void> {
  if (choosingRecovery) return;
  choosingRecovery = true;
  try {
    const copies = await invoke<RecoveryCopy[]>("list_recoveries");
    if (!copies.length) {
      if (!startup) setNote(t("ui.app.recoveryEmpty"));
      return;
    }
    if (busy || document.querySelector("dialog[open]") || (startup && project)) {
      setNote(t("ui.app.recoveryAvailable"));
      return;
    }
    const yes = t("ui.app.recoveryResume"), no = t("ui.app.recoveryNext"), cancel = t("ui.app.later");
    for (const [index, copy] of copies.entries()) {
      const date = recoveryDate(copy.modified);
      const choice = await message(copy.name ? t("ui.app.recoveryOffer", {name: copy.name, date})
        : t("ui.app.recoveryUnnamed", {date}), {
        title: t("ui.appMenu.restoreRecoveryBackup"),
        buttons: index + 1 < copies.length ? {yes, no, cancel} : {ok: yes, cancel},
      });
      if (choice === yes) await openProject(copy);
      if (choice !== no) break;
    }
  } catch (error) { setNote(t("ui.app.recoveryListFailed", {detail: errorText(error)})); }
  finally { choosingRecovery = false; }
}
history.addEventListener("restore-history", event => { void restoreHistory((event as CustomEvent<number>).detail); });

async function backupProject(): Promise<void> {
  // Ne pas perdre un intervalle complet si un calcul se termine juste après l’échéance.
  if (busy || saves.current || choosingRecovery || unsavedDialog.open) {
    window.setTimeout(backupProject, 5_000);
    return;
  }
  try {
    if (!project) return;
    const view = workspace();
    view.recoveryTitle = projectPath?.split(/[\\/]/).at(-1)?.replace(/\.hellophotons$/i, "") ?? recovery.title;
    await recovery.backup(projectFingerprint(view), savedProjectState,
      id => invoke<string>("save_recovery", {id, step: current, workspace: view}),
      (error, last) => {
        const detail = errorText(error);
        setNote(last ? t("ui.app.recoveryStale", {date: recoveryDate(last), detail})
          : t("ui.app.recoveryFailed", {detail}));
      });
  } finally { window.setTimeout(backupProject, 150_000); }
}
window.setTimeout(backupProject, 150_000);

const saves = new SaveRequests(() => busy, saveProject, () => setNote(t("ui.app.savePending")));
const unsavedDialog = $<HTMLDialogElement>("unsaved-dialog");

function requestSave(asNew = false): void {
  if (opening || unsavedDialog.open) return;
  if (stack.visible) {
    void stack.requestSave(asNew);
  } else if (project && (busy || !document.querySelector("dialog[open]"))) {
    void saves.request(asNew);
  }
}

async function askToSave(description = t("ui.window.saveTheChangesToTheProject")): Promise<string> {
  if (unsavedDialog.open) return "cancel";
  unsavedDialog.querySelector("p")!.textContent = description;
  unsavedDialog.returnValue = "cancel";
  const choice = new Promise<string>(resolve => {
    unsavedDialog.addEventListener("close", () => resolve(unsavedDialog.returnValue), {once: true});
  });
  unsavedDialog.showModal();
  return choice;
}

async function confirmProjectReplacement(): Promise<boolean> {
  // Ne pas changer de projet entre la fin du calcul et l’écriture différée.
  if (saves.current && !await saves.current) return false;
  if (!project || savedProjectState === projectFingerprint()) return true;
  if (busy) return false;
  return confirmChanges(askToSave, () => saves.request());
}

async function canQuit(): Promise<boolean> {
  if (unsavedDialog.open || choosingRecovery) return false;
  if (dismissPlanetary()) return false;
  const saving = saves.current;
  if (!await stack.canQuit(() => askToSave(t("ui.app.saveStackChanges")))) return false;
  if (automaticPreview) await stopAutomatic();
  if (busy && panel.canCancelCalculation) {
    if (!await confirmDialog(t("ui.app.stopAndQuit"), {
      title: t("ui.appMenu.quitHellophotons"),
      okLabel: t("ui.app.stopProcessing"), cancelLabel: t("ui.app.keepProcessing"),
    })) return false;
    await panel.cancelCalculation(() => invoke<boolean>("cancel_step"));
  }
  // L’accusé d’annulation précède l’arrêt de l’outil et le nettoyage du moteur.
  // Une écriture déjà lancée, y compris la récupération, va jusqu’à son terme.
  if (saving && !await saving) return false;
  await whenIdle(() => busy || !!recovery.pending);
  if (!await confirmProjectReplacement()) return false;
  if (starNetSettings.downloading) {
    const confirmed = projectFingerprint();
    await invoke("cancel_starnet_download");
    await whenIdle(() => starNetSettings.downloading);
    if (confirmed !== projectFingerprint()) return false;
  }
  return !busy && !stack.working && !recovery.pending && !saves.current;
}

const requestClose = guardClose(canQuit, async () => {
  busy = true;
  try {
    await replaceRecovery();
    await getCurrentWindow().destroy();
  } finally { busy = false; }
}, error => setNote(errorText(error)));
void getCurrentWindow().onCloseRequested(requestClose).catch(error => setNote(errorText(error)));

async function openFile() {
  const path = await open({
    multiple: false,
    filters: [
      { name: t("ui.app.astroImagesFitsXisfTiff"), extensions: ["fits", "fit", "fts", "xisf", "tif", "tiff"] },
      { name: "FITS", extensions: ["fits", "fit", "fts"] },
      { name: "XISF (PixInsight)", extensions: ["xisf"] },
      { name: "TIFF", extensions: ["tif", "tiff"] },
    ],
  }).catch(error => { setNote(t("ui.app.filePickerFailed", {detail: errorText(error)})); return null; });
  if (typeof path === "string") await openWith("open_image", { path });
}

/** Enregistre l'image courante. XISF par défaut ; FITS si l'utilisateur choisit l'extension .fits. */
async function saveFile() {
  if (!project || busy) return;
  busy = true;
  try {
    const path = await save({
      defaultPath: await suggestPath(project, "image") + ".xisf",
      filters: [
        { name: "XISF (PixInsight)", extensions: ["xisf"] },
        { name: t("ui.app.bitFits"), extensions: ["fits", "fit"] },
      ],
    });
    if (typeof path !== "string") return;
    setNote(t("ui.app.saving"));
    const finish = current === 10 ? panel.finishOptions : project.hasStarLayers ? panel.starMix : null;
    await invoke("save_image", { path, finish });
    setNote(t("ui.app.imageSaved", { file: String(path.split(/[\\/]/).pop()) }), true);
  } catch (e) {
    setNote(t("ui.app.couldNotSaveTheImage", { detail: errorText(e) }));
  } finally {
    busy = false;
  }
}

/** Étape 10 : demande un dossier et un nom, puis écrit un fichier par format coché. */
async function exportImage(options: ExportOptions) {
  // L’aperçu de la finition se termine d’abord : le clic n’est pas perdu.
  if (project && previewingFinish) { exportWaiting = true; return; }
  if (!project || busy) return;
  busy = true;
  try {
    const defaultPath = await suggestPath(project, options);
    const path = await save({ title: t("ui.app.exportImage"), defaultPath });
    if (typeof path !== "string") {
      busy = false;
      if (pendingFinishPreview) scheduleFinishPreview(pendingFinishPreview);
      return;
    }
    // Le dossier a pu changer. Le sélecteur ne connaît pas les fichiers
    // de chaque format ni les copies sans annotations.
    const stem = path === defaultPath ? path : path.replace(/\.(png|jpe?g|tiff?|fits?|xisf)$/i, "");
    const base = await freeBase(stem, options);
    panel.startCalculation("apply", false);
    const r = await invoke<{ files: string[]; project: ProjectView }>("export_image", { base, ...options, finish: {starsAmount: options.starsAmount, starsSize: options.starsSize, starsV2:options.starsV2, annotation: options.annotation} });
    setProject(r.project);
    busy = false;
    await showStep(10);
    panel.exported = r.files;
  } catch (e) {
    busy = false;
    panel.finishCalculation();
    panel.error = t("ui.app.exportFailed", { detail: errorText(e) });
    if (pendingFinishPreview && current === 10) scheduleFinishPreview(pendingFinishPreview);
  }
}

async function previewFinish(options: ExportOptions): Promise<void> {
  const request = finishPreviewRequest;
  const selection = stepSelection;
  const image = project;
  const fresh = () => request === finishPreviewRequest && selection === stepSelection && image === project && current === 10;
  busy = previewingFinish = true;
  try {
    const labels = await prepareFinishLayer(options);
    if (!fresh()) return;
    finishPreview = true;
    renderPreviewBadge();
    await reloadCompareLayers();
    if (fresh()) finishLabels.setLabels(labels);
  } catch (error) {
    if (fresh()) panel.error = t("ui.app.finishingPreviewError", { detail: errorText(error) });
  } finally {
    busy = previewingFinish = false;
    const waiting = exportWaiting;
    exportWaiting = false;
    // Les réglages ont pu changer depuis le clic : prendre ceux du panneau.
    if (waiting && current === 10 && panel.finishOptions.formats.length) void exportImage(panel.finishOptions);
    else if (pendingFinishPreview && current === 10) scheduleFinishPreview(pendingFinishPreview);
  }
}

function prepareFinishLayer(options: ExportOptions): Promise<FinishLabel[]> {
  return invoke("prepare_finish_preview", {
    options: options.annotation, starsAmount: options.starsAmount ?? 100, starsSize: options.starsSize ?? 100, starsV2:options.starsV2,
  });
}

function scheduleFinishPreview(options: ExportOptions): void {
  finishPreviewRequest++;
  pendingFinishPreview = options;
  window.clearTimeout(finishPreviewTimer);
  finishPreviewTimer = window.setTimeout(() => {
    if (!busy && current === 10 && pendingFinishPreview) {
      const next = pendingFinishPreview;
      pendingFinishPreview = undefined;
      void previewFinish(next);
    }
  }, 250);
}

async function invokeCancellable<T>(command: string, args: Record<string, unknown>, generation: number): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } finally {
    panel.stopCancellation(generation);
  }
}

function reportCancellation(error: unknown): boolean {
  if (!nativeCancelled(error)) return false;
  panel.showCancellation();
  return true;
}

async function skyOperation(operation: "solve" | "apply" | "preview", height?: number, managed = true): Promise<void> {
  if (busy) return;
  busy = true;
  panel.error = "";
  let generation = operation !== "solve" ? panel.startCalculation(operation, true) : null;
  const onProgress = new Channel<number | null>();
  onProgress.onmessage = progress => { if (generation !== null) panel.reportProgress(progress, generation); };
  try {
    if (operation === "solve") {
      const options = {height: height ?? null, managed};
      const {field, download} = await invoke<{field: number | null; download: {id: string; mb: number} | null}>("sky_plan", options);
      const name = download?.id.toUpperCase() ?? "";
      if (download) {
        const estimate = field === null ? t("ui.app.fieldHeightUnknownAstapWillDetermine")
          : t("ui.app.skyFieldHeight", { height: display.number(field, { maximumFractionDigits: 2 }) });
        if (!await confirmDialog(
          estimate + "\n\n" + t("ui.app.downloadAstapCatalogue", { name, size: display.number(download.mb) }),
          {title: t("ui.app.plateSolvingWithAstap"), okLabel: t("ui.app.downloadAndSolve"), cancelLabel: t("ui.app.later")},
        )) return;
      }
      generation = panel.startSkyResolution(name);
      setProject(await invokeCancellable<ProjectView>("solve_sky", {...options, approved: download?.id ?? null, onProgress}, generation));
      showExternalDiagnostic();
      await showStep(1, false);
    } else {
      await selectColorTab("image");
      const result = await invokeCancellable<{project: ProjectView; report: ColorView}>("calibrate_gaia", {
        apply: operation === "apply", params: panel.color.params, onProgress,
      }, generation!);
      if (operation === "apply") {
        gaiaPreview = false;
        setProject(result.project);
        setCompare(false, false);
        await completeStep(4);
      } else {
        gaiaPreview = true;
        panel.gaiaPreviewReady = true;
        panel.color.dirty = true;
        colorRequest++;
        panel.color.pending = false;
        panel.color.view = result.report;
        updateColorViews();
        setCompare(true, false);
      }
      await reloadCompareLayers();
    }
  } catch (error) {
    if (!reportCancellation(error)) {
      if (operation === "solve") {
        panel.error = t("ui.app.skySolveFailed", { detail: errorText(error) });
        showExternalDiagnostic();
      }
      else {
        panel.error = t("ui.app.gaiaUnavailable", { detail: errorText(error) });
        refreshColorMethod();
      }
    }
  } finally {
    onProgress.onmessage = () => {};
    panel.finishCalculation();
    busy = false;
  }
}

let alternativeRequest=0;
async function restoreAlternativePreview(step:3|4):Promise<void>{
  const request=++alternativeRequest, image=project, selection=stepSelection;
  const params=step===3?panel.graxpertSettings:panel.color.params;
  const key=JSON.stringify(params);
  try {
    const cached=await invoke<{ready:boolean;report?:ColorView;corners?:CornerGaps}>("alternative_preview",{step,params});
    if(request!==alternativeRequest || image!==project || selection!==stepSelection || current!==step || key!==JSON.stringify(step===3?panel.graxpertSettings:panel.color.params))return;
    if (step === 3) {
      if (!panel.graxpertGradient) return;
      graxpertGradientPreview = cached.ready && panel.pendingChanges;
      panel.graxpertPreviewReady = cached.ready;
      panel.graxpertCorners = cached.corners ?? null;
    }
    if(step===4 && panel.colorUsesGaia){gaiaPreview=cached.ready && panel.pendingChanges;panel.gaiaPreviewReady=cached.ready;if(cached.report)panel.color.view=cached.report;panel.color.pending=false;}
    panel.refreshAnalysis();renderPreviewBadge();updateColorViews();await reloadCompareLayers();
  }catch(error){if(selection===stepSelection)setNote(t("ui.app.savedPreviewUnavailable", { detail: errorText(error) }));}
}

function refreshColorMethod() {
  const hadGaiaPreview = gaiaPreview;
  gaiaPreview = false;panel.gaiaPreviewReady=false;
  colorRequest++;
  panel.color.view = null;
  panel.color.pending = !panel.colorUsesGaia;
  panel.refreshAnalysis();
  if (hadGaiaPreview) setCompare(false, false);
  if (colorTab === "stars") void selectColorTab("image");
  else {
    updateColorViews();
    if (hadGaiaPreview) void reloadCompareLayers().catch(showViewError);
  }
  if (panel.color.pending) void measureColors(false);
  else if(panel.colorUsesGaia)void restoreAlternativePreview(4);
}

async function previewGraXpertGradient(): Promise<void> {
  if (busy || panel.gradient.pending) return;
  alternativeRequest++;
  busy = true;
  const generation = panel.startCalculation("preview", true);
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => panel.reportProgress(progress, generation);
  try {
    await invokeCancellable("graxpert_gradient", {params: panel.graxpertSettings, apply: false, onProgress}, generation);
    const metrics = await invoke<{corners?: CornerGaps}>("alternative_preview", {step: 3, params: panel.graxpertSettings});
    panel.graxpertCorners = metrics?.corners ?? null;
    graxpertGradientPreview = true;panel.graxpertPreviewReady=true;
    updateGradientViews();
    setCompare(true, false);
    await reloadCompareLayers();
  } catch (error) {
    if (!reportCancellation(error)) panel.error = t("ui.app.graxpertPreviewUnavailable", { detail: errorText(error) });
  } finally {
    onProgress.onmessage = () => {};
    panel.finishCalculation();
    busy = false;
  }
}

let opticsCacheRequest = 0;
let automaticTimer = 0;
let automaticPreview: { cancellation: PreviewCancellation; done: Promise<void> } | null = null;

function clearAutomaticSchedule(): void {
  clearTimeout(automaticTimer);
  ++opticsCacheRequest;
}

/** Lance un aperçu sans clic dès que la place est libre. `wanted` est relu juste avant le départ. */
function scheduleAutomatic(wanted: () => boolean, run: (cancellation: PreviewCancellation) => Promise<void>): void {
  clearTimeout(automaticTimer);
  const selection = stepSelection;
  const start = () => {
    if (selection !== stepSelection || automaticPreview || !wanted()) return;
    if (busy || document.querySelector("dialog[open]")) {
      automaticTimer = window.setTimeout(start, 35);
      return;
    }
    const cancellation = new PreviewCancellation(() => invoke<boolean>("cancel_step"));
    const done = run(cancellation).finally(() => {
      if (automaticPreview?.cancellation === cancellation) automaticPreview = null;
    });
    automaticPreview = {cancellation, done};
  };
  automaticTimer = window.setTimeout(start, 0);
}

async function stopAutomatic(): Promise<void> {
  clearAutomaticSchedule();
  const active = automaticPreview;
  if (!active) return;
  active.cancellation.stop();
  await active.done;
}

function stepActionBlocked(): boolean {
  return busy && (!automaticPreview || automaticPreview.cancellation.stopping);
}

// ---------- Poussières (étape 2 bis) ----------

/** L’étape des poussières est affichée et ses réglages peuvent changer. */
function dustOpen(): boolean {
  return current === 12 && !recordedStep() && steps().find(step => step.number === 12)?.advice.level === "available";
}

const dustShown = () => dustOpen() && !!panel.dust.view;

function updateDustViews(): void {
  const shown = dustShown();
  dustControls.hidden = !shown;
  dustTabs.show(shown, dustDisplay);
  $("dust-guides").setAttribute("aria-pressed", String(dustGuides));
  dustOverlay.show(shown && dustGuides ? panel.dust.zones : [], panel.dust.selected, shown && dustGuides ? panel.dust.cutouts : []);
  renderPreviewBadge();
}

function showDustAs(display: DustDisplay): void {
  if (display === dustDisplay) return;
  dustDisplay = display;
  updateDustViews();
  void refreshImage().catch(showViewError);
}
dustTabs.onSelect = showDustAs;

function toggleDustGuides(): void {
  dustGuides = !dustGuides;
  updateDustViews();
}
$("dust-guides").addEventListener("click", toggleDustGuides);

/** Oublie les points d’un autre projet ou d’un autre moment de l’historique. */
async function forgetDust(): Promise<void> {
  panel.dust.reset();
  updateDustViews();
  await invoke("dust_close").catch(error => setNote(errorText(error)));
}

/** Cadre le point choisi, ou l’image entière. */
function focusDust(): void {
  clearDustCursor();
  const { zone, marking } = panel.dust;
  const redraw = marking && dustDisplay !== "sky";
  if (marking) {
    dustDisplay = "sky";
    dustGuides = true;
    canvas.focus({preventScroll: true});
  }
  const cutout = zone && panel.dust.cutouts.find(item => item.id === zone.id)?.area;
  if (cutout) {
    const [left, top, width, height] = cutout;
    viewer.restorePosition({
      fitted: false, center: [left + width / 2, top + height / 2],
      scale: Math.min(canvas.width / width, canvas.height / height) / 1.4,
    });
  } else if (zone) {
    const [dx, dy] = zone.halo ?? [0, 0];
    viewer.restorePosition({
      fitted: false, center: [zone.x + dx / 2, zone.y + dy / 2],
      scale: Math.min(canvas.width, canvas.height) / (5 * (zone.radius + Math.hypot(dx, dy) / 2)),
    });
  } else viewer.fit();
  updateDustViews();
  if (redraw) void refreshImage().catch(showViewError);
  else scheduleDetail();
}

async function searchDust(what: DustSearch, automatic?: PreviewCancellation): Promise<void> {
  if (busy) return;
  busy = true;
  const selection = stepSelection;
  await dustEdits.idle();
  panel.dust.foldShare(what.type === "open");
  if (!automatic) panel.startCalculation("preview", true);
  let started = !automatic;
  const onProgress = new Channel<number>();
  onProgress.onmessage = () => {
    automatic?.started();
    // Une recherche déjà faite répond sans rien annoncer : le panneau reste en place.
    if (!started && selection === stepSelection) panel.startCalculation("preview", true, true, true);
    started = true;
  };
  try {
    const view = await invoke<DustView>("dust_search", { what, onProgress });
    if (automatic) await automatic.finished();
    if (automatic?.stopping || selection !== stepSelection) return;
    const chosen = panel.dust.selected;
    panel.dust.update(view);
    if (chosen !== null && what.type !== "open") panel.dust.selected = null;
    if (chosen !== null && panel.dust.selected === null) viewer.fit();
    await refreshImage();
    if (dustShareDue && !view.changed) void shareDust("offer");
    dustShareDue = false;
  } catch (error) {
    if (automatic?.stopping || selection !== stepSelection) return;
    if (!reportCancellation(error)) panel.error = t("ui.app.processingFailed", { detail: errorText(error) });
  } finally {
    onProgress.onmessage = () => {};
    if (automatic) await automatic.finished();
    if (selection === stepSelection) {
      panel.finishCalculation();
      updateDustViews();
    }
    busy = false;
  }
}

/** Demande facultative de partage. Seul `send`, après accord, se connecte. */
async function shareDust(action: ShareAction): Promise<void> {
  const asked = panel.dust.share;
  try {
    const reply = await invoke<ShareReply>("dust_share", { action });
    // Étape quittée ou points modifiés entre-temps : seul un envoi fait encore l’objet d’une réponse.
    if (panel.dust.share !== asked) {
      const late = action === "send" ? answered(asked, reply) : null;
      if (late?.state === "closed") setNote(late.message);
      else if (late?.state === "open") setNote(late.problem ?? "");
      return;
    }
    if (reply.kind === "ready") dustGuides = true;
    panel.dust.answer(reply);
    panel.refreshAnalysis();
    if (action !== "offer") panel.querySelector(".dust-share")?.scrollIntoView({block: "nearest"});
    updateDustViews();
  } catch (error) {
    if (panel.dust.share === asked) panel.dust.foldShare(true);
    panel.refreshAnalysis();
    setNote(errorText(error));
  }
}

const dustEdits = new EditQueue<DustEdit>(async (edit, last) => {
  const selection = stepSelection;
  panel.dust.foldShare(false);
  try {
    const { view, notice } = await invoke<{view: DustView; notice: DustNotice | null}>("dust_edit", { edit });
    // Un réglage plus récent attend : ses valeurs sont déjà à l’écran.
    if (selection !== stepSelection || !last()) return;
    const chosen = panel.dust.selected;
    panel.dust.update(view);
    panel.dust.receive(notice);
    const passing = edit.type === "adjust" && !edit.keep;
    if (!passing) panel.refreshAnalysis();
    if (panel.dust.selected !== chosen) focusDust();
    updateDustViews();
    renderGeneration++;
    await fetchDetail();
    if (last() || !viewer.hasDetail("after")) await fetchBase(["after"]);
  } catch (error) {
    if (selection === stepSelection) setNote(errorText(error));
  }
});

function clearDustCursor(): void {
  if (!dustCursor) return;
  dustCursor = null;
  dustOverlay.aim(null);
  skyStatus.textContent = "";
}

/** Clavier sur l’image : viser un anneau pendant le pointage, ou déplacer le centre du point choisi. */
function handleDustKeys(event: KeyboardEvent): boolean {
  if (!dustShown() || busy) return false;
  const { marking } = panel.dust;
  const zone = panel.dust.cutouts.length ? null : panel.dust.zone;
  if (marking && event.key === "Enter" && dustCursor) {
    if (!event.repeat) dustEdits.push({ type: "mark", ...dustCursor });
  } else {
    const from = marking ? dustCursor ?? skyCenter() : zone;
    const next = from && arrowMove(event, from);
    if (!next) return false;
    if (marking) {
      dustCursor = keepVisible(next);
      dustOverlay.aim(dustCursor);
      skyStatus.textContent = t("ui.app.focusedPixelCoordinate", { ...dustCursor, hint: t("dust.step.keyboardMark") });
    } else {
      dustNudged = true;
      panel.dust.adjust(next, false);
      updateDustViews();
    }
  }
  event.preventDefault();
  event.stopPropagation();
  return true;
}

function keepDustNudge(): void {
  if (!dustNudged) return;
  dustNudged = false;
  panel.dust.adjust({ x: panel.dust.zone?.x, y: panel.dust.zone?.y }, true);
}

async function restoreOpticsPreview(): Promise<void> {
  const request=++opticsCacheRequest, selection=stepSelection, image=project;
  const sharpen=current===5 ? panel.bxtSettings : null;
  if (current!==11 && !sharpen) return;
  const native=panel.nativeOptics;
  const options={...panel.opticsOptions};const key=JSON.stringify({sharpen,options});
  try {
    const status=await invoke<{ready:boolean;backgroundWarning:boolean;report?:{references:number;refinedStars?:number;psfCorrectedStars?:number;shapeCorrectedStars?:number}}>("optics_preview_ready",{native,sharpen,options});
    const ready=status.ready;
    if(request!==opticsCacheRequest || native!==panel.nativeOptics || selection!==stepSelection || image!==project || key!==JSON.stringify({sharpen:current===5?panel.bxtSettings:null,options:panel.opticsOptions})) return;
    panel.opticsReferences=status.report?.references ?? 0;
    panel.opticsRefined=status.report?.refinedStars ?? 0;
    panel.opticsShapeCorrected=status.report?.shapeCorrectedStars ?? 0;
    panel.opticsPsfCorrected=status.report?.psfCorrectedStars ?? 0;
    opticsPreview=ready && panel.pendingChanges;panel.opticsWarning=status.backgroundWarning;panel.opticsPreviewState=ready?"ready":"idle";
    if (current === 11 && native) panel.refreshAnalysis();
    else panel.updateButton();
    if (!ready && native && isPendingOpticsStep()) {
      scheduleAutomatic(() => isPendingOpticsStep() && panel.nativeOptics && panel.opticsPreviewState === "idle",
        cancellation => correctOptics(false, cancellation));
      return;
    }
    renderPreviewBadge();await reloadCompareLayers();if(current===5)syncSharpLoupe();
  } catch(error) {if(selection===stepSelection)setNote(t("ui.app.savedPreviewUnavailable", { detail: errorText(error) }));}
}

async function correctOptics(apply: boolean, automatic?: PreviewCancellation): Promise<void> {
  if (busy) return;
  clearAutomaticSchedule();
  const selection = stepSelection;
  const sharpen = current === 5 ? panel.bxtSettings : null;
  if (current === 5 && (!sharpen || !panel.bxtAvailable)) return;
  busy = true;
  if (!apply) panel.opticsPreviewState = "running";
  panel.opticsWarning = false;
  panel.error = "";
  const generation = panel.startCalculation(apply ? "apply" : "preview", true, true, !!automatic);
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => {
    automatic?.started();
    if (selection === stepSelection) panel.reportProgress(progress, generation);
  };
  try {
    const outcome = await invokeCancellable<{project: ProjectView; backgroundWarning: boolean; report?: {references:number;refinedStars?:number;psfCorrectedStars?:number;shapeCorrectedStars?:number}}>("correct_optics", { apply, native:panel.nativeOptics, sharpen, options: panel.opticsOptions, onProgress }, generation);
    if (automatic) await automatic.finished();
    if (automatic?.stopping || selection !== stepSelection) return;
    const result = outcome.project;
    renderGeneration++;
    if (apply) {
      opticsPreview = false;
      setProject(result);
      setCompare(false, false);
      await refreshImage();
      await completeStep(sharpen ? 5 : 11);
    } else {
      opticsPreview = true;
      viewer.drop("before", "detail");
      viewer.drop("after", "detail");
      await fetchBase();
      if (automatic?.stopping || selection !== stepSelection) return;
      panel.opticsPreviewState = "ready";
      panel.opticsWarning = outcome.backgroundWarning;
      panel.opticsReferences = outcome.report?.references ?? 0;
      panel.opticsRefined = outcome.report?.refinedStars ?? 0;
      panel.opticsShapeCorrected = outcome.report?.shapeCorrectedStars ?? 0;
      panel.opticsPsfCorrected = outcome.report?.psfCorrectedStars ?? 0;
      if (sharpen) syncSharpLoupe();
      if (automatic) renderPreviewBadge();
      else setCompare(true, false);
      await fetchDetail();
    }
  } catch (error) {
    if (automatic?.stopping || selection !== stepSelection) return;
    if (!apply && panel.opticsPreviewState !== "ready" && opticsPreview) {
      opticsPreview = false;
      await reloadCompareLayers().catch(showViewError);
    }
    if (!reportCancellation(error)) {
      panel.error = t("ui.app.opticsFailed", { operation: String(apply ? (sharpen ? t("ui.app.blurxterminatorSharpening") : t("ui.app.opticalCorrection")) : t("steps.stepPanel.previewWithEngine", { engine: panel.opticsName })), detail: errorText(error) });
      if (!panel.nativeOptics) showExternalDiagnostic();
    }
  } finally {
    onProgress.onmessage = () => {};
    if (automatic) await automatic.finished();
    if (selection === stepSelection) {
      if (automatic?.stopping) {
        panel.opticsPreviewState = "idle";
        if (opticsPreview) {
          opticsPreview = false;
          setCompare(false, false);
          await reloadCompareLayers().catch(showViewError);
        }
      }
      if (panel.opticsPreviewState === "running") panel.opticsPreviewState = "idle";
      panel.finishCalculation();
    }
    busy = false;
  }
}

async function runStep(step: number, params: unknown, reduceGreen = false, green: number | null = null) {
  if (busy) return;
  if(step===6 && project?.noiseReplaysLater && !revisionVariantProtected && !await createVariant(6,true))return;
  const adjusting = steps().find(s => s.number === step)?.adjustable === true;
  const graxpert = step === 3 && panel.graxpertGradient;
  busy = true;
  if (step === 12) await dustEdits.idle();
  const generation = panel.startCalculation("apply", true);
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => panel.reportProgress(progress, generation);
  const t0 = performance.now();
  try {
    cropOverlay.show(null);
    if (step === 3) await selectGradientTab("image");
    if (step === 4) await selectColorTab("image");
    const p = graxpert
      ? await invokeCancellable<ProjectView>("graxpert_gradient", {params, apply: true, onProgress}, generation)
      : step === 8 ? await invokeCancellable<ProjectView>("separate_stars", {...params as {engine: string}, apply:true,onProgress}, generation)
      : await invokeCancellable<ProjectView>("run_step", {
        step, params: params ?? null, reduceGreen, green, onProgress,
      }, generation);
    if (step === 7) panel.stopStretchPreview();
    graxpertGradientPreview = false;starPreview=false;
    clearGreenPreview();
    renderGeneration++;
    if (step === 3) panel.gradient.dirty = false;
    if (step === 6) clearNxtPreview();
    if (step === 9) clearBoostPreview();
    if (step === 12) {
      panel.dust.settled();
      dustShareDue = panel.dust.count > 0;
      viewer.fit();
    }
    sourceMode = false; // le moteur montre de nouveau l'image courante
    setProject(p);
    setCompare(false, false);
    await refreshImage();
    await nextFrame();
    stepMs.add(performance.now() - t0);
    const noiseWarning = step === 6 && !adjusting && params
      ? await invoke<NoiseWarning | null>("assess_noise", { params: params as NoiseParams, applied: true }).catch(error => {
          setNote(t("ui.app.noiseMeasurementUnavailable", {detail: errorText(error)}));
          return null;
        })
      : null;
    await completeStep(step, noiseWarning);
    if (reduceGreen && p.greenIntensity) {
      compareGreenResult = true;
      renderCompareLabels();
    }
  } catch (e) {
    panel.finishCalculation();
    if (step === 6 && clearNxtPreview()) await reloadCompareLayers().catch(showViewError);
    if (!reportCancellation(e)) {
      panel.error = t("ui.app.processingFailed", { detail: errorText(e) });
      if (step === 6) showExternalDiagnostic();
    }
  } finally {
    onProgress.onmessage = () => {};
    busy = false;
  }
}

async function changeColorFilter(choice: FilterChoice) {
  if (busy || current !== 4 || panel.historical) return;
  if (automaticPreview) await stopAutomatic();
  else clearAutomaticSchedule();
  if (busy || current !== 4) return;
  const neutralize = panel.color.params?.neutralize ?? true;
  busy = true;
  colorRequest++;
  try {
    const updated = await invoke<ProjectView>("change_color_filter", {choice});
    if (updated.revision === project?.revision) return;
    setProject(updated);
    await showStep(4, false, true);
    if (panel.color.params) {
      panel.color.params.neutralize = neutralize;
      panel.color.dirty = panel.color.pending = true;
      panel.color.onChange();
    }
    panel.querySelector<HTMLButtonElement>("[data-color-filter-edit]")?.focus({preventScroll: true});
  } catch (error) {
    panel.error = errorText(error);
  } finally { busy = false; }
}

async function confirmIdentity(identity: Identity) {
  if (busy) return;
  if (project?.identity && !sameFilterChoice(project.identity.filterChoice ?? undefined, identity.filterChoice ?? undefined)
    && project.history.some(e => e.action === "applied" && e.step !== 1 && e.step !== 10)) {
    // Réutiliser la confirmation qui nomme chaque étape à refaire et sauvegarde l’original.
    if (!variantPlan(project.history, project.restorable, 1)) {
      panel.error = t("steps.filter.noVariant");
      return;
    }
    if (!await createVariant(1)) return;
  }
  busy = true;
  panel.startCalculation("apply", false, false);
  try {
    setProject(await invoke<ProjectView>("confirm_identification", { identity }));
    await completeStep(1);
  } catch (error) {
    panel.finishCalculation();
    panel.error = t("ui.app.couldNotConfirmIdentification", { detail: errorText(error) });
  } finally { busy = false; }
}

async function skipStep(step: number) {
  if (stepActionBlocked() || step !== current) return;
  if (automaticPreview) await stopAutomatic();
  else clearAutomaticSchedule();
  if (busy || step !== current) return;
  busy = true;
  try {
    setProject(await invoke<ProjectView>("skip_step", { step }));
    await completeStep(step);
  } catch (error) {
    panel.error = t("ui.app.couldNotSkipThisStep", { detail: errorText(error) });
  } finally { busy = false; }
}

async function restartStretch() {
  if (busy || !project?.canRestartStretch) return;
  busy = true;
  try {
    const confirmed = await confirmDialog(
      t("ui.app.theProjectWillReturnToThe"),
      { title: t("ui.app.returnToBeforeStretching"), kind: "warning", okLabel: t("ui.app.return"), cancelLabel: t("ui.window.cancel") },
    );
    if (!confirmed) return;
    const p = await invoke<ProjectView>("restart_stretch");
    clearGreenPreview();
    clearBoostPreview();
    raw = false;
    sourceMode = false;
    renderGeneration++;
    setProject(p);
    setCompare(false, false);
    await showStep(7, false);
    await reloadCompareLayers();
  } catch (e) {
    panel.error = t("ui.app.couldNotReturnToBeforeStretching", { detail: errorText(e) });
  } finally {
    busy = false;
  }
}

/** Les versions sont des projets autonomes ; chacune garde ses pixels et ses brouillons. */
async function switchProjectVersion(version: ProjectVersion): Promise<void> {
  if (busy || !project || version.path === projectPath || document.querySelector("dialog[open]")) return;
  if (automaticPreview) await stopAutomatic();
  // Écrire la version quittée protège aussi les réglages qui attendent encore un aperçu.
  if (!await saveProject()) return;
  await openProject(version.path);
}

async function resumeRecordedStep(variantPathOverride?: string): Promise<boolean> {
  const recorded = recordedSettings, image = project, step = current;
  if (busy || !image || !recorded || recorded.step !== step || document.querySelector("dialog[open]")) return false;
  const redo = [...new Set(image.history.slice(recorded.index)
    .filter(entry => entry.action === "applied" && entry.step !== 1 && entry.step !== 10).map(entry => entry.step))];
  const names = redo.map(number => {
    const item = image.steps.find(item => item.number === number);
    return item ? `${stepNumber(number)}. ${stepName(item)}` : String(number);
  });
  const choice = await askRecordedResume(names);
  if (choice === "cancel" || image !== project || current !== step || busy) return false;
  if (automaticPreview) await stopAutomatic();
  let variantPath: string | null = null;
  let family = projectVersions.family ? structuredClone(projectVersions.family) : null;
  if (choice === "variant") {
    if (!projectPath && !await saveProject()) return false;
    if (!projectPath) return false;
    family ??= {id:crypto.randomUUID(),current:"original",members:[{id:"original",name:t("ui.review.original"),path:projectPath}]};
    const base = projectPath.replace(/\.hellophotons$/i, "") + "-variante-" + family.members.length;
    variantPath = variantPathOverride ?? await save({title:t("ui.app.saveVariant"),defaultPath:await freeBase(base,"project")+".hellophotons",filters:projectFilters});
    if (!variantPath || image !== project || current !== step) return false;
    if (family.members.some(member => member.path === variantPath)) {
      panel.error = t("ui.review.resumeFailed",{detail:t("ui.app.saveVariant")});
      return false;
    }
  }
  const dustChanges = panel.historicalDustEdits;
  const previousPath = projectPath;
  const previousFamily = projectVersions.family;
  busy = true;
  let resumed = false;
  try {
    if (choice === "variant" && variantPath && family && previousPath) {
      const id = crypto.randomUUID();
      family.members.push({id,path:variantPath,name:t("ui.review.variantName",{number:family.members.length,step:stepName(image.steps.find(s=>s.number===step)!)})});
      const sourceFamily = structuredClone(family);
      family.current = id;
      const view = workspace();
      // Les deux écritures doivent réussir avant de retirer la moindre étape.
      await invoke("save_project",{path:variantPath,step,workspace:{...view,versions:family}});
      await invoke("save_project",{path:previousPath,step,workspace:{...view,versions:sourceFamily,drafts:view.drafts?.filter(draft => (draft as {step?:number})?.step !== step)}});
      projectPath = variantPath;
      projectVersions.family = family;
    }
    const restored = await invoke<ProjectView>("resume_history_step",{index:recorded.index,revision:recorded.revision});
    resumed = true;
    const key = await invoke<string>("draft_source_key",{step});
    const draftKey = step === 4 && restored.identity ? JSON.stringify([key,restored.identity.imageType,restored.identity.filterChoice]) : key;
    panel.rekeyDraft(draftKey);
    await forgetDust();
    raw = false; sourceMode = false;
    setProject(restored);
    setCompare(false,false);
    await showStep(step,false);
    if (choice === "variant" && projectPath) {
      await writeCurrentProject(projectPath, step, workspace());
      projectVersions.remember();
      addRecent(previousPath!); addRecent(projectPath);
    }
    setNote(t("ui.review.ready"));
  } catch (error) {
    if (!resumed) { projectPath = previousPath; projectVersions.family = previousFamily; projectVersions.render(); }
    panel.error = t("ui.review.resumeFailed",{detail:errorText(error)});
    return false;
  } finally { busy = false; }
  // Le premier calcul n'arrive qu'après le choix explicite de la reprise.
  if (step === 2) await syncCrop();
  else if (step === 3 && panel.graxpertGradient) await previewGraXpertGradient();
  else if (step === 3) await measureGradient(false);
  else if (step === 4 && panel.colorUsesGaia) await skyOperation("preview");
  else if (step === 4) await measureColors(false);
  else if (step === 5 && panel.bxtSettings || step === 11) await correctOptics(false);
  else if (step === 5) changeSharpSettings();
  else if (step === 6 && panel.noise.params?.engine !== "integrated") await previewNxt();
  else if (step === 6) scheduleNoisePreview();
  else if (step === 8) await previewStars();
  else if (step === 9) scheduleBoostPreview();
  else if (step === 12) {
    clearAutomaticSchedule();
    await searchDust({type:"open"});
    for (const edit of dustChanges) dustEdits.push(edit);
    await dustEdits.idle();
  }
  return true;
}

async function createVariant(step: number, replay=false): Promise<boolean> {
  if(busy || !project)return false;
  const plan=variantPlan(project.history,project.restorable,step);if(!plan && !replay)return false;
  const skipped = project.steps.find(s => s.number === step)?.state === "skipped";
  if (skipped && plan && plan.index === project.history.length - 1) {
    await restoreHistory(plan.index, false, step);
    return project.steps.find(s => s.number === step)?.state === "todo";
  }
  const redo=replay?[...new Set(project.history.slice(project.history.map(e=>e.step).lastIndexOf(step)+1).filter(e=>e.action==="applied" && e.step!==1 && e.step!==10).map(e=>e.step))]:plan!.redo;
  const names=redo.map(number => {
    const step = steps().find(item => item.number === number);
    return step ? stepName(step) : String(number);
  }).join(" → ");
  if(!await confirmDialog(t("ui.app.variantConfirmation", { outcome: String(replay?t("ui.app.recalculated"):t("ui.app.doneAgain")), steps: String(names || t("ui.app.noVariantSteps")) }),{title:skipped ? t("ui.app.reEnableInAVariant") : t("ui.app.adjustInAVariant"),okLabel:t("ui.app.createVariant"),cancelLabel:t("ui.window.cancel")}))return false;
  const path=await save({title:t("ui.app.saveVariant"),defaultPath:(projectPath??project.name).replace(/\.[^.]+$/,"")+"-variante.hellophotons",filters:projectFilters});
  if(!path || busy)return false;
  const backup=path.replace(/\.hellophotons$/i,"")+`-version-precedente-${Date.now()}.hellophotons`;
  return saveVariant(step, path, backup, replay, plan?.index);
}

async function saveVariant(step:number, path:string, backup:string, replay:boolean, index?:number):Promise<boolean> {
  if(busy || (!replay && index===undefined))return false;
  busy=true;
  let backupSaved=false;
  try {
    await invoke("save_project",{path:backup,step:current,workspace:workspace()});
    backupSaved=true;
    addRecent(backup);
    // La copie de travail existe avant toute modification de l’historique.
    await invoke("save_project",{path,step:current,workspace:workspace()});
    const family = projectVersions.family ? structuredClone(projectVersions.family)
      : {id:crypto.randomUUID(),current:"original",members:[{id:"original",name:t("ui.review.original"),path:backup}]};
    family.members.find(member=>member.id===family.current)!.path=backup;
    const id=crypto.randomUUID();
    family.members.push({id,path,name:t("ui.review.variantName",{number:family.members.length,step:stepName(steps().find(s=>s.number===step)!)})});
    const sourceFamily=structuredClone(family);
    family.current=id;
    await invoke("save_project",{path:backup,step:current,workspace:{...workspace(),versions:sourceFamily}});
    projectVersions.family=family;
    if(replay){projectPath=path;await writeCurrentProject(path, current, workspace());projectVersions.remember();revisionVariantProtected=true;addRecent(path);setNote(t("ui.app.previousVersionKept", { path: String(backup) }));return true;}
    const restored=await invoke<ProjectView>("restore_history",{index});
    await forgetDust();
    setProject(restored);projectPath=path;panel.resetDrafts();
    setCompare(false,false);await showStep(step,false);await reloadCompareLayers();
    await writeCurrentProject(path, step, workspace());
    revisionVariantProtected=true;addRecent(path);
    projectVersions.remember();
    setNote(t("ui.app.variantCreatedPreviousVersionKept", { path: String(backup) }));return true;
  }catch(error){setNote(t(backupSaved ? "ui.app.variantBackup" : "ui.app.variantBackupFailed", { detail: errorText(error), path: String(backup) }));return false;}
  finally{busy=false;}
}

async function restoreStarPreview():Promise<void>{
  const image=project,selection=stepSelection,engine=panel.starEngine;
  try{
    const ready=await invoke<boolean>("star_preview_ready",{engine});
    if(image!==project || selection!==stepSelection || current!==8 || engine!==panel.starEngine)return;
    starPreview=ready && panel.pendingChanges;panel.starPreviewReady=ready;panel.refreshAnalysis();
    renderPreviewBadge();await reloadCompareLayers();
  }catch(error){if(selection===stepSelection)setNote(errorText(error));}
}
async function previewStars(): Promise<void> {
  if (busy || current !== 8) return;
  busy = true;
  const generation = panel.startCalculation("preview", true);
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => panel.reportProgress(progress, generation);
  try {
    await invokeCancellable("separate_stars", {engine: panel.starEngine, apply: false, onProgress}, generation);
    starPreview = true;
    panel.starPreviewReady = true;
    if (panel.starLayer === "original") {
      panel.starLayer = "object";
      panel.refreshAnalysis();
    }
    renderGeneration++;
    setCompare(true, false);
    await reloadCompareLayers();
    renderPreviewBadge();
  } catch (error) {
    if (!reportCancellation(error)) panel.error = t("ui.app.starSeparationUnavailable", { detail: errorText(error) });
  } finally {
    onProgress.onmessage = () => {};
    panel.finishCalculation();
    busy = false;
  }
}

async function applyPanelDraft(): Promise<void> {
  if (panel.historical) { await resumeRecordedStep(); return; }
  const event = panel.draftApplication;
  if (event?.type === "run") {
    if (event.step === 11 || (event.step === 5 && panel.bxtSettings)) await correctOptics(true);
    else await runStep(event.step, event.params, false, event.green ?? null);
  } else if (event?.type === "gaia") await skyOperation("apply");
  else if (event?.type === "confirm") await confirmIdentity(event.identity);
  else if (event?.type === "green-apply") await runStep(7,{intensity:event.intensity},true);
}

async function requestStep(number: number): Promise<void> {
  if (stepActionBlocked() || number === current || document.querySelector("dialog[open]")) return;
  if (automaticPreview) await stopAutomatic();
  if (busy || number === current) return;
  if (panel.hasUnappliedDraft) {
    const image=project, sourceStep=current;
    const decision=await askDraftNavigation(!panel.historical && !!panel.draftApplication);
    if (decision==="cancel" || image!==project || sourceStep!==current) return;
    if (decision==="apply") {
      await applyPanelDraft();
      // Une erreur conserve le brouillon et le résultat courant.
      if (panel.hasUnappliedDraft || busy) return;
    }
  }
  await showStep(number);
}

panel.addEventListener("panel", (e) => {
  const ev = (e as CustomEvent<PanelEvent>).detail;
  if (ev.type === "resume-recorded") { void resumeRecordedStep(); }
  else if (ev.type === "run") {
    if (ev.step === 11 || (ev.step === 5 && panel.bxtSettings)) void correctOptics(true);
    else void runStep(ev.step, ev.params, false, ev.green ?? null);
  }
  else if (ev.type === "finish-preview") {
    scheduleFinishPreview(ev.options);
  }
  else if (ev.type === "solve-sky") void skyOperation("solve", ev.height);
  else if (ev.type === "gaia") void skyOperation(ev.apply ? "apply" : "preview");
  else if (ev.type === "optics-options") {
    opticsPreview=false;panel.opticsPreviewState="idle";setCompare(false,false);renderPreviewBadge();void reloadCompareLayers().catch(showViewError);void restoreOpticsPreview();
  }
  else if (ev.type === "optics-preview") void correctOptics(false);
  else if(ev.type==="star-preview")void previewStars();
  else if(ev.type==="star-engine")void restoreStarPreview();
  else if (ev.type === "star-layer") {
    renderPreviewBadge();
    setCompare(false, false);
    void reloadCompareLayers().catch(showViewError);
  }
  else if (ev.type === "graxpert-gradient-preview") void previewGraXpertGradient();
  else if (ev.type === "gradient-engine") {
    alternativeRequest++;
    graxpertGradientPreview = false;panel.graxpertPreviewReady=false;
    gradientTab = "image";
    renderGeneration++;
    updateGradientViews();
    if (!panel.graxpertGradient) scheduleGradient();
    else if (!panel.gradient.pending && !ev.sliding) void restoreAlternativePreview(3);
    void refreshImage().catch(showViewError);
  }
  else if (ev.type === "skip") void skipStep(ev.step);
  else if (ev.type === "restart-stretch") void restartStretch();
  else if (ev.type === "variant") void createVariant(ev.step);
  else if (ev.type === "preview") {
    clearGreenPreview();
    greenDraft = panel.greenComparisonDraft;
    updateGreenSuggestion();
    renderPreviewBadge();
    if (viewer.split !== null && stretchComparison()) void reloadCompareLayers().catch(showViewError);
    else void refreshImage().catch(showViewError);
  }
  else if (ev.type === "green-preview") {
    clearTimeout(greenTimer);
    // Avec un étirement modifié, le vert s’affiche dans l’aperçu de l’étirement.
    greenDraft = panel.greenComparisonDraft;
    if (ev.compare && greenDraft === null) compareGreenResult = project?.greenIntensity != null;
    updateGreenSuggestion();renderPreviewBadge();
    if (ev.compare && viewer.split === null) setCompare(true, false);
    renderGeneration++;
    greenTimer = window.setTimeout(() => { void reloadCompareLayers().catch(showViewError); }, 40);
  }
  else if (ev.type === "green-apply") void runStep(7, { intensity: ev.intensity }, true);
  else if (ev.type === "cancel") void panel.cancelCalculation(() => invoke<boolean>("cancel_step"));
  else if (ev.type === "discard" && !busy) {
    setCompare(false, false);
    const appliedColorIndex = current === 4 && project?.colorFilterChanged
      ? project.history.map((e, i) => e.step === 4 && e.action === "applied" ? i + 1 : 0).filter(Boolean).at(-1)
      : undefined;
    if (appliedColorIndex !== undefined) void restoreHistory(appliedColorIndex, false, 4);
    else void showStep(current, false, true);
  }
  else if (ev.type === "select") void requestStep(ev.step);
  else if (ev.type === "open") void openFile();
  else if (ev.type === "confirm") void confirmIdentity(ev.identity);
  else if (ev.type === "color-filter") void changeColorFilter(ev.choice);
  else if (ev.type === "export") void exportImage(ev.options);
  else if (ev.type === "crop") void syncCrop();
  else if (ev.type === "boost") scheduleBoostPreview();
  else if (ev.type === "sharp") changeSharpSettings();
  else if (ev.type === "noise") {
    if (project) syncNoiseLoupe(project);
    void restoreNoisePreview();
    scheduleNoisePreview();
    scheduleNoiseCheck();
  }
  else if (ev.type === "noise-preview") void previewNxt();
  else if (ev.type === "noise-locate" || ev.type === "star-locate") {
    settingsNavigation.select("tools");
    externalTools.show();
    if (ev.type === "star-locate") {
      $("starnet-title").focus();
      void starNetSettings.refresh();
    }
  }
  else if (ev.type === "noise-gentler") tryGentler(ev.warning);
  else if (ev.type === "color") refreshColorMethod();
  else if (ev.type === "gradient") scheduleGradient();
  else if (ev.type === "dust-focus") focusDust();
  else if (ev.type === "dust-share") void shareDust(ev.action);
  else if (ev.type === "dust-search") void searchDust(ev.what);
  else if (ev.type === "dust-edit") dustEdits.push(ev.edit, ev.edit.type === "adjust" && !ev.edit.keep);
  else if (ev.type === "gradient-tool") {
    if (ev.focusImage !== undefined) clearSkyKeyboard();
    updateGradientViews();
    if (panel.gradient.tool) {
      gradientTabs.onSelect("sky");
      if (ev.focusImage) {
        canvas.focus();
        drawSkyKeyboard(skyCenter());
      }
    }
  }
  else if (ev.type === "reveal") void revealItemInDir(ev.path).catch((err) => setNote(t("ui.app.couldNotOpenTheFolder", { detail: errorText(err) })));
});
document.querySelector(".side")!.addEventListener("select-step", (e) => {
  void requestStep((e as CustomEvent<number>).detail);
});

// ---------- Zoom, déplacement, comparateur ----------

const canvas = viewer.canvas;
const dpr = () => window.devicePixelRatio || 1;
$("comparison-slot").outerHTML = divider(true);
const splitEl = $("split");
const nearSplit = (x: number) => viewer.split !== null && Math.abs(x - viewer.split * canvas.clientWidth) < 24;

function moveSplit(value: number): void {
  viewer.split = position(splitEl, value);
}

function setCompare(on: boolean, redraw = true) {
  on &&= canCompare();
  const changed = (viewer.split !== null) !== on;
  if (on && changed) moveSplit(0.5);
  else if (!on) {
    if (document.activeElement === splitEl) (canCompare() ? $("compare") : $("fit")).focus();
    viewer.split = null;
  }
  comparisonButton().setAttribute("aria-pressed", String(on));
  splitEl.hidden = !on;
  renderPreviewBadge();
  if (redraw && changed) void reloadCompareLayers().catch(showViewError);
  else if (on && viewer.hasDetail("after")) void fetchDetail().catch(showViewError);
}

bindDivider(splitEl, () => viewer.split, moveSplit);
let spacePan = false;
function stopSpacePan(): void {
  spacePan = false;
  canvas.classList.remove("pan-key");
}
canvas.addEventListener("blur", stopSpacePan);
canvas.addEventListener("blur", clearSkyKeyboard);
canvas.addEventListener("blur", clearDustCursor);
canvas.addEventListener("blur", keepDustNudge);
canvas.addEventListener("keyup", event => { if (event.key.startsWith("Arrow")) keepDustNudge(); });
window.addEventListener("blur", stopSpacePan);
window.addEventListener("keyup", event => {
  if (event.code === "Space") stopSpacePan();
});
canvas.addEventListener("keydown", event => {
  if (!project || event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.code === "Space") {
    event.preventDefault();
    spacePan = true;
    canvas.style.cursor = "";
    canvas.classList.add("pan-key");
    return;
  }
  if (handleSkyKeys(event) || handleDustKeys(event)) return;
  const step = (event.shiftKey ? 100 : 24) * dpr();
  switch (event.key) {
    case "ArrowLeft": viewer.pan(step, 0); break;
    case "ArrowRight": viewer.pan(-step, 0); break;
    case "ArrowUp": viewer.pan(0, step); break;
    case "ArrowDown": viewer.pan(0, -step); break;
    default: return;
  }
  event.preventDefault();
  scheduleDetail();
});

$("img").addEventListener(
  "wheel",
  (e) => {
    if (e.target !== canvas && !(e.target instanceof Element && e.target.closest(".finish-labels"))) return;
    e.preventDefault();
    meter.poke();
    const bounds = canvas.getBoundingClientRect();
    viewer.zoomAt(Math.exp(-e.deltaY * 0.0015), (e.clientX - bounds.left) * dpr(), (e.clientY - bounds.top) * dpr());
    scheduleDetail();
  },
  { passive: false },
);

let drag: { x: number; y: number; split: boolean } | null = null;
/** Départ d’un geste sur les poussières. `part` : ce qui est tenu, ou `null` pour un simple clic. */
let dustDrag: { x: number; y: number; part: "radius" | "centre" | null; moved: boolean } | null = null;
const dustUnder = (e: PointerEvent) => dustGuides && !panel.dust.marking
  ? dustAt(panel.dust.zones, panel.dust.cutouts.length ? null : panel.dust.selected, imagePoint(e), 12 * dpr() / viewer.view.scale) : null;

function dragDust(e: PointerEvent, keep: boolean): void {
  const zone = panel.dust.zone;
  if (!zone || !dustDrag?.part) return;
  const point = imagePoint(e);
  const [low, high] = zone.limits;
  panel.dust.adjust(dustDrag.part === "radius"
    ? { radius: Math.max(low, Math.min(high, Math.hypot(point.x - zone.x, point.y - zone.y))) }
    : { x: Math.max(0, Math.min(viewer.imgW - 1, point.x)), y: Math.max(0, Math.min(viewer.imgH - 1, point.y)) }, keep);
  updateDustViews();
}

function clickDust(e: PointerEvent): void {
  const point = imagePoint(e);
  if (panel.dust.marking) {
    if (insideImage(point)) dustEdits.push({ type: "mark", ...point });
    return;
  }
  const hit = dustUnder(e);
  if (hit) panel.dust.select(hit.zone.id);
}
let skyDrag: (SkyPoint & { tool: SkyTool }) | null = null;
/** Position du pointeur en pixels de l’image, même hors du cadre. */
function imagePoint(e: PointerEvent): SkyPoint {
  return {
    x: viewer.view.x + e.offsetX * dpr() / viewer.view.scale,
    y: viewer.view.y + e.offsetY * dpr() / viewer.view.scale,
  };
}
function insideImage({ x, y }: SkyPoint): boolean {
  return x >= 0 && y >= 0 && x < viewer.imgW && y < viewer.imgH;
}
function skyPosition(e: PointerEvent) {
  const { x, y } = imagePoint(e);
  return {
    x: Math.max(0, Math.min(viewer.imgW - 1, Math.floor(x))),
    y: Math.max(0, Math.min(viewer.imgH - 1, Math.floor(y))),
  };
}
function polygonAnchor(point: ReturnType<typeof skyPosition>) {
  const vertices = panel.gradient.polygonDraft;
  const first = vertices[0];
  return first && vertices.length >= 3
    && Math.hypot(first.x - point.x, first.y - point.y) * viewer.view.scale <= 12 * dpr()
    ? first : null;
}
function skyFrame({ x, y }: SkyPoint, mark: SkyPoint & { tool: SkyTool }): Frame {
  if (mark.tool === "point") {
    const radius = Math.max(2, Math.round(Math.min(viewer.imgW, viewer.imgH) / 160));
    const left = Math.max(0, mark.x - radius), top = Math.max(0, mark.y - radius);
    return {
      x: left, y: top, width: Math.min(viewer.imgW, mark.x + radius + 1) - left,
      height: Math.min(viewer.imgH, mark.y + radius + 1) - top,
    };
  }
  return { x: Math.min(mark.x, x), y: Math.min(mark.y, y), width: Math.abs(x - mark.x) + 1,
    height: Math.abs(y - mark.y) + 1 };
}

function clearSkyKeyboard(): void {
  if (!skyCursor) return;
  skyCursor = skyCorner = null;
  gradientOverlay.aim(null);
  gradientOverlay.hover(null);
  gradientOverlay.mark(null);
  skyStatus.textContent = "";
}

function skyCenter(): SkyPoint {
  const {x, y, w, h} = viewer.visibleRect();
  return {x: Math.floor(x + w / 2), y: Math.floor(y + h / 2)};
}

/** Point visé après une flèche, d’un pixel ou plus vite avec Maj. */
function arrowMove(event: KeyboardEvent, { x, y }: SkyPoint): SkyPoint | null {
  const distance = event.shiftKey ? Math.max(10, Math.round(24 * dpr() / viewer.view.scale)) : 1;
  switch (event.key) {
    case "ArrowLeft": return { x: x - distance, y };
    case "ArrowRight": return { x: x + distance, y };
    case "ArrowUp": return { x, y: y - distance };
    case "ArrowDown": return { x, y: y + distance };
    default: return null;
  }
}

function keepVisible({ x, y }: SkyPoint): SkyPoint {
  const box = viewer.visibleRect();
  return {
    x: Math.max(Math.ceil(box.x), Math.min(viewer.imgW - 1, Math.floor(box.x + box.w), x)),
    y: Math.max(Math.ceil(box.y), Math.min(viewer.imgH - 1, Math.floor(box.y + box.h), y)),
  };
}

function drawSkyKeyboard(point: SkyPoint): void {
  skyCursor = point;
  gradientOverlay.aim(point);
  const tool = panel.gradient.tool;
  if (skyCorner && tool) gradientOverlay.mark(skyFrame(point, { ...skyCorner, tool }));
  gradientOverlay.hover(panel.gradient.tracingPolygon ? point : null);
  const hint = panel.gradient.tracingPolygon ? t("ui.app.enterAddsAVertexShiftEnter")
    : tool === "point" ? t("ui.app.enterPlacesAPoint")
    : skyCorner ? t("ui.app.enterSetsTheSecondCornerEsc")
    : t("ui.app.enterSetsTheFirstCornerOf");
  skyStatus.textContent = t("ui.app.focusedPixelCoordinate", { x: point.x, y: point.y, hint });
}

function handleSkyKeys(event: KeyboardEvent): boolean {
  const tool = gradientTab === "sky" && panel.gradient.tool;
  if (!tool || busy || skyDrag || spacePan) return false;
  const box = viewer.visibleRect();
  if (box.w < 1 || box.h < 1) return false;
  const cursor = skyCursor ?? skyCenter();
  const next = arrowMove(event, cursor);
  if (!next) switch (event.key) {
    case "Escape":
      if (!skyCorner) return false;
      skyCorner = null;
      gradientOverlay.mark(null);
      break;
    case "Enter":
      if (event.repeat) break;
      if (panel.gradient.tracingPolygon) {
        if (event.shiftKey) panel.gradient.closePolygon();
        else panel.gradient.polygonVertex(cursor);
      } else if (tool === "point") {
        panel.gradient.add(tool, skyFrame(cursor, {...cursor, tool}));
      } else if (skyCorner) {
        const frame = skyFrame(cursor, {...skyCorner, tool});
        if (frame.width <= 2 || frame.height <= 2) {
          skyStatus.textContent = t("ui.app.moveTheSecondCornerFartherAway");
          event.preventDefault();
          return true;
        }
        skyCorner = null;
        gradientOverlay.mark(null);
        panel.gradient.add(tool, frame);
      } else {
        skyCorner = cursor;
      }
      break;
    default: return false;
  }
  event.preventDefault();
  event.stopPropagation();
  drawSkyKeyboard(keepVisible(next ?? cursor));
  return true;
}

cropOverlay.onChange = (f, done) => panel.cropFrame(f, done);
canvas.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || busy) return;
  clearSkyKeyboard();
  if (!spacePan && (current === 5 || current === 6) && noiseLoupe.picking) {
    const point = skyPosition(e);
    noiseLoupe.setPicking(false);
    noiseLoupe.move(point.x, point.y);
    return;
  }
  canvas.setPointerCapture(e.pointerId);
  const tool = gradientTab === "sky" && panel.gradient.tool;
  if (tool && !spacePan && !e.shiftKey) {
    if (!insideImage(imagePoint(e))) return;
    if (panel.gradient.tracingPolygon) {
      const point = skyPosition(e);
      if (polygonAnchor(point)) {
        panel.gradient.closePolygon();
      } else {
        panel.gradient.polygonVertex(point);
      }
      return;
    }
    skyDrag = { ...skyPosition(e), tool };
    gradientOverlay.mark(skyFrame(skyPosition(e), skyDrag));
    return;
  }
  const split = !spacePan && nearSplit(e.offsetX);
  if (dustShown() && !spacePan && !split) {
    const part = dustUnder(e)?.part;
    dustDrag = { x: e.clientX, y: e.clientY, part: part === "radius" || part === "centre" ? part : null, moved: false };
    if (dustDrag.part) return;
  }
  drag = { x: e.clientX, y: e.clientY, split };
});
canvas.addEventListener("pointermove", (e) => {
  canvas.style.cursor = spacePan ? "" : gradientTab === "sky" && panel.gradient.tool && !e.shiftKey ? "crosshair"
    : nearSplit(e.offsetX) ? "ew-resize" : "";
  if (dustShown() && !spacePan && !canvas.style.cursor) {
    const part = dustDrag?.part ?? dustUnder(e)?.part;
    canvas.style.cursor = panel.dust.marking ? "crosshair" : part === "ring" ? "pointer" : part ? "move" : "";
  }
  if (dustDrag && Math.hypot(e.clientX - dustDrag.x, e.clientY - dustDrag.y) > 4) dustDrag.moved = true;
  if (dustDrag?.part) {
    if (dustDrag.moved) dragDust(e, false);
    return;
  }
  if (gradientTab === "sky" && panel.gradient.tracingPolygon && panel.gradient.polygonDraft.length) {
    const point = skyPosition(e);
    const anchor = spacePan || e.shiftKey ? null : polygonAnchor(point);
    if (anchor) canvas.style.cursor = "pointer";
    gradientOverlay.hover(spacePan || e.shiftKey ? null : anchor ?? point);
  }
  if (skyDrag) {
    gradientOverlay.mark(skyFrame(skyPosition(e), skyDrag));
    return;
  }
  if (!drag) return;
  meter.poke();
  if (drag.split) moveSplit(e.offsetX / canvas.clientWidth);
  else {
    viewer.pan((e.clientX - drag.x) * dpr(), (e.clientY - drag.y) * dpr());
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (viewer.mode === "canvas2d") scheduleDetail();
  }
});
canvas.addEventListener("pointerup", (e) => {
  if (dustDrag && !busy) {
    if (!dustDrag.moved) clickDust(e);
    else if (dustDrag.part) dragDust(e, true);
  }
  dustDrag = null;
  if (skyDrag) {
    const mark = skyDrag;
    skyDrag = null;
    gradientOverlay.mark(null);
    const frame = skyFrame(skyPosition(e), mark);
    if (mark.tool === "point" || (frame.width > 2 && frame.height > 2)) panel.gradient.add(mark.tool, frame);
  }
  if (drag && !drag.split) scheduleDetail();
  drag = null;
});
canvas.addEventListener("pointerleave", () => gradientOverlay.hover(null));
canvas.addEventListener("pointercancel", () => {
  if (drag && !drag.split && viewer.mode === "canvas2d") scheduleDetail();
  drag = null;
  dustNudged ||= !!dustDrag?.part && dustDrag.moved;
  keepDustNudge();
  dustDrag = null;
  skyDrag = null;
  gradientOverlay.mark(null);
});
canvas.addEventListener("dblclick", () => {
  if (gradientTab === "sky" && panel.gradient.tool || dustShown()) return;
  viewer.fit();
  scheduleDetail();
});
$("fit").addEventListener("click", () => {
  viewer.fit();
  scheduleDetail();
});
$("one").addEventListener("click", () => {
  viewer.actualSize();
  scheduleDetail();
});
$("compare").addEventListener("click", () => setCompare(viewer.split === null));
window.addEventListener("resize", () => scheduleDetail());

// ---------- Panneau redimensionnable (taille mémorisée) et plein écran ----------

const SIDE_KEY = "hp.side";
const grip = $("grip");
const setSide = (px: number) => {
  const w = Math.round(Math.min(560, Math.max(300, px)));
  document.documentElement.style.setProperty("--side", `${w}px`);
  grip.setAttribute("aria-valuenow", String(w));
  grip.setAttribute("aria-valuetext", t("ui.app.panelWidth", { width: String(w) }));
  localStorage.setItem(SIDE_KEY, String(w));
};
const saved = Number(localStorage.getItem(SIDE_KEY));
if (saved) setSide(saved);

grip.addEventListener("pointerdown", (e) => {
  e.preventDefault(); // pas de sélection de texte pendant le glissement
  grip.setPointerCapture(e.pointerId);
  const move = (ev: PointerEvent) => setSide(ev.clientX);
  const up = () => {
    grip.removeEventListener("pointermove", move);
    grip.removeEventListener("pointerup", up);
    scheduleDetail();
  };
  grip.addEventListener("pointermove", move);
  grip.addEventListener("pointerup", up);
});
grip.addEventListener("keydown", (e) => {
  const now = $("step-sidebar").getBoundingClientRect().width;
  switch (e.key) {
    case "ArrowRight": setSide(now + 20); break;
    case "ArrowLeft": setSide(now - 20); break;
    case "Home": setSide(300); break;
    case "End": setSide(560); break;
    default: return;
  }
  e.preventDefault();
  scheduleDetail();
});

function toggleFull(on = !document.body.classList.contains("full")) {
  document.body.classList.toggle("full", on);
  $("full").setAttribute("aria-pressed", String(on));
  scheduleDetail();
}
$("full").addEventListener("click", () => toggleFull());
initWiki($<HTMLButtonElement>("wiki"));
const helpDialog = $<HTMLDialogElement>("help-dialog");
const defaultSignature = $<HTMLInputElement>("default-signature");
function showHelp(): void {
  defaultSignature.value = localStorage.getItem("hp.signature") ?? "";
  helpDialog.showModal();
}
defaultSignature.addEventListener("input", () => localStorage.setItem("hp.signature", defaultSignature.value));
const credits = $<HTMLDetailsElement>("dependency-credits");
credits.addEventListener("toggle", async () => {
  const list = $("dependency-credits-list");
  const status = $("dependency-credits-status");
  if (!credits.open || list.childElementCount || list.getAttribute("aria-busy") === "true") return;
  list.setAttribute("aria-busy", "true");
  status.textContent = t("ui.app.loadingLicences");
  try {
    const response = await fetch(`${import.meta.env.BASE_URL}dependency-credits.json`);
    if (!response.ok) throw new Error(String(response.status));
    const entries: { name: string; version: string; license: string | null; ecosystem: string; notice?: string }[] = await response.json();
    list.replaceChildren(...entries.map(entry => {
      const item = document.createElement("li");
      const label = `${entry.name} ${entry.version} (${entry.ecosystem}) · ${entry.license ?? t("ui.app.licenceUndeclared")}`;
      if (!entry.notice) {
        item.textContent = label;
        return item;
      }
      const details = document.createElement("details");
      const summary = document.createElement("summary");
      const text = document.createElement("pre");
      summary.textContent = label;
      text.textContent = entry.notice;
      text.lang = "en";
      text.tabIndex = 0;
      details.append(summary, text);
      item.append(details);
      return item;
    }));
    status.textContent = "";
  } catch {
    status.textContent = t("ui.app.couldNotLoadTheListClose");
  } finally {
    list.removeAttribute("aria-busy");
  }
});
void getVersion().then(version => {
  if (!version) return;
  const value = $("app-version");
  value.textContent = t("ui.versionNotice.installed", { version: String(version) });
  value.hidden = false;
  const statusVersion = $("status-version");
  statusVersion.textContent = `v.${version}`;
  statusVersion.hidden = false;
}).catch(() => undefined);
function refreshExportFolder(): void {
  const folder = localStorage.getItem("hp.exportFolder");
  $("export-folder").textContent = folder ?? t("ui.app.systemDefaultFolder");
  $<HTMLButtonElement>("clear-export-folder").disabled = folder === null;
}
refreshExportFolder();
$("choose-export-folder").addEventListener("click", async () => {
  try {
    const folder = await open({ title: t("ui.app.chooseDefaultExportFolder"), directory: true, multiple: false });
    if (typeof folder === "string") {
      localStorage.setItem("hp.exportFolder", folder);
      refreshExportFolder();
    }
  } catch {
    $("export-folder").textContent = t("ui.app.couldNotOpenTheFolderChooser");
  }
});
$("clear-export-folder").addEventListener("click", () => {
  localStorage.removeItem("hp.exportFolder");
  refreshExportFolder();
});
let versionNoticeOrigin: HTMLElement | null = null;
const versionNotice = installVersionNotice(document, {
  check: dismissedVersion => invoke("check_version_notice", { dismissedVersion: dismissedVersion ?? null }),
  open: url => openUrl(url),
  storage: { getItem: key => localStorage.getItem(key), setItem: (key, value) => localStorage.setItem(key, value) },
  showAbout: () => {
    if (document.querySelector("dialog[open]") && !externalDialog.open) return;
    versionNoticeOrigin = $("update-available");
    versionNoticeOrigin.focus({ preventScroll: true });
    settingsNavigation.select("about");
    if (!externalDialog.open) externalDialog.showModal();
    $("version-notice-title").scrollIntoView({ block: "nearest" });
  },
  closeAbout: () => externalDialog.close(),
  restoreFocus: () => $("wiki").focus(),
});
// Fermer À propos après avoir masqué le signalement ne doit pas rendre le focus à un bouton caché.
externalDialog.addEventListener("close", () => {
  if (versionNoticeOrigin) {
    ($("version-notice").hidden ? $("wiki") : versionNoticeOrigin).focus({ preventScroll: true });
    versionNoticeOrigin = null;
  }
});
void invoke<boolean>("version_notice_enabled").then(enabled => {
  if (enabled) requestAnimationFrame(() => { void versionNotice.check(true); });
}).catch(() => undefined);
const checkSignedUpdate = $<HTMLButtonElement>("check-signed-update");
const runSignedUpdate = signedUpdate({
  button: checkSignedUpdate, status: $("update-status"),
  check: async () => { const { check } = await import("@tauri-apps/plugin-updater"); return check({ timeout: 20000 }); },
  confirm: version => confirmDialog(t("ui.app.installHellophotons", { version }), { title: t("ui.app.signedUpdate"), cancelLabel: t("ui.window.cancel") }),
  busy: () => busy || stack.working,
  save: async () => !project || savedProjectState === projectFingerprint() || await saveProject(),
  installing: value => { busy = value; },
});
checkSignedUpdate.addEventListener("click", () => void runSignedUpdate());
void invoke<boolean>("updater_configured").then(configured => { $("signed-update").hidden = !configured; }).catch(() => undefined);

const observerLatitude = $<HTMLInputElement>("observer-latitude");
observerLatitude.value = localStorage.getItem("hp.observerLatitude") ?? "";
observerLatitude.addEventListener("change", () => {
  if (observerLatitude.validity.valid) localStorage.setItem("hp.observerLatitude", observerLatitude.value);
});
const readingScale = $<HTMLSelectElement>("reading-scale");
const updateReadingScale = () => { document.documentElement.style.setProperty("--reading-scale", readingScale.value); };
readingScale.value = localStorage.getItem("hp.readingScale") ?? "1";
if (!readingScale.value) readingScale.value = "1";
updateReadingScale();
readingScale.addEventListener("change", () => {
  localStorage.setItem("hp.readingScale", readingScale.value);
  updateReadingScale();
});
const historyCache = $<HTMLSelectElement>("history-cache");
historyCache.value = localStorage.getItem("hp.historyCache") ?? "1024";
if (!historyCache.value) historyCache.value = "1024";
let historyCacheUpdate = Promise.resolve();
function applyHistoryCache(): void {
  const limit = historyCache.value;
  historyCacheUpdate = historyCacheUpdate.then(async () => {
    const active = project;
    try {
      const result = await invoke<ProjectView | null>("history_cache", {limitMib: Number(limit)});
      if (active && project === active && result) {
        Object.assign(active, {
          steps: result.steps, restorable: result.restorable, futureHistory: result.futureHistory, canUndo: result.canUndo, canRedo: result.canRedo,
        });
        history.project = active;
        if (recordedStep()) await showStep(current, false);
        refreshAppMenu();
      }
      localStorage.setItem("hp.historyCache", limit);
    } catch {
      setNote(t("ui.app.couldNotSetTheHistoryMemory"));
    }
  });
}
historyCache.addEventListener("change", applyHistoryCache);
applyHistoryCache();

const startupTools = Promise.all([externalTools.detect(), externalTools.detectGraXpert(), starNetSettings.refresh()]);
window.addEventListener("keydown", (e) => {
  const t = e.target as HTMLElement;
  const modal = document.querySelector("dialog[open]");
  const editing = !!t.closest("input, textarea, select, [contenteditable=true]");
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z" && !modal && !editing && project) {
    e.preventDefault();
    if (!e.shiftKey && dustShown() && panel.dust.view?.canUndo) {
      if (!e.repeat && !busy) dustEdits.push({ type: "undo" });
      return;
    }
    if (!e.repeat && (e.shiftKey ? project.canRedo : project.canUndo)) void restoreHistory(undefined, !e.shiftKey);
    return;
  }
  if (!project || modal || editing || e.metaKey || e.ctrlKey || e.altKey) return;
  if (e.key === "0") { e.preventDefault(); viewer.fit(); scheduleDetail(); return; }
  if (e.key === "1") { e.preventDefault(); viewer.actualSize(); scheduleDetail(); return; }
  if (gradientTab === "sky" && panel.gradient.polygonDraft.length) {
    if (e.key === "Escape") {
      e.preventDefault();
      panel.gradient.cancelPolygon();
      return;
    }
    if (e.key === "Enter" && !t.closest("button, summary")) {
      e.preventDefault();
      panel.gradient.closePolygon();
      return;
    }
  }
  if (e.key === "Escape" && noiseLoupe.picking) {
    noiseLoupe.setPicking(false);
    return;
  }
  if (dustShown()) {
    if (e.key === "Escape" && (panel.dust.marking || panel.dust.selected !== null)) {
      if (panel.dust.marking) panel.dust.mark(false);
      else panel.dust.select(null);
      return;
    }
    const key = e.key.toLowerCase();
    if (key === "h") toggleDustGuides();
    if (key === "b") showDustAs(dustDisplay === "sky" ? "color" : "sky");
    if (key === "n") showDustAs(dustDisplay === "mono" ? "color" : "mono");
  }
  if (e.key === "f" || e.key === "F") toggleFull();
  if (e.key === "Escape") toggleFull(false);
  if ((e.key === "c" || e.key === "C") && !$<HTMLButtonElement>("compare").disabled) setCompare(viewer.split === null);
});

// ---------- Boucle d'affichage, compteur, console ----------

function loop(now: number) {
  meter.frame(now);
  viewer.draw();
  finishLabels.place(viewer.view, canvas.width / dpr(), canvas.height / dpr(), dpr(), viewer.split);
  referenceOverlay.draw(viewer.view, viewer.imgW, viewer.imgH, canvas.width, canvas.height, dpr());
  cropOverlay.place(viewer.view, dpr());
  if (noiseLoupe.frame) noiseLoupe.place(viewer.view);
  dustOverlay.draw(viewer.view, viewer.imgW, viewer.imgH, canvas.width, canvas.height, dpr());
  gradientOverlay.draw(viewer.view, viewer.imgW, viewer.imgH, canvas.width, canvas.height, dpr());
  if (viewer.split !== null) splitEl.style.left = `${viewer.split * 100}%`;
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);

function clearMeasures() {
  stepMs.clear();
  detailMs.clear();
  meter.frameMs.clear();
}

setInterval(async () => {
  memMb = await invoke<number>("memory_mb");
  if ((document.querySelector(".console") as HTMLDetailsElement).open) renderHud();
}, 1000);

function lines(): [string, string][] {
  return [
    [t("ui.app.image"), project ? t("ui.app.reportImage", { width: String(project.width), height: String(project.height), channels: String(project.channels) }) : "—"],
    [t("ui.app.readOrCreatePrepare"), timings ? `${timings.readMs.toFixed(0)} ms / ${timings.prepareMs.toFixed(0)} ms` : "—"],
    [t("ui.app.preliminaryAnalysis"), fmt(timings?.analyzeMs, "ms")],
    [t("ui.app.channelSimilarityRGRB"), similarity()],
    [t("ui.app.openDisplay"), fmt(timings?.openMs, "ms")],
    [t("ui.app.framesSMedian"), `${fmt(meter.fps(0.5), "")} · ${fmt(meter.fps(0.95), "")}`],
    [t("ui.app.stepClickImageOnScreen"), fmt(stepMs.quantile(0.5), "ms")],
    [t("ui.app.sharpDetailAfterStoppingMedian"), fmt(detailMs.quantile(0.5), "ms")],
    [t("ui.app.memory"), fmt(memMb, t("ui.app.mb"))],
    [t("ui.app.zoom"), displayPercent(viewer.view.scale * 100)],
  ];
}

/** Les coefficients de corrélation mesurés à l'ouverture (console technique). */
function similarity(): string {
  const s = project?.analysis?.imageType.similarity;
  return s ? [s.rg, s.rb, s.gb].map((v) => v.toFixed(2)).join(" · ") : "—";
}

function renderHud() {
  $("hud").innerHTML = lines()
    .map(([k, v]) => `<span>${k}</span><b>${v}</b>`)
    .join("");
}

function report(): string {
  return [
    t("ui.app.reportHellophotonsBatch"),
    t("ui.app.system", { system: String(navigator.userAgent) }),
    t("ui.app.screenDensityCanvas", { width: String(screen.width), height: String(screen.height), density: String(dpr()), canvasWidth: String(canvas.width), canvasHeight: String(canvas.height) }),
    ...lines().map(([k, v]) => `${k} : ${v}`),
    t("ui.app.measurementsFramesStepsSharpAreas", { frames: String(meter.frameMs.count), steps: String(stepMs.count), details: String(detailMs.count) }),
  ].join("\n");
}

$("report").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(report());
    setNote(t("ui.app.reportCopiedToTheClipboard"));
  } catch {
    setNote(t("ui.app.reportCopyFailed"));
  }
});

// ---------- Test automatique : le même parcours sur toutes les machines ----------

/** Joue un parcours fixe sur le fichier demandé ou sur l’image déjà ouverte. */
async function autotest(file?: string) {
  if (file) await openWith("open_image", { path: file });
  if (!project) {
    setNote(t("ui.app.openAnImageBeforeRunningThe"));
    return;
  }
  setNote(t("ui.app.automaticTestRunningLeaveTheWindow"));
  setCompare(false);
  viewer.fit();
  clearMeasures();
  const frames = async (n: number, step: () => void) => {
    for (let i = 0; i < n; i++) {
      meter.poke();
      step();
      await nextFrame();
    }
  };
  const [cx, cy] = [canvas.width * 0.47, canvas.height * 0.52];
  await frames(90, () => viewer.zoomAt(1.035, cx, cy)); // zoom progressif vers le centre
  await fetchDetail();
  await frames(120, () => viewer.pan(6, 3)); // déplacement
  await fetchDetail();
  await showStep(7);
  const params = await invoke("default_params", { step: 7 });
  if (params) await runStep(7, params); // un vrai traitement, avec progression
  setCompare(true);
  viewer.split = 0.2;
  await frames(90, () => (viewer.split = Math.min(0.8, (viewer.split ?? 0) + 0.007))); // comparateur
  viewer.actualSize();
  await fetchDetail();
  await frames(60, () => viewer.pan(-5, 0)); // déplacement à 100 %
  renderHud();
  setNote(t("ui.app.automaticTestCompleteUseCopyReport"));
}

/** Contrôle sur une copie de M51 avec deux étalonnages successifs. */
async function autotestProjectVersions(file: string, folder: string): Promise<string> {
  const checks: string[] = [];
  const ensure = (ok: unknown, message: string) => { if (!ok) throw Error(message); checks.push(message); };
  const {project: opened} = await invoke<Opened>("open_image", {path:file});
  ensure(opened.proposed, "Identification disponible");
  let view = await invoke<ProjectView>("confirm_identification", {identity:opened.proposed});
  for (const step of [2,5,6,7]) {
    const params = await invoke<Record<string,unknown>>("default_params",{step});
    if (step === 5) params.strength = 37;
    view = await invoke<ProjectView>("run_step",{step,params,onProgress:new Channel<number>()});
  }
  projectVersions.family = null; projectVersions.render();
  panel.resetDrafts();
  setProject(view); viewer.setImage(view.width,view.height); viewer.fit();
  projectPath = await join(folder,"original.hellophotons");
  const original = projectPath;
  await showStep(7,false);
  await panel.initialStretchPreview;
  await invoke("save_project",{path:original,step:7,workspace:workspace()});
  savedProjectState = projectFingerprint();
  ensure($("project-versions").hidden,"Sélecteur absent avant toute variante");
  const sample = async () => new Uint8Array(await invoke<ArrayBuffer>("render_view",{after:true,raw:true,x:0,y:0,w:project!.width,h:project!.height,outW:32,outH:32}));
  const equal = (a:Uint8Array,b:Uint8Array) => a.length===b.length && a.every((v,i)=>v===b[i]);
  const before = await sample(), recipe = JSON.stringify(project!.history);
  await showStep(5,false);
  ensure(panel.historical && panel.sharpParams?.strength===37,"Réglages de netteté enregistrés restaurés");
  ensure(document.querySelector('hp-step-tile[aria-label] .step-photo img'),"Vignettes JPEG présentes");
  const activeTile=[...document.querySelectorAll<StepTile>('hp-step-tile')].find(tile=>tile.getAttribute('aria-label')?.startsWith('7.'));
  ensure(activeTile && !activeTile.querySelector('.step-photo'),"Icône de l’étape active conservée");
  const strength = panel.querySelector<HTMLInputElement>('#sharp-strength')!;
  strength.value='45';strength.dispatchEvent(new Event('input',{bubbles:true}));
  ensure(project!.revision===view.revision && JSON.stringify(project!.history)===recipe && equal(before,await sample()),"Modifier un réglage historique conserve pixels et recette");
  let pending = resumeRecordedStep();
  const dialog = document.querySelector<HTMLDialogElement>('.recorded-resume-dialog')!;
  ensure(dialog.open && dialog.querySelectorAll('button').length===3,"Trois choix dans l’alerte");
  dialog.querySelector<HTMLButtonElement>('[value=cancel]')!.click();
  ensure(!await pending && equal(before,await sample()) && JSON.stringify(project!.history)===recipe,"Annuler conserve le parcours et les pixels");
  const copy = await join(folder,'variante.hellophotons');
  pending = resumeRecordedStep(copy);
  document.querySelector<HTMLButtonElement>('.recorded-resume-dialog [value=variant]')!.click();
  ensure(await pending,"Variante enregistrée puis reprise");
  await stopAutomatic();
  ensure(projectPath===copy && !$("project-versions").hidden,"Sélecteur présent après la première variante");
  ensure(project!.steps.find(s=>s.number===7)?.state==='todo' && !project!.canRedo,"Suite caduque retirée de la variante");
  ensure(panel.sharpParams?.strength===45,"Nouveaux réglages transmis à l’aperçu");
  await runStep(5,panel.sharpParams);
  ensure([...project!.history].reverse().find(e=>e.step===5)?.params?.strength===45,"Application conserve les nouveaux réglages");
  const root=projectVersions.family!.members.find(member=>member.path===original)!;
  await switchProjectVersion(root);
  ensure(projectPath===original && project!.steps.find(s=>s.number===7)?.state==='done',"Original rouvert avec sa suite intacte");
  ensure([...project!.history].reverse().find(e=>e.step===5)?.params?.strength===37,"Original conserve la netteté à 37 %");
  ensure(equal(before,await sample()),"Pixels originaux identiques après réouverture");
  const branch=projectVersions.family!.members.find(member=>member.path===copy)!;
  await switchProjectVersion(branch);
  ensure(projectPath===copy && [...project!.history].reverse().find(e=>e.step===5)?.params?.strength===45,"Variante retrouvée par le sélecteur");
  await switchProjectVersion(projectVersions.family!.members.find(member=>member.path===original)!);
  await showStep(5,false);
  const again=panel.querySelector<HTMLInputElement>('#sharp-strength')!;
  again.value='42';again.dispatchEvent(new Event('input',{bubbles:true}));
  pending=resumeRecordedStep();document.querySelector<HTMLButtonElement>('.recorded-resume-dialog [value=resume]')!.click();
  ensure(await pending,"Reprise dans la version courante");
  await stopAutomatic();
  ensure(projectPath===original && projectVersions.family!.members.length===2 && project!.steps.find(s=>s.number===7)?.state==='todo',"Reprendre ne crée pas de variante supplémentaire");
  await saveProject();
  await openProject(copy);
  ensure([...project!.history].reverse().find(e=>e.step===5)?.params?.strength===45,"Reprendre Original ne modifie pas sa variante");
  await openProject(original);
  ensure(panel.sharpParams?.strength===42,"Brouillon retrouvé après fermeture et réouverture");
  return JSON.stringify({passed:true,language:sessionLanguage,checks,files:[original,copy]},null,2);
}

async function autotestStepFrames(path: string): Promise<string> {
  const upload = viewer.upload;
  const pixels = new Map<Side, Uint8Array>();
  viewer.upload = (side, kind, rect, w, h, rgba) => {
    if (kind === "base") pixels.set(side, rgba);
    upload.call(viewer, side, kind, rect, w, h, rgba);
  };
  try {
    await openProject(path);
    const opened = project;
    if (!opened || projectPath !== path) throw new Error("Projet non rouvert.");
    setCompare(false, false);
    raw = false;
    const differences: number[] = [];
    let last: Uint8Array | undefined;
    for (const step of [1, 2, 11, 3, 4]) {
      pixels.clear();
      await showStep(step, false);
      const after = pixels.get("after"), before = pixels.get("before");
      if (!after || !before || project !== opened || current !== step) throw new Error(`Navigation incorrecte à l’étape ${step}`);
      if (step === 1 && canCompare()) throw new Error("Comparaison parasite sur l’image initiale.");
      if (last && step !== 2) {
        if (!canCompare() || before.length !== last.length) throw new Error(`Comparaison indisponible à l’étape ${step}`);
        let changed = 0;
        for (let i = 0; i < before.length; i++) {
          if (before[i] !== last[i]) throw new Error(`Mauvaise image de départ à l’étape ${step}`);
          if (after[i] !== before[i]) changed++;
        }
        if (!changed) throw new Error(`Résultat identique à l’étape ${step}`);
        differences.push(changed);
      }
      last = after;
    }
    setCompare(true, false);
    await showStep(11, false);
    if (viewer.split === null || $("lblAfter").textContent !== t("steps.stepComparison.afterStep", { step: native.step(11, "name") })) throw new Error("Libellé historique incorrect.");
    setProject(await invoke<ProjectView>("skip_step", {step: 6}));
    await showStep(6, false);
    const button = panel.querySelector<HTMLButtonElement>("hp-action-button button");
    if (canCompare() || viewer.split !== null || !button?.closest("[data-reactivate-action]") || button.disabled)
      throw new Error("Étape passée verrouillée ou comparaison parasite.");
    button.click();
    for (let i = 0; busy && i < 500; i++) await new Promise(resolve => setTimeout(resolve, 20));
    if (busy || !panel.noise.params || steps()[5].state !== "todo" || !project?.canRedo || project.history.length !== opened.history.length)
      throw new Error("Réactivation du bruit incomplète.");
    return JSON.stringify({passed: true, steps: [1,2,11,3,4], differences, noiseReactivated: true, redo: true});
  } finally { viewer.upload = upload; }
}

async function autotestProject(path: string, alreadyOpen = false): Promise<string> {
  if (!alreadyOpen) await openProject(path);
  const restored = project;
  if (!restored || projectPath !== path || viewer.baseScale("after") <= 0) {
    throw new Error("Le projet n’a pas été rouvert et affiché.");
  }
  const view = workspace();
  const reopened = {
    name: restored.name, width: restored.width, height: restored.height, step: current,
    stretched: restored.stretched, history: restored.history.map(entry => entry.step),
    redoAvailable: restored.canRedo, view,
  };
  if (restored.canRedo) {
    await restoreHistory();
    if (!project || project === restored || project.revision === restored.revision || viewer.baseScale("after") <= 0) {
      throw new Error("L’instantané suivant n’a pas été rétabli et affiché.");
    }
  }
  return JSON.stringify({
    passed: true,
    reopened,
    afterRedo: project && project !== restored
      ? { stretched: project.stretched, history: project.history.map(entry => entry.step) }
      : null,
  }, null, 2);
}

/** Vérifie le contrat des brouillons dans la vraie WebView sur un petit projet de test. */
async function autotestDraftContract(path:string,folder:string):Promise<void>{
  const preference=localStorage.getItem("hp.drafts.continueWithoutAsking");
  localStorage.removeItem("hp.drafts.continueWithoutAsking");
  try{
    await openProject(path);
    autotestSinglePreviewAction();
    await showStep(6);
    if(!panel.noise.params)throw new Error("Réglages de bruit absents.");
    await requestStep(7);
    if (Number(current) !== 7 || document.querySelector(".draft-dialog")) {
      throw new Error("Une étape intacte a ouvert la confirmation.");
    }
    await showStep(6);
    if (!panel.noise.params) throw new Error("Réglages de bruit absents au retour.");
    panel.noise.params={...panel.noise.params,engine:"integrated",intensity:43};panel.noise.dirty=true;
    await showStep(7);await showStep(6);
    if(panel.noise.params?.intensity!==43 || !panel.noise.dirty)throw new Error("Brouillon perdu en navigation.");
    const cancelled=requestStep(7);
    const cancelDialog=document.querySelector<HTMLDialogElement>(".draft-dialog");
    if(!cancelDialog)throw new Error("Choix de navigation absent.");
    cancelDialog.close("cancel");await cancelled;
    if(current!==6 || !panel.noise.dirty)throw new Error("Annulation de navigation ignorée.");
    const continued=requestStep(7);
    document.querySelector<HTMLDialogElement>(".draft-dialog")!.close("continue");await continued;
    if(Number(current)!==7)throw new Error("Navigation sans application échouée.");
    await showStep(6);
    if(panel.noise.params?.intensity!==43)throw new Error("Brouillon non conservé après Continuer.");
    await runStep(6,panel.noise.params);
    if(project?.steps[5]?.state!=="done" || panel.pendingChanges)throw new Error("Résultat appliqué confondu avec le brouillon.");
    if (!panel.querySelector("[data-primary-settings] #noise-intensity")
      || panel.querySelector(".noise-options .adv")?.firstElementChild?.hasAttribute("data-reset-settings") !== true) {
      throw new Error("Intensité ou rétablissement du bruit mal placés.");
    }
    const receipt = panel.querySelector("[data-processing-state][data-applied-result]");
    if (!receipt)throw new Error("État du résultat appliqué absent.");
    const noiseSlider = () => panel.querySelector<HTMLInputElement>("#noise-intensity")!;
    const setNoise = (value: string) => {
      const field = noiseSlider();
      field.value = value;
      field.dispatchEvent(new Event("input", {bubbles: true}));
    };
    const secondary = () => panel.querySelector<HTMLButtonElement>("[data-secondary]")!;
    if (secondary().dataset.a !== "modify" || !panel.querySelector(".next.go")) {
      throw new Error("Actions manquantes après réduction du bruit.");
    }
    secondary().click();
    setNoise("55");
    if (secondary().dataset.a !== "discard" || panel.querySelector(".next.go")) {
      throw new Error("Le brouillon ne rend pas la suite grise.");
    }
    setNoise("43");
    if (panel.hasUnappliedDraft || !panel.querySelector(".next.go")) {
      throw new Error("Revenir à la valeur appliquée laisse un faux brouillon.");
    }
    setNoise("55");
    const revision = project?.revision;
    const displayedNoise = async () => new Uint8Array(await invoke<ArrayBuffer>("render_view", {
      after: true, raw: false, x: 0, y: 0, w: project!.width, h: project!.height, outW: 128, outH: 96,
    }));
    const beforeReset = performance.now() + 5000;
    while (!panel.noise.preparation && performance.now() < beforeReset) {
      await new Promise(resolve => setTimeout(resolve, 20));
    }
    const suggested = panel.noise.preparation?.suggested;
    if (!suggested) throw new Error("Mesure du bruit manquante pour le rétablissement.");
    const engine = panel.noise.params?.engine;
    panel.querySelector<HTMLButtonElement>(".noise-options [data-reset-settings]")!.click();
    if (Number(panel.noise.params?.intensity) !== suggested.intensity || panel.noise.params?.engine !== engine
      || project?.revision !== revision) throw new Error("Le rétablissement n’a pas repris la proposition du moteur courant.");
    setNoise("55");
    const appliedNoise = await displayedNoise();
    secondary().click();
    const until = performance.now() + 5000;
    while ((panel.hasUnappliedDraft || Number(panel.noise.params?.intensity) !== 43) && performance.now() < until) {
      await new Promise(resolve => setTimeout(resolve, 20));
    }
    if (panel.hasUnappliedDraft || Number(panel.noise.params?.intensity) !== 43 || project?.revision !== revision
      || (await displayedNoise()).some((value, index) => value !== appliedNoise[index])) {
      throw new Error("Annuler les modifications n’a pas restauré le résultat appliqué.");
    }
    await showStep(9);
    if (canCompare() || !comparisonButton().disabled || $("compare-control").title !== t("ui.window.availableAfterPreviewing")) {
      throw new Error("Une étape à faire compare le résultat d’une autre étape.");
    }
    await showStep(7);
    if(!panel.stretchComparisonDraft)throw new Error("Proposition d’étirement non prévisualisée.");
    const sky=panel.querySelector<HTMLInputElement>("#g-sky");
    if(!sky || sky.disabled)throw new Error("Réglage de luminosité du ciel absent.");
    sky.value="12";sky.dispatchEvent(new Event("input",{bubbles:true}));
    if(panel.stretchComparisonDraft.sky?.level!==0.12)throw new Error("Luminosité du ciel non transmise au traitement.");
    await showStep(9);await showStep(7);
    if(panel.stretchComparisonDraft?.sky?.level!==0.12)throw new Error("Brouillon du ciel perdu en navigation.");
    await runStep(7,panel.stretchComparisonDraft);
    await showStep(7);
    const green=panel.querySelector<HTMLInputElement>("#green-strength");
    if(green){
      green.value="37";green.dispatchEvent(new Event("input",{bubbles:true}));
      await showStep(9);await showStep(7);
      if(panel.greenComparisonDraft!==37)throw new Error("Brouillon de réduction du vert perdu.");
      await new Promise(resolve=>setTimeout(resolve,400));
      if(greenDraft!==37)throw new Error("Aperçu du vert perdu au retour sur l’étape.");
      if (panel.querySelector("#green-apply") || !panel.querySelector("[data-primary-settings] #g-sky")) {
        throw new Error("Actions ou réglages d’étirement mal placés.");
      }
      const greenAction = panel.querySelector<HTMLButtonElement>("hp-action-button button")!;
      if (greenAction.disabled || panel.draftApplication?.type !== "green-apply") {
        throw new Error("Le vert seul ne passe pas par le bouton principal.");
      }
      greenAction.click();
      while (busy) await new Promise(resolve => setTimeout(resolve, 20));
      if (Number(project?.greenIntensity) !== 37) throw new Error("Le bouton principal n’a pas appliqué le vert.");
      // Étirement et vert modifiés ensemble, puis étirement seul : le vert doit rester.
      const change=(id:string,value:string)=>{
        const input=panel.querySelector<HTMLInputElement>(id);
        if(!input || input.disabled)throw new Error("Curseur manquant "+id);
        input.value=value;input.dispatchEvent(new Event("input",{bubbles:true}));
      };
      const applyMain=async()=>{
        panel.querySelector<HTMLButtonElement>("hp-action-button button")!.click();
        while(busy)await new Promise(resolve=>setTimeout(resolve,20));
      };
      const settle=()=>new Promise(resolve=>setTimeout(resolve,500));
      const shot=async(action:()=>Promise<unknown>=reloadCompareLayers):Promise<Uint8Array>=>{
        const upload=viewer.upload;let pixels:Uint8Array|undefined;
        viewer.upload=(side,kind,rect,w,h,rgba)=>{
          if(side==="after" && kind==="base")pixels=rgba;
          upload.call(viewer,side,kind,rect,w,h,rgba);
        };
        try{await action();}finally{viewer.upload=upload;}
        if(!pixels)throw new Error("Image de l’étape 7 non affichée.");
        return pixels;
      };
      const gap=(a:Uint8Array,b:Uint8Array)=>a.length===b.length?a.reduce((sum,v,i)=>sum+Math.abs(v-b[i]),0)/a.length:255;
      setCompare(false,false);
      const applied=await shot();
      await showStep(9);await showStep(7);await settle();
      if(gap(applied,await shot())!==0)throw new Error("Vert appliqué absent de l’image au retour sur l’étape.");
      const before=project!.history.length;
      change("#g-sky","13");change("#green-strength","50");
      if(panel.greenComparisonDraft!==null || panel.stretchGreen!==50)throw new Error("Vert et étirement montrés séparément.");
      await settle();
      const draft=await shot();
      await applyMain();
      const difference=gap(draft,await shot());
      await invoke("autotest_trace",{message:`Écart moyen aperçu / résultat : ${difference.toFixed(3)} niveau sur 255`});
      if(difference>1.5)throw new Error("Aperçu commun trop éloigné du résultat.");
      if(project!.greenIntensity!==50 || project!.history.length!==before+2)throw new Error("Vert et étirement non appliqués ensemble.");
      change("#g-sky","12");
      await applyMain();
      if(project!.greenIntensity!==50)throw new Error("Vert perdu en réappliquant l’étirement.");
      // Un vert pas encore appliqué doit s’afficher dès le retour, sans autre geste.
      change("#green-strength","20");await settle();
      const pending=await shot();
      await showStep(8);
      const back=await shot(async()=>{await showStep(7);await settle();});
      if(gap(pending,back)!==0)throw new Error("Aperçu du vert non affiché au retour depuis l’étape 8.");
      change("#green-strength","50");await settle();
    }
    await showStep(9);
    if (!panel.querySelector("[data-primary-settings] #boost-contrast") || panel.querySelector(".boost-explanation")) {
      throw new Error("La finition ne respecte pas la disposition validée.");
    }
    if(!panel.boost.params)throw new Error("Réglages de finition absents.");
    const adjust=(id:string,value:number)=>{
      const input=panel.querySelector<HTMLInputElement>("#"+id);
      if(!input)throw new Error("Curseur manquant "+id);
      input.value=String(value);input.dispatchEvent(new Event("input",{bubbles:true}));
    };
    adjust("boost-contrast",31);
    adjust("boost-filaments",127);
    const mask=panel.querySelector<HTMLSelectElement>("#boost-mask")!;
    mask.value="1"; mask.dispatchEvent(new Event("change"));
    if(panel.boost.mask!==1)throw new Error("Diagnostic de structure absent.");
    await reloadCompareLayers();
    mask.value="";mask.dispatchEvent(new Event("change"));
    await showStep(10);await showStep(9);
    if(panel.boost.params.contrast!==31 || !panel.boost.dirty)throw new Error("Aperçu de finition perdu en navigation.");
    if(panel.boost.params.finishV2?.filaments!==127)throw new Error("Dosage des filaments perdu.");
    await runStep(9,panel.boost.params);
    if(Number(current)!==9 || steps().find(s=>s.number===9)?.state!=="done" || panel.boost.dirty)throw new Error("Échec de la finition.");
    await showStep(7, false);
    if (!recordedStep()?.frame || !canCompare() || $("lblBefore").textContent !== t("steps.stepComparison.automaticStretch")
      || $("lblAfter").textContent !== t("steps.stepComparison.customStretch")) {
      throw new Error("La comparaison de l’étirement enregistré a perdu sa référence automatique.");
    }
    await showStep(10, false);
    window.clearTimeout(finishPreviewTimer);
    pendingFinishPreview = undefined;
    await previewFinish(panel.finishOptions);
    if (!canCompare() || imageBadge.hidden) throw new Error("Aperçu de l’export indisponible.");
    setCompare(true, false);
    if (!imageBadge.hidden || $("lblAfter").textContent !== t("steps.stepComparison.previewEngine", { engine: "HelloPhotons" })) {
      throw new Error("Le badge et la légende de l’export se répètent.");
    }
    const display = (after: boolean, finish: boolean) => invoke<ArrayBuffer>("render_view", {
      after, finishPreview: finish, raw: false, x: 0, y: 0, w: project!.width, h: project!.height, outW: 128, outH: 96,
    }).then(data => new Uint8Array(data));
    const baseline = await display(true, false);
    if ((await display(false, true)).some((value, i) => value !== baseline[i])) {
      throw new Error("L’export ne compare pas l’image courante.");
    }
    setCompare(false, false);
    if (imageBadge.hidden) throw new Error("Le badge ne revient pas après fermeture du comparateur.");
    await showStep(9);
    const variant=variantPlan(project!.history,project!.restorable,7);
    if(!variant?.redo.includes(9))throw new Error("Variante de l’étirement indisponible.");
    const copy=await join(folder,"variante.hellophotons");
    const backup=await join(folder,"precedente.hellophotons");
    if(!await saveVariant(7,copy,backup,false,variant.index))throw new Error("Variante non créée.");
    adjust("g-sky",15);
    if(Number(panel.stretchComparisonDraft?.sky?.level)!==0.15)throw new Error("Étirement non ajustable.");
    await runStep(7,panel.stretchComparisonDraft);
    if(!await saveProject())throw new Error("Variante non enregistrée.");
    await openProject(backup);
    if(projectPath!==backup || steps().find(s=>s.number===9)?.state!=="done" || panel.boost.params?.finishV2?.filaments!==127)throw new Error("Copie de sécurité incorrecte.");
    await openProject(copy);
    const recipe=JSON.parse(await invoke<string>("recipe_json"));
    const last=recipe.entries.filter((e:{process:string})=>e.process==="stretch.ghs").pop();
    if(projectPath!==copy || last?.params.sky?.level!==0.15 || steps().find(s=>s.number===9)?.state==="done")throw new Error("Variante incorrecte à la réouverture.");
    await invoke("autotest_trace",{message:"Variante et sauvegarde rouvertes, ciel à 15 % et ancienne finition à 127 % vérifiés."});
    // Le scénario synthétique sera rouvert ensuite sans sauvegarder ses traitements de test.
    savedProjectState=projectFingerprint();

  }finally{
    if(preference===null)localStorage.removeItem("hp.drafts.continueWithoutAsking");
    else localStorage.setItem("hp.drafts.continueWithoutAsking",preference);
  }
}

/** Le panneau externe conserve une seule action de calcul, puis une action d’application. */
function autotestSinglePreviewAction(): void {
  if (!project) throw new Error("Projet de test absent.");
  const sample = document.createElement("hp-step-panel") as StepPanel;
  sample.hidden = true;
  sample.starEngines = {sxt: true, starnet: false};
  const testProject = {...project, steps: [...project.steps.filter(step => step.number !== 11), {...BLANK[4], number: 11, bxtAvailable:true}]};
  document.body.append(sample);
  try {
    for (const number of [11, 5, 8]) {
      const step: StepView = {...BLANK[number === 11 ? 4 : number - 1], number, optional: true,
        state: "todo", advice: {level: "available", title: "Test", sentence: "Test"}};
      sample.show(testProject, step, number === 5 ? {engine: "bxt", strength: 50, stars: 21, details: 88} : {}, false);
      const actions = () => [...sample.querySelectorAll<HTMLButtonElement>("hp-action-button[data-preview-action] button")];
      if (actions().length !== 1) throw new Error(`Étape ${number} : plusieurs boutons de prévisualisation.`);
      if (number === 11) {
        sample.querySelector<HTMLButtonElement>('[data-optics-engine="integrated"]')!.click();
        if (!sample.nativeOptics || !actions()[0] || sample.querySelector("[data-optics-param]"))
          throw new Error("Changement de moteur optique incohérent.");
      }
      if (number === 8) sample.starPreviewReady = true;
      else sample.opticsPreviewState = "ready";
      sample.refreshAnalysis();
      if (actions().length !== 0) throw new Error(`Étape ${number} : bouton de calcul encore présent après l’aperçu.`);
      if (sample.querySelector("hp-action-button")?.getAttribute("hidden") !== null)
        throw new Error(`Étape ${number} : action principale masquée.`);
      if (number === 5) {
        const slider = sample.querySelector<HTMLInputElement>("#bxt-details")!;
        slider.value = "70";
        slider.dispatchEvent(new Event("input", {bubbles: true}));
        let action: string | null = null;
        sample.addEventListener("panel", event => { action = (event as CustomEvent<PanelEvent>).detail.type; }, {once: true});
        sample.querySelector<HTMLButtonElement>("hp-action-button button")!.click();
        if (action !== "optics-preview" || actions().length !== 1)
          throw new Error("Nouveaux réglages BXT appliqués sans prévisualisation.");
      }
    }
    for (const [from, to] of [[2, 12], [7, 8]] as const) {
      const currentStep = {...BLANK[from - 1], state: "todo" as const};
      const forecast = {...BLANK[7], number: to, availableAfterPrevious: true, advice: {...BLANK[7].advice, level: "unavailable" as const}};
      sample.show({...testProject, steps: [currentStep, forecast, BLANK[9]]}, currentStep, null, false);
      if (!sample.querySelector(`.next[data-next-step="${to}"]:not(.go)`)) {
        throw new Error(`Suite incorrecte au départ de l’étape ${from}.`);
      }
    }
    const savedStars: StepView = {...BLANK[7], state: "done", adjustable: true};
    sample.show({...testProject, history: [{step: 8, action: "applied", label: "Étoiles séparées (StarNet)",
      at: 0, durationMs: 0, params: {engine: "starnet"}}]}, savedStars, null, false);
    if (sample.starEngine !== "starnet" || !sample.querySelector('[data-processing-state][data-condition="missing"]')) {
      throw new Error("Le moteur de séparation enregistré est remplacé ou son absence est masquée.");
    }
    const progressState = () => {
      const meter = sample.querySelector(".step-progress");
      return {
        label: meter?.querySelector(".step-progress-label")?.textContent,
        value: meter?.getAttribute("aria-valuenow"),
        blocks: meter?.querySelectorAll(".step-progress-blocks span").length,
        filled: meter?.querySelectorAll(".step-progress-blocks .filled").length,
        cancel: !!sample.querySelector('[data-a="cancel"]:not([hidden])'),
      };
    };
    const exportStep: StepView = {...BLANK[9], state: "todo"};
    sample.show(testProject, exportStep, null, false);
    if (sample.querySelector('[data-a="finish-preview"]')) throw new Error("Un second bouton lance l’aperçu de l’export.");
    const exporting = sample.startCalculation("apply", false);
    let status = progressState();
    if (status.label !== t("steps.actionButton.inProgress") || status.value !== null || status.blocks !== 10 || status.filled !== 0 || status.cancel) {
      throw new Error("La progression de l’export affiche une valeur ou un bouton d’annulation.");
    }
    sample.finishCalculation();
    const astap = sample.startSkyResolution("D50");
    sample.reportProgress(0.42, astap);
    sample.reportProgress(1, exporting);
    status = progressState();
    if (status.label !== displayPercent(42) || status.filled !== 4 || !status.cancel) throw new Error("La mesure n’est pas montrée par les dix blocs.");
    sample.reportProgress(null, astap);
    status = progressState();
    if (status.label !== t("steps.actionButton.inProgress") || status.filled !== 0 || status.value !== null) throw new Error("La résolution ASTAP affiche un faux total.");
    sample.finishCalculation();
    sample.showCancellation();
    if (!sample.querySelector(".act [data-cancelled]") || progressState().label) {
      throw new Error("Le calcul annulé reste affiché ou le message est absent.");
    }
  } finally { sample.remove(); }
}

/** Projet déjà séparé. Compare le véritable rendu des deux étapes, puis l'export. */
async function autotestStarFinish(path:string,folder:string) {
  await openProject(path);
  if(!project?.hasStarLayers)throw new Error("Le scénario exige des étoiles séparées.");
  await showStep(9);
  for(const [key,value] of [["amount",47],["size",68],["brightness",112],["saturation",80]] as const){
    const field=panel.querySelector<HTMLInputElement>("#stars-"+key);
    if(!field)throw new Error("Réglage stellaire absent "+key);
    field.value=String(value);field.dispatchEvent(new Event("input",{bubbles:true}));
  }
  const sample=async(finish:boolean,scale:number)=>{
    const data=await invoke<ArrayBuffer>("render_view",{after:true,raw:false,finishPreview:finish,boostStars:finish?null:panel.starMix,
      x:512,y:1024,w:256*scale,h:256*scale,outW:256,outH:256});
    return new Uint8Array(data);
  };
  const expected=[await sample(false,1),await sample(false,4)];
  await showStep(10);
  clearTimeout(finishPreviewTimer);pendingFinishPreview=undefined;
  const options=panel.finishOptions;
  if(options.starsAmount!==47 || options.starsSize!==68 || options.starsV2?.brightness!==112 || options.starsV2.saturation!==80)throw new Error("Réglages perdus à l’export.");
  await prepareFinishLayer(options);
  for(const [i,scale] of [1,4].entries()){
    const data=await sample(true,scale);
    if(data.length!==256*256*4 || !data.some((v,j)=>j%4!==3 && v>0) || data.some((v,j)=>v!==expected[i][j]))throw new Error("Différence de recomposition au facteur "+scale);
  }
  const base=await join(folder,"etoiles");
  const saved=await join(folder,"etoiles.hellophotons");
  await invoke("save_image", {path: await join(folder, "etoiles-enregistrees.fits"), finish: panel.finishOptions});
  await invoke("export_image",{base,formats:["png","fits"],jpegQuality:92,recipe:true,finish:panel.finishOptions});
  await invoke("autotest_trace",{message:"Export des étoiles terminé"});
  await invoke("save_project",{path:saved,step:10,workspace:workspace()});
  await invoke("autotest_trace",{message:"Projet de contrôle enregistré"});
  savedProjectState=projectFingerprint();
  const report=await autotestProject(saved);
  await invoke("autotest_trace",{message:"Projet de contrôle rouvert"});
  if(projectPath!==saved || panel.starsV2?.brightness!==112 || panel.starsV2?.saturation!==80 || panel.starsSize!==68 || panel.starsAmount!==47)throw new Error("Réglages stellaires perdus.");
  for(const [i,scale] of [1,4].entries()){
    const reloaded=await sample(true,scale);
    if(reloaded.length!==expected[i].length || reloaded.some((v,j)=>v!==expected[i][j]))throw new Error("Recomposition différente après réouverture.");
  }
  await invoke("autotest_trace",{message:"Étoiles à 47/68/112/80, rendus identiques à 100 % et 25 %, export et réouverture vérifiés."});
  return report;
}

/** HP_UI_CONTRACT avec un FITS vérifie la chaîne optique réelle, sans écrire sur la source. */
async function wait(condition: () => boolean, message: string, timeout = 120000): Promise<void> {
  const until = performance.now() + timeout;
  while (!condition() && performance.now() < until) await new Promise(resolve => setTimeout(resolve, 25));
  if (!condition()) throw new Error(message + " " + (panel.querySelector(".err")?.textContent ?? ""));
}

async function exportControl(folder: string, name: string): Promise<string[]> {
  const base = await join(folder, name);
  const result = await invoke<{files: string[]; project: ProjectView}>("export_image", {
    base, formats: ["png", "fits"], jpegQuality: 92, recipe: true, finish: panel.finishOptions,
  });
  if (!result.files.some(file => file.endsWith(".png")) || !result.files.some(file => file.endsWith(".fits")))
    throw new Error("Fichiers exportés manquants.");
  setProject(result.project);
  return result.files;
}

/**
 * Étape des poussières dans la vraie fenêtre, par ses propres boutons et gestes.
 * `HP_UI_DUST=reference` passe l’étape : l’image donnée est déjà corrigée par un autre moyen.
 */
async function autotestDust(path: string, folder: string, reference: boolean): Promise<string> {
  const isProject = path.endsWith(".hellophotons");
  if (isProject) await openProject(path);
  else {
    if (!await openWith("open_image", {path}) || !project?.proposed) throw new Error("Image de contrôle indisponible.");
    await confirmIdentity(project.proposed);
    await showStep(2);
    await skipStep(2);
  }
  await wait(() => !busy, "Étape précédente encore en cours.");
  const finish = async (name: string) => {
    if (!project?.stretched) {
      const params = await invoke<Record<string, unknown>>("default_params", {step: 7});
      setProject(await invoke<ProjectView>("run_step", {step: 7, params, reduceGreen: false, green: null, onProgress: new Channel<number>()}));
    }
    return exportControl(folder, name);
  };
  if (reference) {
    if (steps().find(step => step.number === 12)?.state === "todo") await skipStep(12);
    // L’étape suivante a lancé son aperçu : l’export n’attend que lui.
    await stopAutomatic();
    return JSON.stringify({passed: true, exported: [await exportControl(folder, "lineaire"), await finish("etiree")]}, null, 2);
  }
  const click = (selector: string) => {
    const button = panel.querySelector<HTMLButtonElement>(selector);
    if (!button || button.disabled || button.hidden) throw new Error("Commande indisponible " + selector);
    button.click();
  };
  const ready = () => wait(() => !busy && !automaticPreview && dustShown(), "Recherche des poussières sans réponse.");
  const settled = async () => { await dustEdits.idle(); await wait(() => !busy, "Réglage en cours."); };
  const sample = async () => new Uint8Array(await invoke<ArrayBuffer>("render_view", {
    after: true, raw: false, dustView: "color", x: 0, y: 0, w: viewer.imgW, h: viewer.imgH, outW: 1024, outH: 1024,
  }));
  const equal = (a: Uint8Array, b: Uint8Array) => a.length === b.length && a.every((value, i) => value === b[i]);
  const started = performance.now();
  if (current !== 12) await showStep(12);
  await ready();
  const searchMs = Math.round(performance.now() - started);
  const found = structuredClone(panel.dust.view!);
  await invoke("autotest_trace", {message: `Recherche en ${searchMs} ms · ${found.zones.length} points · ${$("compare").hasAttribute("disabled") ? "sans" : "avec"} comparaison`});
  if (found.changed || found.canUndo || !found.zones.length || !canCompare()) throw new Error("Aperçu automatique incomplet.");
  let start = await sample();

  // Réglage au curseur, puis retour en arrière.
  click(`[data-dust-select="${found.zones[0].id}"]`);
  const slide = (selector: string, value: number, type: string) => {
    const input = panel.querySelector<HTMLInputElement>(selector)!;
    input.value = String(value);
    input.dispatchEvent(new Event(type, {bubbles: true}));
  };
  const trials: number[] = [];
  for (const power of [90, 70, 50, 30]) {
    const before = performance.now();
    slide("#dust-power", power, "input");
    await settled();
    trials.push(Math.round(performance.now() - before));
  }
  slide("#dust-power", 30, "change");
  await settled();
  if (!panel.dust.view!.changed || panel.dust.zone?.power !== 30 || equal(start, await sample())) throw new Error("Intensité sans effet.");
  document.body.dispatchEvent(new KeyboardEvent("keydown", {key: "z", metaKey: true, bubbles: true}));
  await settled();

  // Un clic au centre d’un point retiré de la liste doit le retrouver.
  click("[data-dust-mark]");
  if (!panel.dust.marking || dustDisplay !== "sky" || imageBadge.textContent !== t("dust.step.markBadge")) throw new Error("Pointage indisponible.");
  const target = found.zones[0];
  const at = {
    pointerId: 1, button: 0, bubbles: true,
    clientX: canvas.getBoundingClientRect().left + (target.x - viewer.view.x) * viewer.view.scale / dpr(),
    clientY: canvas.getBoundingClientRect().top + (target.y - viewer.view.y) * viewer.view.scale / dpr(),
  };
  const capture = canvas.setPointerCapture;
  canvas.setPointerCapture = () => {};
  canvas.dispatchEvent(new PointerEvent("pointerdown", at));
  canvas.dispatchEvent(new PointerEvent("pointerup", at));
  canvas.setPointerCapture = capture;
  await settled();
  if (panel.dust.marking || panel.dust.selected !== target.id || !panel.dust.message) throw new Error("Clic sur un anneau sans réponse.");
  click("[data-dust-all]");
  await settled();
  if (!isProject && panel.querySelector<HTMLButtonElement>("hp-action-button button")?.disabled !== true) throw new Error("Une sélection vide reste applicable.");
  while (panel.dust.view!.canUndo) { dustEdits.push({type: "undo"}); await settled(); }
  if (!equal(start, await sample())) throw new Error("Le retour en arrière ne rend pas l’aperçu de départ.");
  if (isProject) {
    const shown = new Uint8Array(await invoke<ArrayBuffer>("render_view", {
      after: true, raw: false, x: 0, y: 0, w: viewer.imgW, h: viewer.imgH, outW: 1024, outH: 1024,
    }));
    if (!equal(start, shown)) throw new Error("L’établi ne rend pas l’image du projet.");
    return JSON.stringify({passed: true, searchMs, trials, points: found.zones.length, exported: [await exportControl(folder, "lineaire"), await finish("etiree")]}, null, 2);
  }

  // Les traces suggérées arrivent décochées. Les accepter change l’aperçu.
  const suggested = panel.dust.zones.filter(zone => zone.suggested);
  for (const zone of suggested) {
    if (zone.enabled) throw new Error("Suggestion cochée d’office.");
    click(`[data-dust-enable="${zone.id}"]`);
    await settled();
  }
  if (panel.dust.zones.some(zone => zone.suggested)) throw new Error("Suggestion refusée.");
  if (suggested.length) {
    const next = await sample();
    if (equal(start, next)) throw new Error("Suggestion sans effet.");
    start = next;
  }

  // Quitter puis revenir garde les réglages ; appliquer rend l’aperçu.
  await showStep(2);
  await showStep(12);
  await ready();
  if (!equal(start, await sample())) throw new Error("Aperçu différent au retour sur l’étape.");
  setCompare(true, false);
  if ($("lblAfter").textContent !== t("steps.stepComparison.previewEngine", {engine: "ByeByeDonut"})) throw new Error("Légende de l’aperçu incorrecte.");
  click("hp-action-button button");
  await wait(() => !busy && project?.history.at(-1)?.step === 12, "Correction absente.");
  await ready();
  if (panel.dust.view!.changed || panel.hasUnappliedDraft || nextPendingStep(steps(), 12)?.number !== 11) throw new Error("État appliqué incorrect.");
  if (!equal(start, await sample())) throw new Error("L’image appliquée diffère de l’aperçu.");
  // Modifier, puis annuler les modifications.
  click("[data-secondary]");
  slide("#dust-power", 40, "change");
  await settled();
  if (panel.querySelector<HTMLElement>("[data-secondary]")?.dataset.a !== "discard") throw new Error("Annulation des modifications absente.");
  click("[data-secondary]");
  await wait(() => !panel.hasUnappliedDraft && !busy && !automaticPreview, "Modifications conservées.");
  if (!equal(start, await sample())) throw new Error("Image modifiée après annulation.");

  const shared = await autotestDustShare(click, slide, ready);
  if (!equal(start, await sample())) throw new Error("Image modifiée par la demande de partage.");
  const entry = project!.history.at(-1)!;

  const files = [await exportControl(folder, "lineaire")];
  const saved = await join(folder, "ByeByeDonut.hellophotons");
  await invoke("save_project", {path: saved, step: 12, workspace: workspace()});
  savedProjectState = projectFingerprint();
  files.push(await finish("etiree"));
  savedProjectState = projectFingerprint();
  await openProject(saved);
  await wait(() => !busy, "Projet en cours d’ouverture.");
  if (current !== 12 || JSON.stringify([...project?.history ?? []].reverse().find(item => item.step === 12)?.params) !== JSON.stringify(entry.params))
    throw new Error("Sélection perdue à la réouverture.");
  await ready();
  if (panel.dust.view!.changed || !equal(start, await sample())) throw new Error("Points différents à la réouverture.");
  files.push(await exportControl(folder, "lineaire-rouverte"), await finish("etiree-rouverte"));
  return JSON.stringify({passed: true, searchMs, trials, points: found.zones, shared, exported: files, saved}, null, 2);
}

/** Refuse une première demande, puis partage la seconde avec le récepteur local configuré. */
async function autotestDustShare(
  click: (selector: string) => void, slide: (selector: string, value: number, type: string) => void, ready: () => Promise<void>,
): Promise<unknown> {
  const share = () => panel.dust.share;
  if ((await invoke<ShareReply>("dust_share", {action: "offer"})).kind === "off") {
    if (share()) throw new Error("Partage proposé sans serveur configuré.");
    return null;
  }
  const apply = async (power: number) => {
    click(`[data-dust-select="${panel.dust.zones[0].id}"]`);
    slide("#dust-power", power, "change");
    await dustEdits.idle();
    if (share()) throw new Error("Demande conservée malgré un nouveau réglage.");
    click("hp-action-button button");
    await wait(() => !busy && !panel.dust.view?.changed, "Nouveaux réglages non appliqués.");
    await ready();
    await wait(() => !!share(), "Partage non proposé.");
  };
  const start = panel.dust.zones[0].power;
  await apply(40);
  const refusal = share();
  if (refusal?.state === "closed") {
    // De grands couples dépassent la taille d’un lot : la raison s’affiche et rien ne part.
    if (refusal.thanks || !refusal.message) throw new Error("Refus du partage sans raison.");
    await apply(start);
    return {refused: refusal.message};
  }
  await new Promise(resolve => window.setTimeout(resolve, 2500));
  click('[data-dust-share="decline"]');
  if (share() || !panel.querySelector("[data-dust-enable]")) throw new Error("Refus sans effet.");
  await showStep(12);
  // La liste reste affichée : laisser d’abord partir la relecture automatique.
  await new Promise(resolve => window.setTimeout(resolve, 500));
  await ready();
  if (share()) throw new Error("Demande répétée après un refus.");
  await apply(start);
  click('[data-dust-share="open"]');
  await wait(() => share()?.state === "open", "Lot non préparé.");
  const open = share();
  if (open?.state !== "open" || panel.querySelector("[data-dust-enable]") || panel.querySelectorAll("[data-dust-select]").length !== panel.dust.found.length)
    throw new Error("Contenu du partage incomplet.");
  const {host, bytes, points} = open.parcel;
  click(`[data-dust-select="${points[0].id}"]`);
  await nextFrame();
  await invoke("autotest_trace", {message: `Partage prêt · ${bytes} octets vers ${host}`});
  await new Promise(resolve => window.setTimeout(resolve, 3000));
  click('[data-dust-share="send"]');
  await wait(() => share()?.state === "closed", "Envoi sans réponse.");
  const end = share();
  if (end?.state !== "closed" || !end.thanks) throw new Error("Envoi refusé.");
  await new Promise(resolve => window.setTimeout(resolve, 1500));
  return {host, bytes, points, message: end.message};
}

/** Parcours natif de l’ouverture au PNG/FITS, avec contrôle des liens d’aide en contexte. */
async function autotestWalkthrough(path: string, folder: string): Promise<string> {
  if (!await openWith("open_image", {path}) || !project?.proposed) throw new Error("Image de contrôle indisponible.");
  const traversed: {step: number; state: string}[] = [];
  const help = () => {
    const button = panel.querySelector<HTMLButtonElement>(".wiki-help[data-wiki-article]");
    const id = button?.dataset.wikiArticle;
    if (!id) throw new Error("Lien d’aide absent.");
    button.click();
    if ($("wiki-title").textContent?.trim() !== articlesById.get(id)?.title) throw new Error("Fiche absente pour " + id);
    closeFiche();
  };
  await confirmIdentity(project.proposed);
  traversed.push({step: 1, state: "done"});
  await showStep(2);
  const crop = panel.querySelector<HTMLButtonElement>("hp-action-button button");
  if (crop && !crop.disabled) {
    crop.click();
    await wait(() => !busy, "Recadrage en cours.");
  }
  if (steps().find(step => step.number === 2)?.state !== "done") await skipStep(2);
  for (const step of [2, 12, 11, 3, 4, 5, 6, 7, 8, 9]) {
    const view = steps().find(item => item.number === step);
    if (!view) continue;
    if (step !== 2) await showStep(step);
    if (step === 12 || step === 11) help();
    if (step === 4 && panel.colorUsesGaia) {
      panel.querySelector<HTMLButtonElement>('[data-color-method="integrated"]')?.click();
    }
    if (view.state === "todo") {
      if (step === 11) {
        await wait(() => !busy && panel.opticsPreviewState === "ready", "Correction optique indisponible.");
        if (!canCompare()) throw new Error("Comparateur optique indisponible.");
        await correctOptics(true);
      } else if (step === 12 || step === 8) {
        if (view.advice.level !== "unavailable") await skipStep(step);
      } else if (step === 4 && panel.color.unresolved) {
        await wait(() => !panel.color.pending, "Vérification du filtre en cours.");
        const skip = panel.querySelector<HTMLButtonElement>('[data-a="skip"]');
        if (panel.color.view?.canApply !== false || !skip || skip.hidden || skip.disabled)
          throw new Error("Un filtre indéterminé doit permettre de passer sans équilibrage.");
        skip.click();
        await wait(() => !busy, "Passage des couleurs en cours.");
        if (steps().find(item => item.number === 4)?.state !== "skipped")
          throw new Error("Équilibrage inattendu sans filtre identifié.");
      } else {
        const button = () => panel.querySelector<HTMLButtonElement>("hp-action-button button");
        await wait(() => {
          const measuring = panel.querySelector('[data-processing-state][data-condition="measuring"]');
          return !measuring && (!!button() && !button()!.disabled
            || !!panel.querySelector('[data-a="skip"]'));
        }, "Action indisponible à l’étape " + step);
        if (button() && !button()!.disabled && !button()!.closest("[data-sample-action]")) {
          button()!.click();
          await wait(() => !busy, "Traitement en cours à l’étape " + step);
        } else {
          await skipStep(step);
        }
      }
    }
    const state = steps().find(item => item.number === step)?.state ?? "absent";
    const optionalUnavailable = (step === 12 || step === 8) && view.advice.level === "unavailable";
    if (state !== "done" && state !== "skipped" && !optionalUnavailable)
      throw new Error("Étape " + step + " non terminée. " + (panel.querySelector(".err")?.textContent ?? ""));
    traversed.push({step, state: optionalUnavailable && state === "todo" ? "unavailable" : state});
    await invoke("autotest_trace", {message: "Étape " + step + " · " + traversed.at(-1)?.state});
  }
  await showStep(10);
  clearTimeout(finishPreviewTimer);
  pendingFinishPreview = undefined;
  const options = panel.finishOptions;
  await previewFinish(options);
  if (!canCompare()) throw new Error("Aperçu de l’export manquant.");
  const exportFiles = (name: string) => exportControl(folder, name);
  const exported = await exportFiles("image");
  const saved = await join(folder, "parcours.hellophotons");
  await invoke("save_project", {path: saved, step: 10, workspace: workspace()});
  savedProjectState = projectFingerprint();
  await openProject(saved);
  if (projectPath !== saved || current !== 10 || !project?.stretched) throw new Error("Parcours perdu à la réouverture.");
  const reopened = await exportFiles("image-rouverte");
  return JSON.stringify({passed: true, traversed, exported, reopened, saved}, null, 2);
}

async function autotestOptics(path: string, folder: string) {
  const expectedVersion = 6;
  const opened = await invoke<Opened>("open_image", {path});
  const identity = opened.project.proposed;
  if (!identity) throw new Error("Identification de test absente.");
  await invoke("confirm_identification", {identity});
  const start = await invoke<ProjectView>("skip_step", {step:2});
  setProject(start);
  viewer.setImage(start.width, start.height);
  const waitFor = async (condition: () => boolean, message: string, timeout = 12000) => {
    const until = performance.now() + timeout;
    while (!condition() && performance.now() < until) {
      await new Promise(resolve => setTimeout(resolve, 10));
    }
    if (!condition()) throw new Error(message);
  };
  const enterOptics = async () => {
    await showStep(11);
    if (!panel.nativeOptics) {
      const native = panel.querySelector<HTMLButtonElement>('[data-optics-engine="integrated"]');
      if (!native) throw new Error("Correction intégrée absente.");
      if (automaticPreview || busy) throw new Error("BlurXTerminator a démarré sans clic.");
      native.click();
    }
  };

  await enterOptics();
  await waitFor(() => !!automaticPreview, "L’aperçu optique n’a pas démarré automatiquement.");
  const operation = automaticPreview!;
  if (canCompare() || !comparisonButton().disabled || !panel.querySelector('[data-a="skip"]')
    || !panel.querySelector('[data-a="next"]') || !panel.querySelector(".step-progress")) {
    throw new Error("Poursuite ou affichage incorrect pendant l’aperçu automatique.");
  }
  panel.querySelector<HTMLButtonElement>('[data-a="next"]')!.click();
  if (panel.hasUnappliedDraft) {
    await waitFor(() => !!document.querySelector(".draft-dialog"), "La navigation ne propose pas de garder le moteur choisi en brouillon.");
    document.querySelector<HTMLDialogElement>(".draft-dialog")!.close("continue");
  }
  await waitFor(() => Number(current) === 3 && !busy, "La suite n’a pas avancé après l’annulation.");
  if (Number(current) !== 3 || busy || automaticPreview || !operation.cancellation.stopping
    || project?.revision !== start.revision || document.querySelector(".draft-dialog")) {
    throw new Error("La suite n’a pas attendu l’arrêt de l’aperçu automatique.");
  }
  await invoke("autotest_trace", {message: "Ensuite a arrêté l’aperçu, l’étape 2 ter reste à faire."});

  await enterOptics();
  let bxtWaitsForClick: boolean | null = null;
  if (panel.bxtAvailable) {
    panel.querySelector<HTMLButtonElement>('[data-optics-engine="bxt"]')!.click();
    await new Promise(resolve => setTimeout(resolve, 180));
    const action = panel.querySelector("hp-action-button[data-preview-action] button");
    bxtWaitsForClick = !panel.nativeOptics && !busy && !automaticPreview && !opticsPreview && !!action;
    if (!bxtWaitsForClick) throw new Error("BlurXTerminator ne reste pas en attente du clic.");
    panel.querySelector<HTMLButtonElement>('[data-optics-engine="integrated"]')!.click();
  }
  await waitFor(() => !!automaticPreview || opticsPreview, "Aperçu absent au retour sur l’étape.");
  panel.querySelector<HTMLButtonElement>('[data-a="skip"]')!.click();
  await waitFor(() => Number(current) === 3 && !busy, "Passer n’a pas avancé après l’annulation.");
  if (automaticPreview
    || !project?.history.some(entry => entry.step === 11 && entry.action === "skipped")) {
    throw new Error("Passer n’a pas attendu l’arrêt de l’aperçu avant de changer d’étape.");
  }
  const beforeSkip = await invoke<ProjectView>("restore_history", {previous: true});
  setProject(beforeSkip);
  const memoryStart = await invoke<number>("memory_mb");
  let memoryPeak = memoryStart;
  let measuringMemory = false;
  const timer = window.setInterval(() => {
    if (measuringMemory) return;
    measuringMemory = true;
    void invoke<number>("memory_mb").then(rss => {
      memoryPeak = Math.max(memoryPeak, rss);
    }).catch(() => undefined).finally(() => { measuringMemory = false; });
  }, 100);
  const previewStartedAt = performance.now();
  try {
    await enterOptics();
    await waitFor(() => opticsPreview && !automaticPreview && !busy, "L’aperçu automatique n’est pas devenu disponible.");
    memoryPeak = Math.max(memoryPeak, await invoke<number>("memory_mb"));
  } finally {
    window.clearInterval(timer);
  }
  const previewMs = performance.now() - previewStartedAt;
  if (!panel.nativeOptics || !opticsPreview || !panel.opticsReferences || viewer.split !== null
    || imageBadge.hidden || !canCompare())
    throw new Error("Aperçu optique absent. " + panel.querySelector(".err")?.textContent);
  setCompare(true, false);
  if (!imageBadge.hidden || $("lblAfter").textContent !== t("steps.stepComparison.previewEngine", { engine: "HelloPhotons" })) {
    throw new Error("La légende optique et le badge ne suivent pas le comparateur.");
  }
  // La correction peut ne concerner que les bords du champ.
  const w = Math.min(512,start.width), h = Math.min(512,start.height);
  const right = start.width-w, bottom = start.height-h;
  const regions = [
    {x:Math.floor(right/2),y:Math.floor(bottom/2)},
    {x:0,y:0}, {x:right,y:0}, {x:0,y:bottom}, {x:right,y:bottom},
  ];
  const sample = async (region: {x:number;y:number}, after:boolean, preview:boolean) =>
    new Uint8Array(await invoke<ArrayBuffer>("render_view", {
      after, raw:false, opticsPreview:preview, nativeOptics:true,
      ...region, w, h, outW:w, outH:h,
    }));
  const samples: {region: {x:number;y:number}; before:Uint8Array; after:Uint8Array; changed:number}[] = [];
  for (const region of regions) {
    const before = await sample(region,false,true), after = await sample(region,true,true);
    const changed = after.reduce((n,value,i)=>n+Number(value!==before[i]),0);
    samples.push({region,before,after,changed});
  }
  const changed = samples.reduce((n,s)=>n+s.changed,0);
  if (!changed) throw new Error("Aperçu identique à la source au centre et dans les quatre coins.");
  await correctOptics(true);
  const entry = project?.history.at(-1);
  if (!entry || entry.step!==11 || entry.params?.engine!=="integrated" || entry.params.version!==expectedVersion || panel.pendingChanges)
    throw new Error("Correction non inscrite dans le projet.");
  const verify = async () => {
    for (const {region,before,after} of samples) {
      const result = await sample(region,true,false), source = await sample(region,false,false);
      if (after.some((v,i)=>v!==result[i] || before[i]!==source[i])) throw new Error("Comparaison optique modifiée.");
    }
  };
  await verify();
  const saved = folder+"/optique.hellophotons";
  await invoke("save_project",{path:saved,step:11,workspace:workspace()});
  const [restored,step] = await invoke<[ProjectView,number]>("open_project",{path:saved});
  if (step!==11 || restored.history.at(-1)?.params?.engine!=="integrated" || restored.history.at(-1)?.params?.version!==expectedVersion) throw new Error("Recette optique perdue.");
  await verify();
  $("recipe-sd").click();
  const gallery = $<HTMLDialogElement>("sd-viewer");
  const photo = $<HTMLImageElement>("sd-image");
  const choices = $<HTMLSelectElement>("sd-list");
  for (let i=0; i<120 && !photo.src; i++) await nextFrame();
  await photo.decode();
  if (!gallery.open || choices.length!==2 || Math.max(photo.naturalWidth,photo.naturalHeight)!==Math.min(960,Math.max(start.width,start.height)))
    throw new Error("Aperçus SD absents ou dimensions incorrectes après réouverture.");
  $("sd-next").click();
  await photo.decode();
  if (!choices.selectedOptions[0].textContent?.includes(stepNumber(11))) throw new Error("Aperçu SD optique absent.");
  gallery.close();
  const regionsChecked = samples.map(({region,changed})=>({...region,changed}));
  return JSON.stringify({passed:true,previewMs,memoryStartMB:memoryStart,memoryPeakMB:memoryPeak,bxtWaitsForClick,changed,regionsChecked,entry},null,2);
}

// HP_UI_GRAXPERT · NGC 7023 (bilan ou projet) ou NGC 6960 (FITS au fond sombre).
async function autotestGraXpert(path: string, folder: string): Promise<string> {
  const upload = viewer.upload;
  const layers = new Map<Side, Uint8Array>();
  let width = 0, height = 0;
  viewer.upload = (side, kind, rect, w, h, rgba) => {
    if (kind === "base") {
      layers.set(side, rgba);
      width = w;
      height = h;
    }
    upload.call(viewer, side, kind, rect, w, h, rgba);
  };
  const identical = (a: Uint8Array, b: Uint8Array) => a.length === b.length && a.every((v, i) => v === b[i]);
  const reports = [];
  try {
    const fromReport = path.endsWith(".json");
    const darkSky = /\.fits?$/i.test(path);
    if (darkSky) {
      if (!await openWith("open_image", {path}) || !project?.proposed) throw Error("FITS indisponible.");
      await invoke("confirm_identification", {identity: project.proposed});
      setProject(await invoke<ProjectView>("skip_step", { step: 2 }));
    } else if (fromReport) {
      await stack.smoke(path, folder, false);
      if (!project?.proposed || stackOrigin?.flatCoverage !== "none") throw Error("Bilan sans flat attendu.");
      await invoke("confirm_identification", {identity: project.proposed});
      const params = await invoke("default_params", {step: 2});
      await invoke("run_step", {step: 2, params, onProgress: new Channel<number>()});
      const corrected = await invoke<{project: ProjectView}>("correct_optics", {apply: true, native: true, onProgress: new Channel<number>()});
      setProject(corrected.project);
      viewer.setImage(corrected.project.width, corrected.project.height);
    } else await openProject(path);
    if (!project || (!darkSky && !fromReport && (projectPath !== path || !project.steps[2].adjustable)) || !panel.graxpertAvailable)
      throw Error("Projet modifiable à l’étape 3 et GraXpert requis.");
    const measured = async () => {
      for (let i = 0; i < 300 && panel.gradient.pending; i++) await nextFrame();
      if (panel.gradient.pending) throw Error("Mesure du ciel inachevée.");
    };
    await showStep(3, false);
    await measured();
    raw = false;
    panel.querySelector<HTMLButtonElement>('[data-gradient-engine="graxpert"]')!.click();
    await restoreAlternativePreview(3);
    await reloadCompareLayers();
    const reference = layers.get(fromReport || darkSky ? "after" : "before")!;
    const menu = panel.querySelector<HTMLSelectElement>("#graxpert-correction")!;
    const proposed = menu.value, menuHeight = menu.getBoundingClientRect().height;
    if (menuHeight < 40 || fromReport && (proposed !== "division" || !panel.querySelector('.diag.vignette[data-flat-coverage="none"]')))
      throw Error("Suggestion ou taille du menu incorrecte " + [menuHeight, proposed, panel.querySelector(".diag")?.textContent]);
    if (fromReport) await previewGraXpertGradient();
    for (const mode of ["subtraction", "division"] as const) {
      const correction = panel.querySelector<HTMLSelectElement>("#graxpert-correction")!;
      correction.value = mode;
      correction.dispatchEvent(new Event("change"));
      if (fromReport && mode === "subtraction") {
        panel.querySelector<HTMLButtonElement>('[data-gradient-engine="integrated"]')!.click();
        await measureGradient(false);
        panel.querySelector<HTMLButtonElement>('[data-gradient-engine="graxpert"]')!.click();
        if (panel.graxpertSettings.division) throw Error("Choix manuel écrasé.");
      }
      await restoreAlternativePreview(3);
      await previewGraXpertGradient();
      const before = layers.get("before")!;
      const adjusted = darkSky && mode === "subtraction";
      const greenChanged = reference.some((v, i) => i % 4 === 1 && v !== before[i]);
      if (!graxpertGradientPreview || viewer.split === null || graxpertAdjusted !== adjusted || greenChanged !== adjusted)
        throw Error("Comparaison incorrecte en " + mode + " " + panel.querySelector(".err")?.textContent);
      const after = layers.get("after")!;
      const measuredGaps = panel.graxpertCorners;
      if (measuredGaps?.before == null || measuredGaps[mode] == null ||
          !panel.querySelector(".corner-chart")) throw Error("Mesure des coins absente.");
      if (fromReport && mode === "subtraction" && panel.querySelectorAll(".corner-row").length !== 3)
        throw Error("Les deux modes ne sont pas comparés à lissage identique.");
      const median = (y: number, w: number, h: number) => {
        const bins = new Uint32Array(256);
        for (let j = y; j < y + h; j++) for (let i = 0; i < w; i++) bins[after[4 * (j * width + i) + 1]]++;
        let n = 0;
        return bins.findIndex(count => (n += count) >= w * h / 2);
      };
      const size = Math.round(128 * width / project.width);
      const sky = median(0, width, height);
      const corners = [median(0, size, size), median(height - size, size, size)];
      if (sky < 16 || (!darkSky && (sky < 30 || corners.some(level => Math.abs(level - sky) > 10))))
        throw Error("Fond anormal " + [mode, sky, ...corners]);
      if (adjusted) {
        moveSplit(0.34);
        await reloadCompareLayers();
        if (viewer.split !== 0.34 || $("pvSub").textContent !== t("ui.app.sameDisplayBothSides")) throw Error("Séparation modifiée.");
        setCompare(false, false);
        await reloadCompareLayers();
        if (!identical(after, layers.get("after")!) || $("pvSub").textContent !== t("ui.app.fileUnchanged")) throw Error("Affichage seul incorrect.");
        setCompare(true, false);
        raw = true;
        await reloadCompareLayers();
        if (graxpertAdjusted || identical(after, layers.get("after")!)) throw Error("Affichage linéaire incorrect.");
        raw = false;
        await reloadCompareLayers();
        if (!identical(before, layers.get("before")!) || !identical(after, layers.get("after")!)) throw Error("Réglage instable.");
      }
      await runStep(3, panel.graxpertSettings);
      const verify = async () => {
        await measured();
        await reloadCompareLayers();
        if (fromReport && stackOrigin?.flatCoverage !== "none") throw Error("État des flats perdu.");
        if (graxpertAdjusted !== adjusted || graxpertGradientPreview || !panel.graxpertGradient || panel.graxpertSettings.division !== (mode === "division")
          || !identical(before, layers.get("before")!) || !identical(after, layers.get("after")!))
          throw Error("Comparaison différente de l’aperçu en " + mode);
      };
      await verify();
      const saved = folder + "/" + mode + ".hellophotons";
      await invoke("save_project", {path: saved, step: 3, workspace: workspace()});
      savedProjectState = projectFingerprint();
      await openProject(saved);
      if (projectPath !== saved) throw Error("Échec de réouverture");
      await verify();
      reports.push({mode, sky, adjusted, corners, measuredGaps, saved});
    }
    if (darkSky) {
      for (const step of [4, 5]) setProject(await invoke<ProjectView>("skip_step", {step}));
      await showStep(6, false);
      await wait(() => !!panel.noise.preparation, "Mesure du bruit absente.");
      for (const engine of ["graxpert", "integrated", "graxpert"]) {
        panel.querySelector<HTMLButtonElement>(`[data-noise-engine="${engine}"]`)!.click();
        await nextFrame();
        if (panel.noise.params?.engine !== engine || !!noiseLoupe.frame !== (engine === "integrated"))
          throw Error("Loupe incorrecte pour " + engine);
      }
    }
    return JSON.stringify({passed: true, proposed, menuHeight, reports});
  } finally { viewer.upload = upload; }
}

/** HP_UI_FILTERS=optical · vrai projet résolu, sans accès Gaia ni écriture de recette. */
async function autotestOpticalSetup(path: string) {
  panel.color.profileStorage = sessionStorage;
  const [image] = await invoke<[ProjectView]>("open_project", {path});
  setProject(image);
  await showStep(4, false);
  await wait(() => !panel.color.pending, "Couleurs");
  if (!panel.colorUsesGaia || !panel.color.params) throw Error("Projet Gaia couleur attendu");
  const sample = async () => new Uint8Array(await invoke<ArrayBuffer>("render_view", {
    after: true, raw: true, x: 0, y: 0, w: image.width, h: image.height, outW: 256, outH: 192,
  }));
  const original = await sample();
  const open = () => {
    panel.querySelector<HTMLButtonElement>("[data-optical-setup]")!.click();
    return document.querySelector<HTMLDialogElement>(".optical-dialog[open]")!;
  };
  let dialog = open();
  const click = (selector: string) => dialog.querySelector<HTMLElement>(selector)!.click();
  const check = async (tone: string) => {
    await wait(() => !dialog.querySelector("[data-accept]:disabled"), "Profil", 5000);
    if (!dialog.querySelector(`[data-tone="${tone}"]`) || dialog.scrollWidth > dialog.clientWidth + 1) {
      throw Error(dialog.innerText);
    }
  };
  const upload = async (header: string, rows: string) => {
    const input = dialog.querySelector<HTMLInputElement>("input[type=file]")!;
    const transfer = new DataTransfer();
    transfer.items.add(new File([header + "\n" + rows], "optique.csv", {type:"text/csv"}));
    input.files = transfer.files;
    input.dispatchEvent(new Event("change"));
    await check("warn");
    if (!dialog.querySelector('[value="unsure"]:checked')) throw Error("Déclaration héritée");
  };
  await check("info");
  const canvas = dialog.querySelector("canvas")!;
  await wait(() => canvas.getContext("2d")!.getImageData(220,220,1,1).data[3] === 255, "Vignette", 5000);
  await upload("nm,r,v,b,transmission", "400,0,0,0,0\n500,0.2,0.6,0.9,0.85\n600,0,0,0,0");
  click('[value="yes"]');
  await check("stop");
  if (dialog.querySelector("#opt-twice")?.getAttribute("visibility") !== "visible") throw Error("Double filtre");
  click('[value="no"]');
  await check("good");
  click("[data-cancel]");
  if (panel.color.params.responseProfile) throw Error("Annulation");
  dialog = open();
  await upload("nm,r,v,b", "480,0,0.1,0.5\n700,0.9,0,0");
  click('[value="yes"]');
  await check("warn");
  if (!dialog.querySelector("[data-explain]")?.textContent?.includes("480–700")) throw Error("Couverture");
  await upload("nm,r,v,b", "400,0,0,0\n500,0.1,0.6,0.8\n600,0,0,0");
  click('[value="yes"]');
  await check("good");
  click("[data-accept]");
  const profile = () => panel.color.params?.responseProfile;
  if (!profile()?.filterInRgb || !panel.colorUsesGaia || panel.gaiaPreviewReady) throw Error("Profil non retenu");
  dialog = open();
  await check("good");
  click("[data-color-profile-remove]");
  click("[data-accept]");
  if (profile() || !panel.colorUsesGaia) throw Error("Blanc solaire");
  const after = await sample();
  if (!original.every((v,i) => v === after[i])) throw Error("Pixels modifiés");
  return JSON.stringify({passed:true,language:sessionLanguage,object:image.identity?.object,bytes:after.length});
}

async function autotestGaia(path: string, folder: string) {
  await openProject(path);
  if (!project || current !== 4 || appliedColor(project.history) !== "legacy-gaia") {
    throw new Error("Projet de test Gaia ancien attendu à l’étape Couleurs.");
  }
  const selected = () => panel.querySelector('[data-color-method="gaia"]')?.getAttribute("aria-pressed") === "true";
  const run = async (label: string) => {
    const button = panel.querySelector<HTMLButtonElement>("hp-action-button button");
    if (!selected() || !button || button.disabled || !button.textContent?.includes(label)) {
      throw new Error("Action Gaia manquante " + label + " · " + button?.textContent);
    }
    button.click();
    const start = performance.now();
    while (busy && performance.now() - start < 30000) await new Promise(resolve => setTimeout(resolve, 25));
    if (busy || panel.querySelector(".err")) throw new Error("Échec du calcul Gaia " + panel.querySelector(".err")?.textContent);
  };
  const sample = async (preview: boolean) => new Uint8Array(await invoke<ArrayBuffer>("render_view", {
    after: true, raw: false, gaiaPreview: preview, x: 0, y: 0, w: project!.width, h: project!.height, outW: 968, outH: 965,
  }));
  const old = await sample(false);
  panel.querySelector<HTMLButtonElement>('[data-a="modify"]')?.click();
  await run(t("steps.stepPanel.previewSolarWhite"));
  if (!gaiaPreview || !panel.color.view?.gaiaSolar || viewer.split === null) throw new Error("Aperçu solaire absent.");
  const expected = await sample(true);
  if (expected.every((v, i) => v === old[i])) throw new Error("Ancien étalonnage conservé dans l’aperçu.");
  await run(t("steps.stepPanel.calibrateColours"));
  const verify = async () => {
    const pixels = await sample(false);
    setCompare(true, false);
    if (!selected() || panel.pendingChanges || appliedColor(project!.history) !== "gaia"
      || $("lblAfter").textContent !== t("steps.stepComparison.afterStep", { step: native.step(4, "name") }) || expected.some((v, i) => v !== pixels[i])) {
      throw new Error("Méthode ou pixels différents après application de Gaia.");
    }
    setCompare(false, false);
  };
  await verify();
  const saved = folder + "/M51-Gaia.hellophotons";
  await invoke("save_project", {path: saved, step: 4, workspace: workspace()});
  savedProjectState = projectFingerprint();
  await openProject(saved);
  if (projectPath !== saved) throw new Error("Projet Gaia non rouvert.");
  await verify();
  return JSON.stringify({passed: true, saved, params: project.history.at(-1)?.params}, null, 2);
}

// Réception au lancement et à chaud. Installer l’écoute avant de vider la file,
// puis passer par les mêmes protections que le menu Projet.
async function receiveDocuments(check: boolean) {
  let pending = Promise.resolve();
  let startup = !check;
  const drain = () => {
    pending = pending.then(async () => {
      const paths = await invoke<string[]>("take_projects");
      for (const path of new Set(paths)) {
        if (path === projectPath) continue;
        while (busy || document.querySelector("dialog[open]")) {
          await new Promise(resolve => setTimeout(resolve, 200));
        }
        const recent = localStorage.getItem("hp.recentProjects");
        await openProject(path);
        if (check) {
          let report: string;
          try {
            report = await autotestProject(path, true);
          } finally {
            if (recent === null) localStorage.removeItem("hp.recentProjects");
            else localStorage.setItem("hp.recentProjects", recent);
          }
          await invoke("finish_autotest", { report, passed: true });
          return;
        }
      }
      if (startup) {
        startup = false;
        await recoverProject(true);
      }
    }).catch(async error => {
      if (check) await invoke("finish_autotest", { report: JSON.stringify({passed:false,error:errorText(error)}), passed:false });
      else setNote(errorText(error));
    });
  };
  await listen("projects-ready", drain);
  drain();
}

const initialStep = showStep(1);

/** Contrôle dans la vraie WebView ; le backend reste entièrement hors réseau. */
async function autotestVersionNotice(file: string, expected: string): Promise<string> {
  const key = "hp.versionNotice.v1";
  const saved = localStorage.getItem(key);
  const checks: string[] = [];
  const ensure = (value: unknown, label: string) => { if (!value) throw Error(label); checks.push(label); };
  try {
    ensure(!await invoke<boolean>("version_notice_enabled"), "Recherche automatique désactivée pendant les contrôles");
    ensure(await openWith("open_image", { path: file }), "Image réelle ouverte");
    const fingerprint = projectFingerprint();
    const pixels = () => invoke<ArrayBuffer>("render_view", { after: true, raw: true, x: 0, y: 0,
      w: project!.width, h: project!.height, outW: 128, outH: 96 });
    const before = new Uint8Array(await pixels());
    ensure(before.length > 0 && before.some(value => value > 0), "Aperçu réel non vide");
    $("wiki").focus();
    const active = document.activeElement;
    await Promise.all([versionNotice.check(), pixels()]);
    ensure(document.activeElement === active && !externalDialog.open, "Annonce sans prise de focus ni ouverture imposée");
    ensure(versionNotice.state.result?.kind === expected, "Réponse IPC attendue : " + expected);
    ensure($("signed-update").hidden, "Installation signée absente de l’alpha non configurée");
    if (expected === "available") {
      ensure(!$("version-notice").hidden, "Signalement visible dans la barre");
      $("update-available").click();
      ensure(externalDialog.open && !$("settings-about").hidden, "À propos ouvert depuis le signalement");
      const close = externalDialog.querySelector<HTMLButtonElement>('form[method="dialog"] button')!;
      close.click();
      await nextFrame();
      ensure(!externalDialog.open && document.activeElement === $("update-available"), "Retour au signalement après fermeture");
      $("update-available").click();
      $("version-notice-later").click();
      ensure($("version-notice").hidden && !externalDialog.open, "Plus tard masque et ferme");
      await versionNotice.check();
      ensure(versionNotice.state.result?.kind === "available" && !versionNotice.state.result.remind,
        "Consultation manuelle conserve la version sans réactiver le rappel");
      settingsNavigation.select("about"); externalDialog.showModal();
      ensure(!$("version-notice-dismissed").hidden && !$("version-notice-actions").hidden, "Version encore consultable");
      externalDialog.close();
    } else {
      ensure($("version-notice").hidden, "Aucun signalement en l’absence de nouvelle version");
      settingsNavigation.select("about"); externalDialog.showModal();
      ensure(!$("version-notice-detail").hidden, "Explication locale disponible");
      ensure(expected === "current" || $("version-notice-title").textContent !== t("ui.versionNotice.current"), "Aucun faux à jour");
      externalDialog.close();
    }
    const after = new Uint8Array(await pixels());
    ensure(before.length === after.length && before.every((value, index) => value === after[index]), "Pixels d’aperçu identiques");
    ensure(projectFingerprint() === fingerprint, "Projet et historique inchangés");
    return JSON.stringify({ passed: true, language: sessionLanguage, expected, checks, comparedBytes: before.length });
  } finally {
    if (saved === null) localStorage.removeItem(key); else localStorage.setItem(key, saved);
    if (externalDialog.open) externalDialog.close();
  }
}

/** HP_UI_CONTRACT=sliders · M_51.fits, contrôles du panneau et vraies mesures de bruit. */
async function autotestSliders(file: string, stop?: number): Promise<string> {
  const {project: opened} = await invoke<Opened>("open_image", {path:file});
  if (!opened.proposed) throw Error("Identification absente.");
  const source = await invoke<ProjectView>("confirm_identification", {identity:opened.proposed});
  setProject(source);
  viewer.setImage(source.width, source.height);
  const shifts: Record<string,number> = {};
  const range = (id: string) => panel.querySelector<HTMLInputElement>("#" + id)!;
  const move = (input: HTMLInputElement, value: number) => {
    input.valueAsNumber = value;
    input.dispatchEvent(new Event("input", {bubbles:true}));
  };
  const measure = async (id: string, values: number[], settle: (value: number) => Promise<void>) => {
    const input = range(id);
    const options = input.closest("details");
    if (options) options.open = true;
    input.focus({preventScroll:true});
    input.scrollIntoView({block:"center"});
    await nextFrame();
    const top = input.getBoundingClientRect().top;
    const position = () => [input.getBoundingClientRect().top, panel.scrollTop, panel.scrollHeight, panel.clientHeight, panel.style.paddingBottom, input.matches(":focus")];
    const start = position();
    for (const value of values) {
      move(input, value);
      const moved = position();
      await settle(value);
      await nextFrame();
      const shift = Math.abs(input.getBoundingClientRect().top - top);
      shifts[id] = Math.max(shifts[id] ?? 0, shift);
      if (range(id) !== input || document.activeElement !== input || input.valueAsNumber !== value || shift > 1)
        throw Error(JSON.stringify({id, value, shift, start, moved, end:position(), connected:input.isConnected, focus:document.activeElement?.id}));
    }
  };

  const regressions: string[] = [];
  await showStep(3);
  await wait(() => !panel.gradient.pending, "Mesure du gradient absente.");
  const gradient = range("gradient-strength");
  gradient.focus({preventScroll:true});
  move(gradient, 72);
  gradient.dispatchEvent(new Event("change", {bubbles:true}));
  if (range("gradient-strength") !== gradient || document.activeElement !== gradient)
    regressions.push("gradient : le changement remplace le curseur et perd le focus");
  await wait(() => !panel.gradient.pending, "Nouvelle mesure du gradient absente.");
  if (range("gradient-strength") !== gradient)
    regressions.push("gradient : la mesure asynchrone remplace le curseur");

  await measure("gradient-strength", [70, 69, 68, 67], async value => {
    const slider = range("gradient-strength");
    slider.dispatchEvent(new Event("change", {bubbles:true}));
    await wait(() => !panel.gradient.pending, "Mesure du gradient inachevée.");
    if (panel.gradient.params?.intensity !== value) throw Error("Intensité du gradient non enregistrée.");
  });
  const gradientOptions = panel.querySelector<HTMLDetailsElement>(".gradient-options")!;
  gradientOptions.open = true;
  await nextFrame();
  const fineness = panel.querySelector<HTMLSelectElement>("#gradient-fineness")!;
  fineness.focus({preventScroll:true});
  fineness.value = "fine";
  fineness.dispatchEvent(new Event("change", {bubbles:true}));
  await wait(() => !panel.gradient.pending, "Mesure du modèle fin inachevée.");
  if (document.activeElement?.id !== "gradient-fineness" || !panel.querySelector<HTMLDetailsElement>(".gradient-options")?.open)
    throw Error(JSON.stringify({message:"Détail ou focus du gradient perdu.", focus:document.activeElement?.id,
      open:panel.querySelector<HTMLDetailsElement>(".gradient-options")?.open, expanded:panel.gradient.expanded}));

  for (const value of ["manual", "automatic"]) {
    const mode = panel.querySelector<HTMLSelectElement>("#gradient-mode")!;
    mode.focus({preventScroll:true});
    mode.value = value;
    mode.dispatchEvent(new Event("change", {bubbles:true}));
    await wait(() => !panel.gradient.pending, "Mesure du mode du gradient inachevée.");
    if (String(document.activeElement?.id) !== "gradient-mode" || !panel.querySelector<HTMLDetailsElement>(".gradient-options")?.open)
      throw Error(JSON.stringify({message:"Focus du mode perdu.", focus:document.activeElement?.id, value}));
  }

  if (stop === 3) return JSON.stringify({passed:!regressions.length, language:sessionLanguage, paused:3, shifts, regressions});

  await showStep(6);
  await wait(() => !!panel.noise.preparation, "Mesure du bruit absente.");
  const state = () => panel.querySelector<HTMLElement>(".noise-warning")?.dataset.state;
  const stable = () => wait(() => state() === "clear" || state() === "warning", "Contrôle du lissage inachevé.", 15000);
  await measure("noise-protection", [20, 50], stable);
  const intensity = range("noise-intensity");
  // Première intensité signalée sur cette image : elle dépend du calcul du bruit.
  let clear = 0, warned = 80;
  while (warned - clear > 1) {
    const middle = Math.round((clear + warned) / 2);
    move(intensity, middle);
    await stable();
    if (state() === "warning") warned = middle; else clear = middle;
  }
  await measure("noise-intensity", [80, clear, warned, 80], async value => {
    await stable();
    const warning = value >= warned;
    if (warning !== (state() === "warning") || panel.querySelector<HTMLButtonElement>(".noise-warning button")!.hidden === warning)
      throw Error("Alerte incohérente à " + value);
  });
  panel.querySelector<HTMLButtonElement>(".noise-warning button")!.click();
  await stable();
  if (state() !== "clear" || intensity.valueAsNumber <= 0 || intensity.valueAsNumber >= warned || document.activeElement !== intensity)
    throw Error("Réglage plus doux incorrect.");

  // Activer les commandes BXT pour le test sans lancer de logiciel externe.
  hideNoiseLoupe();
  const test = {...source, steps: [...source.steps.filter(s => s.number !== 11), {...BLANK[4], number:11, bxtAvailable:true}]};
  for (const number of [5, 11]) {
    current = number;
    const step: StepView = {...BLANK[4], number, optional:true, state:"todo",
      advice:{level:"available", title:"Test", sentence:"Test"}};
    panel.show(test, step, {engine:"bxt",stars:35,details:50}, false);
    panel.nativeOptics = false;
    panel.opticsWarning = true;
    panel.refreshAnalysis();
    const options = panel.querySelector<HTMLDetailsElement>(".optics-options")!;
    options.open = true;
    const protect = panel.querySelector<HTMLInputElement>('[data-optics-param="protectBorders"]')!;
    protect.focus({preventScroll:true});
    protect.click();
    if (!options.isConnected || !panel.querySelector<HTMLDetailsElement>(".optics-options")?.open)
      regressions.push(`BXT ${number} : la case remplace et ferme les options`);
    if (number === 5) {
      const details = panel.querySelector<HTMLDetailsElement>(".optics-options")!;
      details.open = true;
      panel.querySelector<HTMLInputElement>('[data-optics-param="automaticPsf"]')!.click();
      const psf = range("bxt-psf");
      psf.focus({preventScroll:true});
      const diameter = panel.opticsOptions.psfDiameter;
      for (const value of ["", "2", "2.7"]) {
        psf.value = value;
        psf.dispatchEvent(new Event("input", {bubbles:true}));
        if (!psf.isConnected || document.activeElement !== psf) {
          regressions.push("BXT 5 : la saisie FWHM remplace le champ et perd le focus");
          break;
        }
      }
      await restoreOpticsPreview();
      if (panel.opticsOptions.psfDiameter !== 2.7 || psf.value !== "2.7" || document.activeElement !== psf || !psf.isConnected)
        regressions.push("BXT 5 : FWHM décimal perdu après le retour asynchrone");
      psf.value = "";
      psf.dispatchEvent(new Event("input", {bubbles:true}));
      if (panel.opticsOptions.psfDiameter !== 2.7 || diameter <= 0)
        throw Error("Une saisie vide ne doit pas remplacer la PSF valide.");
      psf.dispatchEvent(new Event("change", {bubbles:true}));
      if (psf.value !== "2.7") throw Error("La validation ne restaure pas la PSF valide.");
    }
    const settle = async () => { await restoreOpticsPreview(); };
    if (number === 5) await measure("bxt-details", [60, 75], settle);
    panel.opticsWarning = true;
    panel.updateButton();
    await measure("bxt-overlap", [30, 45], settle);
    if (panel.querySelector(".processing-warning") || !panel.querySelector(".optics-options[open]"))
      throw Error("Options ou alerte incorrectes à l’étape " + number);
    if (stop === number) return JSON.stringify({passed:!regressions.length, language:sessionLanguage, paused:number, shifts, regressions});
  }
  if (regressions.length) throw Error(regressions.join(" ; "));
  return JSON.stringify({passed:true, language:sessionLanguage, shifts, gradient:panel.gradient.params?.intensity,
    checked:["gradient input/change + async", "gradient options + focus", "BXT 5/11 checkbox + options", "FWHM empty/decimal + async", "range position + focus", "noise warning"]});
}

/** HP_UI_CONTRACT=ghs sur un FITS linéaire en couleurs liées, sans écriture de projet. */
async function autotestGhs(file: string): Promise<string> {
  const opened = await invoke<Opened>("open_image", {path: file});
  const identity = opened.project.proposed;
  if (!identity) throw Error("Identification absente.");
  const source = await invoke<ProjectView>("confirm_identification", {identity});
  setProject(source);
  viewer.setImage(source.width, source.height);
  await showStep(7);
  const settle = () => wait(() => panel.stretchPreviewReady, "Aperçu GHS indisponible.", 15000);
  const pixels = async () => new Uint8Array(await invoke<ArrayBuffer>("render_view", {
    after: true, raw: false, x: 0, y: 0, w: source.width, h: source.height, outW: 320, outH: 220,
  }));
  const black = () => panel.querySelector<HTMLInputElement>("#g-black")!;
  const button = (direction: number) => panel.querySelector<HTMLButtonElement>(`[aria-controls="g-black"][data-step="${direction}"]`)!;
  const draft = () => JSON.stringify(panel.stretchComparisonDraft);
  const status = () => panel.querySelector(".black-estimate")?.textContent;
  await settle();
  const details = panel.querySelector<HTMLDetailsElement>("#ghsAdv")!;
  details.open = true;
  await nextFrame();
  details.scrollIntoView({block: "start"});
  await nextFrame();
  const sliders = [...panel.querySelectorAll<HTMLInputElement>("#ghsAdv input[data-k]")];
  const original = draft();
  if (sliders.length !== 6 || panel.scrollWidth > panel.clientWidth + 1) throw Error("Disposition des curseurs GHS incorrecte.");
  for (const input of sliders) {
    const pair = panel.querySelectorAll<HTMLButtonElement>(`button[aria-controls="${input.id}"]`);
    if (pair.length !== 2 || [...pair].some(b => !b.getAttribute("aria-label"))) throw Error("Boutons GHS incomplets.");
    const first = pair[1].disabled ? 0 : 1;
    const start = input.valueAsNumber;
    pair[first].click();
    if (Math.abs(Math.abs(input.valueAsNumber - start) - Number(input.step)) > 1e-9) throw Error("Pas incorrect pour " + input.id);
    pair[1 - first].click();
    if (input.valueAsNumber !== start) throw Error("Retour impossible pour " + input.id);
  }
  await settle();
  const initial = draft(), before = await pixels(), estimate = status();
  if (original !== initial) throw Error("Valeurs initiales GHS perdues après un aller-retour.");
  const top = black().getBoundingClientRect().top;
  button(1).click();
  button(1).click();
  await settle();
  const after = await pixels(), adjusted = draft(), nextEstimate = status();
  const shift = black().getBoundingClientRect().top - top;
  if (Math.abs(shift) > 1 || !estimate || estimate.includes("—") || !after.some((v,i) => v !== before[i])) {
    throw Error(JSON.stringify({shift, estimate, nextEstimate, changed: adjusted !== initial}));
  }
  await showStep(9);
  await showStep(7);
  await settle();
  if (draft() !== adjusted) throw Error("Brouillon GHS perdu.");
  button(-1).click();
  button(-1).click();
  await settle();
  if (draft() !== initial || (await pixels()).some((v,i) => v !== before[i])) throw Error("Dérive du point noir.");
  for (const value of [black().max, black().min]) {
    black().value = value;
    black().dispatchEvent(new Event("input", {bubbles: true}));
    await settle();
    if (!button(value === black().min ? -1 : 1).disabled) throw Error("Borne GHS ignorée.");
  }
  black().value = String(JSON.parse(adjusted).channels[0].black);
  black().dispatchEvent(new Event("input", {bubbles: true}));
  await settle();
  if (draft() !== adjusted) throw Error("Réglage différent après passage aux bornes.");
  await runStep(7, panel.stretchComparisonDraft);
  const recipe = JSON.parse(await invoke<string>("recipe_json"));
  const applied = recipe.entries.findLast((e: {process: string}) => e.process === "stretch.ghs");
  if (!applied || !JSON.parse(adjusted).channels.every((c: {black: number}, i: number) =>
    c.black === applied.params.channels[i].black)) throw Error("Point noir différent dans la recette.");
  return JSON.stringify({passed: true, language: sessionLanguage, sliders: sliders.length, estimate, nextEstimate,
    shift, identicalPixels: before.length / 4, draftRestored: true, limits: true, recipe: true});
}

/** Deux lancements, même dossier de rapports isolé. Ne jamais toucher à la bibliothèque réelle. */
async function autotestLibrary(file:string,folder:string,create:boolean):Promise<string> {
  const checks:string[]=[];
  const ensure=(ok:unknown,label:string)=>{if(!ok)throw Error(label);checks.push(label)};
  const picker=()=>document.querySelector<HTMLDialogElement>(".filter-picker[open]")!;
  const click=(selector:string)=>{
    const target=picker()?.querySelector<HTMLButtonElement>(selector);
    if(!target)throw Error(selector+" · "+picker()?.innerText);
    target.click();
  };
  const action=(key:string)=>click(`[data-picker="${key}"]`);
  const edit=(key:string,value:string)=>{
    const el=picker().querySelector<HTMLInputElement>(`[name="${key}"]`)!;
    el.value=value;el.dispatchEvent(new Event("input",{bubbles:true}));
  };
  const submit=async()=>{
    click("[type=submit]");
    await wait(()=>!!picker().querySelector("[data-picker=use]")||!!picker().querySelector("[data-error]")?.textContent,"Enregistrement",10000);
    if(picker().querySelector("[data-error]")?.textContent)throw Error(picker().querySelector("[data-error]")!.textContent!);
  };
  const open=()=>panel.querySelector<HTMLButtonElement>("[data-filter-edit]")!.click();
  ensure(!library.readOnly && !library.recovered,"Bibliothèque accessible");
  ensure(await openWith("open_image",{path:file}),"Image ouverte");
  await showStep(1,false);
  open();
  await nextFrame();
  ensure(document.activeElement?.matches("[data-search]")&&picker().scrollWidth<=picker().clientWidth,"Volet et focus clavier");
  click('[data-tab="all"]');
  const decimal = (n: number) => display.number(n, {maximumFractionDigits: 2});
  for (const r of filterCatalogue) {
    click(`[data-id="${r.id}"]`);
    const card = picker().querySelector<HTMLElement>(".fc-card")!;
    card.querySelector("details")!.open = true;
    await nextFrame();
    ensure(card.innerText.includes(sessionLanguage === "fr" ? "Courbe non fournie" : "No curve available")
      && card.querySelectorAll("[data-filter-source]").length === r.sourceUrls.length
      && picker().querySelector("[data-picker=use]") && picker().scrollWidth <= picker().clientWidth
      && !card.querySelector("canvas, .sp-graph"), "Fiche intégrée · " + r.id);
    if (r.id === "astronomik-cls-ccd") {
      const rail = card.querySelector(".fc-axis")!.getBoundingClientRect();
      const intervals = [...card.querySelectorAll(".fc-interval")].map(el => el.getBoundingClientRect());
      ensure(intervals.length === 2 && intervals.every((rect, i) => {
        const [lo, hi] = r.passbands[i].rangeNm!;
        const nm = (x:number) => 400 + (x - rail.left) * 300 / rail.width;
        return rect.height === rail.height && rect.top === rail.top &&
          Math.abs(nm(rect.left) - lo) < 1 && Math.abs(nm(rect.right) - hi) < 1;
      }), "Bornes sur la règle sans ordonnée");
    } else if (r.id === "askar-super-d1") {
      ensure(card.querySelectorAll(".fc-pin").length === 2 && card.querySelector(".fc-difference")
        && card.innerText.includes(decimal(656.6)) && card.innerText.includes(decimal(656.3)), "Écart Hα expliqué");
      click("[data-mode=width]");
      const bars = [...card.querySelectorAll(".fc-widths span")].map(el => el.getBoundingClientRect().width);
      ensure(Math.abs(bars[0] / bars[1] - 6.5 / 8.5) < 0.01 && !card.querySelector(".fc-ruler")!.clientWidth, "Largeurs à échelle commune");
      click("[data-mode=position]");
    } else if (r.id === "svbony-sv240-w9191a") {
      const sizes = [...card.querySelectorAll(".fc-rim")].map(el => el.getBoundingClientRect().width);
      click('[data-variant="svbony-sv240-w9191b"]');
      ensure(Math.abs(sizes[0] / sizes[1] - 2 / 1.25) < 0.03 && picker().innerText.includes("25, 22")
        && !project?.identity?.filterChoice?.confirmed, "Deux diamètres sans choix implicite");
    } else if (r.id === "optolong-l-enhance") {
      ensure(card.querySelectorAll(".fc-groups > span").length === 2 && card.querySelectorAll(".fc-groups strong").length === 3
        && !card.querySelector(".fc-ruler, .fc-widths"), "Deux fenêtres sans largeurs déduites");
    }
    action("back");
  }
  click('[data-tab="suggested"]');
  if(create) {
    const sample = async () => new Uint8Array(await invoke<ArrayBuffer>("render_view", {
      after:true,raw:true,x:0,y:0,w:project!.width,h:project!.height,outW:256,outH:192
    }));
    const before = await sample();
    ensure(!library.records.length,"Bibliothèque initialement vide");
    const search=picker().querySelector<HTMLInputElement>("[data-search]")!;
    search.value="SV220";search.dispatchEvent(new Event("input"));
    ensure(picker().querySelectorAll(".fp-item").length===3,"Recherche SV220 sans sélection automatique");
    click('[data-tab="suggested"]');
    click('[data-id="antlia-triband-rgb-ultra"]');
    picker().dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true,cancelable:true}));
    await nextFrame();
    ensure(document.activeElement?.matches('[data-id="antlia-triband-rgb-ultra"]'),"Échap rend le focus au modèle");
    click('[data-id="antlia-triband-rgb-ultra-ii"]');
    action("copy");
    ensure(!picker().querySelector<HTMLInputElement>("[name=aliases]")!.value,"Copie sans alias implicite");
    const model = picker().querySelector<HTMLInputElement>("[name=model]")!;
    const kind = picker().querySelector<HTMLSelectElement>("[name=physicalKind]")!;
    const fieldStyle = getComputedStyle(model), kindStyle = getComputedStyle(kind);
    ensure(kind.offsetHeight >= 44 && kind.offsetHeight === model.offsetHeight &&
      kind.offsetWidth === model.offsetWidth && kindStyle.fontFamily === fieldStyle.fontFamily &&
      kindStyle.fontSize === fieldStyle.fontSize && kindStyle.fontWeight === fieldStyle.fontWeight,
      "Type physique aligné sur le champ modèle, dimensions et police");
    edit("model","Jardin");edit("manufacturer","");edit("physicalKind","unknown");
    const section = picker().querySelector<HTMLDetailsElement>(".sp-editor")!;
    section.open=true;
    const set=(selector:string,value:string,event="input")=>{
      const el=section.querySelector<HTMLInputElement>(selector)!;
      el.value=value;el.dispatchEvent(new Event(event,{bubbles:true}));
    };
    click("[data-add-band]");
    set("[data-field=label]","Hα + [S II]");
    set("[data-field=center]","-3");
    click("[type=submit]");
    ensure(document.activeElement?.matches("[data-field=center][aria-invalid=true]"),"Centre invalide, focus sur le champ");
    set("[data-field=center]","660,5");
    set("[data-field=width]","22.5");
    set("[data-field=low]","640");
    set("[data-field=high]","680");
    click("[data-add-band]");
    set("[data-band]:last-child [data-field=label]","[O III]");
    ensure(!section.querySelector("[data-guide]"),"Aucune transmission déduite des bandes");
    click("[data-import]");
    const transfer=new DataTransfer();
    transfer.items.add(new File(["nm;transmission\n640;0\n655;0,2\n656,3;0,955\n658;0,1\n670;0"],"essai.csv"));
    const file=section.querySelector<HTMLInputElement>("[data-file]")!;
    file.files=transfer.files;file.dispatchEvent(new Event("change"));
    await wait(()=>!!section.querySelector("[data-problem]")!.textContent,"Lecture du CSV");
    ensure(section.querySelector<HTMLButtonElement>("[data-apply]")!.disabled,"Unité obligatoire");
    set("[data-unit]","fraction","change");
    const graph=section.querySelector<SVGElement>("[data-preview] [role=slider]")!;
    graph.focus();
    graph.dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowRight",bubbles:true}));
    ensure(graph.getAttribute("aria-valuenow")==="4","Lecture au clavier");
    click("[data-preview] [data-zoom=in]");
    ensure(!section.querySelector<HTMLButtonElement>("[data-preview] [data-zoom=all]")!.disabled,"Zoom local");
    click("[data-preview] [data-zoom=all]");
    set("[data-importer] [data-field=source]","Contrôle local");
    click("[data-apply]");
    click("[data-import]");
    set("[data-csv]","nm,transmission\n400,1\n400,2");
    set("[data-unit]","percent","change");
    ensure(section.querySelector("[data-problem]")!.textContent?.includes("3")&&section.querySelector<HTMLButtonElement>("[data-apply]")!.disabled,"Doublon signalé à la ligne 3");
    picker().dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true,cancelable:true}));
    ensure(section.querySelector("[data-current]")!.textContent?.includes("essai.csv") && picker().scrollWidth<=picker().clientWidth,"Remplacement annulé, volet sans débordement");
    edit("aliases","Roue 3, ROUE-3");
    click("[type=submit]");
    ensure(picker().querySelector("[data-alias-error]")!.textContent&& !library.records.length,"Doublon refusé");
    edit("aliases","Roue 3");action("alias");
    click("[type=submit]");
    ensure(picker().querySelector("[data-conflicts]")?.textContent?.includes("Ultra II")&&!library.records.length,"Collision visible et bloquée");
    await nextFrame();
    click("[name=shared]");await submit();
    ensure(!project?.identity?.filterChoice?.confirmed,"Aucun choix implicite");
    action("edit");edit("model","Jardin II");click("[name=shared]");await submit();
    const after = await sample();
    ensure(before.length>0 && before.length===after.length && before.every((v,i)=>v===after[i]),"Rendu intact après modification de la fiche");
    ensure(library.records[0].revision===2 && matchFilters("Roue 3")[0]?.model==="Jardin II","Révision et alias");
    action("close");
    return JSON.stringify({passed:true,language:sessionLanguage,id:library.records[0].id,checks});
  }
  const r=library.records[0];
  ensure(r?.revision===2 && r.model==="Jardin II" && matchFilters("roue-3").length===1,"Fiche retrouvée après redémarrage");
  ensure(picker().querySelectorAll(".fp-item").length===3 && project?.proposed?.filterChoice?.kind==="unknown","Trois candidats, aucune attribution");
  const select=()=>click(`[data-id="${r.id}"]`);
  ensure(r.spectrum?.bands[0].rangeNm?.[1]===680 && r.spectrum.bands[0].centerNm===660.5 && r.spectrum.bands[1].centerNm===null
    && r.spectrum.curve?.points[2][1]===0.955 && r.spectrum.curve.provenance.source==="Contrôle local","Bandes et courbe retrouvées");
  select();click(".sp-saved summary");
  await wait(()=>!!picker().querySelector(".sp-graph[role=slider]"),"Graphique rouvert");
  action("edit");click("[data-remove-curve]");click("[data-yes]");action("back");
  ensure(library.records[0].spectrum?.curve?.file==="essai.csv","Retrait annulé");
  action("use");
  panel.querySelector<HTMLButtonElement>("hp-action-button button")!.click();
  await wait(()=>!!project?.identity && !busy,"Identification du filtre personnel");
  ensure(project?.identity?.filterChoice?.record?.id===r.id && project.identity.filterChoice.raw==="Antlia Tri-Band","Choix personnel dans l’identification");
  ensure((await invoke<{filter:string}>("default_params",{step:4})).filter==="unknown","Aucune méthode spectrale inventée");
  await stack.smokeFilters(file,folder,r.id);
  checks.push("Même fiche dans l’inventaire et après réouverture .hpstack");
  await showStep(1,false);
  open();click('[data-tab="mine"]');select();action("remove");action("back");
  ensure(library.records.length===1,"Annulation de la suppression");
  action("remove");action("delete");
  await wait(()=>!library.records.length,"Suppression",10000);
  action("close");
  ensure(project?.identity?.filterChoice?.name==="Jardin II"&&matchFilters("Antlia Tri-Band").length===2,"Projet et modèles intégrés intacts");
  return JSON.stringify({passed:true,language:sessionLanguage,id:r.id,checks});
}

/** #8 · Pile réelle puis réouverture dans un second processus sans bibliothèque. */
async function autotestFilterProject(file: string, folder: string, mode: string) {
  const legacy = mode === "project-legacy";
  const create = mode === "project-create";
  if (library.readOnly || library.records.length) throw Error("Bibliothèque de test non isolée");
  let path = file;
  if (create) {
    const fields = { manufacturer: "", model: "Filtre de contrôle", physicalKind: "unknown", shared: false } as const;
    const provenance = {quality:"unverified",source:"Contrôle",conditions:""} as const;
    await changeFilter({ action: "save", ...fields, aliases: ["Roue 8"], spectrum: {
      provenance, bands:[{label:"Hα",centerNm:656.3,fwhmNm:null,rangeNm:null}],
      curve:{file:"test.csv",unit:"percent",points:[[655,0],[656.3,96],[657,0]],provenance}
    } });
    const id = library.records[0].id;
    const result = await stack.smoke(file, folder, false, false, false, id);
    path = result.path;
    if (project?.proposed?.filterChoice?.record?.id !== id) throw Error("Choix de la pile perdu avant identification");
    await invoke("save_project", {path: await join(folder,"Proposition.hellophotons"),step:1,workspace:workspace()});
    const proposed = project.proposed;
    setProject(await invoke<ProjectView>("confirm_identification", {identity: proposed}));
    await invoke("save_project", {path:await join(folder,"Projet.hellophotons"),step:1,workspace:workspace()});
    await changeFilter({ action: "save", ...fields, id, model: "Autre filtre", aliases: [] });
    if (library.records[0].revision !== 2) throw Error("Modification absente");
    await changeFilter({ action: "delete", id });
  }
  const stackChoice = create ? stackOrigin?.filterChoice : await stack.smokeSavedFilter(path);
  if (!stackChoice || library.records.length) throw Error("Choix absent ou suppression non enregistrée");
  const frozen = stackChoice.snapshot?.definition;
  if (!legacy && (!frozen || !isPersonal(frozen) || frozen.spectrum?.curve?.points[1][1] !== 96))
    throw Error("Spectre absent du bilan d’empilement");
  const sample = async (p: ProjectView) => {
    const buffer = await invoke<ArrayBuffer>("render_view", {after:true,raw:true,x:0,y:0,w:p.width,h:p.height,outW:256,outH:192});
    return Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", buffer))).map(n=>n.toString(16).padStart(2,"0")).join("");
  };
  const expected = create && project ? await sample(project) : null;
  if (!legacy) {
    const proposalPath = await join(await dirname(path), "Proposition.hellophotons");
    const [unconfirmed] = await invoke<[ProjectView]>("open_project",{path:proposalPath});
    if (unconfirmed.identity || !sameFilterChoice(unconfirmed.proposed?.filterChoice ?? undefined,stackChoice))
      throw Error("Proposition non restaurée");
  }
  const [reopened,,saved] = await invoke<[ProjectView,number,Workspace]>("open_project",{path:path.replace(/\.hpstack$/, ".hellophotons")});
  const c = reopened.identity?.filterChoice;
  if (!c || c.raw !== stackChoice.raw) throw Error("Nom source perdu");
  if (!legacy && (!sameFilterChoice(c,stackChoice) || c.snapshot?.definition?.model !== "Filtre de contrôle"
      || !isPersonal(c.snapshot.definition) || c.snapshot.definition.spectrum?.curve?.points[1][1] !== 96
      || c.snapshot.definition.aliases[0] !== "Roue 8" || !sameFilterChoice(c,saved.stackOrigin?.filterChoice)
      || !saved.stackOrigin?.filterSources?.includes(c.raw))) throw Error("Fiche ou provenance perdue");
  const pixels = await sample(reopened);
  if (expected && expected !== pixels) throw Error("Aperçu modifié");
  setProject(reopened);
  await showStep(1,false);
  if (!panel.querySelector(".filter-choice")?.textContent?.includes(c.name)) throw Error("Libellé enregistré absent");
  return JSON.stringify({passed:true,language:sessionLanguage,path,choice:c,pixels,poses:reopened.analysis?.header.frames});
}

/** HP_UI_FILTERS : formulaire réel, choix persisté et garde des couleurs. */
async function autotestColorFilter(file: string, folder: string): Promise<string> {
  const checks: string[] = [];
  const ensure = (ok: unknown, label: string) => { if (!ok) throw Error(label); checks.push(label); };
  const {project: opened} = await invoke<Opened>("open_image", {path: file});
  if (!opened.proposed) throw Error("Identification absente");
  let view = await invoke<ProjectView>("confirm_identification", {identity: opened.proposed});
  const crop = await invoke<Record<string, unknown>>("default_params", {step: 2});
  crop.frame = {x: 8, y: 6, width: opened.width - 16, height: opened.height - 12};
  view = await invoke<ProjectView>("run_step", {step: 2, params: crop, onProgress: new Channel<number>()});
  view = await invoke<ProjectView>("skip_step", {step: 12});
  view = (await invoke<{project: ProjectView}>("correct_optics", {apply: true, native: true, onProgress: new Channel<number>()})).project;
  view = await invoke<ProjectView>("run_step", {step: 3, params: await invoke("default_params", {step: 3}), onProgress: new Channel<number>()});
  setProject(view); viewer.setImage(view.width, view.height);
  await showStep(4, false);
  await wait(() => !panel.color.pending, "Mesure initiale");
  const prefix = JSON.stringify(view.history), count = view.history.length;
  const sample = async () => new Uint8Array(await invoke<ArrayBuffer>("render_view", {after: true, raw: true, x: 0, y: 0, w: view.width, h: view.height, outW: 256, outH: 192}));
  const same = (a: Uint8Array, b: Uint8Array) => a.length === b.length && a.every((v, i) => v === b[i]);
  const before = await sample();
  const open = () => {
    panel.querySelector<HTMLButtonElement>("[data-color-filter-edit]")!.click();
    return document.querySelector<HTMLDialogElement>(".color-filter-dialog[open]")!;
  };
  const manual = (dialog: HTMLDialogElement, name: string) => {
    document.querySelector<HTMLButtonElement>('.filter-picker:not(.color-filter-dialog) [data-picker="manual"]')!.click();
    const input = dialog.querySelector<HTMLInputElement>("[data-filter-name]")!;
    input.value = name; input.dispatchEvent(new Event("input"));
    return input;
  };
  let dialog = open();
  const escape = manual(dialog, "ZWO Duo-Band");
  ensure(dialog.querySelector('[data-close][aria-label]')?.textContent === "×", "Croix accessible dans la saisie manuelle");
  escape.dispatchEvent(new KeyboardEvent("keydown", {key: "Escape", bubbles: true, cancelable: true}));
  ensure(!dialog.open, "Échap annule la saisie manuelle et revient aux couleurs");
  ensure(JSON.stringify(project!.history) === prefix && same(before, await sample()), "Annulation : historique et image intacts");
  const choose = async (name: string, id?: string) => {
    const d = open();
    if (id) {
      const picker = document.querySelector<HTMLDialogElement>(".filter-picker:not(.color-filter-dialog)[open]")!;
      picker.querySelector<HTMLButtonElement>('[data-tab="all"]')!.click();
      picker.querySelector<HTMLButtonElement>(`[data-id="${id}"]`)!.click();
      picker.querySelector<HTMLButtonElement>('[data-picker="use"]')!.click();
    } else {
      manual(d, name);
      d.querySelector<HTMLButtonElement>("[data-filter-save]")!.click();
    }
    await wait(() => !busy && project?.identity?.filterChoice?.name === name && !panel.color.pending, "Choix du filtre " + name);
  };
  await choose("ZWO Duo-Band", "zwo-duo-band");
  ensure(current === 4 && panel.color.params?.filter === "dual-band" && panel.color.narrowband, "Choix direct, réglages bi-bande actualisés sans quitter Couleurs");
  ensure(JSON.stringify(project!.history.slice(0, count)) === prefix && same(before, await sample()), "Recadrage, correction optique et gradient conservés après le choix");
  ensure(project!.width === view.width && project!.height === view.height && project!.analysis?.header.filter === opened.analysis?.header.filter, "Cadre et en-tête source conservés");
  const path = await join(folder, "Filtre-direct.hellophotons");
  await invoke("save_project", {path, step: 4, workspace: workspace()});
  const [reopened] = await invoke<[ProjectView]>("open_project", {path});
  setProject(reopened); await showStep(4, false);
  await wait(() => !panel.color.pending, "Réouverture avant application");
  ensure(panel.color.params?.filter === "dual-band" && same(before, await sample()) && JSON.stringify(project!.history.slice(0, count)) === prefix, "Projet rouvert avant application : filtre, pixels et traitements conservés");
  setProject(await invoke<ProjectView>("restore_history", {previous: true}));
  ensure(JSON.stringify(project!.history) === prefix && same(before, await sample()), "Annuler le choix rétablit le filtre précédent sans perdre les traitements");
  setProject(await invoke<ProjectView>("restore_history", {}));
  await showStep(4, false); await wait(() => !panel.color.pending, "Rétablissement");
  ensure(project!.identity?.filterChoice?.name === "ZWO Duo-Band", "Rétablir retrouve le filtre choisi");
  const button = () => panel.querySelector<HTMLButtonElement>("hp-action-button button")!;
  ensure(!button().disabled, "Équilibrage disponible avec le nouveau filtre");
  button().click();
  await wait(() => !busy && project!.history.some(e => e.step === 4 && e.action === "applied"), "Équilibrage bi-bande");
  const balanced = await sample();
  await choose("ZWO UV/IR Cut");
  ensure(panel.color.params?.filter === "uv-ir" && !panel.color.narrowband && project!.identity?.imageType === "osc", "Retour large bande : type et réglages actualisés");
  ensure(same(balanced, await sample()) && JSON.stringify(project!.history.slice(0, count)) === prefix, "Modification après équilibrage : dernier résultat et traitements antérieurs intacts");
  ensure(panel.hasUnappliedDraft && !button().disabled, "Nouvel équilibrage proposé sur la source conservée");
  await invoke("save_project", {path: await join(folder, "Filtre-apres-couleurs.hellophotons"), step: 4, workspace: workspace()});
  panel.querySelector<HTMLButtonElement>('[data-secondary][data-a="discard"]')!.click();
  await wait(() => !busy && !project!.colorFilterChanged && project!.identity?.filterChoice?.name === "ZWO Duo-Band", "Annulation après équilibrage");
  ensure(!panel.hasUnappliedDraft && same(balanced, await sample()), "Annuler les modifications retrouve le filtre et le résultat appliqués");
  await showStep(4, false, true);
  await wait(() => !panel.color.pending, "Dernier affichage");
  dialog = open();
  const picker = document.querySelector<HTMLDialogElement>(".filter-picker:not(.color-filter-dialog)[open]")!;
  ensure(picker && picker.scrollWidth <= picker.clientWidth + 1, "Bouton direct vers le sélecteur commun, sans débordement");
  return JSON.stringify({passed: true, language: sessionLanguage, checks, path});
}

async function autotestUnknownFilter(file: string, folder: string): Promise<string> {
  const checks: string[] = [];
  const ensure = (value: unknown, label: string) => { if (!value) throw Error(label); checks.push(label); };
  const {project: opened} = await invoke<Opened>("open_image", {path: file});
  if (!opened.proposed) throw Error("Identification absente");
  opened.proposed.imageType = "osc";
  opened.proposed.filterChoice = {raw: opened.analysis?.header.filter ?? "", name: "", kind: "unknown", confirmed: false};
  setProject(await invoke<ProjectView>("confirm_identification", {identity: opened.proposed}));
  viewer.setImage(opened.width, opened.height);
  await showStep(4, false);
  await wait(() => !panel.color.pending, "Mesure du fond");
  const button = () => panel.querySelector<HTMLButtonElement>("hp-action-button button")!;
  const sky = () => panel.querySelector<HTMLInputElement>("[data-color-sky]")!;
  ensure(panel.color.unresolved && panel.color.view?.canApply && panel.querySelector<HTMLButtonElement>('[data-color-method="gaia"]')?.disabled,
    "Filtre inconnu conservé, neutralisation disponible, Gaia indisponible");
  ensure(!button().disabled && button().textContent?.includes(t("steps.colorForm.neutraliseTheSkyBackground")),
    "Action disponible et nommée selon le traitement réel");
  ensure(!panel.querySelector(".filter-warning"), "Aucune demande bloquante de filtre");
  sky().click();
  await wait(() => !panel.color.pending, "Neutralisation désactivée");
  ensure(button().disabled, "Aucun équilibrage inventé sans neutralisation");
  sky().click();
  await wait(() => !panel.color.pending, "Neutralisation réactivée");
  ensure(!button().disabled, "Neutralisation de nouveau disponible");
  button().focus();
  ensure(document.activeElement === button(), "Action accessible au clavier");
  button().click();
  await wait(() => !busy && project?.history.some(e => e.step === 4 && e.action === "applied") === true, "Application");
  const entry = [...(project?.history ?? [])].reverse().find(e => e.step === 4);
  ensure(entry && native.history(entry).text.toLowerCase().includes(sessionLanguage === "fr" ? "fond du ciel" : "sky background"),
    "Historique de la neutralisation");
  const path = await join(folder, "Fond-sans-filtre.hellophotons");
  await invoke("save_project", {path, step: 4, workspace: workspace()});
  const [reopened] = await invoke<[ProjectView]>("open_project", {path});
  setProject(reopened);
  await showStep(4, false);
  await wait(() => !panel.color.pending, "Réouverture");
  ensure(panel.color.unresolved && panel.color.view?.canApply && panel.color.view.gains.every(v => v === 1),
    "Projet rouvert, filtre inconnu et gains inchangés conservés");
  return JSON.stringify({passed: true, language: sessionLanguage, checks, path});
}

async function autotestFilters(file: string, folder: string): Promise<string> {
  const checks: string[] = [];
  const ensure = (value: unknown, label: string) => { if (!value) throw Error(label); checks.push(label); };
  ensure(await openWith("open_image", { path: file }), "Image réelle ouverte");
  await showStep(1, false);
  ensure(project?.analysis && project.proposed, "Analyse et proposition présentes");
  const original = JSON.stringify(project!.analysis!.header);
  const xisf = /\.xisf$/i.test(file);
  const raw = xisf ? "ANTLIA_tri band" : "Antlia Tri-Band";
  const proposed = project!.proposed!.filterChoice;
  ensure(project!.analysis!.header.filter === raw && proposed?.raw === raw &&
    proposed.kind === "multiband" && !proposed.confirmed, "Nom Antlia ambigu conservé sans présumer du modèle");
  const first = "Antlia Triband RGB Ultra", second = first + " II";
  const details = panel.querySelector("[data-filter-details]")?.textContent;
  ensure(details?.includes(first + " · " + second), "Les deux générations Antlia sont proposées");
  const before = new Uint8Array(await invoke<ArrayBuffer>("render_view", {after:true,raw:true,x:0,y:0,w:project!.width,h:project!.height,outW:128,outH:96}));
  const button = (selector: string) => { const el=panel.querySelector<HTMLButtonElement>(selector); if (!el) throw Error("Bouton absent : "+selector); el.click(); };
  button("[data-filter-edit]");
  document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="manual"]')!.click();
  ensure(document.activeElement?.matches("[data-filter-name]"), "Focus dans le nom du filtre");
  const input = panel.querySelector<HTMLInputElement>("[data-filter-name]")!;
  input.value="Modification annulée";
  input.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}));
  ensure(!panel.querySelector("[data-filter-name]") && panel.textContent?.includes(raw), "Échap conserve le nom source");
  button("hp-action-button button");
  await wait(() => !!project?.identity && !busy, "Poursuite sans précision impossible");
  const ambiguous = await invoke<{filter:string}>("default_params", {step:4});
  ensure(!project!.identity!.filterChoice?.confirmed && ambiguous.filter === "multiband" &&
    (await invoke<{gains:number[]}>("color_view", {params:ambiguous})).gains.every(v => v === 1),
    "Poursuite sans choix possible, sans gains inventés ni attribution Hα/OIII");
  await showStep(1, false);
  button("[data-filter-edit]");
  document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="manual"]')!.click();
  const antlia = panel.querySelector<HTMLInputElement>("[data-filter-name]")!;
  antlia.value = second;
  antlia.dispatchEvent(new Event("input"));
  ensure(panel.querySelector<HTMLSelectElement>("[data-filter-kind]")?.value === "light-pollution" &&
    panel.querySelector(".filter-details b")?.textContent === second, "Fiche et catégorie du Triband RGB Ultra II");
  button("[data-filter-save]");
  button("hp-action-button button");
  await wait(() => project?.identity?.filterChoice?.name === second && !busy, "Choix Antlia non confirmé");
  const choice = project!.identity!.filterChoice!;
  ensure(choice.confirmed && choice.raw === raw && choice.kind === "light-pollution" &&
    project!.identity!.imageType === "osc", "Choix Antlia confirmé sans modifier le nom acquis");
  const path=await join(folder,"Filtre.hellophotons");
  await invoke("save_project",{path,step:1,workspace:workspace()});
  const [reopened]=await invoke<[ProjectView,number,Workspace]>("open_project",{path});
  ensure(JSON.stringify(reopened.identity?.filterChoice)===JSON.stringify(project!.identity!.filterChoice),"Choix du filtre restauré à la réouverture");
  ensure((await invoke<{filter:string}>("default_params", {step:4})).filter === "light-pollution",
    "Catégorie antipollution restaurée côté moteur");
  ensure(JSON.stringify(reopened.analysis!.header)===original,"En-tête source inchangé");
  const after=new Uint8Array(await invoke<ArrayBuffer>("render_view",{after:true,raw:true,x:0,y:0,w:reopened.width,h:reopened.height,outW:128,outH:96}));
  ensure(before.length===after.length&&before.every((v,i)=>v===after[i]),"Pixels affichés identiques après identification et réouverture");
  setProject(reopened);
  await showStep(1,false);
  button("[data-filter-edit]");
  document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="manual"]')!.click();
  panel.querySelector<HTMLInputElement>("[data-filter-name]")!.value="SVBONY SV220 7nm SII OIII";
  panel.querySelector<HTMLInputElement>("[data-filter-name]")!.dispatchEvent(new Event("input"));
  button("[data-filter-save]");
  button("hp-action-button button");
  await wait(()=>project?.identity?.filterChoice?.name === "SVBONY SV220 7nm SII OIII" && !busy,"Identification non confirmée");
  ensure(project!.identity!.filterChoice!.kind==="multiband", "SII/OIII ne devient pas Hα/OIII");
  const unknown=await invoke<{filter:string}>("default_params",{step:4});
  ensure(unknown.filter==="multiband", "Catégorie multibande conservée côté moteur");
  const unresolved=await invoke<{gains:number[];stars:unknown[]}>("color_view",{params:unknown});
  ensure(unresolved.gains.every(v => v === 1) && !unresolved.stars.length, "Sans méthode adaptée, aucun blanc stellaire inventé");
  await showStep(4, false);
  await wait(() => !panel.color.pending, "Mesure couleur non terminée");
  ensure(panel.color.unresolved && !panel.colorUsesGaia && panel.color.view?.gains.every(v => v === 1),
    "Aucune calibration automatique proposée dans le panneau Couleurs");
  await showStep(1, false);
  button("[data-filter-edit]");
  document.querySelector<HTMLButtonElement>('.filter-picker [data-picker="manual"]')!.click();
  panel.querySelector<HTMLInputElement>("[data-filter-name]")!.value="ZWO Duo-Band";
  panel.querySelector<HTMLInputElement>("[data-filter-name]")!.dispatchEvent(new Event("input"));
  const model = panel.querySelector<HTMLInputElement>("[data-filter-name]")!;
  const kind = panel.querySelector<HTMLSelectElement>("[data-filter-kind]")!;
  ensure(kind.value === "dual-band", "ZWO Duo-Band reconnu en cours de saisie");
  model.value = "SV220";
  model.dispatchEvent(new Event("input"));
  ensure(kind.value === "multiband", "Le nom ambigu ne reprend pas le choix bi-bande précédent");
  model.value = "ZWO Duo-Band";
  model.dispatchEvent(new Event("input"));
  button("[data-filter-save]");
  button("hp-action-button button");
  await wait(()=>project?.identity?.filterChoice?.kind==="dual-band"&&!busy,"Choix Hα/OIII non confirmé");
  ensure(project!.identity!.imageType==="biband","Choix Hα/OIII explicite transmis au type d’image");
  ensure((await invoke<{filter:string}>("default_params",{step:4})).filter==="dual-band","Choix confirmé transmis aux couleurs");
  await showStep(4, false);
  ensure(panel.color.params?.filter === "dual-band" && !panel.colorUsesGaia,
    "Retour aux couleurs avec la nouvelle catégorie et sans Gaia");
  await wait(() => !panel.color.pending, "Mesure bi-bande non terminée");
  const stacking = await stack.smokeFilters(file, folder);
  checks.push("Choix Antlia de première génération restauré depuis .hpstack, regroupement inchangé");
  return JSON.stringify({passed:true,file,path,proposed,choice,stacking,language:sessionLanguage,checks},null,2);
}

async function autotestStarNetSettings(path: string, mode: string): Promise<string> {
  const check = (condition: unknown, detail: string) => { if (!condition) throw Error(detail); };
  const root = externalDialog.querySelector(".starnet-settings")!;
  const control = <T extends HTMLElement = HTMLElement>(key: string) => root.querySelector<T>(`[data-star="${key}"]`)!;
  const wait = async (test: () => boolean, detail: string) => {
    const deadline = Date.now() + 30_000;
    while (!test()) {
      if (Date.now() > deadline) throw Error(detail);
      await new Promise(resolve => setTimeout(resolve, 25));
    }
  };
  const pathKey = "hp.starnetPath";
  const previous = localStorage.getItem(pathKey);
  await starNetSettings.refresh();
  localStorage.setItem(pathKey, path);
  try {
    settingsNavigation.select("tools");
    externalTools.show();
    await invoke("autotest_trace", { message: `StarNet · ${mode} · réglages ouverts` });
    await starNetSettings.refresh();
    await invoke("autotest_trace", { message: `StarNet · ${mode} · vérification terminée` });
    const status = control("status");
    const action = control<HTMLButtonElement>("open");
    check(!root.querySelector("details")!.open, "Les détails doivent s’ouvrir à la demande.");
    if (mode === "inspect" || mode === "accept" || mode === "download") {
      const initiallyMissing = mode === "download";
      check(!action.hidden && action.textContent === t("ui.starnet.activate"), status.textContent ?? "État d’activation absent.");
      check(status.textContent === t(initiallyMissing ? "ui.starnet.unverified" : "ui.starnet.pending"), status.textContent ?? "État vide.");
      action.click();
      if (initiallyMissing) {
        check(!control("recover").hidden && control("licence").hidden, "Licence affichée sans vérification.");
        control<HTMLButtonElement>("download").click();
        await wait(() => !control("licence").hidden, "Licence officielle non récupérée.");
      }
      check(!control("licence").hidden && action.hidden, "Le panneau doit remplacer l’action de la ligne.");
      const accept = control<HTMLButtonElement>("accept");
      const style = getComputedStyle(accept);
      check(!accept.disabled && accept.getClientRects().length > 0 &&
        style.backgroundColor !== "rgba(0, 0, 0, 0)" && style.backgroundColor !== style.color,
        "Bouton d’acceptation StarNet invisible ou désactivé.");
      const terms = control("text").textContent ?? "";
      check(terms.startsWith("STARNET2 SOFTWARE LICENSE AGREEMENT") && terms.length > 10_000, "Licence tronquée ou absente.");
      control("consent").querySelector<HTMLButtonElement>("[data-star-back]")!.click();
      check(!action.hidden && control("licence").hidden && !panel.starEngines.starnet, "Refus ignoré.");
      if (mode === "accept") {
        action.click();
        control<HTMLButtonElement>("accept").click();
        await wait(() => control("presentation").classList.contains("available") || !!control("feedback").textContent, "Aucun résultat après le clic d’accord.");
        check(control("presentation").classList.contains("available"), control("feedback").textContent || status.textContent || "Accord non restauré.");
        check(action.hidden && panel.starEngines.starnet, "Moteur non activé après accord.");
      }
    } else if (mode === "reopen") {
      check(action.hidden && panel.starEngines.starnet && !control("receipt").hidden, status.textContent ?? "Accord non relu.");
      root.querySelector("details")!.open = true;
      control<HTMLButtonElement>("reread").click();
      check(!control("licence").hidden && control("consent").hidden, "La relecture redemande un accord.");
    } else if (mode === "conflict") {
      check(!panel.starEngines.starnet && status.textContent === t("ui.starnet.unverified"), status.textContent ?? "État vide.");
      action.click();
      check(!control("recover").hidden && control("download").hidden && !control("restore-program").hidden, "Une licence contradictoire ne doit pas être remplacée silencieusement.");
    } else {
      throw Error(`Mode de contrôle StarNet inconnu (${mode}).`);
    }
    return JSON.stringify({ passed: true, mode, language: sessionLanguage, status: status.textContent, available: panel.starEngines.starnet });
  } finally {
    if (previous === null) localStorage.removeItem(pathKey);
    else localStorage.setItem(pathKey, previous);
    externalDialog.close();
  }
}

// Lancement automatique (variable d'environnement HP_AUTOTEST) : utile pour les mesures sans clic.
function restoreTestRecents(recent: string | null): void {
  if (recent === null) localStorage.removeItem("hp.recentProjects");
  else localStorage.setItem("hp.recentProjects", recent);
}

void invoke<{ planetary_series:boolean;planetary_finish:boolean;planetary_balance:boolean;planetary_live:boolean;planetary_stack:boolean;planetary:boolean;versions:boolean;security:boolean;version_notice?:string;file?: string;association:boolean;ghs:boolean;sliders:boolean;sliders_stop?:number;contract:boolean;walkthrough:boolean;stars:boolean;starnet_settings?:string;gaia:boolean;graxpert:boolean;filters?:string;dust:boolean;reference:boolean;frames:boolean;stacking:boolean;gain:boolean;review:boolean;separate:boolean;auto:boolean;solve:boolean;folder:string } | null>("autotest_config").then(async (cfg) => {
  // Seul le lancement explicite avec HP_AUTOTEST autorise ce traitement réel.
  if (cfg) {
    $("auto").hidden = false;
    $("auto").addEventListener("click", () => void autotest().catch(error => setNote(errorText(error))));
  } else {
    // Une seule indication par rafale, y compris si l’affichage de la note échoue.
    let nextNotice = 0;
    const unexpected = () => {
      if (Date.now() < nextNotice) return;
      nextNotice = Date.now() + 5000;
      setNote(t("ui.appMenu.unexpectedError"));
    };
    window.addEventListener("error", unexpected);
    window.addEventListener("unhandledrejection", unexpected);
  }
  if (cfg?.security) {
    try { await invoke("finish_autotest", {report:await (await import("./security-contract.ts")).securityContract(cfg.file),passed:true}); }
    catch(error) { await invoke("finish_autotest", {report:JSON.stringify({passed:false,error:errorText(error)}),passed:false}); }
    return;
  }
  if ((cfg?.planetary_series || cfg?.planetary_finish || cfg?.planetary || cfg?.planetary_stack || cfg?.planetary_live || cfg?.planetary_balance) && cfg.file) {
    try {
      await initialStep;
      const { inspectCapture } = await import("./ui/planetary/autotest");
      const report = cfg.planetary_series
        ? await (await import("./ui/planetary/series-autotest")).checkSeries(planetary,cfg.file,cfg.folder)
        : cfg.planetary_finish
        ? await (await import("./ui/planetary/finish-autotest")).checkFinish(planetary,cfg.file,cfg.folder,openProject)
        : cfg.planetary_live
        ? await (await import("./ui/planetary/autotest")).checkLive(planetary,cfg.file)
        : cfg.planetary_balance
        ? await (await import("./ui/planetary/stack-autotest")).checkBalance(planetary,cfg.file,cfg.folder)
        : cfg.planetary_stack
        ? await (await import("./ui/planetary/stack-autotest")).checkStack(cfg.file)
        : await inspectCapture(planetary, cfg.file);
      await invoke("finish_autotest", {report: JSON.stringify(report), passed: true});
    } catch (error) {
      await invoke("finish_autotest", {report: JSON.stringify({passed:false, error:String(error)}), passed:false});
    }
    return;
  }
  if (cfg?.starnet_settings && cfg.file) {
    try { await invoke("finish_autotest", {report: await autotestStarNetSettings(cfg.file, cfg.starnet_settings), passed: true}); }
    catch (error) { await invoke("finish_autotest", {report: JSON.stringify({passed: false, error: errorText(error)}), passed: false}); }
    return;
  }
  await Promise.all([initialStep,filtersReady]);
  if (!cfg || cfg.association) {
    await receiveDocuments(!!cfg);
    return;
  }
  await startupTools;
  if (cfg.filters?.startsWith("stack-calibration") && cfg.file) {
    try {
      const report = await stack.smokeCalibration(cfg.file, cfg.folder, cfg.filters.endsWith("-view"));
      if (!cfg.filters.endsWith("-view")) await invoke("finish_autotest", {report:JSON.stringify(report),passed:true});
    } catch(error) {
      await invoke("finish_autotest", {report:JSON.stringify({passed:false,error:errorText(error),stack:error instanceof Error?error.stack:null}),passed:false});
    }
    return;
  }
  if (cfg.versions && cfg.file) {
    try { await invoke("finish_autotest",{report:await autotestProjectVersions(cfg.file,cfg.folder),passed:true}); }
    catch(error) { await invoke("finish_autotest",{report:JSON.stringify({passed:false,error:errorText(error),stack:error instanceof Error?error.stack:undefined}),passed:false}); }
    return;
  }
  if (cfg.version_notice && cfg.file) {
    try { await invoke("finish_autotest", { report: await autotestVersionNotice(cfg.file, cfg.version_notice), passed: true }); }
    catch (error) { await invoke("finish_autotest", { report: JSON.stringify({ passed: false, error: errorText(error) }), passed: false }); }
    return;
  }
  if ((cfg.ghs || cfg.sliders) && cfg.file) {
    try { await invoke("finish_autotest", {report:cfg.sliders ? await autotestSliders(cfg.file, cfg.sliders_stop) : await autotestGhs(cfg.file),passed:true}); }
    catch (error) { await invoke("finish_autotest", {report:JSON.stringify({passed:false,error:errorText(error),stack:error instanceof Error?error.stack:null}),passed:false}); }
    return;
  }
  if (cfg.filters && cfg.file) {
    try {
      const report=cfg.filters==="scan-progress" ? JSON.stringify(await stack.smokeScan(cfg.file, cfg.folder))
        :cfg.filters==="scan-library" ? JSON.stringify(await stack.smokeLibraryScan(cfg.file))
        :cfg.filters==="edit-color" ? await autotestColorFilter(cfg.file, cfg.folder)
        :cfg.filters==="sky-only" ? await autotestUnknownFilter(cfg.file, cfg.folder)
        :cfg.filters==="optical" ? await autotestOpticalSetup(cfg.file)
        :cfg.filters.startsWith("project-")
        ?await autotestFilterProject(cfg.file,cfg.folder,cfg.filters)
        :cfg.filters.startsWith("library-")
        ?await autotestLibrary(cfg.file,cfg.folder,cfg.filters==="library-create")
        :await autotestFilters(cfg.file,cfg.folder);
      await invoke("finish_autotest",{report,passed:true});
    }
    catch (error) { await invoke("finish_autotest", {report:JSON.stringify({passed:false,error:errorText(error),stack:error instanceof Error?error.stack:null}),passed:false}); }
    return;
  }
  if (cfg.stacking && cfg.file) {
    try {
      if (cfg.gain) {
        const result = await stack.smokeDarkGain(cfg.file, cfg.folder);
        await invoke("finish_autotest", { report: JSON.stringify({ passed: true, ...result }), passed: true });
        return;
      }
      const result = await stack.smoke(cfg.file,cfg.folder,cfg.separate,cfg.auto,cfg.review);
      if (current!==1 || !project?.analysis || project.width!==result.bounds.width || project.height!==result.bounds.height) throw Error("Analyse absente ou dimensions incorrectes.");
      if (project.stretched || project.channels !== result.bounds.channels ||
          project.analysis.header.frames !== result.poses || project.analysis.header.totalS === null ||
          Math.abs(project.analysis.header.totalS - result.seconds) > 1e-6 ||
          $("stack-origin").hidden || $("welcome").hidden === false)
        throw Error("Les données du bilan ne correspondent pas au traitement affiché.");
      if (cfg.solve && !project.sky) throw Error("Résolution locale absente. " + panel.querySelector(".err")?.textContent);
      const path=await join(cfg.folder,"Traitement.hellophotons");
      const view=workspace();
      await invoke("save_project",{path,step:1,workspace:view});
      const [reopened,step,saved]=await invoke<[ProjectView,number,Workspace]>("open_project",{path});
      if(step!==1 || !reopened.analysis || saved.stackOrigin?.hash!==result.hash || saved.stackOrigin?.project!==result.path ||
          reopened.stretched || reopened.analysis.header.frames!==result.poses || reopened.analysis.header.totalS!==project.analysis.header.totalS)throw Error("Traitement indépendant non restauré");
      await invoke("finish_autotest",{report:JSON.stringify({passed:true,...result,pathPost:path,step,sky:reopened.sky,analysis:reopened.analysis}),passed:true});
    } catch (error) {
      await invoke("finish_autotest",{report:JSON.stringify({passed:false,error:errorText(error)}),passed:false});
    }
    return;
  }
  if (cfg.file && (cfg.dust || cfg.contract && /\.fits?$/i.test(cfg.file))) {
    const recent = localStorage.getItem("hp.recentProjects");
    try {
      const result = cfg.dust ? await autotestDust(cfg.file, cfg.folder, cfg.reference)
        : cfg.walkthrough ? await autotestWalkthrough(cfg.file, cfg.folder) : await autotestOptics(cfg.file,cfg.folder);
      if (cfg.walkthrough || cfg.dust) restoreTestRecents(recent);
      await invoke("finish_autotest",{report:result,passed:true});
    } catch (error) {
      if (cfg.walkthrough || cfg.dust) restoreTestRecents(recent);
      const detail = error instanceof Error ? error.stack : JSON.stringify(error);
      await invoke("finish_autotest",{report:JSON.stringify({passed:false,error:errorText(error),detail}),passed:false});
    }
    return;
  }
  if (cfg.file && (cfg.file.toLowerCase().endsWith(".hellophotons") || cfg.graxpert && /\.(json|fits?)$/i.test(cfg.file))) {
    try {
      const recent=localStorage.getItem("hp.recentProjects");
      let result:string;
      try{
        if(cfg.contract)await autotestDraftContract(cfg.file,cfg.folder);
        result=cfg.graxpert ? await autotestGraXpert(cfg.file, cfg.folder) : cfg.frames ? await autotestStepFrames(cfg.file) : cfg.gaia ? await autotestGaia(cfg.file, cfg.folder) : cfg.stars ? await autotestStarFinish(cfg.file,cfg.folder) : await autotestProject(cfg.file);
      }finally{
        if(recent===null)localStorage.removeItem("hp.recentProjects");else localStorage.setItem("hp.recentProjects",recent);
      }
      await invoke("finish_autotest", { report: result, passed: true });
    } catch (error) {
      await invoke("finish_autotest", { report: JSON.stringify({ passed: false, error: errorText(error) }), passed: false });
    }
    return;
  }
  await autotest(cfg.file);
  await invoke("finish_autotest", { report: report() });
}, error => setNote(errorText(error)));

// La copie est prise en charge par le menu natif, même pendant un calcul.
void listen<boolean>("diagnostics-copied", ({ payload }) => {
  setNote(payload ? t("ui.appMenu.diagnosticCopied") : t("ui.appMenu.diagnosticCopyFailed"), payload);
}).catch(error => setNote(t("ui.app.couldNotCreateTheApplicationMenu", { detail: errorText(error) })));

// Les actions de la barre système réutilisent les mêmes contrôles que l’interface.
void installAppMenu({
  open: () => void openFile(),
  stack: showStacking,
  planetary: showPlanetary,
  series: () => void planetary.series(),
  saveImage: () => void saveFile(),
  saveProject: requestSave,
  quit: () => void requestClose(),
  openProject: path => void chooseProject(path),
  recoverProject: () => void recoverProject(),
  redo: () => { if (project?.canRedo) void restoreHistory(); },
  settings: () => { updateNamePreview(); settingsNavigation.select("general"); externalTools.show(); void starNetSettings.refresh(); },
  help: showHelp,
  about: () => { settingsNavigation.select("about"); externalTools.show(); },
  available: () => !busy && !document.querySelector("dialog[open]"),
  // Les Réglages concernent aussi l’empilement : ils s’ouvrent par-dessus, sauf pendant un calcul.
  settingsAvailable: () => !busy && !stack.working && !document.querySelector("dialog[open]:not(#stacking)"),
}).then(menu => {
  appMenu = menu;
  refreshAppMenu();
}).catch(error => setNote(t("ui.app.couldNotCreateTheApplicationMenu", { detail: errorText(error) })));
