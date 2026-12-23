import { appliedColor } from "./color-method";
import { variantPlan } from "./variant-plan";
import { DRAFT_PREFERENCE } from "./draft-navigation";
import { DraftStore } from "./draft-store";
import { blurOptions, opticsOptionsHtml, type BlurOptions } from "./optics-options";
import { opticsWarningHtml, savedOpticsWarning } from "./optics-warning";
import { bindStarControls } from "./star-controls";
// <hp-step-panel> : la colonne de droite, pour l'étape choisie.
// Même modèle pour toutes les étapes (mockups) : titre, phrase, diagnostic,
// une seule action principale (+ « Passer » si l'étape le permet), puis les options avancées.

import type { Identity, ProjectView, StepView } from "../types";
import { BoostForm, type BoostParams } from "./boost-form";
import { ColorForm, type ColorParams } from "./color-form";
import type { ActionButton, ButtonState } from "./action-button";
import { type CropParams, CropForm, type Frame, type SideCut } from "./crop-form";
import { type ExportOptions, type ExportWorkspace, ExportForm } from "./export-form";
import { ADVANCED_SUMMARY, picto } from "./icons";
import { GradientForm, type GradientParams } from "./gradient-form";
import { cornerChart, correctionHint, graxpertAdvice, suggestDivision, type CornerGaps } from "./graxpert-gradient";
import type { Origin } from "./stack-model";
import { IdentifyForm } from "./identify";
import { NoiseForm, type NoiseParams, type NoiseWarning } from "./noise-form";
import { type GhsParams, StretchForm } from "./stretch-form";
import { rich } from "../wiki/terms";
import { stepArticles } from "../wiki/content";

/** Ce que le panneau demande à l'application. */
export type PanelEvent =
  | { type: "run"; step: number; params: unknown }
  | { type: "skip"; step: number }
  | { type: "restart-stretch" }
  | { type: "variant"; step: number }
  | { type: "cancel" }
  | { type: "select"; step: number }
  | { type: "open" }
  | { type: "confirm"; identity: Identity }
  | { type: "export"; options: ExportOptions }
  | { type: "reveal"; path: string }
  | { type: "preview" }
  | { type: "green-preview"; intensity: number; compare?: boolean }
  | { type: "green-apply"; intensity: number }
  | { type: "boost" }
  | { type: "noise" }
  | { type: "noise-preview" }
  | { type: "optics-preview" }
  | { type: "optics-options" }
  | { type: "finish-preview"; options: ExportOptions }
  | { type: "solve-sky"; height?: number }
  | { type: "gaia"; apply: boolean }
  | { type: "star-layer"; layer: string }
  | { type: "star-preview" }
  | { type: "star-engine" }
  | { type: "graxpert-gradient-preview" }
  | { type: "gradient-engine"; sliding?: boolean }
  | { type: "sharp" }
  | { type: "noise-locate" }
  | { type: "noise-gentler"; warning: NoiseWarning }
  | { type: "color" }
  | { type: "crop" }
  | { type: "gradient" }
  | { type: "gradient-tool"; focusImage?: boolean };

import { nextPendingStep, stepNumber } from "./step-navigation";
export { nextPendingStep, stepOrder, stepNumber } from "./step-navigation";

export interface SharpPreparation {
  advice: StepView["advice"];
  reliable: boolean;
}

export class StepPanel extends HTMLElement {
  #project: ProjectView | null = null;
  #step: StepView | null = null;
  #params: Record<string, unknown> | null = null;
  sharp: SharpPreparation | null = null;
  sharpDirty = false;
  opticsWarning = false;
  opticsDirty = false;
  nativeOptics = false;
  opticsReferences = 0;
  opticsRefined = 0;
  opticsPsfCorrected = 0;
  opticsShapeCorrected = 0;
  get opticsName(): string { return this.nativeOptics ? "HelloPhotons" : "BlurXTerminator"; }
  opticsOptions: BlurOptions = blurOptions(null);
  #sharpBxt = false;
  #bxt = {engine: "bxt", stars: 50, details: 50};

  get bxtAvailable(): boolean {
    return !!this.#project?.steps.find(step => step.number === 11)?.bxtAvailable;
  }

  get bxtSettings() {
    return this.#step?.number === 5 && this.#sharpBxt ? {...this.#bxt,optics:{...this.opticsOptions}} : null;
  }
  graxpertAvailable = false;
  starEngines = {sxt: false, starnet: false};
  starEngine = "sxt";
  starLayer = "object";
  starsAmount = 100;
  starsSize = 100;
  starsV2: import("./star-controls").StarFinish | null = {brightness:100,saturation:100};
  get starMix() {
    return {starsAmount:this.starsAmount, starsSize:this.starsSize, starsV2:this.starsV2};
  }
  graxpertGradient = false;
  graxpertSettings = {engine: "graxpert", division: false, smoothing: 10};
  flatCoverage: Origin["flatCoverage"];
  graxpertCorners: CornerGaps | null = null;
  #graxpertExplicit = false;

  updateGradientSuggestion(): void {
    if (!this.#graxpertExplicit && !this.graxpertPreviewReady && !this.gradient.pending) {
      this.graxpertSettings.division = suggestDivision(this.flatCoverage, this.gradient.view?.analysis);
    }
    this.render();
  }

  get sharpParams(): Record<string, unknown> | null {
    return this.#step?.number === 5 && (this.#step.state === "todo" || this.#step.adjustable)
      ? this.bxtSettings ?? this.#params : null;
  }

  #running = false;
  opticsPreviewState: "idle" | "running" | "ready" = "idle";
  #opticsProgress = 0;
  #solvingSky = false;
  #catalog = "";
  #error = "";
  #identify = new IdentifyForm();
  #stretch = new StretchForm();
  #export = new ExportForm();

  get exportWorkspace(): ExportWorkspace { return this.#export.workspace; }
  set exportWorkspace(saved: ExportWorkspace | null) { this.#export.workspace = saved; }
  get finishOptions(): ExportOptions {
    return {...this.#export.options, ...this.starMix};
  }
  #crop = new CropForm();
  readonly gradient = new GradientForm();
  readonly color = new ColorForm();
  #colorVariants: Partial<Record<"gaia"|"integrated",ColorParams>> = {};
  #colorChoice: "gaia" | "integrated" | null = null;
  readonly boost = new BoostForm();
  readonly noise = new NoiseForm();
  /** Les fichiers du dernier export, montrés sous le bouton de l'étape 10. */
  #files: string[] = [];

  constructor() {
    super();
    this.#identify.onChange = () => this.render();
    this.#stretch.onPreview = () => this.emit({ type: "preview" });
    this.#stretch.onChange = () => this.updateButton();
    this.#stretch.onGreenPreview = (intensity, compare) => this.emit({ type: "green-preview", intensity, compare });
    this.#stretch.onGreenApply = (intensity) => this.emit({ type: "green-apply", intensity });
    this.#export.onChange = () => this.render();
    this.boost.onReset = () => {
      this.#error = "";
      this.render();
      this.querySelector<HTMLElement>("[data-boost-reset-all]")?.focus({ preventScroll: true });
    };
    this.boost.onChange = () => {
      this.updateButton();
      this.emit({ type: "boost" });
    };
    this.noise.onChange = () => {
      this.updateButton();
      this.emit({ type: "noise" });
    };
    this.noise.onEngine = () => {
      const engine = this.noise.params?.engine;
      this.render();
      this.querySelector<HTMLElement>(`[data-noise-engine="${engine}"]`)?.focus({ preventScroll: true });
      this.emit({ type: "noise" });
    };
    this.noise.onLocate = () => this.emit({ type: "noise-locate" });
    this.noise.onGentler = warning => this.emit({ type: "noise-gentler", warning });
    this.color.onChange = () => {
      if (this.#colorChoice === null && this.color.view?.gaiaColors?.length) this.#colorChoice = "gaia";
      this.#error = "";
      this.emit({ type: "color" });
    };
    this.gradient.onChange = () => {
      this.#error = "";
      this.render();
      this.emit({ type: "gradient" });
    };
    this.gradient.onTool = (focusImage) => {
      this.render();
      this.emit({ type: "gradient-tool", focusImage });
    };
    this.#crop.onChange = () => {
      this.render();
      this.emit({ type: "crop" });
    };
  }

  gaiaPreviewReady=false;
  graxpertPreviewReady=false;
  starPreviewReady=false;
  starDirty=false;
  #drafts = new DraftStore();
  #draftSource = "";
  #skipDraftRestore = false;
  private snapshot() {
    return { params:this.#params, sharpBxt:this.#sharpBxt,bxt:this.#bxt,opticsOptions:this.opticsOptions,sharpDirty:this.sharpDirty,opticsDirty:this.opticsDirty,nativeOptics:this.nativeOptics,
      gradient:this.gradient.params,gradientDirty:this.gradient.dirty,graxpert:this.graxpertGradient,graxpertSettings:this.graxpertSettings,graxpertExplicit:this.#graxpertExplicit,
      noise:this.noise.params,noiseDirty:this.noise.dirty,noiseDrafts:this.noise.drafts,
      colorVariants:this.#colorVariants,color:this.color.params,colorDirty:this.color.dirty,colorChoice:this.#colorChoice,
      crop:this.#crop.params,cropDirty:this.#crop.dirty,cropEditing:this.#crop.editing,
      greenDraft:this.#stretch.greenDraft,stretch:this.#stretch.params,stretchDirty:this.#stretch.dirty,
      boost:this.boost.params,boostDirty:this.boost.dirty,starDirty:this.starDirty,starEngine:this.starEngine };
  }
  private captureDraft(): void {if(this.#draftSource)this.#drafts.set(this.#draftSource,this.snapshot());}
  leaveStep():void {this.captureDraft();this.#draftSource="";}
  resetDrafts(): void {this.#drafts.clear();this.#draftSource="";}
  applied(): void {this.captureDraft();this.#draftSource="";this.#skipDraftRestore=true;}
  get pendingChanges(): boolean {
    const s=this.#step;if(!s || !this.#project || s.number===10 || s.number===12)return false;
    if(s.number===1)return this.#identify.dirty;
    return s.number===7 && this.#stretch.greenDirty || s.state==="todo" && s.advice.level!=="unavailable" || this.adjusting(s);
  }
  private get longPreviewEvent(): PanelEvent | null {
    const s=this.#step;if(!s || !this.pendingChanges)return null;
    if((s.number===11 || s.number===5 && !!this.bxtSettings) && this.opticsPreviewState!=="ready")return {type:"optics-preview"};
    if(s.number===3 && this.graxpertGradient && !this.graxpertPreviewReady)return {type:"graxpert-gradient-preview"};
    if(s.number===4 && this.colorUsesGaia && !this.gaiaPreviewReady)return {type:"gaia",apply:false};
    if(s.number===6 && this.noise.params?.engine!=="integrated" && !this.noise.previewReady)return {type:"noise-preview"};
    if(s.number===8 && !this.starPreviewReady)return {type:"star-preview"};
    return null;
  }
  get draftApplication(): PanelEvent | null {
    const s=this.#step;if(!s || this.blocked(s) || this.longPreviewEvent)return null;
    if(s.number===1) {const identity=this.#identify.draft;return identity?{type:"confirm",identity:{...identity}}:null;}
    if(s.number===7 && this.#stretch.greenDirty)return {type:"green-apply",intensity:this.#stretch.greenDraft??0};
    if(s.number===4 && this.colorUsesGaia)return {type:"gaia",apply:true};
    const params=s.number===8?{engine:this.starEngine}:this.isStretch(s)?this.#stretch.params:this.isCrop(s)?this.#crop.params:s.number===3?(this.graxpertGradient?this.graxpertSettings:this.gradient.params):s.number===4?this.color.params:s.number===5?this.sharpParams:s.number===6?this.noise.params:s.number===9?this.boost.params:this.#params;
    return {type:"run",step:s.number,params};
  }

  /** Affiche une étape. `params` : réglages par défaut (null si l'étape n'a pas encore de traitement). */
  show(project: ProjectView | null, step: StepView, params: Record<string, unknown> | null, previewStretch: boolean, sourceKey = ""): void {
    this.captureDraft();
    this.#draftSource=sourceKey;
    this.#project = project;
    this.#export.hasSky = !!project?.sky;
    const capture = project?.analysis?.header;
    this.#export.capture = capture ? {date: capture.dateObs, equipment: [capture.telescope, capture.camera].filter(Boolean).join(" · ")} : null;
    this.#step = step;
    this.gaiaPreviewReady=this.graxpertPreviewReady=false;
    this.opticsWarning = savedOpticsWarning(project?.history ?? [],step.number);
    const previous = [...(project?.history ?? [])].reverse().find(e => e.step === step.number)?.params;
    this.nativeOptics = step.number === 11 && (previous?.engine === "integrated" || (!this.bxtAvailable && step.state === "todo"));
    const report = previous?.report as {references?: number; refinedStars?: number; psfCorrectedStars?: number; shapeCorrectedStars?: number} | undefined;
    this.opticsReferences = Number(report?.references ?? 0);
    this.opticsRefined = Number(report?.refinedStars ?? 0);
    this.opticsShapeCorrected = Number(report?.shapeCorrectedStars ?? 0);
    this.opticsPsfCorrected = Number(report?.psfCorrectedStars ?? 0);
    const savedOptics = params?.optics ?? previous?.optics;
    this.opticsOptions = blurOptions(savedOptics);
    this.opticsDirty = false;
    this.#params = params;
    if (step.number === 8) { this.starDirty=false;this.starPreviewReady=false;this.starLayer = "object"; this.starEngine = params?.engine === "starnet" ? "starnet" : params?.engine === "sxt" ? "sxt" : this.starEngines.sxt ? "sxt" : "starnet"; }
    this.sharp = null;
    this.sharpDirty = false;
    this.#sharpBxt = step.number === 5 && params?.engine === "bxt";
    if (step.number === 5) {
      this.#bxt = {engine: "bxt", stars: Number(params?.stars ?? 50), details: Number(params?.details ?? 50)};
      if (this.#sharpBxt) this.#params = {strength: 50, protectStars: true};
    }
    this.#running = false;
    this.opticsPreviewState = "idle";
    this.#opticsProgress = 0;
    this.#error = "";
    this.#files = [];
    const method = step.number === 4 && step.state === "done" ? appliedColor(project?.history ?? []) : null;
    this.#colorChoice = method === "legacy-gaia" ? "gaia" : method;
    this.#colorVariants = {};
    const external = step.number === 3 && params?.engine === "graxpert";
    this.graxpertGradient = external;
    this.#graxpertExplicit = external;
    this.graxpertCorners = null;
    this.graxpertSettings = {engine: "graxpert", division: params?.division === true, smoothing: Number(params?.smoothing ?? 10)};
    this.gradient.load(step.number === 3 && (step.state !== "done" || step.adjustable)
      ? external ? {mode: "automatic", fineness: "normal", intensity: 100, points: [], boxes: [], protected: [], protectedPolygons: []} : params as unknown as GradientParams | null : null);
    this.noise.load(step.number === 6 && (step.state === "todo" || step.adjustable)
      ? params as unknown as NoiseParams | null : null);
    this.boost.load(step.number === 9 && (step.state !== "done" || step.adjustable)
      ? params as unknown as BoostParams | null : null);
    this.color.load(
      step.number === 4 && (step.state !== "done" || step.adjustable) ? params as unknown as ColorParams | null : null,
      step.number === 4 && step.advice.level !== "unavailable" && (!!params || project?.lastColor === true),
      capture ?? null, step.state === "todo",
    );

    if (project && step.number === 1) this.#identify.load(project);
    if (project && this.isCrop(step) && params) this.#crop.load(params as unknown as CropParams, step.state === "todo");
    if (project && this.isStretch(step) && params) {
      this.#stretch.configureGreen(project.greenIntensity);
      this.#stretch.load(params as unknown as GhsParams, project.channels, (step.state === "todo" || previewStretch) && !project.greenIntensity);
    }
    else this.#stretch.unload();
    const d=this.#drafts.get<ReturnType<typeof this.snapshot>>(sourceKey);
    if(d) {
      if(step.number===5) {this.#bxt=d.bxt;if(this.#sharpBxt)this.#params=d.params;else this.opticsOptions=d.opticsOptions;}
      if(step.number===6)this.noise.drafts=d.noiseDrafts;
      if(step.number===4)this.#colorVariants=d.colorVariants;
      if (step.number === 3) {
        if (external && d.gradient) this.gradient.load(d.gradient);
        if (!external) {
          this.graxpertSettings = d.graxpertSettings;
          this.#graxpertExplicit = d.graxpertExplicit;
        }
      }
      if(!this.#skipDraftRestore) {
        if(step.number===11) this.nativeOptics=d.nativeOptics || !this.bxtAvailable;
        if(step.number===5 || step.number===11) {this.opticsOptions=d.opticsOptions;this.opticsDirty=d.opticsDirty;}
        if(step.number===5) {this.#params=d.params;this.#sharpBxt=d.sharpBxt;this.sharpDirty=d.sharpDirty;}
        if(step.number===3) {this.graxpertGradient=d.graxpert;this.graxpertSettings=d.graxpertSettings;this.gradient.load(d.gradient);this.gradient.dirty=d.gradientDirty;}
        if(step.number===4) {this.color.load(d.color,!!d.color,capture??null,false);this.color.dirty=d.colorDirty;this.#colorChoice=d.colorChoice;}
        if(step.number===6) {this.noise.params=d.noise;this.noise.dirty=d.noiseDirty;}
        if(step.number===2 && d.crop) {this.#crop.load(d.crop,d.cropEditing);this.#crop.dirty=d.cropDirty;}
        if(step.number===7 && d.stretch) {this.#stretch.load(d.stretch,project?.channels??3,true);this.#stretch.dirty=d.stretchDirty;this.#stretch.greenDraft=d.greenDraft;}
        if(step.number===9) {this.boost.load(d.boost);this.boost.dirty=d.boostDirty;}
        if(step.number===8){this.starEngine=d.starEngine;this.starDirty=d.starDirty;}
      }
    }
    if (step.number === 4 && this.colorUsesGaia && (step.state === "todo" || this.color.dirty)) {
      this.color.pending = false;
    }
    if(step.number===9 && step.state==="todo" && !d)this.boost.dirty=true;
    this.#skipDraftRestore=false;
    this.render();
  }

  openGreenCorrection(): void {
    this.#stretch.openGreen();
  }

  resetIdentification(): void {
    this.#identify.reset();
  }

  get greenComparisonDraft():number|null {return this.#stretch.greenDirty?this.#stretch.greenDraft:null;}

  get stretchComparisonDraft(): GhsParams | null {
    const step = this.#step;
    if (!step || !this.isStretch(step) || (step.state === "done" && !this.#stretch.dirty)) return null;
    return this.#stretch.params;
  }

  refreshAnalysis(): void {
    this.render();
  }

  /** Début ou fin d'un calcul. */
  set running(v: boolean) {
    if (this.#step?.number === 6) {
      if (v && !this.#running) this.noise.beginProgress(this, "apply", true);
      else if (!v && this.#running) this.noise.endProgress(this);
    }
    if (v && !this.#running) this.#opticsProgress = 0;
    this.#running = v;
    if (!v) this.#solvingSky = false;
    this.render();
  }

  startSkyResolution(catalog = ""): void {
    this.#catalog = catalog;
    this.#solvingSky = true;
    this.running = true;
  }

  set progress(p: number) {
    if (this.#step?.number === 6) this.noise.updateProgress(this, p);
    if (this.#running && (this.#step?.number === 11 || this.bxtSettings)) {
      if (!Number.isFinite(p)) return;
      this.#opticsProgress = Math.max(this.#opticsProgress, Math.min(1, p));
      this.renderOpticsProgress();
      return;
    }
    if (this.#solvingSky && this.#catalog && p >= 0.9) {
      this.#catalog = "";
      const status = this.querySelector(".sky-status");
      if (status) status.textContent = "Résolution du champ avec ASTAP…";
    }
    const b = this.querySelector<ActionButton>("hp-action-button");
    if (b) b.progress = p;
  }

  private renderOpticsProgress(): void {
    const meter = this.querySelector<HTMLElement>(".optics-progress");
    if (!meter) return;
    const percent = Math.floor(Math.round(this.#opticsProgress * 1000) / 10);
    meter.setAttribute("aria-valuenow", String(percent));
    meter.querySelector(".optics-percent")!.textContent = `${percent} %`;
    meter.querySelectorAll(".optics-blocks span").forEach((block, index) => {
      block.classList.toggle("filled", percent >= (index + 1) * 10);
    });
  }

  /** Le cadre à montrer sur l'image (étape 2), ou null. `ratio` : rapport imposé. */
  get cropView(): { frame: Frame; ratio: number | null; adjusting: boolean; sides: SideCut[] } | null {
    const s = this.#step;
    const p = this.#crop.params;
    if (!s || !p || !this.isCrop(s) || !this.#crop.editing || this.#running) return null;
    return { frame: p.frame, ratio: this.#crop.ratio, adjusting: s.state === "done", sides: p.sides ?? [] };
  }

  /** Le cadre vient d'être tiré sur l'image. `done` : la souris est relâchée. */
  cropFrame(f: Frame, done: boolean): void {
    this.#crop.setFrame(f);
    const sum = this.querySelector("#cropSum");
    if (sum) sum.textContent = this.#crop.summary();
    if (done) this.updateButton();
  }

  /** Fichiers créés par l'export : le panneau les liste, avec « Afficher dans le Finder ». */
  set exported(files: string[]) {
    this.#files = files;
    this.render();
  }

  set error(msg: string) {
    this.#error = msg;
    this.render();
  }

  #processingStatus={title:"",detail:""};
  setProcessingStatus(title:string,detail:string):void {this.#processingStatus={title,detail};this.updateProcessingStatus();}
  private updateProcessingStatus():void {
    const element=this.querySelector<HTMLElement>("[data-processing-state]");if(!element)return;
    const title=document.createElement("strong"),detail=document.createElement("small");
    title.textContent=this.#processingStatus.title;detail.textContent=this.#processingStatus.detail;
    element.replaceChildren(title,detail);
  }

  private emit(detail: PanelEvent): void {
    this.dispatchEvent(new CustomEvent<PanelEvent>("panel", { detail, bubbles: true }));
  }

  private gradientBlocked(s: StepView): boolean {
    if (s.number === 3 && this.graxpertGradient) return !this.graxpertAvailable || this.gradient.pending;
    return s.number === 3 && !!this.gradient.params
      && (this.gradient.pending || this.gradient.view?.analysis.degree == null);
  }

  private get gaiaAvailable(): boolean {
    const p = this.#project;
    return this.#step?.number === 4 && !!this.color.params && !!p?.sky && p.channels === 3
      && !p.stretched && p.identity?.imageType === "osc" && !this.color.narrowband;
  }

  get colorUsesGaia(): boolean {
    return this.gaiaAvailable && (this.#colorChoice === "gaia" || (this.#colorChoice === null
      && (this.#step?.state === "todo" || !!this.color.view?.gaiaColors?.length)));
  }

  useIntegratedColors(): void {
    this.#colorChoice = "integrated";
    this.color.dirty = true;
  }

  private blocked(s: StepView): boolean {
    return (s.number === 11 && !this.nativeOptics && !this.bxtAvailable) || (s.number === 5 && !!this.sharpParams && (this.bxtSettings ? !this.bxtAvailable : !this.sharp?.reliable)) || (s.number === 6 && !this.noiseCanApply()) || this.gradientBlocked(s) || (s.number === 4 && !!this.color.params
      && !this.colorUsesGaia && (this.color.pending || !this.color.view?.canApply));
  }

  private noiseCanApply(): boolean {
    return !!this.noise.params && !this.noise.previewing
      && this.noise.engineAvailable;
  }

  private advice(s: StepView) {
    if (s.number === 12 && s.state === "todo" && s.advice.level === "available"
        && (this.flatCoverage === "none" || this.flatCoverage === "mixed")) {
      const title = this.flatCoverage === "none" ? "Empilement sans flat" : "Certaines poses sont sans flat";
      return { ...s.advice, title };
    }
    if (s.number === 5 && this.bxtSettings && this.sharpParams) return this.bxtAvailable
      ? {level: "available", title: "BlurXTerminator · mode complet", sentence: "Ajuste séparément les étoiles et les détails de l’objet. Le flou est estimé automatiquement."} as const
      : {level: "unavailable", title: "BlurXTerminator indisponible", sentence: "Vérifie le CLI et sa licence dans Réglages ou choisis HelloPhotons."} as const;
    if (s.number === 5 && this.sharp) return this.sharp.advice;
    if (s.number === 6 && this.noise.preparation && !this.#project?.noiseReplaysLater) return this.noise.preparation.advice;
    if (s.number === 3 && this.graxpertGradient) return graxpertAdvice(this.flatCoverage, this.gradient.view?.analysis);
    if (s.number === 3 && this.gradient.view) return this.gradient.view.advice;
    if (s.number === 4 && this.color.view && !this.color.pending) {
      if (this.color.view.gaiaColors?.length && s.state === "done" && !this.color.dirty) {
        return {level: "available", title: "Étalonnage Gaia appliqué",
          sentence: appliedColor(this.#project?.history ?? []) === "legacy-gaia"
            ? "Ancien étalonnage. Tu peux comparer le blanc solaire avant de remplacer ce résultat."
            : `${this.color.view.gaiaColors.length} références Gaia DR3.`} as const;
      }
      return this.color.view.advice;
    }
    if (s.number === 4 && this.colorUsesGaia) return {
      level: "available", title: "Champ résolu",
      sentence: "Gaia compare les couleurs des étoiles de l’image à celles du catalogue.",
    } as const;
    return s.advice;
  }

  private buttonState(s: StepView): ButtonState {
    if (this.#running) return "run";
    if (!this.#project) return s.number === 1 ? "reco" : "off";
    // L'export peut toujours se refaire : jamais « appliqué », grisé sans format choisi.
    if (this.isExport(s)) return this.#export.options.formats.length === 0 ? "off" : s.advice.level === "recommended" ? "reco" : "avail";
    if (s.state === "done" && (s.number !== 1 || !this.#identify.dirty)) return "ok";
    if (this.blocked(s)) return "off";
    const level = s.number === 4 && this.colorUsesGaia ? "recommended" : this.advice(s).level;
    return level === "recommended" ? "reco" : level === "available" ? "avail" : "off";
  }

  private render(): void {
    const s = this.#step;
    if (!s) return;
    const graxpertFocus = this.querySelector("#graxpert-correction:focus, #graxpert-smoothing:focus")?.id;
    const objectInput = this.querySelector<HTMLInputElement>("#objName");
    const objectSelection = objectInput && document.activeElement === objectInput
      ? [objectInput.selectionStart, objectInput.selectionEnd] as const : null;
    const project = this.#project;
    const state = this.buttonState(s);
    const advice = this.advice(s);
    const opticsRunning = (s.number === 11 || !!this.bxtSettings) && this.#running;
    const measuring = s.number === 3 && this.gradient.pending;
    const vignette = s.number === 3 && !measuring && this.gradient.view?.analysis.possibleVignetting;
    const measuringColor = s.number === 4 && this.color.pending && !this.colorUsesGaia;
    const loadingTitle = s.number === 5 && this.sharpParams && !this.bxtSettings && !this.sharp ? "Mesure du flou…" : s.number === 6 && this.noise.params && !this.noise.preparation ? "Mesure du bruit…" : measuring ? "Mesure du ciel…" : measuringColor ? "Analyse des couleurs…" : null;
    const chooseSky = s.number === 3 && !this.graxpertGradient && !this.#running && !measuring
      && this.gradient.params?.mode === "automatic" && this.gradient.view?.analysis.degree === null
      && !this.gradient.polygonDraft.length;
    const canSkip =
      !!project &&
      !this.#running &&
      !measuringColor &&
      !(s.number === 6 && this.noise.previewing) &&
      s.state === "todo" &&
      advice.level !== "unavailable" &&
      (s.optional || (s.skippable && advice.level === "available"));
    const continueWithoutCorrection = chooseSky && canSkip;
    const showSkip = canSkip && !continueWithoutCorrection;
    const steps = project?.steps ?? [];
    const next = nextPendingStep(steps, s.number);
    const done = s.state !== "todo";
    const skipped = s.state === "skipped";
    const resume = skipped && project ? variantPlan(project.history, project.restorable, s.number) : null;
    const direct = resume && resume.index === project!.history.length - 1;

    const why = this.#error
      ? '<p class="why err" role="alert"></p>'
      : this.#running
        ? s.number === 12
          ? '<p class="why" role="status">Vérifie les zones dans la fenêtre ByeByeDonut. Tu peux aussi la fermer sans modifier le projet.</p>'
          : this.#solvingSky
          ? `<p class="why sky-status" role="status">${this.#catalog ? "Téléchargement et vérification du catalogue ASTAP " + this.#catalog + "…" : "Résolution du champ avec ASTAP…"}</p>`
          : this.opticsPreviewState === "running"
            ? `<p class="why" role="status">Calcul ${this.opticsName} sur l’image entière (${project ? (project.width * project.height / 1e6).toFixed(1).replace(".", ",") : ""} MP). Le résultat sera réutilisé à l’application.</p>`
            : '<p class="why">Calcul en cours. Tu peux continuer à regarder l’image.</p>'
        : s.state === "skipped"
          ? !resume ? '<p class="why">L’image précédant cette étape n’est plus dans l’historique.</p>'
            : direct ? '<p class="why">Retrouve les réglages sans appliquer de traitement.</p>'
            : '<p class="why">Une variante conservera la version actuelle et permettra de reprendre ici.</p>'
          : this.#files.length
            ? this.filesHtml()
            : this.isExport(s) && state === "off"
              ? '<p class="why">Coche au moins un format.</p>'
              : state === "ok"
            ? s.number === 6 && this.#project?.noiseReplaysLater
              ? '<p class="why">La grande image et la loupe montrent le débruitage avant l’étirement.</p>'
              : !s.adjustable && !s.frame?.canCompare ? ""
              : `<p class="why">Traitement appliqué. Clique sur « Avant / après » sous l’image (touche C) pour comparer.</p>`
            : "";

    const isLoad = s.number === 1;
    // Étape 1 avec une image : l'action principale valide l'identification.
    const identify = isLoad && !!project?.analysis;
    const confirmed = identify && !this.#identify.dirty;
    const adjusting = this.adjusting(s);
    const updateGaia = s.number === 4 && s.adjustable && this.colorUsesGaia && !adjusting && !this.#running
      && appliedColor(project?.history ?? []) === "legacy-gaia";
    const editDust = s.number === 12 && s.adjustable && advice.level === "available" && !this.#running;
    const editNoise = s.number === 6 && s.adjustable && !!this.noise.params && !adjusting && !this.#running && !this.noise.previewing;
    const editStretch = s.adjustable && this.isStretch(s) && !adjusting && !this.#running;
    const label = adjusting
      ? this.adjustmentLabel(s)
      : updateGaia ? "Prévisualiser le blanc solaire"
      : editDust ? "Revoir les poussières"
      : editNoise ? "Ajuster la réduction du bruit"
      : editStretch
      ? "Ajuster l’étirement"
      : identify
      ? confirmed
        ? "Identification validée"
        : "Valider l’identification"
      : this.isExport(s)
        ? this.#files.length ? "Exporter à nouveau" : "Exporter"
        : isLoad
        ? "Ouvrir une image"
        : state === "ok"
          ? s.number === 9 ? "Objet sublimé" : `${s.name} : fait`
          : this.actionLabel(s);

    this.innerHTML = `
      <div class="sh">
        <span class="stile ${state === "ok" || (this.isExport(s) && s.state === "done" && !this.#running) ? "ok" : s.state === "skipped" ? "skip" : ""}">${picto(s.key, "")}</span>
        <div><small>${s.number === 11 || s.number === 12 ? "Après le recadrage" : `Étape ${s.number} sur 10 · phase ${s.phase}`}</small><h2>${s.name}</h2></div>
      </div>
      <p class="lead">${s.number === 3 && this.graxpertGradient ? "Corrige les variations de luminosité du fond de ciel." : rich(s.lead)}</p>
      ${project && s.number!==1 && (s.number!==12 || done) ? '<div class="processing-state" role="status" data-processing-state></div>' : ""}
      ${s.optional && !done && s.number !== 12 ? '<p class="optnote">Étape facultative : tu peux l’appliquer ou la passer.</p>' : ""}
      ${isLoad ? this.loadInfo() : project && (!done || s.adjustable) ? `<div class="diag${vignette ? " vignette" : ""}"><div><b>${loadingTitle ?? advice.title}</b><small>${loadingTitle ? "" : advice.sentence}</small></div></div>` : ""}
      ${this.gaiaAvailable ? `<div class="gradient-tools" role="group" aria-label="Méthode de correction des couleurs">
        <button type="button" data-color-method="gaia" aria-pressed="${this.colorUsesGaia}" ${this.#running ? "disabled" : ""}>Étalonnage avec Gaia</button>
        <button type="button" data-color-method="integrated" aria-pressed="${!this.colorUsesGaia}" ${this.#running ? "disabled" : ""}>Équilibrage des couleurs</button>
      </div>` : ""}
      ${s.number === 4 ? this.color.methodHtml() : ""}
      ${s.number === 6 && this.noise.preparation?.snr != null
        ? `<p class="noise-snr">${rich("Rapport signal/bruit ([[SNR]]) local estimé")} · ${this.noise.preparation.snr.toLocaleString("fr-FR", { maximumFractionDigits: 1 })}</p>` : ""}
      ${s.number === 9 && (this.boost.params || s.state === "done")
        ? `<p class="boost-scope">${project?.hasStarLayers ? "Objet et étoiles réglables séparément" : "Image entière · étoiles protégées"}</p>` : ""}
      ${this.isExport(s) ? this.#export.formatsHtml(this.#running) : ""}
      ${s.number === 6 && this.noise.params ? `<div class="noise-warning" hidden>
        <div role="status"><strong></strong><p></p></div><button type="button" class="btn ghost" ${this.#running ? "disabled" : ""}></button>
      </div>` : ""}
      ${s.number === 3 && this.gradient.params ? `<div class="gradient-tools" role="group" aria-label="Moteur du gradient">
        <button type="button" data-gradient-engine="integrated" aria-pressed="${!this.graxpertGradient}" ${this.#running ? "disabled" : ""}>HelloPhotons</button>
        <button type="button" data-gradient-engine="graxpert" aria-pressed="${this.graxpertGradient}" ${this.#running || !this.graxpertAvailable ? "disabled" : ""}>GraXpert</button>
      </div>` : ""}
      ${s.number === 3 && this.graxpertGradient && this.gradient.params ? this.graxpertOptions() : ""}
      ${s.number === 11 && (s.state === "todo" || s.adjustable) ? `
        <div class="gradient-tools" role="group" aria-label="Moteur de correction optique">
          <button type="button" data-optics-engine="integrated" aria-pressed="${this.nativeOptics}" ${this.#running ? "disabled" : ""}>HelloPhotons</button>
          <button type="button" data-optics-engine="bxt" aria-pressed="${!this.nativeOptics}" ${this.#running || !this.bxtAvailable ? "disabled" : ""}>BlurXTerminator</button>
        </div>
        <p class="why">${this.nativeOptics
          ? "Sans IA · Atténue les déformations des étoiles et les petites traînées" + (project?.channels === 3 ? " et réduit les franges colorées." : ".")
          : "BlurXTerminator · Correct Only"}</p>
        ${this.nativeOptics && this.opticsReferences > 0 ? `<p class="why">${this.opticsReferences.toLocaleString("fr-FR")} étoiles de référence${this.opticsShapeCorrected ? `<br>Forme affinée sur ${this.opticsShapeCorrected.toLocaleString("fr-FR")} étoiles` : this.opticsRefined ? `<br>Profils affinés sur ${this.opticsRefined.toLocaleString("fr-FR")} étoiles isolées` : ""}${this.opticsPsfCorrected ? `<br>Forme corrigée par PSF locale sur ${this.opticsPsfCorrected.toLocaleString("fr-FR")} étoiles` : ""}</p>` : ""}` : ""}
      ${s.number === 5 && this.sharpParams ? this.sharpControls() : ""}
      ${s.number === 6 ? this.noise.engineHtml(this.#running) : ""}
      ${s.number === 6 ? this.noise.progressHtml() : ""}
      ${s.number === 8 && s.advice.level !== "unavailable" && (s.state === "todo" || s.adjustable) ? `<label class="lab" for="star-engine">Moteur</label>
        <select id="star-engine" ${this.#running ? "disabled" : ""}>
          <option value="sxt" ${this.starEngines.sxt ? "" : "disabled"} ${this.starEngine === "sxt" ? "selected" : ""}>StarXTerminator</option>
          <option value="starnet" ${this.starEngines.starnet ? "" : "disabled"} ${this.starEngine === "starnet" ? "selected" : ""}>StarNet</option>
        </select>` : ""}
      ${s.number === 8 && (project?.hasStarLayers || this.starPreviewReady) ? `<div class="gradient-tools" aria-label="Calque affiché">
        ${[["original", "Image étirée"], ["object", "Sans étoiles"], ["stars", "Étoiles seules"]].map(([key, text]) =>
          `<button type="button" data-star-layer="${key}" aria-pressed="${this.starLayer === key}">${text}</button>`).join("")}</div>` : ""}
      ${(s.number === 9 || s.number === 10) && project?.hasStarLayers ? `<div class="adv">
        <b>Réintégration des étoiles</b>
        <label for="stars-amount">Quantité d’étoiles <output for="stars-amount">${this.starsAmount} %</output></label>
        <input id="stars-amount" type="range" min="0" max="100" value="${this.starsAmount}">
        <label for="stars-size">Taille des étoiles <output for="stars-size">${this.starsSize} %</output></label>
        <input id="stars-size" type="range" min="0" max="100" value="${this.starsSize}">
        <details class="advanced"><summary>Réglages fins des étoiles</summary>
          ${this.starsV2 ? "" : '<p class="why">Ancien profil de taille. Modifier ces réglages active le nouveau profil.</p>'}
          <label for="stars-brightness">Luminosité <output for="stars-brightness">${this.starsV2?.brightness ?? 100} %</output></label>
          <input id="stars-brightness" type="range" min="0" max="200" value="${this.starsV2?.brightness ?? 100}">
          ${this.boost.params?.bands==="mono" || project.channels===1 ? "" : `<label for="stars-saturation">Saturation des étoiles <output for="stars-saturation">${this.starsV2?.saturation ?? 100} %</output></label>
          <input id="stars-saturation" type="range" min="0" max="200" value="${this.starsV2?.saturation ?? 100}">`}
          <small>Ces réglages sont partagés avec l’export. La saturation ne restaure pas les couleurs des cœurs écrêtés.</small>
        </details>
      </div>` : ""}
      <div class="act" data-s="${state}">
        <div class="duo${showSkip || this.#running || s.number === 6 && this.noise.previewing ? " two" : ""}">
          <hp-action-button ${opticsRunning || (s.number === 12 && this.#running) || (s.number === 6 && (this.#running || this.noise.previewing)) ? "hidden" : ""}></hp-action-button>
          ${opticsRunning ? `<div class="optics-progress" role="progressbar"
            aria-label="Progression ${this.opticsName}" aria-valuemin="0" aria-valuemax="100">
            <span class="optics-percent" aria-hidden="true"></span>
            <span class="optics-blocks" aria-hidden="true">${"<span></span>".repeat(10)}</span>
          </div>` : ""}
          ${showSkip ? '<button type="button" class="btn ghost" data-a="skip">Passer</button>' : ""}
          ${this.#running || s.number === 6 && this.noise.previewing ? `<button type="button" class="btn ghost" data-a="cancel">${this.#solvingSky ? "Annuler la résolution" : "Annuler"}</button>` : ""}
        </div>
        ${continueWithoutCorrection ? '<button type="button" class="btn ghost" data-a="choose-sky">Choisir où mesurer</button>' : ""}
        ${isLoad && !project && !this.#running ? '<button type="button" class="btn ghost" data-stack-start>Empiler des images…</button>' : ""}
        ${isLoad && project && !this.#running ? '<button type="button" class="btn ghost" data-a="open">Ouvrir une autre image</button>' : ""}
        ${s.number === 1 && project && !this.#running && !project.sky ? `<details class="advanced">
          <summary>Champ de l’image</summary>
          <label>Hauteur en degrés <input data-sky-height type="number" step="any" min="0.01" max="180" placeholder="Automatique"></label>
          <p class="why">Laisse ce champ vide pour utiliser les données de l’image.</p>
        </details>
        <button class="btn ghost" type="button" data-a="solve-sky">Résoudre le champ avec ASTAP</button>` : ""}
        ${s.number === 4 && project && !project.sky && project.channels === 3 && !project.stretched && project.identity?.imageType === "osc"
          ? '<p class="why">Résous le champ à l’étape 1 pour utiliser Gaia.</p>' : ""}
        ${why}
        ${s.number === 3 && this.graxpertGradient ? cornerChart(this.graxpertCorners, this.graxpertSettings.division, project?.channels === 1) : ""}
        ${this.pendingChanges && s.number!==1 ? '<p class="draft-note">Réglages non appliqués : la suite utilisera le dernier résultat appliqué. Tes réglages restent conservés.</p>' : ""}
        ${opticsWarningHtml(this.opticsWarning && (s.number === 11 || (s.number === 5 && !!this.bxtSettings)))}
        ${s.number === 7 && s.state === "done" && project?.canRestartStretch && !this.#running
          ? '<button type="button" class="btn ghost" data-a="restart-stretch">Repartir avant l’étirement…</button>' : ""}
        ${s.number === 9 && this.boost.params?.paletteReset
          ? '<p class="why">La palette naturelle est proposée pour l’identification actuelle. Applique les réglages pour l’enregistrer.</p>' : ""}
        ${localStorage.getItem(DRAFT_PREFERENCE)==="true" ? '<button class="wiki-help" type="button" data-a="draft-preference">Redemander avant de quitter un aperçu</button>' : ""}
        ${next && project && !this.#running ? `<button type="button" class="next${done ? " go" : ""}" data-a="next">${picto(next.key, "")}<span>${done ? "Étape suivante" : "Ensuite"} : ${stepNumber(next.number)}. ${next.name}</span></button>` : ""}
      </div>
      ${project && s.state==="done" && !s.adjustable && variantPlan(project.history,project.restorable,s.number) ? '<button class="btn ghost" type="button" data-a="variant">Ajuster dans une variante…</button>' : ""}
      ${s.number <= 10 ? `<button class="wiki-help" type="button" data-wiki-article="${stepArticles[s.number - 1]}">En savoir plus</button>` : ""}
      ${this.advanced(s)}`;

    if (graxpertFocus) this.querySelector<HTMLElement>("#" + graxpertFocus)?.focus({preventScroll: true});
    const btn = this.querySelector<ActionButton>("hp-action-button")!;
    this.updateProcessingStatus();
    if (opticsRunning) this.renderOpticsProgress();
    const error = this.querySelector(".act .why.err");
    if (error) error.textContent = this.#error;
    const previewEvent=this.longPreviewEvent;
    btn.label = previewEvent ? this.previewLabel(previewEvent) : continueWithoutCorrection ? "Continuer sans corriger" : chooseSky ? "Choisir où mesurer" : label;
    btn.state = chooseSky || editDust || editStretch || editNoise || updateGaia ? "avail" : adjusting && !this.#running && !this.blocked(s) ? "reco" : this.#running ? state : identify ? (confirmed ? "ok" : "reco") : isLoad ? (project ? "avail" : "reco") : state;
    if (skipped && !this.#running) {
      btn.label = !resume ? "Étape passée" : direct ? "Réactiver cette étape" : "Réactiver dans une variante…";
      btn.state = resume ? "avail" : "off";
    }
    btn.addEventListener("run", () => {
      if (skipped) {
        if (resume) this.emit({ type: "variant", step: s.number });
        return;
      }
      if (s.number === 12 && (editDust || state === "avail")) {
        this.emit({ type: "run", step: s.number, params: null });
        return;
      }
      if (continueWithoutCorrection) {
        this.emit({ type: "skip", step: s.number });
        return;
      }
      if (chooseSky) {
        this.gradient.startManual();
        return;
      }
      if (updateGaia) {
        this.emit({ type: "gaia", apply: false });
        return;
      }
      const currentPreview = this.longPreviewEvent;
      if(currentPreview && !this.blocked(s)){this.emit(currentPreview);return;}
      if (editNoise && !this.adjusting(s)) {
        this.noise.expanded = true;
        this.render();
        this.querySelector<HTMLElement>("#noise-intensity")?.focus();
        return;
      }
      if (editStretch && !this.adjusting(s)) {
        this.#stretch.openAdvanced();
        return;
      }
      const draft = this.#identify.draft;
      if (identify && draft) {
        if (!confirmed) this.emit({ type: "confirm", identity: { ...draft } });
      } else if (isLoad) this.emit({ type: "open" });
      else if (this.isExport(s)) {
        if (state !== "off") this.emit({ type: "export", options: this.finishOptions });
      } else if (this.blocked(s) || state === "off" || (state === "ok" && !this.adjusting(s))) return;
      else if (s.number === 4 && this.colorUsesGaia) this.emit({type: "gaia", apply: true});
      else
        this.emit({
          type: "run",
          step: s.number,
          params: s.number === 8 ? {engine: this.starEngine} : this.isStretch(s) ? this.#stretch.params : this.isCrop(s) ? this.#crop.params : s.number === 3 ? (this.graxpertGradient ? this.graxpertSettings : this.gradient.params) : s.number === 4 ? this.color.params : s.number === 6 ? this.noise.params : s.number === 9 ? this.boost.params : this.#params,
        });
    });
    this.querySelector('[data-a="draft-preference"]')?.addEventListener("click",()=>{localStorage.removeItem(DRAFT_PREFERENCE);this.render();});
    this.querySelector('[data-a="open"]')?.addEventListener("click", () => this.emit({ type: "open" }));
    if (identify) this.#identify.bind(this);
    this.querySelector('[data-a="variant"]')?.addEventListener("click",()=>this.emit({type:"variant",step:s.number}));
    this.querySelector('[data-a="restart-stretch"]')?.addEventListener("click", () => this.emit({ type: "restart-stretch" }));
    this.querySelector('[data-a="skip"]')?.addEventListener("click", () => this.emit({ type: "skip", step: s.number }));
    this.querySelector('[data-a="choose-sky"]')?.addEventListener("click", () => this.gradient.startManual());
    this.querySelector('[data-a="solve-sky"]')?.addEventListener("click", () => {
      const field = this.querySelector<HTMLInputElement>("[data-sky-height]");
      if (field && !field.reportValidity()) return;
      this.emit({type: "solve-sky", height: field?.value ? field.valueAsNumber : undefined});
    });
    this.querySelectorAll<HTMLButtonElement>("[data-color-method]").forEach(button => button.addEventListener("click", () => {
      const method = button.dataset.colorMethod === "gaia" ? "gaia" : "integrated";
      if (this.colorUsesGaia === (method === "gaia")) return;
      const previous=this.colorUsesGaia?"gaia":"integrated";
      if(this.color.params)this.#colorVariants[previous]=structuredClone(this.color.params);
      const restored=this.#colorVariants[method];
      if(restored)this.color.params=structuredClone(restored);
      this.#colorChoice = method;
      this.color.dirty = true;
      this.#error = "";
      this.emit({type: "color"});
      this.querySelector<HTMLElement>(`[data-color-method="${method}"]`)?.focus({preventScroll: true});
    }));
    this.querySelectorAll<HTMLButtonElement>("[data-optics-engine]").forEach(button => {
      button.onclick = () => {
        const native = button.dataset.opticsEngine === "integrated";
        if (native === this.nativeOptics || this.#running) return;
        this.nativeOptics = native;
        this.opticsPreviewState = "idle";
        this.opticsDirty = true;
        this.opticsWarning = false;
        this.opticsReferences = 0;
        this.opticsRefined = 0;
        this.opticsPsfCorrected = 0;
        this.opticsShapeCorrected = 0;
        this.#error = "";
        this.render();
        this.emit({type:"optics-options"});
      };
    });
    this.querySelector('[data-a="cancel"]')?.addEventListener("click", () => this.emit({ type: "cancel" }));
    this.querySelector('[data-a="next"]')?.addEventListener("click", () => next && this.emit({ type: "select", step: next.number }));
    if (this.isStretch(s)) this.#stretch.bind(this);
    this.querySelector<HTMLSelectElement>("#star-engine")?.addEventListener("change", event => {
      this.starEngine = (event.currentTarget as HTMLSelectElement).value;this.starDirty=true;this.starPreviewReady=false;this.emit({type:"star-engine"});this.render();
    });
    this.querySelectorAll<HTMLButtonElement>("[data-star-layer]").forEach(button => button.addEventListener("click", () => {
      this.starLayer = button.dataset.starLayer ?? "object";
      this.render();
      this.emit({type: "star-layer", layer: this.starLayer});
    }));
    if (this.isExport(s)) {
      this.#export.bind(this);
      const requestPreview = () => this.emit({
        type: "finish-preview", options: this.finishOptions,
      });
      bindStarControls(this, this, requestPreview);
      this.#export.onDecorationChange = requestPreview;
      this.querySelector('[data-a="finish-preview"]')?.addEventListener("click", requestPreview);
    }
    if (this.isCrop(s)) this.#crop.bind(this);
    if (s.number === 3) {
      this.gradient.bind(this);
      this.querySelectorAll<HTMLButtonElement>("[data-gradient-engine]").forEach(button => button.addEventListener("click", () => {
        this.graxpertGradient = button.dataset.gradientEngine === "graxpert";
        this.gradient.tool = null;
        this.gradient.dirty = true;
        this.render();
        this.emit({type: "gradient-engine"});
      }));
      this.querySelector<HTMLSelectElement>("#graxpert-correction")?.addEventListener("change", event => {
        this.#graxpertExplicit = true;
        this.graxpertSettings.division = (event.currentTarget as HTMLSelectElement).value === "division";
        this.querySelector("#graxpert-hint")!.textContent = correctionHint(this.graxpertSettings.division);
        this.gradient.dirty = true;
        this.updateButton();
        this.emit({type: "gradient-engine"});
      });
      this.querySelector<HTMLInputElement>("#graxpert-smoothing")?.addEventListener("input", event => {
        this.graxpertSettings.smoothing = (event.currentTarget as HTMLInputElement).valueAsNumber;
        this.graxpertPreviewReady = false;
        this.graxpertCorners = null;
        this.querySelector(".corner-chart")?.remove();
        const output = this.querySelector("output[for=graxpert-smoothing]");
        if (output) output.textContent = `${this.graxpertSettings.smoothing} %`;
        this.gradient.dirty = true;
        this.updateButton();
        // Ne pas reconstruire le curseur sous le pointeur pendant le glissement.
        this.emit({type: "gradient-engine", sliding: true});
      });
      this.querySelector("#graxpert-smoothing")?.addEventListener("change", () => this.emit({type: "gradient-engine"}));
    }
    this.querySelectorAll<HTMLInputElement>("[data-optics-param]").forEach(input => input.addEventListener("input", () => {
      const key=input.dataset.opticsParam as keyof BlurOptions;
      Object.assign(this.opticsOptions,{[key]:input.type==="checkbox" ? input.checked : input.valueAsNumber});
      this.opticsOptions=blurOptions(this.opticsOptions);
      this.opticsDirty=true;this.sharpDirty ||= s.number===5;this.opticsWarning=false;this.opticsPreviewState="idle";
      if (input.type==="range") {const output=input.previousElementSibling?.querySelector("output");if(output)output.textContent=`${input.value} %`;}
      else this.render();
      this.updateButton();this.emit({type:"optics-options"});
    }));
    if (s.number === 4) this.color.bind(this);
    if (s.number === 5) {
      this.querySelectorAll<HTMLButtonElement>("[data-sharp-engine]").forEach(button => {
        button.onclick = () => {
          const bxt = button.dataset.sharpEngine === "bxt";
          if (bxt === this.#sharpBxt) return;
          this.#sharpBxt = bxt;
          this.sharpDirty = true;
    this.opticsWarning = false;
          this.opticsPreviewState = "idle";
          this.render();
          this.emit({type: "sharp"});
        };
      });
      for (const key of ["stars", "details"] as const) {
        this.querySelector<HTMLInputElement>("#bxt-" + key)?.addEventListener("input", event => {
          const input = event.currentTarget as HTMLInputElement;
          this.querySelector("output[for=bxt-" + key + "]")!.textContent = input.value + " %";
          this.opticsPreviewState = "idle";
          this.setSharp(key, input.valueAsNumber);
        });
      }
      this.querySelector<HTMLInputElement>("#sharp-strength")?.addEventListener("input", event => {
        const input = event.currentTarget as HTMLInputElement;
        this.setSharp("strength", input.valueAsNumber);
        const value = this.querySelector("output[for=sharp-strength]");
        if (value) value.textContent = `${input.value} %`;
      });
      this.querySelector<HTMLInputElement>("#sharp-protect")?.addEventListener("change", event => {
        this.setSharp("protectStars", (event.currentTarget as HTMLInputElement).checked);
      });
    }
    if (s.number === 6) this.noise.bind(this);
    if (s.number === 9) {
      this.boost.bind(this, this.#running);
      bindStarControls(this, this, () => this.emit({type:"boost"}));
    }
    this.querySelector('[data-a="edit-crop"]')?.addEventListener("click", () => {
      this.#crop.editing = true;
      this.render();
      this.emit({ type: "crop" });
    });
    this.querySelector('[data-a="reveal"]')?.addEventListener("click", () => this.emit({ type: "reveal", path: this.#files[0] }));
    if (objectSelection) {
      const input = this.querySelector<HTMLInputElement>("#objName");
      input?.focus({preventScroll: true});
      input?.setSelectionRange(...objectSelection);
    }
  }

  private sharpControls(): string {
    const bxt = this.bxtSettings;
    const disabled = this.#running ? "disabled" : "";
    const slider = (key: "stars" | "details", label: string, max: number) => `<label for="bxt-${key}">${label}
      <output for="bxt-${key}">${this.#bxt[key]} %</output></label>
      <input id="bxt-${key}" type="range" min="0" max="${max}" value="${this.#bxt[key]}" ${disabled}>`;
    return `<div class="gradient-tools" role="group" aria-label="Moteur de netteté">
      <button type="button" data-sharp-engine="integrated" aria-pressed="${!bxt}" ${disabled}>HelloPhotons</button>
      <button type="button" data-sharp-engine="bxt" aria-pressed="${!!bxt}" ${this.#running || !this.bxtAvailable ? "disabled" : ""}>BlurXTerminator</button>
    </div>
    ${!this.bxtAvailable ? '<p class="why">BlurXTerminator nécessite le CLI RC Astro et une licence active.</p>' : ""}
    ${bxt && this.bxtAvailable ? `<div class="adv">
      ${slider("stars", "Netteté des étoiles", 70)}
      ${slider("details", "Détails de l’objet", 100)}
      </div>` : ""}`;
  }

  private setSharp(key: string, value: number | boolean): void {
    if (!this.sharpParams) return;
    if (this.#sharpBxt && (key === "stars" || key === "details")) this.#bxt[key] = Number(value);
    else this.#params![key] = value;
    this.sharpDirty = true;
    this.opticsWarning = false;
    this.updateButton();
    this.emit({ type: "sharp" });
  }

  /** Étape 2 à faire, ou faite et encore ajustable, avec un cadre proposé. */
  private isCrop(s: StepView): boolean {
    return s.number === 2 && !!this.#project && (s.state === "todo" || s.adjustable) && !!this.#params?.frame;
  }

  /** Étape 10 avec une image ouverte : formats, bouton « Exporter ». */
  private isExport(s: StepView): boolean {
    return s.number === 10 && !!this.#project;
  }

  /** Le retour d'export : combien de fichiers, lesquels, et où les trouver. */
  private filesHtml(): string {
    const n = this.#files.length;
    const names = this.#files.map((f) => `<li>${f.split(/[\\/]/).pop()}</li>`).join("");
    const where = /Mac/i.test(navigator.userAgent) ? "le Finder" : /Win/i.test(navigator.userAgent) ? "l’Explorateur" : "le dossier";
    return `<div class="done-files" role="status"><p class="why">${n} fichier${n > 1 ? "s" : ""} enregistré${n > 1 ? "s" : ""} :</p><ul>${names}</ul>
      <button type="button" class="btn ghost" data-a="reveal">Afficher dans ${where}</button></div>`;
  }

  private loadInfo(): string {
    const p = this.#project;
    if (!p) return '<div class="diag"><div><b>Aucune image ouverte</b><small>Ton image empilée, au format FITS, XISF ou TIFF.</small></div></div>';
    return this.#identify.html();
  }

  /** Étape faite dont l'utilisateur a changé les réglages : le bouton propose de les appliquer. */
  private adjusting(s: StepView): boolean {
    return s.state === "done" && ((this.isStretch(s) && this.#stretch.dirty) || (this.isCrop(s) && this.#crop.dirty)
      || (s.number === 11 && s.adjustable && this.opticsDirty)
      || (s.number === 3 && s.adjustable && this.gradient.dirty)
      || (s.number === 4 && s.adjustable && this.color.dirty)
      || (s.number === 5 && s.adjustable && this.sharpDirty)
      || (s.number === 6 && s.adjustable && this.noise.dirty)
      || (s.number === 8 && s.adjustable && this.starDirty)
      || (s.number === 9 && s.adjustable && this.boost.dirty));
  }

  /** Met à jour le bouton principal sans redessiner le panneau (les curseurs restent en main). */
  private updateButton(): void {
    const s = this.#step;
    const btn = this.querySelector<ActionButton>("hp-action-button");
    if (!s || !btn || this.#running) return;
    if (!this.adjusting(s)) {
      if (this.longPreviewEvent) btn.label = this.previewLabel(this.longPreviewEvent);
      else if (this.isStretch(s) && s.state !== "done") btn.label = this.actionLabel(s);
      return;
    }
    btn.label = this.longPreviewEvent ? this.previewLabel(this.longPreviewEvent) : this.adjustmentLabel(s);
    btn.state = "reco";
    const why = this.querySelector(".act .why");
    if (why)
      why.textContent = this.isCrop(s)
        ? "Cadre modifié. Applique-le pour refaire le recadrage à partir de l’image d’avant."
        : s.number === 5
          ? "Applique les réglages pour remplacer la netteté précédente."
        : s.number === 9
          ? "Applique les réglages pour remplacer la finition précédente."
          : s.number === 6 ? this.#project?.noiseReplaysLater
            ? "La loupe montre le réglage. À l’application, les traitements suivants seront recalculés."
            : "Applique les réglages pour remplacer la réduction du bruit précédente."
          : "Réglages modifiés : l’aperçu montre le résultat. Applique-les pour remplacer l’étirement.";
  }

  private adjustmentLabel(s: StepView): string {
    if (s.number === 4 || s.number === 5) return this.actionLabel(s);
    return s.number === 6 && this.#project?.noiseReplaysLater
      ? `Appliquer avec ${this.noiseEngineLabel()} et recalculer la suite`
      : s.number === 6 ? `Appliquer avec ${this.noiseEngineLabel()}` : "Appliquer les nouveaux réglages";
  }

  private previewLabel(event: PanelEvent): string {
    if (event.type === "optics-preview") return `Prévisualiser ${this.opticsName}`;
    if (event.type === "star-preview") return "Prévisualiser la séparation";
    if (event.type === "graxpert-gradient-preview") return "Prévisualiser GraXpert";
    if (event.type === "gaia") return "Prévisualiser l’étalonnage Gaia";
    return `Prévisualiser ${this.noiseEngineLabel()}`;
  }

  private noiseEngineLabel(): string {
    return this.noise.engineName;
  }

  private actionLabel(s: StepView): string {
    if (s.number === 5 && this.sharpParams) return this.bxtSettings ? "Appliquer avec BlurXTerminator" : "Appliquer avec HelloPhotons";
    if (s.number === 6 && this.noise.params) return `Appliquer avec ${this.noiseEngineLabel()}`;
    if (s.number === 4) return this.colorUsesGaia ? "Étalonner les couleurs"
      : this.color.narrowband ? "Équilibrer les canaux" : "Équilibrer les couleurs";
    const sky = this.gradient.view?.analysis;
    if (s.number === 3 && !this.graxpertGradient && sky?.possibleVignetting && sky.degree === 1) return "Corriger la pente";
    return this.isStretch(s) && this.#stretch.params?.custom ? "Appliquer l’étirement" : s.action;
  }

  /** Étape 7 à faire, avec des réglages GHS : on montre l'histogramme et les réglages. */
  private isStretch(s: StepView): boolean {
    return s.number === 7 && (s.state === "todo" || s.adjustable) && Array.isArray(this.#params?.channels);
  }

  private graxpertOptions(): string {
    const { division, smoothing } = this.graxpertSettings;
    const disabled = this.#running || this.gradient.pending ? "disabled" : "";
    return `<div class="adv graxpert-options">
      <label for="graxpert-correction">Correction</label>
      <div class="graxpert-select">
        <select id="graxpert-correction" aria-describedby="graxpert-hint" ${disabled}>
          <option value="subtraction" ${!division ? "selected" : ""}>Soustraction</option>
          <option value="division" ${division ? "selected" : ""}>Division</option>
        </select>
      </div>
      <small id="graxpert-hint">${correctionHint(division)}</small>
    </div>
    <div class="adv graxpert-smoothing">
      <label for="graxpert-smoothing">Lissage <output for="graxpert-smoothing">${smoothing} %</output></label>
      <input id="graxpert-smoothing" type="range" min="0" max="100" value="${smoothing}" ${disabled}>
    </div>`;
  }

  private advanced(s: StepView): string {
    if ((s.number === 11 && !this.nativeOptics) || (s.number === 5 && !!this.bxtSettings)) return `<details class="advanced optics-options">${ADVANCED_SUMMARY}${opticsOptionsHtml(this.opticsOptions,s.number===5,this.#running)}</details>`;
    if (this.isExport(s)) return this.#export.decorationHtml() + this.#export.advancedHtml(this.#running);
    if (s.number === 3 && this.graxpertGradient) return "";
    if (s.number === 3) return this.gradient.html(this.#running);
    if (s.number === 4) return this.color.html(this.#running, this.gaiaAvailable);
    if (s.number === 5 && this.sharpParams && !this.bxtSettings && this.sharp?.reliable) {
      const disabled = this.#running ? "disabled" : "";
      const strength = Number(this.sharpParams.strength);
      return `<details class="advanced sharp-options">${ADVANCED_SUMMARY}
        <div class="adv"><label for="sharp-strength">Force <output for="sharp-strength">${strength} %</output></label>
        <input id="sharp-strength" type="range" min="0" max="100" value="${strength}" ${disabled}>
        <label><input id="sharp-protect" type="checkbox" ${this.sharpParams.protectStars ? "checked" : ""} ${disabled}> Protéger les étoiles brillantes</label></div>
      </details>`;
    }
    if (s.number === 6) return this.noise.advancedHtml(this.#running);
    if (s.number === 9) return this.boost.html(this.#running);
    if (this.isCrop(s)) {
      const edit =
        s.state === "done" && !this.#crop.editing && !this.#running
          ? '<button type="button" class="btn ghost" data-a="edit-crop">Modifier le cadre</button>'
          : "";
      return edit + this.#crop.html(this.#running);
    }
    return this.isStretch(s) ? `<div class="ghs">${this.#stretch.html(this.#running)}</div>` : "";
  }
}

customElements.define("hp-step-panel", StepPanel);
