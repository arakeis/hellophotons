import { bindDivider, divider, position } from "./ui/comparison";
import { installRecipeViewer } from "./ui/recipe-viewer";
import { Stacking } from "./ui/stacking";
import type { Origin } from "./ui/stack-model";
import { installNaming, suggestedStem } from "./ui/project-name";
import { listen } from "@tauri-apps/api/event";
import { appliedColor, colorLabels } from "./ui/color-method";
import { variantPlan } from "./ui/variant-plan";
import { askDraftNavigation } from "./ui/draft-navigation";
// HelloPhotons : le chef d'orchestre de l'interface.
// Il relie les composants (tuiles, panneau d'étape, historique, visionneuse) aux commandes du moteur.
// Parallèle PHP : le contrôleur frontal qui reçoit les clics et appelle les services.

import { Channel, invoke } from "@tauri-apps/api/core";
import { completedTransition, stepNumber } from "./ui/step-navigation";
import { installAppMenu, type AppMenu } from "./ui/app-menu";
import { getVersion } from "@tauri-apps/api/app";
import { dirname, join } from "@tauri-apps/api/path";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm as confirmDialog, open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { FrameMeter, Series, fmt } from "./metrics";
import type { Identity, Opened, ProjectView, StepView } from "./types";
import "./ui/action-button";
import type { History } from "./ui/history";
import "./ui/history";
import type { BoostParams, BoostPreparation } from "./ui/boost-form";
import { ReferenceOverlay, type ColorView } from "./ui/color-form";
import { CropOverlay } from "./ui/crop-overlay";
import { DetailLoupe } from "./ui/detail-loupe";
import type { NoiseParams, NoisePreparation, NoiseWarning } from "./ui/noise-form";
import { ExternalTools } from "./ui/external-tools";
import type { Frame } from "./ui/crop-form";
import type { GradientTab, GradientView, SkyPoint, SkyTool } from "./ui/gradient-form";
import type { CornerGaps } from "./ui/graxpert-gradient";
import { GradientOverlay } from "./ui/gradient-overlay";
import { ViewTabs } from "./ui/view-tabs";
import { installSprite } from "./ui/icons";
import type { ExportOptions, ExportWorkspace } from "./ui/export-form";
import { FinishLabels, type FinishLabel } from "./ui/finish-labels";
import { nextPendingStep, stepOrder, type PanelEvent, type SharpPreparation, type StepPanel } from "./ui/step-panel";
import "./ui/welcome";
import { closeFiche, initWiki } from "./wiki/ui";
import type { StepTile } from "./ui/step-tile";
import "./ui/step-tile";
import { Viewer, type Rect, type Side, type ViewPosition } from "./viewer";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
installSprite();
installRecipeViewer(() => !!project);
let appMenu: AppMenu | undefined;

const viewer = new Viewer($<HTMLCanvasElement>("view"));
const displayMode = $("display-mode");
if (viewer.mode !== "webgl2") {
  displayMode.hidden = false;
  displayMode.textContent = viewer.mode === "canvas2d"
    ? "Mode d’affichage de secours actif"
    : "Affichage de l’image indisponible sur cet appareil";
}
const cropOverlay = new CropOverlay($("img"));
const finishLabels = new FinishLabels($("img"));
const gradientOverlay = new GradientOverlay($("view-panel"));
const gradientTabs = new ViewTabs<GradientTab>([
  ["image", "Image"], ["model", "Gradient retiré"], ["sky", "Ciel détecté"],
], $("view-panel"), "Vues du gradient");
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
  ["image", "Image"], ["stars", "Étoiles de référence"],
], $("view-panel"), "Vues des couleurs", "color");
$("view-controls").prepend(colorTabs.element);
const referenceOverlay = new ReferenceOverlay($("view-panel"), $("view-controls"), viewer.canvas);
const boostBadge = document.createElement("p");
boostBadge.className = "gradient-legend";
boostBadge.textContent = "Aperçu des réglages";
boostBadge.hidden = true;
$("view-controls").append(boostBadge);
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
let gaiaPreview = false;
let finishPreview = false;
let finishPreviewRequest = 0;
let finishPreviewTimer: number | undefined;
let pendingFinishPreview: ExportOptions | undefined;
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
let savedProjectState = "";
let revisionVariantProtected=false;
let lastRecoveryState = "";
let allowClose = false;

let current = 1; // étape affichée à droite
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
const BLANK: StepView[] = [
  ["load", "Charger et identifier", "Valider l'identification", "Ouvre ton image empilée. L'appli l'analyse et te propose ce qu'elle a reconnu."],
  ["crop", "Recadrer", "", ""],
  ["grad", "Retirer le gradient", "", ""],
  ["color", "Couleurs", "", ""],
  ["sharp", "Netteté", "", ""],
  ["noise", "Réduire le bruit", "", ""],
  ["stretch", "Étirer", "", ""],
  ["stars", "Séparer les étoiles", "", ""],
  ["boost", "Sublimer l'objet", "", ""],
  ["export", "Finaliser et exporter", "", ""],
].map(([key, name, action, lead], i) => ({
  number: i + 1,
  key,
  name,
  action,
  lead,
  phase: i < 6 ? 1 : 2,
  optional: [5, 6, 8].includes(i + 1),
  skippable: i > 0 && i < 9,
  state: "todo",
  adjustable: false,
  advice: { level: "unavailable", title: "", sentence: "" },
}));

const steps = () => project?.steps ?? BLANK;

// ---------- Affichage de l'image ----------

/** Taille maximale de la couche de base (plus grand côté, en pixels). */
const BASE_SIDE = viewer.mode === "canvas2d" ? 1280 : 2048;

/** Lire un résultat antérieur ne restaure jamais le curseur de l’historique. */
function recordedStep() {
  const step = project?.steps.find(s => s.number === current);
  return step && step.state !== "todo" && !step.adjustable && current !== 10 ? step : null;
}

function displayedStretch() {
  if (current === 6 && project?.noiseReplaysLater) return false;
  return recordedStep()?.frame?.stretched ?? project?.stretched;
}

/** Demande à Rust les pixels d'une zone, et les envoie à la carte graphique. */
async function fetchLayer(side: Side, kind: "base" | "detail", rect: Rect, outW: number, outH: number) {
  if (viewer.mode === "unavailable") return;
  const generation = renderGeneration;
  const detail = detailGen;
  const saved = recordedStep();
  const buf = await invoke<ArrayBuffer>("render_view", {
    recordedStep: saved?.frame ? current : null,
    after: side === "after", raw, gradientSky: gradientTab === "sky", displayPreview: current === 7 || sourceMode,
    integratedColorPreview: current===4 && !panel.colorUsesGaia && panel.color.view?.canApply && !panel.color.pending && panel.pendingChanges ? panel.color.params : null,
    colorReferences: current === 4 && colorTab === "stars",
    gradientPreview: manualGradientPreview() && !panel.gradient.pending ? panel.gradient.params : null,
    stretchComparison: viewer.split !== null ? stretchComparison() : null,
    boostPreview: boostPreview(),
    boostMask: current===9 ? panel.boost.mask : null,
    boostStars: current===9 && project?.hasStarLayers ? panel.starMix : null,
    finishPreview, gaiaPreview, starPreview:current===8 && starPreview?panel.starEngine:null, starLayer: current === 8 && (project?.hasStarLayers || starPreview) ? panel.starLayer : null,
    opticsOptions: panel.opticsOptions, nativeOptics: panel.nativeOptics,
    nxtPreview: nxtPreviewIntensity, opticsPreview, sharpPreview: opticsPreview && current === 5 ? panel.bxtSettings : null, graxpertGradientPreview, graxpertNoisePreview: panel.noise.params?.engine === "graxpert",
    noiseComparison: noiseComparison(),
    greenPreview: greenDraft ?? (viewer.split !== null ? greenComparison() : null),
    ...rect, outW, outH,
  });
  if (generation !== renderGeneration || (kind === "detail" && detail !== detailGen)) return;
  viewer.upload(side, kind, rect, outW, outH, new Uint8Array(buf));
}

const sides = (): Side[] => (viewer.split === null ? ["after"] : ["before", "after"]);

async function fetchBase() {
  if (!project) return;
  // La taille affichée : celle de l'image courante, ou de l'image d'avant quand on ajuste un recadrage.
  const [W, H] = [viewer.imgW, viewer.imgH];
  const k = Math.min(1, (boostPreview() ? 896 : BASE_SIDE) / Math.max(W, H));
  const full = { x: 0, y: 0, w: W, h: H };
  const [w, h] = [Math.max(1, Math.round(W * k)), Math.max(1, Math.round(H * k))];
  await Promise.all((["before", "after"] as Side[]).map((s) => fetchLayer(s, "base", full, w, h)));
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
  detailTimer = window.setTimeout(fetchDetail, 120);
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
    });
    $(`ph${phase}`).classList.toggle("cur", (stepOrder(current) <= 6 ? 1 : 2) === phase);
  }
  history.project = project;
}

async function showStep(n: number, previewStretch = true) {
  const wasRecorded = !!recordedStep() || (current === 6 && project?.noiseReplaysLater);
  panel.leaveStep();
  const selection = ++stepSelection;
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
  const leavingStretch = current === 7 && n !== 7 && !!project;
  if (leavingStretch) {
    await invoke("clear_preview").catch(() => null);
  }
  if (selection !== stepSelection) return;
  current = n;
  renderSteps();
  updateGreenSuggestion();
  const s = steps().find(step => step.number === n);
  if (!s) return;
  const saved = recordedStep();
  if (isPendingOpticsStep(s)) setCompare(false, false);
  let params: Record<string, unknown> | null = null;
  if (!saved && project && s.number !== 1 && s.number !== 12 && s.advice.level !== "unavailable") {
    params = await invoke<Record<string, unknown>>("default_params", { step: n }).catch(() => null);
  }
  if (selection !== stepSelection) return;
  const sourceKey=project && (!saved || n===1)?await invoke<string>("draft_source_key",{step:n}).catch(()=>""):"";
  if(selection!==stepSelection)return;
  panel.show(project, s, params, previewStretch,sourceKey);
  if(n===7){greenDraft=panel.greenComparisonDraft;updateGreenSuggestion();}
  if (!canCompare()) setCompare(false, false);
  renderPreviewBadge();
  await syncCrop();
  if (selection !== stepSelection) return;
  if (project && !sourceMode) {
    const { width, height } = saved?.frame ?? project;
    if (viewer.imgW !== width || viewer.imgH !== height) viewer.setImage(width, height);
    $("file").textContent = `${project.name} · ${width} × ${height} px`;
  }
  if (viewer.split !== null) renderCompareLabels();
  if (saved || wasRecorded || leavingStretch || viewer.split !== null || (n === 6 && project?.noiseReplaysLater)
      || wasOpticsPreview || wasNxtPreview || wasSky || wasGreen || wasStars || wasBoost || (wasColor !== (n === 4) && !project?.lastColor && project)) await refreshImage();
  if (saved || selection !== stepSelection) return;
  if (n === 5 && panel.sharpParams && project && selection === stepSelection) {
    syncSharpLoupe();
    if (panel.bxtSettings) void restoreOpticsPreview();
    void invoke<SharpPreparation>("prepare_sharp").then(data => {
      if (selection !== stepSelection || current !== 5) return;
      panel.sharp = data;
      panel.refreshAnalysis();
      syncSharpLoupe();
    }).catch(error => {
      if (selection === stepSelection) panel.error = `Mesure de la netteté indisponible : ${error}`;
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
        setNote(`Impossible de préparer les réglages proposés et l’histogramme : ${error}`);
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
}

function updateColorViews() {
  const view = panel.color.view;
  const stars = panel.color.pending ? [] : view?.stars ?? [];
  const visible = current === 4 && !!project && (!!panel.color.params || project.lastColor);
  colorTabs.show(visible, colorTab, stars.length ? [] : ["stars"]);
  referenceOverlay.show(visible && colorTab === "stars" ? stars : [], view?.gaiaColors);
  $<HTMLButtonElement>("compare").disabled = sourceMode || colorTab === "stars" || !canCompare();
}

async function selectColorTab(tab: ColorTab) {
  if (current !== 4 || tab === colorTab) return;
  colorTab = tab;
  if (tab === "stars") setCompare(false, false);
  updateColorViews();
  await reloadCompareLayers();
}

colorTabs.onSelect = (tab) => { void selectColorTab(tab).catch((e) => setNote(String(e))); };

async function measureColors(applied: boolean) {
  const id = ++colorRequest;
  try {
    const view = await invoke<ColorView>("color_view", { params: applied ? null : panel.color.params });
    if (id !== colorRequest || current !== 4) return;
    panel.color.view = view;
  } catch (e) {
    if (id !== colorRequest || current !== 4) return;
    panel.color.view = null;
    panel.error = `Impossible d’analyser les couleurs : ${e}`;
  }
  panel.color.pending = false;
  panel.refreshAnalysis();
  updateColorViews();
  renderPreviewBadge();
  if (viewer.split !== null) renderCompareLabels();
  await reloadCompareLayers();
}


function manualGradientPreview(): boolean {
  const view = panel.gradient.view;
  return current === 3 && !panel.graxpertGradient && gradientTab === "image" && !!view
    && view.analysis.degree !== null && (steps()[2].state !== "done" || panel.gradient.dirty);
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
  const previewing = manualGradientPreview();
  updateGreenSuggestion();
  gradientLegend.hidden = !visible || (gradientTab === "image" && !previewing);
  gradientLegend.textContent = gradientTab === "sky"
    ? params?.mode === "manual" ? "Bleu · références manuelles   Hachures · zones exclues"
      : !view ? "Recherche des zones de ciel…"
      : view.analysis.degree === null
        ? `Cercles gris clair · ${view.analysis.samples.filter(sample => sample.accepted).length} zones candidates   Hachures · zones exclues`
        : "Vert · mesures retenues   Hachures · zones exclues"
    : previewing ? "Aperçu de la correction · réglages manuels"
    : `${panel.gradient.dirty || steps()[2].state !== "done" ? "Aperçu · " : ""}Gris neutre · aucune correction   Plus clair · lumière retirée`;
  renderPreviewBadge();
  $<HTMLButtonElement>("compare").disabled = sourceMode || gradientTab !== "image" || previewing || !canCompare();
}

async function selectGradientTab(tab: GradientTab) {
  if (tab === gradientTab || current !== 3) return;
  const refresh = tab !== "model";
  gradientTab = tab;
  if (tab !== "image" || manualGradientPreview()) setCompare(false);
  if (refresh) {
    renderGeneration++;
    viewer.drop("after", "detail");
  }
  updateGradientViews();
  if (refresh) await refreshImage();
}

gradientTabs.onSelect = (tab) => { void selectGradientTab(tab).catch((e) => setNote(String(e))); };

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
    panel.error = `Impossible de mesurer le ciel : ${e}`;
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
    if (manualGradientPreview()) setCompare(false);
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
  const v = panel.cropView;
  if (v?.adjusting && !sourceMode) {
    const [w, h] = await invoke<[number, number]>("show_source", { step: 2 });
    sourceMode = true;
    viewer.setImage(w, h);
    await refreshImage();
  } else if (!v?.adjusting && sourceMode) {
    await invoke("clear_preview").catch(() => null);
    sourceMode = false;
    if (project) viewer.setImage(project.width, project.height);
    await refreshImage();
  }
  // Pendant l'ajustement du cadre, il n'y a rien à comparer : l'écran montre l'image d'avant.
  $<HTMLButtonElement>("compare").disabled = sourceMode || !canCompare();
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
  if (warning && number === 6) panel.noise.showWarning(panel, warning);
  if (!transition?.automatic) return;
  const dialog = $<HTMLDialogElement>("step-transition");
  if (document.querySelector("dialog[open]")) return;
  $("transition-title").textContent = `Passage à l’étape ${stepNumber(transition.next.number)} · ${transition.next.name}`;
  $("transition-description").textContent = "Passage automatique dans 2 secondes.";
  $("transition-result-label").textContent = transition.completed.state === "skipped" ? "Étape passée" : "Identification validée";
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
  project = p;
  // Le recadrage change la taille de l'image : la visionneuse repart de l'image entière.
  if (!sourceMode && (viewer.imgW !== p.width || viewer.imgH !== p.height)) viewer.setImage(p.width, p.height);
  if (p.stretched) raw = false;
  renderPreviewBadge();
  renderCompareLabels();
  updateGreenSuggestion();
  $("file").textContent = `${p.name} · ${p.width} × ${p.height} px`;
  refreshAppMenu();
  $("welcome").hidden = true;
  closeFiche();
  const cmp = $<HTMLButtonElement>("compare");
  cmp.disabled = !canCompare();
  if (!canCompare()) setCompare(false);
  void invoke<string>("recipe_json", { includePreviews: false }).then((j) => { if (p === project) $("recipe").textContent = j; });
}

/** Le badge « Prévisualisation » : visible tant que l'image est linéaire. */
function renderPreviewBadge() {
  const step=steps().find(s=>s.number===current);
  const draft=panel.pendingChanges;
  const nativeLoupe=current===5 && !panel.bxtSettings || current===6 && panel.noise.params?.engine==="integrated";
  const ready=greenDraft!==null || opticsPreview || graxpertGradientPreview || gaiaPreview || starPreview || current===6 && panel.noise.previewReady || nativeLoupe || current===7 && !!panel.stretchComparisonDraft || !!boostPreview() || manualGradientPreview() || current===4 && !panel.colorUsesGaia && panel.color.view?.canApply;
  const engine=current===11?panel.opticsName:current===5 && panel.bxtSettings?"BlurXTerminator":current===3 && panel.graxpertGradient?"GraXpert":current===4 && panel.colorUsesGaia?"Gaia DR3":current===6?panel.noise.engineName:current===8?(panel.starEngine==="sxt"?"StarXTerminator":"StarNet"):"HelloPhotons";
  const settings=current===5?(panel.bxtSettings?`Étoiles ${panel.bxtSettings.stars} % · détails ${panel.bxtSettings.details} %`:`Force ${panel.sharpParams?.strength??50} %`):current===6?`Intensité ${panel.noise.params?.intensity??0} %`:current===9?`Contraste ${panel.boost.params?.contrast??0} %`:"";
  panel.setProcessingStatus(current===10?"Aperçu de l’image à exporter":draft?(ready?`Aperçu · ${engine}`:`Réglages proposés · ${engine}`):step?.state==="done"?"Résultat appliqué":"Image conservée",[settings,draft?(nativeLoupe?"Aperçu dans la loupe ; la grande image conserve le résultat appliqué.":ready?"Compare et ajuste avant d’appliquer.":"Le calcul long démarre avec Prévisualiser."):step?.state==="done"?"La coche verte indique l’application du traitement.":""].filter(Boolean).join(" · "));

  boostBadge.hidden = !graxpertGradientPreview && !opticsPreview && boostPreview() === null && nxtPreviewIntensity === null && !(current === 6 && panel.noise.previewReady);
  boostBadge.textContent = graxpertGradientPreview ? "Aperçu GraXpert" : opticsPreview ? `Aperçu ${panel.opticsName}` : nxtPreviewIntensity === null && !(current === 6 && panel.noise.previewReady) ? "Aperçu des réglages" : `Aperçu ${panel.noise.engineName}`;
  const saved = recordedStep();
  if (saved) {
    boostBadge.hidden = !!saved.frame;
    boostBadge.textContent = "Aperçu indisponible · dernier résultat affiché";
    const line = project?.history.slice().reverse().find(entry => entry.step === current);
    panel.setProcessingStatus(saved.state === "skipped" ? "Étape passée" : "Résultat enregistré", line?.label ?? "");
  }
  const b = $("preview");
  b.hidden = !project || displayedStretch() === true || gradientTab === "model" || (viewer.split !== null && stretchComparison() !== null);
  b.setAttribute("aria-pressed", String(!raw));
  $("pvTitle").textContent = raw ? "Image réelle (linéaire)" : "Affichage éclairci";
  $("pvSub").textContent = raw
    ? "Presque noire : c'est normal avant l'étape 7. Clique pour revenir à la prévisualisation."
    : "Stretching à l’écran uniquement. Clique pour voir l’image linéaire.";
}

function noiseComparison() {
  const params = panel.noise.params;
  return current === 6 && (viewer.split !== null || panel.noise.previewReady || project?.noiseReplaysLater && !panel.noise.dirty) && params
    ? { params, applied: project?.steps[5]?.adjustable === true && !panel.noise.dirty }
    : null;
}

function stretchComparison() {
  if (recordedStep()) return null;
  if (boostPreview() || opticsPreview || nxtPreviewIntensity !== null || noiseComparison()) return null;
  const draft = current === 7 ? panel.stretchComparisonDraft : null;
  if (draft) return { custom: draft.custom === true, draft };
  const custom = project?.stretchResultCustom;
  return typeof custom === "boolean" ? { custom, draft: null } : null;
}

function canCompare(): boolean {
  if (current === 8 && panel.starLayer === "original") return false;
  const saved = recordedStep();
  if (saved) return saved.frame?.canCompare === true;
  if (isPendingOpticsStep()) return opticsPreview;
  if (current === 5 && panel.sharpParams && (panel.sharpDirty || !project?.steps[4]?.adjustable)) return opticsPreview;
  return manualGradientPreview() || starPreview || current===4 && !panel.colorUsesGaia && panel.color.view?.canApply===true && panel.pendingChanges || gaiaPreview || graxpertGradientPreview || opticsPreview || (current === 6 && !!panel.noise.params) || nxtPreviewIntensity !== null || project?.canCompare === true || stretchComparison() !== null || (current === 9 && !!panel.boost.params);
}

function isPendingOpticsStep(step = steps().find(item => item.number === 11)): boolean {
  return current === 11 && step?.number === 11 && step.state === "todo" && step.advice.level === "available";
}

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
  boostBadge.hidden = true;
  return active;
}

function scheduleBoostPreview() {
  renderGeneration++;
  boostRevision++;
  viewer.drop("after", "detail");
  if (viewer.split !== null) viewer.drop("before", "detail");
  renderPreviewBadge();
  if(panel.boost.mask!==null){boostBadge.hidden=false;boostBadge.textContent="Diagnostic · non exporté";}
  $<HTMLButtonElement>("compare").disabled = false;
  renderCompareLabels();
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
    if (revision === boostRevision) scheduleDetail();
  } catch (e) {
    if (revision === boostRevision) setNote(`Impossible d’afficher l’aperçu : ${e}`);
  } finally {
    boostPainting = false;
    if (current===9 && revision !== boostRevision && !boostFrame) {
      boostFrame = requestAnimationFrame(() => { void paintBoostPreview(); });
    }
  }
}

function greenComparison(): number | null {
  if (current !== 7) return null;
  return greenDraft ?? (compareGreenResult ? project?.greenIntensity ?? null : null);
}

function clearGreenPreview() {
  clearTimeout(greenTimer);
  greenDraft = null;
  compareGreenResult = false;
}

function updateGreenSuggestion() {
  $("green-suggestion").hidden = !project?.greenSuggested || greenDraft !== null
    || gradientTab !== "image";
}

$("green-suggestion").addEventListener("click", async () => {
  if (busy) return;
  await showStep(7, false);
  panel.openGreenCorrection();
});

function renderCompareLabels() {
  const comparison = stretchComparison();
  const left = $("lblBefore");
  const right = $("lblAfter");
  const saved = recordedStep();
  if (saved) {
    left.hidden = right.hidden = !canCompare();
    left.textContent = `Avant · ${saved.name}`;
    right.textContent = `Après · ${saved.name}`;
    return;
  }
  const green = greenComparison() !== null;
  const integratedPreview = current === 4 && !panel.colorUsesGaia && !!panel.color.view?.canApply
    && !panel.color.pending && panel.pendingChanges;
  const colors = (project?.lastColor === true || integratedPreview) && comparison === null;
  const preview = boostPreview();
  const finish = preview !== null || project?.lastBoost === true;
  const noiseDraft = noiseComparison();
  const noise = !project?.noiseReplaysLater && project?.steps[5]?.adjustable === true;
  left.hidden = right.hidden = !gaiaPreview && !graxpertGradientPreview && !opticsPreview && nxtPreviewIntensity === null && !noiseDraft && !green && comparison === null && !colors && !finish && !noise;
  if (gaiaPreview) {
    left.textContent = "Avant l’étalonnage";
    right.textContent = "Aperçu Gaia DR3";
  } else if (graxpertGradientPreview) {
    left.textContent = "Avant la correction du gradient";
    right.textContent = "Aperçu GraXpert";
  } else if (opticsPreview) {
    left.textContent = current === 5 ? "Avant la netteté" : "Avant la correction optique";
    right.textContent = current === 5 ? "Aperçu BlurXTerminator · Netteté" : panel.nativeOptics ? "Aperçu HelloPhotons · Correction optique" : "Aperçu BlurXTerminator · Correct Only";
  } else if (nxtPreviewIntensity !== null) {
    left.textContent = "Avant la réduction du bruit";
    right.textContent = `Aperçu ${panel.noise.engineName}`;
  } else if (noiseDraft) {
    left.textContent = "Avant la réduction du bruit";
    right.textContent = noiseDraft.applied ? "Bruit réduit"
      : noiseDraft.params.engine === "integrated" ? "Aperçu HelloPhotons" : `Aperçu ${panel.noise.engineName} à lancer`;
  } else if (green) {
    left.textContent = "Image étirée";
    right.textContent = "Vert réduit";
  } else if (comparison) {
    left.textContent = comparison.custom ? "Étirement automatique" : "Image avant étirement";
    right.textContent = comparison.custom ? "Étirement personnalisé" : "Étirement automatique";
  } else if (finish) {
    left.textContent = "Image étirée avant finition";
    right.textContent = boostDraft() ? "Réglages en aperçu" : preview ? "Finition proposée" : "Après la finition";
  } else if (colors) {
    [left.textContent, right.textContent] = colorLabels(appliedColor(project?.history ?? []), integratedPreview);
  } else if (noise) {
    left.textContent = "Avant la réduction du bruit";
    right.textContent = "Bruit réduit";
  }
}

const externalDialog = $<HTMLDialogElement>("external-tools");
const externalTools = new ExternalTools(externalDialog, status => {
  panel.noise.rc = status.noise;
  const hadPreview = clearNxtPreview();
  if (current === 6) {
    panel.refreshAnalysis();
    if (hadPreview) void reloadCompareLayers();
    scheduleNoisePreview();
    scheduleNoiseCheck();
  }
  void syncOpticsStep();
  void refreshStarEngines();
}, () => busy, status => {
  panel.graxpertAvailable = status.gradient;
  panel.noise.graxpertAvailable = status.noise;
  if (current === 3 || current === 6) panel.refreshAnalysis();
});

let starnetTermsChecksum: string | null = null;
async function refreshStarEngines(): Promise<void> {
  const status = await invoke<{
    starnet: string | null; sxt: boolean; starnet_enabled: boolean; terms: {checksum: string; text: string} | null;
  }>("star_engines", { path: localStorage.getItem("hp.starnetPath"), acceptedLicense: localStorage.getItem("hp.starnetLicense") })
    .catch(() => ({starnet: null, sxt: false, starnet_enabled: false, terms: null}));
  panel.starEngines = {sxt: status.sxt, starnet: status.starnet_enabled};
  externalDialog.querySelector("[data-starnet-path]")!.textContent = status.starnet
    ? `${status.starnet} · ${status.starnet_enabled ? "Disponible" : status.terms ? "Détecté — licence à consulter et accepter ci-dessous." : "Détecté — fichier de licence introuvable dans l’installation."}`
    : "Exécutable StarNet introuvable.";
  externalDialog.querySelector<HTMLInputElement>("[data-starnet-manual]")!.value = status.starnet ?? localStorage.getItem("hp.starnetPath") ?? "";
  externalDialog.querySelector<HTMLElement>("[data-starnet-terms]")!.hidden = !status.terms;
  externalDialog.querySelector("[data-starnet-license]")!.textContent = status.terms?.text ?? "";
  externalDialog.querySelector<HTMLButtonElement>("[data-starnet-accept]")!.disabled = status.starnet_enabled;
  starnetTermsChecksum = status.terms?.checksum ?? null;
  if (current === 8 && !busy) void showStep(8);
}

externalDialog.querySelector("[data-starnet-accept]")?.addEventListener("click", () => {
  if (!starnetTermsChecksum) return;
  localStorage.setItem("hp.starnetLicense", starnetTermsChecksum);
  void refreshStarEngines();
});
externalDialog.querySelector("[data-starnet-choose]")?.addEventListener("click", async () => {
  const defaultPath = localStorage.getItem("hp.starnetPath") ?? (/Mac/i.test(navigator.userAgent) ? "/usr/local/bin/starnet2" : undefined);
  const selected = await open({title: "Choisir l’exécutable starnet2", defaultPath, multiple: false, directory: false}).catch(() => null);
  if (typeof selected !== "string") return;
  localStorage.setItem("hp.starnetPath", selected);
  await refreshStarEngines();
});
externalDialog.querySelector("[data-starnet-check]")?.addEventListener("click", async () => {
  if (busy) return;
  const path = externalDialog.querySelector<HTMLInputElement>("[data-starnet-manual]")!.value.trim();
  if (path) localStorage.setItem("hp.starnetPath", path);
  else localStorage.removeItem("hp.starnetPath");
  await refreshStarEngines();
});
externalDialog.querySelector("[data-starnet-auto]")?.addEventListener("click", async () => {
  if (busy) return;
  localStorage.removeItem("hp.starnetPath");
  await refreshStarEngines();
});

async function syncOpticsStep(): Promise<void> {
  const active = project;
  if (!active) return;
  const optics = await invoke<StepView | null>("external_optics_step").catch(() => undefined);
  if (optics === undefined || active !== project) return;
  if (optics) optics.frame = active.steps.find(step => step.number === 11)?.frame;
  active.steps = active.steps.filter(step => step.number !== 11);
  if (optics) active.steps.push(optics);
  renderSteps();
  if (current === 11) void showStep(optics ? 11 : 3);
  else if (current === 5 && panel.bxtSettings && !busy) { changeSharpSettings(); panel.opticsPreviewState = "idle"; panel.refreshAnalysis(); }
  else if (!busy) panel.refreshAnalysis();
}

function showExternalDiagnostic(): void {
  void invoke<string | null>("external_diagnostic").then(diagnostic => {
    const output = $("external-diagnostic");
    output.textContent = diagnostic;
    output.hidden = !diagnostic;
  }).catch(() => undefined);
}

async function prepareNoise(selection: number, image: ProjectView, applied: boolean): Promise<void> {
  try {
    const data = await invoke<NoisePreparation>("prepare_noise");
    if (selection !== stepSelection || current !== 6) return;
    panel.noise.prepare(data, applied);
    panel.refreshAnalysis();
    noiseLoupe.show(image.width, image.height, data.sky);
    void restoreNoisePreview();
    scheduleNoiseComparison();
    scheduleNoiseCheck();
  } catch (error) {
    if (selection === stepSelection && current === 6) panel.error = `Mesure du bruit indisponible : ${error}`;
  }
}

function hideNoiseLoupe(): void {
  noiseRevision++;
  clearTimeout(noiseTimer);
  noiseLoupe.hide();
  noiseCheckRevision++;
  clearTimeout(noiseCheckTimer);
  clearTimeout(noiseComparisonTimer);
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
  $<HTMLButtonElement>("compare").disabled = !canCompare();
  if (refresh) void reloadCompareLayers();
  syncSharpLoupe();
  if (panel.bxtSettings) void restoreOpticsPreview();
}

function scheduleNoisePreview(): void {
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
  let noiseProgress: number | null = null;
  try {
    const applied = sharp ? project?.steps[4]?.adjustable === true && !panel.sharpDirty
      : project?.steps[5]?.adjustable === true && !panel.noise.dirty;
    if (!sharp && !applied && params.engine === "integrated" && !busy) {
      noiseProgress = panel.noise.beginProgress(panel, "preview", false);
    }
    const size = noiseLoupe.rasterSize(frame);
    const pixels = await invoke<ArrayBuffer>(sharp ? "render_sharp" : "render_noise", {
      frame, params, preview: sharp && opticsPreview, applied: applied && nxtPreviewIntensity === null, raw, outWidth: size.width, outHeight: size.height,
    });
    if (revision !== noiseRevision) return;
    noiseLoupe.paint(size, pixels);
    if (sharp) {
      noiseLoupe.message(applied ? "Netteté appliquée." : !panel.bxtSettings ? "Aperçu de la déconvolution."
        : opticsPreview ? "Aperçu BlurXTerminator." : "Lance l’aperçu BlurXTerminator pour comparer.");
      return;
    }
    noiseLoupe.message(panel.noise.previewing ? `${panel.noise.engineName} calcule l’image entière…`
      : nxtPreviewIntensity !== null ? `Aperçu ${panel.noise.engineName}.`
      : applied ? "Comparaison du résultat appliqué."
      : panel.noise.params?.engine !== "integrated" && pixels.byteLength === size.width * size.height * 4 ? `Clique sur « Prévisualiser ${panel.noise.engineName} » pour comparer.`
      : "Aperçu des réglages.");
  } catch (error) {
    if (revision === noiseRevision) noiseLoupe.clear(`Aperçu indisponible : ${error}`);
  } finally {
    if (noiseProgress !== null) panel.noise.endProgress(panel, noiseProgress);
    noisePainting = false;
    if (revision !== noiseRevision && noiseLoupe.frame) scheduleNoisePreview();
  }
}

function scheduleNoiseCheck(): void {
  noiseCheckRevision++;
  panel.noise.showWarning(panel, null);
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
    const warning = await invoke<NoiseWarning | null>("assess_noise", { params, applied: applied && nxtPreviewIntensity === null });
    if (revision === noiseCheckRevision) panel.noise.showWarning(panel, warning);
  } catch (error) {
    console.warn("Contrôle du lissage indisponible", error);
  } finally {
    noiseChecking = false;
    if (revision !== noiseCheckRevision && current === 6) scheduleNoiseCheck();
  }
}

let noiseCacheRequest = 0;

async function restoreNoisePreview(): Promise<void> {
  const request = ++noiseCacheRequest;
  const params = panel.noise.params && { ...panel.noise.params };
  const image = project;
  const selection = stepSelection;
  panel.noise.previewReady = false;
  const cleared = clearNxtPreview();
  if (cleared) void reloadCompareLayers();
  else scheduleNoiseComparison();
  if (current !== 6 || !params) return;
  try {
    const ready = await invoke<boolean>("noise_preview_ready", { params });
    if (request !== noiseCacheRequest || image !== project || selection !== stepSelection || current !== 6
      || JSON.stringify(params) !== JSON.stringify(panel.noise.params)) return;
    panel.noise.previewReady = ready;
    nxtPreviewIntensity = ready && panel.pendingChanges && params.engine !== "integrated" ? params.intensity : null;
    panel.refreshAnalysis();
    renderCompareLabels();
    renderPreviewBadge();
    await reloadCompareLayers();
    scheduleNoisePreview();
    scheduleNoiseCheck();
  } catch (error) { setNote(`Aperçu conservé indisponible : ${error}`); }
}

function clearNxtPreview(): boolean {
  if (nxtPreviewIntensity === null) return false;
  nxtPreviewIntensity = null;
  renderCompareLabels();
  renderPreviewBadge();
  const can = canCompare();
  $<HTMLButtonElement>("compare").disabled = !can;
  if (!can) setCompare(false, false);
  return true;
}

function scheduleNoiseComparison(): void {
  if (!noiseComparison()) return;
  renderCompareLabels();
  renderGeneration++;
  clearTimeout(noiseComparisonTimer);
  noiseComparisonTimer = window.setTimeout(() => {
    if (noiseComparison()) void reloadCompareLayers().catch(error => setNote(`Comparateur indisponible : ${error}`));
  }, 160);
}

function tryGentler(warning: NoiseWarning): void {
  const params = panel.noise.params;
  if (!params || busy) return;
  params.intensity = warning.intensity;
  panel.noise.previewReady = false;
  panel.noise.dirty = true;
  panel.noise.expanded = true;
  panel.refreshAnalysis();
  panel.querySelector<HTMLElement>("#noise-intensity")?.focus({ preventScroll: true });
  noiseLoupe.move(warning.frame.x + warning.frame.width / 2, warning.frame.y + warning.frame.height / 2);
  scheduleNoisePreview();
  scheduleNoiseCheck();
  if (clearNxtPreview()) void reloadCompareLayers();
  else scheduleNoiseComparison();
  if (params.engine !== "integrated") void previewNxt();
}

async function previewNxt(): Promise<void> {
  if (panel.noise.previewing) {
    await invoke("cancel_step");
    return;
  }
  const params = panel.noise.params;
  if (busy || !params || !panel.noise.engineAvailable) return;
  busy = true;
  panel.error = "";
  panel.noise.previewing = true;
  const noiseProgress = panel.noise.beginProgress(panel, "preview", true);
  scheduleNoiseCheck();
  panel.refreshAnalysis();
  noiseLoupe.message(`${panel.noise.engineName} calcule l’image entière…`);
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => {
    if (panel.noise.previewing && noiseProgress === panel.noise.progress.generation) {
      panel.noise.updateProgress(panel, progress, noiseProgress);
      noiseLoupe.message(`Calcul ${panel.noise.engineName} · ${Math.round(progress * 100)} %`);
    }
  };
  try {
    await invoke("preview_noise", { params, onProgress });
    panel.noise.previewReady = true;
    nxtPreviewIntensity = params.engine === "integrated" ? null : params.intensity;
    $<HTMLButtonElement>("compare").disabled = false;
    renderCompareLabels();
    renderPreviewBadge();
    await reloadCompareLayers();
    scheduleNoisePreview();
  } catch (error) {
    panel.noise.previewing = false;
    clearNxtPreview();
    if (String(error) === "annulé") noiseLoupe.message("Aperçu annulé.");
    else {
      const message = String(error);
      panel.error = message.startsWith(`${panel.noise.engineName} ·`) ? message : `${panel.noise.engineName} · ${message}`;
      noiseLoupe.message(`Échec de l’aperçu ${panel.noise.engineName}. L’image est conservée.`);
      showExternalDiagnostic();
    }
  } finally {
    panel.noise.endProgress(panel, noiseProgress);
    panel.noise.previewing = false;
    busy = false;
    panel.refreshAnalysis();
    scheduleNoiseCheck();
  }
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

function setNote(text: string) {
  const n = $("note");
  n.textContent = text;
  n.hidden = !text;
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
  (path, origin, stackInput) => openWith("open_image", {path, stackInput}, origin),
  () => stackOrigin, setStackOrigin, recentProjects, openProject,
);
function showStacking() { if (!busy) stack.show(); }
panel.addEventListener("click", event => {
  if ((event.target as Element).closest("[data-stack-start]")) showStacking();
});
$("stack-origin").onclick = () => { if (!busy) stack.showOrigin(); };

async function openWith(cmd: "open_image", args: Record<string, unknown> = {}, origin:Origin|null=null):Promise<boolean> {
  if (busy || !await confirmProjectReplacement()) return false;
  busy = true;
  setNote("Ouverture et analyse de l'image…");
  const t0 = performance.now();
  let solveOnOpen = false;
  try {
    const o = await invoke<Opened>(cmd, args);
    stack.resetLink();
    setStackOrigin(origin);
    projectPath = null;
    savedProjectState = "";
    lastRecoveryState = "";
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
    if (viewer.mode === "canvas2d") scheduleDetail();
    solveOnOpen = o.solveOnOpen;
  } catch (e) {
    setNote(`Impossible d'ouvrir l'image : ${e}`);
    if (origin) throw e;
    return false;
  } finally {
    busy = false;
  }
  if (origin) $<HTMLDialogElement>("stacking").close();
  if (solveOnOpen && current === 1) await skyOperation("solve", undefined, false);
  return true;
}

const projectFilters = [{name: "Projet HelloPhotons", extensions: ["hellophotons"]}];

interface Workspace extends ViewPosition {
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
    ...viewer.position(),
    stackOrigin,
    split: viewer.split,
    raw,
    ...panel.starMix,
    export: panel.exportWorkspace,
  };
}

function projectFingerprint(view?: Workspace): string {
  if (!project) return "";
  const {fitted, center, scale, split, raw, starsAmount, starsSize, starsV2, stackOrigin: origin, export: exportSettings} = view ?? workspace();
  // En mode ajusté, les dimensions de la fenêtre déterminent la position à la réouverture.
  const position = fitted ? null : [center.map(value => Math.round(value * 1000)), scale];
  return JSON.stringify([
    project.name, project.revision, project.history, project.identity, project.sky,
    current, position, split, raw, starsAmount, starsSize, starsV2, exportSettings, origin,
  ]);
}

function recentProjects(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem("hp.recentProjects") ?? "[]");
    return Array.isArray(saved) ? saved.filter((path): path is string => typeof path === "string").slice(0, 6) : [];
  } catch { return []; }
}

function refreshAppMenu(): void {
  void appMenu?.update({ hasProject: !!project, canRedo: !!project?.canRedo, recentProjects: recentProjects() })
    .catch(error => setNote(`Impossible de mettre à jour le menu : ${error}`));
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

async function saveProject(asNew = false): Promise<boolean> {
  if (!project || busy) return false;
  busy = true;
  try {
    const path = !asNew && projectPath ? projectPath : await save({
      title: "Enregistrer le projet HelloPhotons",
      defaultPath: await suggestPath(project, "project") + ".hellophotons",
      filters: projectFilters,
    });
    if (!path) return false;
    const view = workspace();
    const savedState = projectFingerprint(view);
    await invoke("save_project", {path, step: current, workspace: view});
    projectPath = path;
    savedProjectState = savedState;
    addRecent(path);
    localStorage.setItem("hp.projectFolder", await dirname(path));
    setNote("Projet enregistré.");
    return true;
  } catch (error) {
    setNote(String(error));
    return false;
  } finally { busy = false; }
}

async function openProject(path: string, recovery = false): Promise<void> {
  if (busy || !await confirmProjectReplacement()) return;
  busy = true;
  try {
    const [opened, step, savedView] = await invoke<[ProjectView, number, Workspace | null]>("open_project", {path});
    raw = false;
    sourceMode = false;
    projectPath = recovery ? null : path;
    stack.resetLink();
    setStackOrigin(savedView?.stackOrigin ?? null);
    panel.resetIdentification();
    panel.resetDrafts();revisionVariantProtected=false;
    setProject(opened);
    panel.starsAmount = Math.min(100, savedView?.starsAmount ?? 100);
    panel.starsSize = Math.min(100, savedView?.starsSize ?? 100);
    panel.starsV2 = savedView?.starsV2 ?? (opened.hasStarLayers ? null : {brightness:100,saturation:100});
    panel.exportWorkspace = savedView?.export ?? null;
    setCompare(false, false);
    await showStep(opened.steps.some(item => item.number === step) ? step : 1, false);
    if (savedView) {
      viewer.restorePosition(savedView);
      raw = savedView.raw && !displayedStretch();
      if (typeof savedView.split === "number" && Number.isFinite(savedView.split) && canCompare()) {
        setCompare(true, false);
        moveSplit(savedView.split);
      }
      renderPreviewBadge();
    } else {
      viewer.fit();
    }
    const restoredFinish = panel.finishOptions;
    let labels: FinishLabel[] = [];
    if (current === 10 &&
        (restoredFinish.annotation?.catalog || restoredFinish.annotation?.signature.trim() || opened.hasStarLayers)) {
      window.clearTimeout(finishPreviewTimer);
      pendingFinishPreview = undefined;
      finishPreviewRequest++;
      try {
        labels = await prepareFinishLayer(restoredFinish);
        finishPreview = true;
      } catch {
        setNote("Aperçu de la finition indisponible.");
      }
    }
    await reloadCompareLayers();
    finishLabels.setLabels(labels);
    savedProjectState = recovery ? "" : projectFingerprint();
    if (!recovery) addRecent(path);
    setNote(recovery ? "Sauvegarde de secours restaurée." : "");
  } catch (error) { setNote(String(error)); }
  finally { busy = false; }
}

async function restoreHistory(index?: number, previous = false, reopenStep?: number): Promise<void> {
  if (busy || !project) return;
  busy = true;
  try {
    const restored = await invoke<ProjectView>("restore_history", {index, previous});
    raw = false;
    sourceMode = false;
    setProject(restored);
    setCompare(false, false);
    if (reopenStep !== undefined) await showStep(reopenStep, false);
    else await showNextStep();
    await reloadCompareLayers();
    if (index !== undefined && reopenStep === undefined) history.focusHeading();
  } catch (error) { setNote(String(error)); }
  finally { busy = false; }
}

async function chooseProject(path?: string): Promise<void> {
  const selected = path ?? await open({ title: "Ouvrir un projet HelloPhotons", filters: projectFilters, multiple: false });
  if (typeof selected === "string") await openProject(selected);
}

async function recoverProject(): Promise<void> {
  const path = await invoke<string>("recovery_path").catch(() => null);
  if (path) await openProject(path, true);
}
history.addEventListener("restore-history", event => { void restoreHistory((event as CustomEvent<number>).detail); });
let recoveryRunning = false;
window.setInterval(async () => {
  const active = project;
  const snapshot = projectFingerprint();
  if (!snapshot || busy || recoveryRunning || snapshot === lastRecoveryState || snapshot === savedProjectState) return;
  recoveryRunning = true;
  try {
    const path = await invoke<string>("recovery_path");
    if (busy || project !== active) return;
    const view = workspace();
    const state = projectFingerprint(view);
    if (state === savedProjectState || state === lastRecoveryState) return;
    await invoke("save_project", {path, step: current, workspace: view});
    if (project === active) lastRecoveryState = state;
  } catch { /* La sauvegarde manuelle reste disponible. */ }
  finally { recoveryRunning = false; }
}, 150_000);

const unsavedDialog = $<HTMLDialogElement>("unsaved-dialog");
async function confirmProjectReplacement(): Promise<boolean> {
  if (!project || savedProjectState === projectFingerprint()) return true;
  if (busy || unsavedDialog.open) return false;
  unsavedDialog.returnValue = "cancel";
  const choice = new Promise<string>(resolve => {
    unsavedDialog.addEventListener("close", () => resolve(unsavedDialog.returnValue), {once: true});
  });
  unsavedDialog.showModal();
  const decision = await choice;
  if (decision === "discard") return true;
  return decision === "save" && await saveProject();
}

void getCurrentWindow().onCloseRequested(async event => {
  if (current === 12 && busy && !allowClose) {
    event.preventDefault();
    setNote("Ferme la fenêtre ByeByeDonut ou annule l’examen avant de quitter.");
    return;
  }
  if (allowClose || (!stack.pending && (!project || savedProjectState === projectFingerprint()))) return;
  event.preventDefault();
  if (!await stack.canQuit()) return;
  if (!await confirmProjectReplacement()) return;
  allowClose = true;
  await getCurrentWindow().close();
}).catch(() => undefined);

async function openFile() {
  const path = await open({
    multiple: false,
    filters: [
      { name: "Images astro (FITS, XISF, TIFF)", extensions: ["fits", "fit", "fts", "xisf", "tif", "tiff"] },
      { name: "FITS", extensions: ["fits", "fit", "fts"] },
      { name: "XISF (PixInsight)", extensions: ["xisf"] },
      { name: "TIFF", extensions: ["tif", "tiff"] },
    ],
  });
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
        { name: "FITS 32 bits", extensions: ["fits", "fit"] },
      ],
    });
    if (typeof path !== "string") return;
    setNote("Enregistrement…");
    await invoke("save_image", { path });
    setNote(`Image enregistrée : ${path.split(/[\\/]/).pop()}`);
    setTimeout(() => setNote(""), 4000);
  } catch (e) {
    setNote(`Impossible d'enregistrer l'image : ${e}`);
  } finally {
    busy = false;
  }
}

/** Étape 10 : demande un dossier et un nom, puis écrit un fichier par format coché. */
async function exportImage(options: ExportOptions) {
  if (!project || busy) return;
  busy = true;
  try {
    const defaultPath = await suggestPath(project, options);
    const path = await save({ title: "Exporter l’image", defaultPath });
    if (typeof path !== "string") { busy = false; return; }
    // Le dossier a pu changer. Le sélecteur ne connaît pas les fichiers
    // de chaque format ni les copies sans annotations.
    const stem = path === defaultPath ? path : path.replace(/\.(png|jpe?g|tiff?|fits?|xisf)$/i, "");
    const base = await freeBase(stem, options);
    panel.running = true;
    const r = await invoke<{ files: string[]; project: ProjectView }>("export_image", { base, ...options, finish: {starsAmount: options.starsAmount, starsSize: options.starsSize, starsV2:options.starsV2, annotation: options.annotation} });
    setProject(r.project);
    busy = false;
    await showStep(10);
    panel.exported = r.files;
  } catch (e) {
    busy = false;
    panel.running = false;
    panel.error = `L'export n'a pas abouti : ${e}`;
  }
}

async function previewFinish(options: ExportOptions): Promise<void> {
  const request = finishPreviewRequest;
  const selection = stepSelection;
  const image = project;
  const fresh = () => request === finishPreviewRequest && selection === stepSelection && image === project && current === 10;
  busy = true;
  try {
    const labels = await prepareFinishLayer(options);
    if (!fresh()) return;
    finishPreview = true;
    setCompare(false, false);
    await reloadCompareLayers();
    if (fresh()) finishLabels.setLabels(labels);
  } catch (error) {
    if (fresh()) panel.error = `Aperçu de la finition indisponible · ${error}`;
  } finally {
    busy = false;
    if (pendingFinishPreview && current === 10) scheduleFinishPreview(pendingFinishPreview);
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

async function skyOperation(operation: "solve" | "apply" | "preview", height?: number, managed = true): Promise<void> {
  if (busy) return;
  busy = true;
  panel.error = "";
  if (operation !== "solve") panel.running = true;
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => { panel.progress = progress; };
  try {
    if (operation === "solve") {
      const options = {height: height ?? null, managed};
      const {field, download} = await invoke<{field: number | null; download: {id: string; mb: number} | null}>("sky_plan", options);
      const name = download?.id.toUpperCase() ?? "";
      if (download) {
        const estimate = field === null ? "Hauteur du champ inconnue. ASTAP cherchera l’échelle automatiquement."
          : "Hauteur du champ · " + field.toLocaleString("fr-FR", {maximumFractionDigits: 2}) + "°.";
        if (!await confirmDialog(
          estimate + "\n\nTélécharger le catalogue " + name + " (" + download.mb.toLocaleString("fr-FR") + " Mo) depuis SourceForge ? Il restera disponible hors ligne. Ton image reste sur cet ordinateur.",
          {title: "Astrométrie avec ASTAP", okLabel: "Télécharger et résoudre", cancelLabel: "Plus tard"},
        )) return;
      }
      panel.startSkyResolution(name);
      setProject(await invoke<ProjectView>("solve_sky", {...options, approved: download?.id ?? null, onProgress}));
      showExternalDiagnostic();
      await showStep(1, false);
    } else {
      await selectColorTab("image");
      const result = await invoke<{project: ProjectView; report: ColorView}>("calibrate_gaia", {
        apply: operation === "apply", params: panel.color.params, onProgress,
      });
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
        $<HTMLButtonElement>("compare").disabled = false;
        setCompare(true, false);
      }
      await reloadCompareLayers();
    }
  } catch (error) {
    if (String(error) !== "annulé") {
      if (operation === "solve") {
        panel.error = `Champ non résolu · ${error} Tu peux toujours valider l’identification.`;
        showExternalDiagnostic();
      }
      else {
        panel.useIntegratedColors();
        panel.error = `Gaia indisponible · ${error} L’équilibrage intégré est proposé.`;
        refreshColorMethod();
      }
    }
  } finally {
    panel.running = false;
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
  }catch(error){if(selection===stepSelection)setNote(`Aperçu conservé indisponible : ${error}`);}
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
    if (hadGaiaPreview) void reloadCompareLayers();
  }
  if (panel.color.pending) void measureColors(false);
  else if(panel.colorUsesGaia)void restoreAlternativePreview(4);
}

async function previewGraXpertGradient(): Promise<void> {
  if (busy || panel.gradient.pending) return;
  alternativeRequest++;
  busy = true;
  panel.running = true;
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => { panel.progress = progress; };
  try {
    await invoke("graxpert_gradient", {params: panel.graxpertSettings, apply: false, onProgress});
    const metrics = await invoke<{corners?: CornerGaps}>("alternative_preview", {step: 3, params: panel.graxpertSettings}).catch(() => null);
    panel.graxpertCorners = metrics?.corners ?? null;
    graxpertGradientPreview = true;panel.graxpertPreviewReady=true;
    updateGradientViews();
    setCompare(true, false);
    await reloadCompareLayers();
  } catch (error) {
    if (String(error) !== "annulé") panel.error = `Aperçu GraXpert indisponible · ${error}`;
  } finally {
    panel.running = false;
    busy = false;
  }
}

let opticsCacheRequest=0;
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
    opticsPreview=ready && panel.pendingChanges;panel.opticsWarning=status.backgroundWarning;panel.opticsPreviewState=ready?"ready":"idle";panel.refreshAnalysis();
    renderCompareLabels();renderPreviewBadge();await reloadCompareLayers();if(current===5)syncSharpLoupe();
  } catch(error) {if(selection===stepSelection)setNote(`Aperçu conservé indisponible : ${error}`);}
}

async function correctOptics(apply: boolean, enteringStep = false): Promise<void> {
  if (busy && !enteringStep) return;
  const wasBusy = busy;
  const selection = stepSelection;
  const sharpen = current === 5 ? panel.bxtSettings : null;
  if (current === 5 && (!sharpen || !panel.bxtAvailable)) return;
  busy = true;
  ++opticsCacheRequest;
  if (!apply) panel.opticsPreviewState = "running";
  panel.opticsWarning = false;
  panel.error = "";
  panel.running = true;
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress => {
    if (selection === stepSelection) panel.progress = progress;
  };
  try {
    const outcome = await invoke<{project: ProjectView; backgroundWarning: boolean; report?: {references:number;refinedStars?:number;psfCorrectedStars?:number;shapeCorrectedStars?:number}}>("correct_optics", { apply, native:panel.nativeOptics, sharpen, options: panel.opticsOptions, onProgress });
    if (selection !== stepSelection) return;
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
      if (selection !== stepSelection) return;
      panel.opticsPreviewState = "ready";
      panel.opticsWarning = outcome.backgroundWarning;
      panel.opticsReferences = outcome.report?.references ?? 0;
      panel.opticsRefined = outcome.report?.refinedStars ?? 0;
      panel.opticsShapeCorrected = outcome.report?.shapeCorrectedStars ?? 0;
      panel.opticsPsfCorrected = outcome.report?.psfCorrectedStars ?? 0;
      if (sharpen) syncSharpLoupe();
      $<HTMLButtonElement>("compare").disabled = false;
      setCompare(true, false);
      await fetchDetail();
    }
  } catch (error) {
    if (selection !== stepSelection) return;
    if (!apply && panel.opticsPreviewState !== "ready" && opticsPreview) {
      opticsPreview = false;
      await reloadCompareLayers().catch(() => undefined);
    }
    if (String(error) !== "annulé") {
      panel.error = `${apply ? (sharpen ? "Netteté BlurXTerminator" : "Correction optique") : "Aperçu " + panel.opticsName} indisponible : ${error}`;
      if (!panel.nativeOptics) showExternalDiagnostic();
    }
  } finally {
    onProgress.onmessage = () => {};
    if (selection === stepSelection) {
      if (panel.opticsPreviewState === "running") panel.opticsPreviewState = "idle";
      panel.running = false;
    }
    busy = wasBusy;
  }
}

async function runStep(step: number, params: unknown, reduceGreen = false) {
  if (busy) return;
  if(step===6 && project?.noiseReplaysLater && !revisionVariantProtected && !await createVariant(6,true))return;
  const adjusting = steps().find(s => s.number === step)?.adjustable === true;
  const graxpert = step === 3 && panel.graxpertGradient;
  busy = true;
  panel.running = true;
  const noiseGeneration = step === 6 ? panel.noise.progress.generation : null;
  const onProgress = new Channel<number>();
  onProgress.onmessage = p => {
    if (noiseGeneration !== null && noiseGeneration !== panel.noise.progress.generation) return;
    panel.progress = p;
  };
  const t0 = performance.now();
  try {
    cropOverlay.show(null);
    if (step === 3) await selectGradientTab("image");
    if (step === 4) await selectColorTab("image");
    const p = graxpert
      ? await invoke<ProjectView>("graxpert_gradient", {params, apply: true, onProgress})
      : step === 8 ? await invoke<ProjectView>("separate_stars", {...params as {engine: string}, apply:true,onProgress})
      : await invoke<ProjectView>("run_step", { step, params: params ?? null, reduceGreen, onProgress });
    graxpertGradientPreview = false;starPreview=false;
    clearGreenPreview();
    renderGeneration++;
    if (step === 3) panel.gradient.dirty = false;
    if (step === 6) clearNxtPreview();
    if (step === 9) clearBoostPreview();
    sourceMode = false; // le moteur montre de nouveau l'image courante
    setProject(p);
    setCompare(false, false);
    await refreshImage();
    await nextFrame();
    stepMs.add(performance.now() - t0);
    const noiseWarning = step === 6 && !adjusting && params
      ? await invoke<NoiseWarning | null>("assess_noise", { params: params as NoiseParams, applied: true }).catch(() => null)
      : null;
    await completeStep(step, noiseWarning);
    if (reduceGreen && p.greenIntensity) {
      compareGreenResult = true;
      renderCompareLabels();
    }
  } catch (e) {
    panel.running = false;
    if (step === 6 && clearNxtPreview()) await reloadCompareLayers().catch(() => undefined);
    if (String(e) !== "annulé") {
      panel.error = `Le traitement n'a pas abouti : ${e}`;
      if (step === 6) showExternalDiagnostic();
    }
    else setNote("Calcul annulé : l'image n'a pas changé.");
  } finally {
    onProgress.onmessage = () => {};
    busy = false;
  }
}

async function confirmIdentity(identity: Identity) {
  if (busy) return;
  busy = true;
  panel.running = true;
  try {
    setProject(await invoke<ProjectView>("confirm_identification", { identity }));
    await completeStep(1);
  } catch (error) {
    panel.running = false;
    panel.error = `Impossible de valider l’identification : ${error}`;
  } finally { busy = false; }
}

async function skipStep(step: number) {
  if (busy) return;
  busy = true;
  try {
    setProject(await invoke<ProjectView>("skip_step", { step }));
    await completeStep(step);
  } catch (error) {
    panel.error = `Impossible de passer cette étape : ${error}`;
  } finally { busy = false; }
}

async function restartStretch() {
  if (busy || !project?.canRestartStretch) return;
  busy = true;
  try {
    const confirmed = await confirmDialog(
      "Le projet reviendra à l’image préparée. L’étirement et les traitements appliqués ensuite seront retirés du projet. Les fichiers déjà enregistrés restent disponibles.",
      { title: "Repartir avant l’étirement", kind: "warning", okLabel: "Repartir", cancelLabel: "Annuler" },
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
    panel.error = `Impossible de revenir avant l’étirement : ${e}`;
  } finally {
    busy = false;
  }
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
  const names=redo.map(n=>steps().find(s=>s.number===n)?.name??String(n)).join(" → ");
  if(!await confirmDialog(`Une copie complète de la version actuelle sera conservée. Dans la variante, les traitements suivants seront ${replay?"recalculés":"à refaire"} : ${names || "aucun"}.`,{title:skipped ? "Réactiver dans une variante" : "Ajuster dans une variante",okLabel:"Créer la variante",cancelLabel:"Annuler"}))return false;
  const path=await save({title:"Enregistrer la variante",defaultPath:(projectPath??project.name).replace(/\.[^.]+$/,"")+"-variante.hellophotons",filters:projectFilters});
  if(!path || busy)return false;
  const backup=path.replace(/\.hellophotons$/i,"")+`-version-precedente-${Date.now()}.hellophotons`;
  return saveVariant(step, path, backup, replay, plan?.index);
}

async function saveVariant(step:number, path:string, backup:string, replay:boolean, index?:number):Promise<boolean> {
  if(busy || (!replay && index===undefined))return false;
  busy=true;
  try {
    await invoke("save_project",{path:backup,step:current,workspace:workspace()});
    addRecent(backup);
    // La copie de travail existe avant toute modification de l’historique.
    await invoke("save_project",{path,step:current,workspace:workspace()});
    if(replay){projectPath=path;revisionVariantProtected=true;addRecent(path);setNote(`Version précédente conservée : ${backup}`);return true;}
    const restored=await invoke<ProjectView>("restore_history",{index});
    setProject(restored);projectPath=path;panel.resetDrafts();
    setCompare(false,false);await showStep(step,false);await reloadCompareLayers();
    await invoke("save_project",{path,step,workspace:workspace()});
    savedProjectState=projectFingerprint();revisionVariantProtected=true;addRecent(path);
    setNote(`Variante créée. Version précédente conservée : ${backup}`);return true;
  }catch(error){setNote(`Variante : ${error}. Copie de sécurité : ${backup}`);return false;}
  finally{busy=false;}
}

async function restoreStarPreview():Promise<void>{
  const image=project,selection=stepSelection,engine=panel.starEngine;
  try{
    const ready=await invoke<boolean>("star_preview_ready",{engine});
    if(image!==project || selection!==stepSelection || current!==8 || engine!==panel.starEngine)return;
    starPreview=ready && panel.pendingChanges;panel.starPreviewReady=ready;panel.refreshAnalysis();
    renderPreviewBadge();await reloadCompareLayers();
  }catch(error){if(selection===stepSelection)setNote(String(error));}
}
async function previewStars():Promise<void>{
  if(busy || current!==8)return;
  busy=true;panel.running=true;panel.error="";
  const progress=new Channel<number>();progress.onmessage=p=>{panel.progress=p;};
  try{
    await invoke("separate_stars",{engine:panel.starEngine,apply:false,onProgress:progress});
    starPreview=true;panel.starPreviewReady=true;renderGeneration++;
    setCompare(true,false);await reloadCompareLayers();renderPreviewBadge();
  }catch(error){if(String(error)!=="annulé")panel.error=`Séparation indisponible : ${error}`;}
  finally{progress.onmessage=()=>{};panel.running=false;busy=false;}
}

async function applyPanelDraft(): Promise<void> {
  const event = panel.draftApplication;
  if (event?.type === "run") {
    if (event.step === 11 || (event.step === 5 && panel.bxtSettings)) await correctOptics(true);
    else await runStep(event.step, event.params);
  } else if (event?.type === "gaia") await skyOperation("apply");
  else if (event?.type === "confirm") await confirmIdentity(event.identity);
  else if (event?.type === "green-apply") await runStep(7,{intensity:event.intensity},true);
}

async function requestStep(number: number): Promise<void> {
  if (busy || number === current || document.querySelector("dialog[open]")) return;
  if (panel.pendingChanges) {
    const image=project, sourceStep=current;
    const decision=await askDraftNavigation(!!panel.draftApplication);
    if (decision==="cancel" || image!==project || sourceStep!==current) return;
    if (decision==="apply") {
      await applyPanelDraft();
      // Une erreur conserve le brouillon et le résultat courant.
      if (panel.pendingChanges || busy) return;
    }
  }
  await showStep(number);
}

panel.addEventListener("panel", (e) => {
  const ev = (e as CustomEvent<PanelEvent>).detail;
  if (ev.type === "run") {
    if (ev.step === 11 || (ev.step === 5 && panel.bxtSettings)) void correctOptics(true);
    else void runStep(ev.step, ev.params);
  }
  else if (ev.type === "finish-preview") {
    scheduleFinishPreview(ev.options);
  }
  else if (ev.type === "solve-sky") void skyOperation("solve", ev.height);
  else if (ev.type === "gaia") void skyOperation(ev.apply ? "apply" : "preview");
  else if (ev.type === "optics-options") {
    opticsPreview=false;panel.opticsPreviewState="idle";setCompare(false,false);renderPreviewBadge();void reloadCompareLayers();void restoreOpticsPreview();
  }
  else if (ev.type === "optics-preview") void correctOptics(false);
  else if(ev.type==="star-preview")void previewStars();
  else if(ev.type==="star-engine")void restoreStarPreview();
  else if (ev.type === "star-layer") {
    $<HTMLButtonElement>("compare").disabled = !canCompare();
    setCompare(false, false);
    void reloadCompareLayers();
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
    void refreshImage();
  }
  else if (ev.type === "skip") void skipStep(ev.step);
  else if (ev.type === "restart-stretch") void restartStretch();
  else if (ev.type === "variant") void createVariant(ev.step);
  else if (ev.type === "preview") {
    clearGreenPreview();
    updateGreenSuggestion();
    renderCompareLabels();
    if (viewer.split !== null && stretchComparison()) void reloadCompareLayers();
    else void refreshImage();
  }
  else if (ev.type === "green-preview") {
    clearTimeout(greenTimer);
    greenDraft = ev.intensity;
    updateGreenSuggestion();renderPreviewBadge();
    renderCompareLabels();
    if (ev.compare && viewer.split === null) setCompare(true, false);
    renderGeneration++;
    greenTimer = window.setTimeout(() => { void reloadCompareLayers(); }, 40);
  }
  else if (ev.type === "green-apply") void runStep(7, { intensity: ev.intensity }, true);
  else if (ev.type === "cancel") void invoke("cancel_step");
  else if (ev.type === "select" && !busy) void requestStep(ev.step);
  else if (ev.type === "open") void openFile();
  else if (ev.type === "confirm") void confirmIdentity(ev.identity);
  else if (ev.type === "export") void exportImage(ev.options);
  else if (ev.type === "crop") void syncCrop();
  else if (ev.type === "boost") scheduleBoostPreview();
  else if (ev.type === "sharp") changeSharpSettings();
  else if (ev.type === "noise") {
    void restoreNoisePreview();
    scheduleNoisePreview();
    scheduleNoiseCheck();
  }
  else if (ev.type === "noise-preview") void previewNxt();
  else if (ev.type === "noise-locate") externalTools.show();
  else if (ev.type === "noise-gentler") tryGentler(ev.warning);
  else if (ev.type === "color") refreshColorMethod();
  else if (ev.type === "gradient") scheduleGradient();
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
  else if (ev.type === "reveal") void revealItemInDir(ev.path).catch((err) => setNote(`Impossible d'ouvrir le dossier : ${err}`));
});
document.querySelector(".side")!.addEventListener("select-step", (e) => {
  if (!busy) void requestStep((e as CustomEvent<number>).detail);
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
  const changed = (viewer.split !== null) !== on;
  const hadBoostPreview = boostPreview() !== null;
  const hadNoiseComparison = noiseComparison() !== null;
  if (on) moveSplit(0.5);
  else {
    if (document.activeElement === splitEl) $("compare").focus();
    viewer.split = null;
  }
  $("compare").setAttribute("aria-pressed", String(on));
  splitEl.hidden = !on;
  renderCompareLabels();
  renderPreviewBadge();
  if (redraw && changed && (hadNoiseComparison || noiseComparison() || stretchComparison() || greenComparison() !== null || hadBoostPreview || boostPreview())) void reloadCompareLayers();
  else if (on && viewer.hasDetail("after")) void fetchDetail();
}

bindDivider(splitEl, () => viewer.split, moveSplit);
let spacePan = false;
function stopSpacePan(): void {
  spacePan = false;
  canvas.classList.remove("pan-key");
}
canvas.addEventListener("blur", stopSpacePan);
canvas.addEventListener("blur", clearSkyKeyboard);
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
  if (handleSkyKeys(event)) return;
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
let skyDrag: (SkyPoint & { tool: SkyTool }) | null = null;
function skyPosition(e: PointerEvent) {
  return {
    x: Math.max(0, Math.min(viewer.imgW - 1, Math.floor(viewer.view.x + e.offsetX * dpr() / viewer.view.scale))),
    y: Math.max(0, Math.min(viewer.imgH - 1, Math.floor(viewer.view.y + e.offsetY * dpr() / viewer.view.scale))),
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

function drawSkyKeyboard(point: SkyPoint): void {
  skyCursor = point;
  gradientOverlay.aim(point);
  const tool = panel.gradient.tool;
  if (skyCorner && tool) gradientOverlay.mark(skyFrame(point, { ...skyCorner, tool }));
  gradientOverlay.hover(panel.gradient.tracingPolygon ? point : null);
  const hint = panel.gradient.tracingPolygon ? "Entrée ajoute un sommet. Maj + Entrée ferme le contour."
    : tool === "point" ? "Entrée place un point."
    : skyCorner ? "Entrée fixe le second coin. Échap annule."
    : "Entrée fixe le premier coin du rectangle.";
  skyStatus.textContent = `Repère à ${point.x}, ${point.y} px. ${hint}`;
}

function handleSkyKeys(event: KeyboardEvent): boolean {
  const tool = gradientTab === "sky" && panel.gradient.tool;
  if (!tool || busy || skyDrag || spacePan) return false;
  const box = viewer.visibleRect();
  if (box.w < 1 || box.h < 1) return false;
  const cursor = skyCursor ?? skyCenter();
  const distance = event.shiftKey ? Math.max(10, Math.round(24 * dpr() / viewer.view.scale)) : 1;
  let { x, y } = cursor;
  switch (event.key) {
    case "ArrowLeft": x -= distance; break;
    case "ArrowRight": x += distance; break;
    case "ArrowUp": y -= distance; break;
    case "ArrowDown": y += distance; break;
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
          skyStatus.textContent = "Éloigne le second coin pour tracer un rectangle d’au moins trois pixels de côté.";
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
  drawSkyKeyboard({
    x: Math.max(Math.ceil(box.x), Math.min(viewer.imgW - 1, Math.floor(box.x + box.w), x)),
    y: Math.max(Math.ceil(box.y), Math.min(viewer.imgH - 1, Math.floor(box.y + box.h), y)),
  });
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
    const x = viewer.view.x + e.offsetX * dpr() / viewer.view.scale;
    const y = viewer.view.y + e.offsetY * dpr() / viewer.view.scale;
    if (x < 0 || y < 0 || x >= viewer.imgW || y >= viewer.imgH) return;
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
  drag = { x: e.clientX, y: e.clientY, split: !spacePan && nearSplit(e.offsetX) };
});
canvas.addEventListener("pointermove", (e) => {
  canvas.style.cursor = spacePan ? "" : gradientTab === "sky" && panel.gradient.tool && !e.shiftKey ? "crosshair"
    : nearSplit(e.offsetX) ? "ew-resize" : "";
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
  skyDrag = null;
  gradientOverlay.mark(null);
});
canvas.addEventListener("dblclick", () => {
  if (gradientTab === "sky" && panel.gradient.tool) return;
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
  grip.setAttribute("aria-valuetext", `${w} pixels`);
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
  status.textContent = "Chargement des licences…";
  try {
    const response = await fetch(`${import.meta.env.BASE_URL}dependency-credits.json`);
    if (!response.ok) throw new Error(String(response.status));
    const entries: { name: string; version: string; license: string | null; ecosystem: string }[] = await response.json();
    list.replaceChildren(...entries.map(entry => {
      const item = document.createElement("li");
      item.textContent = `${entry.name} ${entry.version} (${entry.ecosystem}) · ${entry.license ?? "Licence non déclarée"}`;
      return item;
    }));
    status.textContent = "";
  } catch {
    status.textContent = "Impossible de charger la liste. Referme puis ouvre cette section pour réessayer.";
  } finally {
    list.removeAttribute("aria-busy");
  }
});
void getVersion().then(version => {
  if (!version) return;
  const value = $("app-version");
  value.textContent = `Version ${version}`;
  value.hidden = false;
}).catch(() => undefined);
function refreshExportFolder(): void {
  const folder = localStorage.getItem("hp.exportFolder");
  $("export-folder").textContent = folder ?? "Dossier proposé par le système";
  $<HTMLButtonElement>("clear-export-folder").disabled = folder === null;
}
refreshExportFolder();
$("choose-export-folder").addEventListener("click", async () => {
  try {
    const folder = await open({ title: "Choisir le dossier d’export par défaut", directory: true, multiple: false });
    if (typeof folder === "string") {
      localStorage.setItem("hp.exportFolder", folder);
      refreshExportFolder();
    }
  } catch {
    $("export-folder").textContent = "Impossible d’ouvrir le sélecteur de dossier.";
  }
});
$("clear-export-folder").addEventListener("click", () => {
  localStorage.removeItem("hp.exportFolder");
  refreshExportFolder();
});
const checkUpdateButton = $<HTMLButtonElement>("check-update");
const updateAvailable = $<HTMLButtonElement>("update-available");
const updateStatus = $("update-status");
checkUpdateButton.addEventListener("click", () => void checkForUpdate(true));
updateAvailable.addEventListener("click", () => {
  helpDialog.showModal();
  void checkForUpdate(true);
});
void invoke<boolean>("updater_configured").then(configured => {
  if (!configured) return;
  checkUpdateButton.hidden = false;
  void checkForUpdate(false);
}).catch(() => undefined);

async function checkForUpdate(interactive: boolean): Promise<void> {
  if (checkUpdateButton.disabled) return;
  checkUpdateButton.disabled = true;
  if (interactive) updateStatus.textContent = "Recherche d’une nouvelle version…";
  try {
    const {check} = await import("@tauri-apps/plugin-updater");
    const update = await check({timeout: 20000});
    updateAvailable.hidden = update === null;
    if (!update) {
      if (interactive) updateStatus.textContent = "HelloPhotons est à jour.";
      return;
    }
    try {
      updateAvailable.textContent = `Version ${update.version} disponible`;
      updateStatus.textContent = `Version ${update.version} disponible.`;
      if (!interactive || !await confirmDialog(`Installer HelloPhotons ${update.version} ?`, {title: "Mise à jour signée"})) return;
      updateStatus.textContent = "Téléchargement de la mise à jour…";
      await update.download();
      if (busy) {
        updateStatus.textContent = "Attends la fin du traitement avant d’installer la mise à jour.";
        return;
      }
      if (project && savedProjectState !== projectFingerprint() && !await saveProject()) {
        updateStatus.textContent = "Enregistre le projet pour poursuivre l’installation.";
        return;
      }
      busy = true;
      try {
        updateStatus.textContent = "Installation de la mise à jour…";
        await update.install();
        updateAvailable.hidden = true;
        updateStatus.textContent = "Mise à jour installée. Relance HelloPhotons.";
      } finally { busy = false; }
    } finally { await update.close().catch(() => undefined); }
  } catch {
    if (interactive) updateStatus.textContent = "La mise à jour n’a pas abouti. Réessaie plus tard.";
  } finally { checkUpdateButton.disabled = false; }
}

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
      setNote("Impossible de régler la mémoire de l’historique.");
    }
  });
}
historyCache.addEventListener("change", applyHistoryCache);
applyHistoryCache();

const startupTools = Promise.all([externalTools.detect(), externalTools.detectGraXpert()]);
window.addEventListener("keydown", (e) => {
  const t = e.target as HTMLElement;
  const modal = document.querySelector("dialog[open]");
  const editing = !!t.closest("input, textarea, select, [contenteditable=true]");
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z" && !modal && !editing && project) {
    e.preventDefault();
    if (!e.repeat && (e.shiftKey ? project.canRedo : project.canUndo)) void restoreHistory(undefined, !e.shiftKey);
    return;
  }
  if (document.querySelector("dialog[open]") || t.matches("input, textarea, select") || e.metaKey || e.ctrlKey || e.altKey) return;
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
  if (e.key === "f" || e.key === "F") toggleFull();
  if (e.key === "Escape") toggleFull(false);
  if ((e.key === "c" || e.key === "C") && !$<HTMLButtonElement>("compare").disabled) setCompare(viewer.split === null);
});

// ---------- Boucle d'affichage, compteur, console ----------

function loop(now: number) {
  meter.frame(now);
  viewer.draw();
  finishLabels.place(viewer.view, canvas.width / dpr(), canvas.height / dpr(), dpr(), viewer.split);
  referenceOverlay.draw(viewer.view, canvas.width, canvas.height, dpr());
  cropOverlay.place(viewer.view, dpr());
  if (noiseLoupe.frame) noiseLoupe.place(viewer.view);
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
    ["Image", project ? `${project.width} × ${project.height} px, ${project.channels} canal(aux)` : "—"],
    ["Lecture (ou création) / préparation", timings ? `${timings.readMs.toFixed(0)} ms / ${timings.prepareMs.toFixed(0)} ms` : "—"],
    ["Pré-analyse", fmt(timings?.analyzeMs, "ms")],
    ["Ressemblance des canaux R-V · R-B · V-B", similarity()],
    ["Ouverture → affichage", fmt(timings?.openMs, "ms")],
    ["Images/s (médiane · 95 %)", `${fmt(meter.fps(0.5), "")} · ${fmt(meter.fps(0.95), "")}`],
    ["Étape 7 : clic → image à l'écran", fmt(stepMs.quantile(0.5), "ms")],
    ["Zone nette après arrêt (méd.)", fmt(detailMs.quantile(0.5), "ms")],
    ["Mémoire", fmt(memMb, "Mo")],
    ["Zoom", `${(viewer.view.scale * 100).toFixed(0)} %`],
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
    "Rapport · HelloPhotons, lot 1",
    `Système : ${navigator.userAgent}`,
    `Écran : ${screen.width} × ${screen.height}, densité ${dpr()}, canvas ${canvas.width} × ${canvas.height}`,
    ...lines().map(([k, v]) => `${k} : ${v}`),
    `Mesures : ${meter.frameMs.count} images, ${stepMs.count} étapes, ${detailMs.count} zones nettes`,
  ].join("\n");
}

$("report").addEventListener("click", async () => {
  await navigator.clipboard.writeText(report());
  setNote("Rapport copié dans le presse-papiers.");
});

// ---------- Test automatique : le même parcours sur toutes les machines ----------

/** Joue un parcours fixe sur le fichier demandé ou sur l’image déjà ouverte. */
async function autotest(file?: string) {
  if (file) await openWith("open_image", { path: file });
  if (!project) {
    setNote("Ouvre une image avant de lancer le test automatique.");
    return;
  }
  setNote("Test automatique en cours… ne touche pas à la fenêtre.");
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
  const params = await invoke("default_params", { step: 7 }).catch(() => null);
  if (params) await runStep(7, params); // un vrai traitement, avec progression
  setCompare(true);
  viewer.split = 0.2;
  await frames(90, () => (viewer.split = Math.min(0.8, (viewer.split ?? 0) + 0.007))); // comparateur
  viewer.actualSize();
  await fetchDetail();
  await frames(60, () => viewer.pan(-5, 0)); // déplacement à 100 %
  renderHud();
  setNote("Test automatique terminé. « Copier le rapport » dans la console technique.");
}

$("auto").addEventListener("click", () => void autotest());

/** Contrôle sur une copie de M51 avec deux étalonnages successifs. */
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
    if (viewer.split === null || !$("lblAfter").textContent?.includes("aberrations")) throw new Error("Libellé historique incorrect.");
    setProject(await invoke<ProjectView>("skip_step", {step: 6}));
    await showStep(6, false);
    const button = panel.querySelector<HTMLButtonElement>("hp-action-button button");
    if (canCompare() || viewer.split !== null || !button?.textContent?.includes("Réactiver cette étape") || button.disabled)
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
    const receipt=panel.querySelector("[data-processing-state]")?.textContent;
    if(!receipt?.includes("Résultat appliqué"))throw new Error("État du résultat appliqué absent.");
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
      await runStep(7,{intensity:37},true);
    }
    await showStep(9);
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
      const actions = () => [...sample.querySelectorAll<HTMLButtonElement>("button")]
        .filter(button => button.textContent?.includes("Prévisualiser"));
      if (actions().length !== 1) throw new Error(`Étape ${number} : plusieurs boutons de prévisualisation.`);
      if (number === 11) {
        sample.querySelector<HTMLButtonElement>('[data-optics-engine="integrated"]')!.click();
        if (!sample.nativeOptics || !actions()[0]?.textContent?.includes("HelloPhotons") || sample.querySelector("[data-optics-param]"))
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
  await invoke("export_image",{base,formats:["png","fits"],jpegQuality:92,recipe:true,finish:panel.starMix});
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
// Test natif interactif. La validation passe par la vraie fenêtre ByeByeDonut.
async function autotestDust(path: string, folder: string) {
  const opened = await invoke<Opened>("open_image", {path});
  const identity = opened.project.proposed;
  if (!identity) throw new Error("Identification absente.");
  await invoke("confirm_identification", {identity});
  const start = await invoke<ProjectView>("skip_step", {step: 2});
  setProject(start);
  await showNextStep(2);
  await refreshImage();
  const button = panel.querySelector<HTMLButtonElement>("hp-action-button button");
  if (current !== 12 || !button || button.disabled) throw new Error("Éditeur indisponible après le recadrage.");
  await invoke("autotest_trace", {message:"Étape ByeByeDonut disponible."});
  await new Promise(resolve => setTimeout(resolve, 1200));
  button.click();
  while (busy) await new Promise(resolve => setTimeout(resolve, 100));
  const entry = project?.history.at(-1);
  const zones = entry?.params?.zones;
  if (entry?.step !== 12 || !Array.isArray(zones) || !zones.length || !project?.canCompare
      || nextPendingStep(steps(), 12)?.number !== 11) {
    throw new Error("Correction absente. " + (panel.querySelector(".err")?.textContent ?? ""));
  }
  const saved = await join(folder, "ByeByeDonut.hellophotons");
  await invoke("save_project", {path:saved, step:12, workspace:workspace()});
  const [restored, step] = await invoke<[ProjectView, number]>("open_project", {path:saved});
  if (step !== 12 || JSON.stringify(restored.history.at(-1)?.params) !== JSON.stringify(entry.params))
    throw new Error("Sélection perdue à la réouverture.");
  const before = await invoke<ProjectView>("restore_history", {previous:true});
  const after = await invoke<ProjectView>("restore_history");
  if (before.history.length !== start.history.length || after.history.at(-1)?.step !== 12)
    throw new Error("Retour arrière ou rétablissement impossible.");
  return JSON.stringify({passed:true, saved, signs:zones.map(z => z.sign)});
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
  await showStep(11);
  const native = panel.querySelector<HTMLButtonElement>('[data-optics-engine="integrated"]');
  if (!native) throw new Error("Correction intégrée absente.");
  native.click();
  const t = performance.now();
  await correctOptics(false);
  const previewMs = performance.now()-t;
  if (!panel.nativeOptics || !opticsPreview || !panel.opticsReferences || viewer.split === null)
    throw new Error("Aperçu optique absent. " + panel.querySelector(".err")?.textContent);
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
  return JSON.stringify({passed:true,previewMs,changed,regionsChecked,entry},null,2);
}

// HP_UI_GRAXPERT accepte le bilan sans flat de NGC 7023 ou un ancien projet à l'étape 3.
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
    if (fromReport) {
      await stack.smoke(path, folder, false);
      if (!project?.proposed || stackOrigin?.flatCoverage !== "none") throw Error("Bilan sans flat attendu.");
      await invoke("confirm_identification", {identity: project.proposed});
      const params = await invoke("default_params", {step: 2});
      await invoke("run_step", {step: 2, params, onProgress: new Channel<number>()});
      const corrected = await invoke<{project: ProjectView}>("correct_optics", {apply: true, native: true, onProgress: new Channel<number>()});
      setProject(corrected.project);
      viewer.setImage(corrected.project.width, corrected.project.height);
    } else await openProject(path);
    if (!project || (!fromReport && (projectPath !== path || !project.steps[2].adjustable)) || !panel.graxpertAvailable)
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
    const before = layers.get(fromReport ? "after" : "before")!;
    const menu = panel.querySelector<HTMLSelectElement>("#graxpert-correction")!;
    const proposed = menu.value, menuHeight = menu.getBoundingClientRect().height;
    if (menuHeight < 40 || fromReport && (proposed !== "division" || !panel.querySelector(".diag.vignette")?.textContent?.includes("Aucun flat")))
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
      if (!graxpertGradientPreview || viewer.split === null || !identical(before, layers.get("before")!))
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
      if (sky < 30 || corners.some(level => Math.abs(level - sky) > 10)) throw Error("Fond anormal " + [mode, sky, ...corners]);
      await runStep(3, panel.graxpertSettings);
      const verify = async () => {
        await measured();
        await reloadCompareLayers();
        if (fromReport && stackOrigin?.flatCoverage !== "none") throw Error("État des flats perdu.");
        if (graxpertGradientPreview || !panel.graxpertGradient || panel.graxpertSettings.division !== (mode === "division")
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
      reports.push({mode, sky, corners, measuredGaps, saved});
    }
    return JSON.stringify({passed: true, proposed, menuHeight, reports});
  } finally { viewer.upload = upload; }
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
  await run("Prévisualiser le blanc solaire");
  if (!gaiaPreview || !panel.color.view?.gaiaSolar || viewer.split === null) throw new Error("Aperçu solaire absent.");
  const expected = await sample(true);
  if (expected.every((v, i) => v === old[i])) throw new Error("Ancien étalonnage conservé dans l’aperçu.");
  await run("Étalonner les couleurs");
  const verify = async () => {
    const pixels = await sample(false);
    setCompare(true, false);
    if (!selected() || panel.pendingChanges || appliedColor(project!.history) !== "gaia"
      || !$("lblAfter").textContent?.includes("Gaia") || expected.some((v, i) => v !== pixels[i])) {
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
    }).catch(async error => {
      if (check) await invoke("finish_autotest", { report: JSON.stringify({passed:false,error:String(error)}), passed:false });
      else setNote(String(error));
    });
  };
  await listen("projects-ready", drain);
  drain();
}

const initialStep = showStep(1);

// Lancement automatique (variable d'environnement HP_AUTOTEST) : utile pour les mesures sans clic.
void invoke<{ file?: string;association:boolean;contract:boolean;stars:boolean;gaia:boolean;graxpert:boolean;dust:boolean;frames:boolean;stacking:boolean;review:boolean;separate:boolean;auto:boolean;solve:boolean;folder:string } | null>("autotest_config").then(async (cfg) => {
  await initialStep;
  if (!cfg || cfg.association) {
    await receiveDocuments(!!cfg);
    return;
  }
  await startupTools;
  if (cfg.stacking && cfg.file) {
    try {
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
      await invoke("finish_autotest",{report:JSON.stringify({passed:false,error:String(error)}),passed:false});
    }
    return;
  }
  if (cfg.file && (cfg.dust || cfg.contract && /\.fits?$/i.test(cfg.file))) {
    try {
      const result = cfg.dust ? await autotestDust(cfg.file, cfg.folder) : await autotestOptics(cfg.file,cfg.folder);
      await invoke("finish_autotest",{report:result,passed:true});
    } catch (error) {
      await invoke("finish_autotest",{report:JSON.stringify({passed:false,error:String(error)}),passed:false});
    }
    return;
  }
  if (cfg.file && (cfg.file.toLowerCase().endsWith(".hellophotons") || cfg.graxpert && cfg.file.endsWith(".json"))) {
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
      await invoke("finish_autotest", { report: JSON.stringify({ passed: false, error: String(error) }), passed: false });
    }
    return;
  }
  await autotest(cfg.file);
  await invoke("finish_autotest", { report: report() });
});

// Les actions de la barre système réutilisent les mêmes contrôles que l’interface.
void installAppMenu({
  open: () => void openFile(),
  stack: showStacking,
  saveImage: () => void saveFile(),
  saveProject: asNew => void saveProject(asNew),
  openProject: path => void chooseProject(path),
  recoverProject: () => void recoverProject(),
  redo: () => { if (project?.canRedo) void restoreHistory(); },
  settings: () => { updateNamePreview(); externalTools.show(); },
  help: showHelp,
  about: () => $<HTMLDialogElement>("about-dialog").showModal(),
  available: () => !busy && !document.querySelector("dialog[open]"),
  // Les Réglages concernent aussi l’empilement : ils s’ouvrent par-dessus, sauf pendant un calcul.
  settingsAvailable: () => !busy && !stack.working && !document.querySelector("dialog[open]:not(#stacking)"),
}).then(menu => {
  appMenu = menu;
  refreshAppMenu();
}).catch(error => setNote(`Impossible de créer le menu de l’application : ${error}`));
