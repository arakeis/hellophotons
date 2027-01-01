import { displayPercent, display, errorText, escapeHtml, native, rich as messageWithLinks, sessionLanguage, t } from "../i18n/session.ts";
import { invoke } from "../i18n/ipc.ts";
import { htmlNumber } from "./html-number.ts";
import { OperationProgress } from "./operation-progress";
import { appliedStarEngine, sameSettings, stepStatus } from "./step-status";
import { appliedColor } from "./color-method";
import { variantPlan } from "./variant-plan";
import { DRAFT_PREFERENCE } from "./draft-navigation";
import { DraftStore } from "./draft-store";
import { validSavedDraft } from "./saved-drafts";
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
import { ADVANCED_SUMMARY, automaticSettingsButton, engineRow, picto, SPINNER } from "./icons";
import { DustForm, type DustEdit, type DustSearch, type DustView } from "./dust-form";
import type { ShareAction } from "./dust-share";
import { GradientForm, type GradientParams } from "./gradient-form";
import { cornerChart, correctionHint, graxpertAdvice, suggestDivision, type CornerGaps } from "./graxpert-gradient";
import type { Origin } from "./stack-model";
import { IdentifyForm } from "./identify";
import { NoiseForm, type NoiseParams, type NoiseWarning } from "./noise-form";
import { type GhsParams, StretchForm } from "./stretch-form";
import { rich } from "../wiki/terms";
import { scienceButton, scienceFor } from "../wiki/science/topics.ts";
import { stepArticles } from "../wiki/content";
import { adviceText, stepName } from "./step-text.ts";
import { wikiHtml, wikiTerm } from "./wiki-text.ts";
import type { FilterChoice } from "./filter-model.ts";

/** Ce que le panneau demande à l'application. */
export type PanelEvent =
  | { type: "resume-recorded" }
  | { type: "run"; step: number; params: unknown; green?: number | null }
  | { type: "skip"; step: number }
  | { type: "restart-stretch" }
  | { type: "variant"; step: number }
  | { type: "cancel" }
  | { type: "discard" }
  | { type: "select"; step: number }
  | { type: "open" }
  | { type: "confirm"; identity: Identity }
  | { type: "color-filter"; choice: FilterChoice }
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
  | { type: "star-locate" }
  | { type: "star-engine" }
  | { type: "graxpert-gradient-preview" }
  | { type: "gradient-engine"; sliding?: boolean }
  | { type: "sharp" }
  | { type: "noise-locate" }
  | { type: "noise-gentler"; warning: NoiseWarning }
  | { type: "color" }
  | { type: "crop" }
  | { type: "gradient" }
  | { type: "gradient-tool"; focusImage?: boolean }
  | { type: "dust-edit"; edit: DustEdit }
  | { type: "dust-search"; what: DustSearch }
  | { type: "dust-share"; action: ShareAction }
  | { type: "dust-focus" };

import { nextPendingStep, stepNumber } from "./step-navigation";
export { nextPendingStep, stepOrder, stepNumber } from "./step-navigation";

export interface SharpPreparation {
  advice: StepView["advice"];
  reliable: boolean;
}

export class StepPanel extends HTMLElement {
  #historical = false;
  #historicalDustEdits: DustEdit[] = [];
  #importedDrafts = new Map<number, ReturnType<StepPanel["snapshot"]>>();
  savedDrafts(): unknown[] {
    this.captureDraft();
    const latest = new Map<number, ReturnType<StepPanel["snapshot"]>>();
    for (const draft of [...this.#importedDrafts.values(), ...this.#drafts.values()] as ReturnType<StepPanel["snapshot"]>[]) {
      if (draft.step) latest.set(draft.step, draft);
    }
    return [...latest.values()].filter(draft => draft.pending);
  }
  restoreDrafts(values: unknown): void {
    this.#importedDrafts.clear();
    if (!Array.isArray(values) || values.length > 100) return;
    for (const value of values) {
      if (!validSavedDraft(value)) continue;
      this.#importedDrafts.set(value.step, structuredClone(value));
    }
  }
  get historical(): boolean { return this.#historical; }
  get historicalDustEdits(): DustEdit[] { return structuredClone(this.#historicalDustEdits); }
  rekeyDraft(key: string): void {
    this.#drafts.set(key, this.snapshot());
    this.#draftSource = "";
  }
  loadRecordedDust(view: DustView): void {
    if (!this.dust.view) {
      this.dust.update(structuredClone(view));
    }
    this.#baseline = structuredClone(view);
    this.render();
  }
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
    this.refreshGradientAnalysis();
  }

  /** Une mesure ne doit pas recréer le curseur encore tenu au clavier ou à la souris. */
  private refreshGradientAnalysis(): void {
    const s = this.#step;
    if (!s || s.number !== 3 || this.graxpertGradient || this.#running || !this.querySelector("#gradient-strength")) {
      this.render();
      return;
    }
    this.keepSliderStill(() => {
      if (!this.#error) this.querySelector(".act .why.err")?.remove();
      const advice = this.advice(s);
      const diag = this.querySelector(".diag");
      const measuring = this.gradient.pending;
      const title = diag?.querySelector("b");
      const sentence = diag?.querySelector("small");
      if (title) title.textContent = measuring ? t("steps.stepPanel.measuringTheSkyBackground") : advice.title;
      if (sentence) sentence.textContent = measuring ? "" : advice.sentence;
      diag?.classList.toggle("vignette", !measuring && !!this.gradient.view?.analysis.possibleVignetting);
      const template = document.createElement("template");
      template.innerHTML = this.gradient.html(false);
      const hint = this.querySelector("#gradient-mode-hint");
      if (hint) hint.textContent = template.content.querySelector("#gradient-mode-hint")?.textContent ?? "";
      this.updateActions(s);
    });
  }

  get sharpParams(): Record<string, unknown> | null {
    return this.#step?.number === 5 && (this.#step.state === "todo" || this.#step.adjustable)
      ? this.bxtSettings ?? this.#params : null;
  }

  #running = false;
  #automatic = false;
  opticsPreviewState: "idle" | "running" | "ready" = "idle";
  #progress = new OperationProgress();
  #showBlocks = false;
  #cancellable = false;
  #cancelPending = false;
  #cancelled = false;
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
  readonly dust = new DustForm();
  /** Les fichiers du dernier export, montrés sous le bouton de l'étape 10. */
  #files: string[] = [];

  constructor() {
    super();
    this.addEventListener("click", event => {
      const button = (event.target as Element).closest<HTMLButtonElement>("[data-reset-settings]");
      if (button && this.#step && !this.#running) void this.resetAutomatic(this.#step, button);
    });
    this.#identify.onChange = () => this.render();
    this.#identify.onDraftInput = () => this.updateButton();
    this.#stretch.onPreview = () => this.emit({ type: "preview" });
    this.#stretch.onChange = () => this.updateButton();
    this.#stretch.onGreenPreview = (intensity, compare) => {
      this.updateButton();
      this.emit({ type: "green-preview", intensity, compare });
    };
    this.#export.onChange = () => this.render();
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
    this.color.onFilter = choice => this.emit({type: "color-filter", choice});
    this.color.onMethod = method => {
      this.#colorChoice = method;
      this.#colorVariants = {};
      this.#legacyGaiaEdit = method === "gaia" && !this.color.params?.responseProfile
        && appliedColor(this.#project?.history ?? []) === "legacy-gaia";
      this.color.onChange();
    };
    this.color.onChange = () => {
      if (this.#colorChoice === null && this.color.view?.gaiaColors?.length) this.#colorChoice = "gaia";
      this.#error = "";
      this.emit({ type: "color" });
    };
    this.gradient.onChange = (controlsUnchanged) => {
      this.#error = "";
      if (controlsUnchanged) this.refreshGradientAnalysis();
      else this.render();
      this.emit({ type: "gradient" });
    };
    this.gradient.onTool = (focusImage) => {
      this.render();
      this.emit({ type: "gradient-tool", focusImage });
    };
    this.dust.onEdit = edit => {
      this.updateButton();
      this.emit({ type: "dust-edit", edit });
    };
    this.dust.onSearch = what => this.emit({ type: "dust-search", what });
    this.dust.onShare = action => {
      this.render();
      this.emit({ type: "dust-share", action });
    };
    this.dust.onFocus = () => {
      this.render();
      this.emit({ type: "dust-focus" });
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
  #baseline: unknown;
  #previewRequested = false;
  #previewWork = false;
  #legacyGaiaEdit = false;

  private get settings(): unknown {
    switch (this.#step?.number) {
      case 1: return this.#identify.draft;
      case 2: return this.#crop.params;
      case 3: return this.graxpertGradient ? this.graxpertSettings : this.gradient.params;
      case 4: return { gaia: this.colorUsesGaia, params: this.color.params };
      case 5: return this.bxtSettings ?? this.sharpParams;
      case 6: return this.noise.params;
      case 7: return { stretch: this.#stretch.params, green: this.#stretch.greenDraft };
      case 8: return this.starEngine;
      case 9: return this.boost.params;
      case 11: return this.nativeOptics ? "integrated" : this.opticsOptions;
      case 12: return this.#historical ? this.dust.view : null;
      default: return null;
    }
  }

  private get settingsChanged(): boolean {
    const s = this.#step;
    if (!s || !this.#project || (s.state !== "todo" && !s.adjustable && s.number !== 1)) return false;
    return !sameSettings(this.settings, this.#baseline)
      || (s.number === 1 && this.#identify.hasUnconfirmedObject)
      || (s.number === 3 && !this.graxpertGradient && this.gradient.polygonDraft.length > 0)
      || (s.number === 9 && !!this.boost.params?.paletteReset && this.boost.dirty)
      || (s.number === 4 && s.state === "done" && !!this.#project.colorFilterChanged)
      || (s.number === 12 && !!this.dust.view?.changed);
  }

  get hasUnappliedDraft(): boolean { return this.settingsChanged || this.#previewRequested; }

  stopStretchPreview(): void { this.#stretch.unload(); }

  discardDraft(): void {
    this.#drafts.delete(this.#draftSource);
    this.#draftSource = "";
    this.#previewRequested = false;
    if (this.#step?.number === 1) this.#identify.reset();
  }

  prepareNoise(data: Parameters<NoiseForm["prepare"]>[0], applied: boolean): void {
    const updateBaseline = !applied && !this.noise.dirty && !this.settingsChanged;
    this.noise.prepare(data, applied);
    if (updateBaseline) this.#baseline = structuredClone(this.settings);
    this.render();
  }

  showNoiseFeedback(feedback: Parameters<NoiseForm["showWarning"]>[1]): void {
    this.keepSliderStill(() => this.noise.showWarning(this, feedback));
  }

  markPreviewRequested(): void {
    this.#previewRequested = true;
    this.updateButton();
  }
  private async resetAutomatic(s: StepView, button: HTMLButtonElement): Promise<void> {
    const source = this.#draftSource;
    const before = structuredClone(this.settings);
    const current = () => this.#step === s && this.#draftSource === source && !this.#running && sameSettings(this.settings, before);
    button.disabled = true;
    try {
      this.#error = "";
      if (s.number === 1) {
        const input = this.querySelector<HTMLInputElement>("[data-sky-height]");
        if (input) input.value = "";
      } else if (s.number === 2) {
        this.#crop.resetAutomatic();
      } else if (s.number === 3 && this.graxpertGradient) {
        this.graxpertSettings = {engine: "graxpert", smoothing: 10,
          division: suggestDivision(this.flatCoverage, this.gradient.view?.analysis)};
        this.#graxpertExplicit = false;
        this.gradient.dirty = true;
        this.emit({type: "gradient-engine"});
      } else if (s.number === 5 && this.bxtSettings || s.number === 11) {
        this.opticsOptions = blurOptions(null);
        this.opticsDirty = true;
        if (s.number === 5) {
          this.#bxt = {engine: "bxt", stars: 50, details: 50};
          this.sharpDirty = true;
        }
        this.opticsPreviewState = "idle";
        this.opticsWarning = false;
        this.emit({type: "optics-options"});
      } else if (s.number === 6 && this.noise.params && this.noise.preparation) {
        this.noise.params = {...this.noise.preparation.suggested, engine: this.noise.params.engine};
        this.noise.dirty = true;
        this.emit({type: "noise"});
      } else if (s.number === 7) {
        await this.#stretch.reset(undefined, current);
        if (this.#step !== s || this.#running) return;
      } else if (s.number === 9) {
        this.resetStarMix();
        this.boost.resetAutomatic();
      } else if (s.number === 10) {
        this.resetStarMix();
        this.#export.workspace = null;
        this.emit({type: "finish-preview", options: this.finishOptions});
      } else if (s.number === 12) {
        this.emit({type: "dust-search", what: {type: "automatic"}});
      } else if (s.number === 3 || s.number === 4 || s.number === 5) {
        const proposed = await invoke<Record<string, unknown>>("default_params", {step: s.number, automatic: true, recorded: this.#historical});
        if (!current()) return;
        if (s.number === 3 && this.gradient.params) {
          const defaults = proposed as unknown as GradientParams;
          // Les repères posés à la main ont leur propre commande.
          this.gradient.params = {...this.gradient.params, intensity: defaults.intensity, fineness: defaults.fineness};
          this.gradient.dirty = this.gradient.pending = true;
          this.emit({type: "gradient"});
        } else if (s.number === 4) {
          this.color.params = proposed as unknown as ColorParams;
          this.color.dirty = true;
          this.emit({type: "color"});
        } else if (s.number === 5) {
          this.#params = proposed;
          this.sharpDirty = true;
          this.emit({type: "sharp"});
        }
      }
      if (this.#step !== s || this.#running) return;
      this.render();
      const restored = this.querySelector<HTMLButtonElement>("[data-reset-settings]");
      const details = restored?.closest("details");
      if (details) details.open = true;
      restored?.focus({preventScroll: true});
    } catch (error) {
      if (this.#step === s) this.error = t("steps.stepPanel.couldNotRestoreAutomaticSettings", { detail: errorText(error) });
    } finally {
      if (button.isConnected) button.disabled = false;
    }
  }

  private resetStarMix(): void {
    if (!this.#project?.hasStarLayers) return;
    this.starsAmount = this.starsSize = 100;
    this.starsV2 = {brightness: 100, saturation: 100};
  }

  private snapshot() {
    return { step:this.#step?.number, pending:this.hasUnappliedDraft, dustView:this.dust.view, dustSelected:this.dust.selected, dustEdits:this.#historicalDustEdits,
      previewRequested: this.#previewRequested, baseline: this.#baseline, params:this.#params, sharpBxt:this.#sharpBxt,bxt:this.#bxt,opticsOptions:this.opticsOptions,sharpDirty:this.sharpDirty,opticsDirty:this.opticsDirty,nativeOptics:this.nativeOptics,
      gradient:this.gradient.params,gradientDirty:this.gradient.dirty,graxpert:this.graxpertGradient,graxpertSettings:this.graxpertSettings,graxpertExplicit:this.#graxpertExplicit,
      noise:this.noise.params,noiseDirty:this.noise.dirty,noiseDrafts:this.noise.drafts,
      colorVariants:this.#colorVariants,color:this.color.params,colorDirty:this.color.dirty,colorChoice:this.#colorChoice,
      crop:this.#crop.params,cropDirty:this.#crop.dirty,cropEditing:this.#crop.editing,
      greenDraft:this.#stretch.greenDraft,stretch:this.#stretch.params,stretchOrigin:this.#stretch.origin,stretchDirty:this.#stretch.dirty,
      boost:this.boost.params,boostDirty:this.boost.dirty,starDirty:this.starDirty,starEngine:this.starEngine };
  }
  private captureDraft(): void {if(this.#draftSource)this.#drafts.set(this.#draftSource,this.snapshot());}
  leaveStep():void {this.captureDraft();this.#draftSource="";}
  resetDrafts(): void {this.#drafts.clear();this.#importedDrafts.clear();this.#draftSource="";}
  applied(): void {this.captureDraft();this.#draftSource="";this.#skipDraftRestore=true;}
  get pendingChanges(): boolean {
    const s=this.#step;if(!s || !this.#project || s.number===10)return false;
    if(s.number===1)return this.#identify.dirty;
    if (s.number === 12 && !this.dust.count) return this.hasUnappliedDraft;
    return s.state === "todo" && s.advice.level !== "unavailable" || this.hasUnappliedDraft;
  }
  private get longPreviewEvent(): PanelEvent | null {
    const s=this.#step;if(!s)return null;
    if (s.number === 4 && this.setupBlocked) return null;
    if (s.number === 4 && this.#legacyGaiaEdit && this.colorUsesGaia && !this.gaiaPreviewReady) return {type: "gaia", apply: false};
    if (!this.pendingChanges) return null;
    if((s.number===11 || s.number===5 && !!this.bxtSettings) && this.opticsPreviewState!=="ready")return {type:"optics-preview"};
    if(s.number===3 && this.graxpertGradient && !this.graxpertPreviewReady)return {type:"graxpert-gradient-preview"};
    if(s.number===4 && this.colorUsesGaia && !this.gaiaPreviewReady)return {type:"gaia",apply:false};
    if(s.number===6 && this.noise.params?.engine!=="integrated" && !this.noise.previewReady)return {type:"noise-preview"};
    if(s.number===8 && !this.starPreviewReady)return {type:"star-preview"};
    return null;
  }
  get draftApplication(): PanelEvent | null {
    if (this.#historical) return {type: "resume-recorded"};
    const s=this.#step;if(!s || this.blocked(s) || this.longPreviewEvent)return null;
    if(s.number===1) {const identity=this.#identify.draft;return identity && !this.#identify.hasUnconfirmedObject?{type:"confirm",identity:{...identity}}:null;}
    if(s.number===7 && this.#stretch.greenDirty && !this.stretchDirty)return {type:"green-apply",intensity:this.#stretch.greenDraft??0};
    if(s.number===4 && this.colorUsesGaia)return {type:"gaia",apply:true};
    const params=s.number===8?{engine:this.starEngine}:this.isStretch(s)?this.#stretch.params:this.isCrop(s)?this.#crop.params:s.number===3?(this.graxpertGradient?this.graxpertSettings:this.gradient.params):s.number===4?this.color.params:s.number===5?this.sharpParams:s.number===6?this.noise.params:s.number===9?this.boost.params:this.#params;
    return {type:"run",step:s.number,params,green:this.stretchGreen};
  }

  /** Affiche une étape. `params` : réglages par défaut (null si l'étape n'a pas encore de traitement). */
  show(project: ProjectView | null, step: StepView, params: Record<string, unknown> | null, previewStretch: boolean, sourceKey = "", historical = false): void {
    this.captureDraft();
    this.#historical = historical;
    this.#historicalDustEdits = [];
    this.#stretch.recorded = historical;
    this.classList.toggle("historical-edit", historical);
    this.#draftSource=sourceKey;
    this.#project = project;
    this.#export.hasSky = !!project?.sky;
    const capture = project?.analysis?.header;
    this.#export.capture = capture ? {date: capture.dateObs, equipment: [capture.telescope, capture.camera].filter(Boolean).join(" · ")} : null;
    this.#step = step;
    this.#previewReady = this.#previewInLoupe = false;
    this.gaiaPreviewReady=this.graxpertPreviewReady=false;
    this.opticsWarning = savedOpticsWarning(project?.history ?? [],step.number);
    const previous = [...(project?.history ?? [])].reverse().find(e => e.step === step.number)?.params;
    this.nativeOptics = step.number === 11 && (previous?.engine === "integrated" || step.state === "todo");
    const report = previous?.report as {references?: number; refinedStars?: number; psfCorrectedStars?: number; shapeCorrectedStars?: number} | undefined;
    this.opticsReferences = Number(report?.references ?? 0);
    this.opticsRefined = Number(report?.refinedStars ?? 0);
    this.opticsShapeCorrected = Number(report?.shapeCorrectedStars ?? 0);
    this.opticsPsfCorrected = Number(report?.psfCorrectedStars ?? 0);
    const savedOptics = params?.optics ?? previous?.optics;
    this.opticsOptions = blurOptions(savedOptics);
    this.opticsDirty = false;
    this.#params = params;
    if (step.number === 8) {
      this.starDirty = false;
      this.starPreviewReady = false;
      this.starLayer = "object";
      this.starEngine = appliedStarEngine(project?.history ?? []) ?? (this.starEngines.sxt ? "sxt" : "starnet");
    }
    if (historical || step.number !== 12 || step.state !== "todo" && !step.adjustable) this.dust.reset();
    this.sharp = null;
    this.sharpDirty = false;
    this.#sharpBxt = step.number === 5 && params?.engine === "bxt";
    if (step.number === 5) {
      this.#bxt = {engine: "bxt", stars: Number(params?.stars ?? 50), details: Number(params?.details ?? 50)};
      if (this.#sharpBxt) this.#params = {strength: 50, protectStars: true};
    }
    this.#running = this.#automatic = false;
    this.opticsPreviewState = "idle";
    this.#progress.finish();
    this.#showBlocks = this.#cancellable = this.#cancelPending = this.#cancelled = false;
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
      capture ?? null, step.state === "todo", (project?.identity ?? project?.proposed)?.filterChoice,
    );

    if (project && step.number === 1) this.#identify.load(project);
    if (project && this.isCrop(step) && params) this.#crop.load(params as unknown as CropParams, step.state === "todo");
    if (project && this.isStretch(step) && params) {
      this.#stretch.configureGreen(project.greenIntensity);
      this.#stretch.load(params as unknown as GhsParams, project.channels, (step.state === "todo" || previewStretch) && !project.greenIntensity);
    }
    else this.#stretch.unload();
    this.#previewRequested = this.#previewWork = this.#legacyGaiaEdit = false;
    this.#baseline = structuredClone(step.number === 1 ? project?.identity ?? project?.proposed ?? this.settings : this.settings);
    const d=this.#drafts.get<ReturnType<typeof this.snapshot>>(sourceKey) ?? this.#importedDrafts.get(step.number);
    this.#importedDrafts.delete(step.number);
    if(d) {
      if(step.number===5) {this.#bxt=d.bxt;if(this.#sharpBxt)this.#params=d.params;else this.opticsOptions=blurOptions(d.opticsOptions);}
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
        this.#previewRequested = d.previewRequested;
        if (step.number === 6 && step.state === "todo" && d.noiseDirty) this.#baseline = d.baseline;
        if(step.number===11) this.nativeOptics=d.nativeOptics || !this.bxtAvailable;
        if(step.number===5 || step.number===11) {this.opticsOptions=blurOptions(d.opticsOptions);this.opticsDirty=d.opticsDirty;}
        if(step.number===5) {this.#params=d.params;this.#sharpBxt=d.sharpBxt;this.sharpDirty=d.sharpDirty;}
        if(step.number===3) {this.graxpertGradient=d.graxpert;this.graxpertSettings=d.graxpertSettings;this.gradient.load(d.gradient);this.gradient.dirty=d.gradientDirty;}
        if(step.number===4) {this.color.load(d.color,!!d.color,capture??null,false,(project?.identity ?? project?.proposed)?.filterChoice);this.color.dirty=d.colorDirty;this.#colorChoice=d.colorChoice;}
        if(step.number===6) {this.noise.params=d.noise;this.noise.dirty=d.noiseDirty;}
        if(step.number===2 && d.crop) {this.#crop.load(d.crop,d.cropEditing);this.#crop.dirty=d.cropDirty;}
        if(step.number===7 && d.stretch) {this.#stretch.load(d.stretch,project?.channels??3,step.state === "todo" || !sameSettings(d.stretch, this.#stretch.params), d.stretchOrigin);this.#stretch.dirty=d.stretchDirty;this.#stretch.greenDraft=d.greenDraft;}
        if(step.number===9) {this.boost.load(d.boost);this.boost.dirty=d.boostDirty;}
        if(step.number===8){this.starEngine=d.starEngine;this.starDirty=d.starDirty;}
      }
    }
    if (step.number === 4 && project?.colorFilterChanged) {
      this.#colorChoice = "integrated";
      this.color.dirty = true;
    }
    if (step.number === 4 && this.colorUsesGaia && (step.state === "todo" || this.color.dirty)) {
      this.color.pending = false;
    }
    if(step.number===9 && step.state==="todo" && !d)this.boost.dirty=true;
    if (d && step.number === 12) {
      this.dust.update(d.dustView); this.dust.selected = d.dustSelected;
      this.#historicalDustEdits = d.dustEdits;
    }
    if (historical) {
      this.gradient.pending = this.color.pending = false;
      if (step.number === 5 && !this.bxtSettings) this.sharp = {advice: step.advice, reliable: true};
      if (step.number === 2) this.#crop.editing = true;
    }
    this.#skipDraftRestore=false;
    this.render();
  }

  openGreenCorrection(): void {
    this.#stretch.openGreen();
  }

  resetIdentification(): void {
    this.#identify.reset();
  }

  /** Vert en aperçu sur l’étirement appliqué. Avec un étirement modifié, voir `stretchGreen`. */
  get greenComparisonDraft():number|null {return this.#stretch.greenDirty && !this.stretchDirty?this.#stretch.greenDraft:null;}
  /** Réduction du vert à montrer et à appliquer avec l’étirement en cours de réglage. */
  get stretchGreen():number|null {return this.#step && this.isStretch(this.#step)?this.#stretch.greenDraft:null;}

  get stretchDirty(): boolean {
    const baseline = this.#baseline as {stretch?: GhsParams | null} | undefined;
    return !!this.#step && this.isStretch(this.#step) && !sameSettings(this.#stretch.params, baseline?.stretch);
  }

  get stretchPreviewReady(): boolean { return this.#stretch.displayReady; }
  get initialStretchPreview(): Promise<void> { return this.#stretch.initialPreview; }

  get stretchComparisonDraft(): GhsParams | null {
    const step = this.#step;
    if (!step || !this.isStretch(step) || (step.state === "done" && !this.stretchDirty)) return null;
    return this.#stretch.params;
  }

  refreshAnalysis(): void {
    this.render();
  }

  startCalculation(kind: "preview" | "apply", cancellable: boolean, showBlocks = true, automatic = false): number {
    this.#running = true;
    this.#automatic = automatic;
    this.#previewWork = kind === "preview";
    this.#cancellable = cancellable;
    this.#showBlocks = showBlocks;
    this.#cancelPending = this.#cancelled = false;
    this.#error = "";
    const generation = this.#progress.start(kind);
    this.render();
    return generation;
  }

  finishCalculation(): void {
    this.#running = this.#automatic = this.#solvingSky = this.#previewWork = this.#cancellable = false;
    this.#progress.finish();
    this.render();
  }

  showCancellation(): void {
    this.#cancelled = true;
    this.render();
  }

  stopCancellation(generation: number): void {
    if (!this.#running || generation !== this.#progress.generation) return;
    this.#cancellable = false;
    if (this.#step) this.updateActions(this.#step);
  }

  get canCancelCalculation(): boolean {
    return this.#running && this.#cancellable && !this.#cancelPending;
  }

  async cancelCalculation(send: () => Promise<boolean>): Promise<void> {
    if (!this.#cancellable || this.#cancelPending) return;
    const generation = this.#progress.generation;
    this.#cancelPending = true;
    if (this.#step) this.updateActions(this.#step);
    try {
      if (await send()) return;
    } catch (error) {
      if (this.#running && generation === this.#progress.generation) this.error = t("steps.stepPanel.couldNotCancelProcessing", { detail: errorText(error) });
    }
    if (generation !== this.#progress.generation) return;
    this.#cancelPending = false;
    if (this.#step) this.updateActions(this.#step);
  }

  startSkyResolution(catalog = ""): number {
    this.#catalog = catalog;
    this.#solvingSky = true;
    return this.startCalculation("apply", true);
  }

  reportProgress(value: number | null, generation: number): void {
    if (!this.#running || generation !== this.#progress.generation) return;
    this.#progress.report(value, generation);
    if (this.#solvingSky && this.#catalog && value === null) {
      this.#catalog = "";
      const status = this.querySelector(".sky-status");
      if (status) status.textContent = t("steps.stepPanel.plateSolvingWithAstap");
    }
    this.renderProgress();
  }

  private renderProgress(): void {
    const meter = this.querySelector<HTMLElement>(".step-progress");
    if (!meter) return;
    const value = this.#progress.value;
    const percent = value === null ? null : Math.min(100, Math.floor(value * 100 + 1e-5));
    if (percent === null) meter.removeAttribute("aria-valuenow");
    else meter.setAttribute("aria-valuenow", String(percent));
    meter.querySelector<HTMLElement>(".step-progress-spinner")!.hidden = percent !== null;
    const label = percent === null ? t("steps.actionButton.inProgress") : displayPercent(percent);
    meter.setAttribute("aria-valuetext", label);
    meter.querySelector(".step-progress-label")!.textContent = label;
    meter.querySelectorAll(".step-progress-blocks span").forEach((block, index) => {
      block.classList.toggle("filled", percent !== null && percent >= (index + 1) * 10);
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

  #previewReady = false;
  #previewInLoupe = false;

  setPreviewStatus(ready: boolean, inLoupe: boolean): void {
    this.#previewReady = ready;
    this.#previewInLoupe = inLoupe;
    const step = this.#step;
    if (step) this.keepSliderStill(() => this.updateProcessingStatus(this.actions(step)));
  }

  private updateProcessingStatus(status: ReturnType<typeof stepStatus>): void {
    const element = this.querySelector<HTMLElement>("[data-processing-state]");
    if (!element) return;
    element.dataset.condition = status.condition;
    element.toggleAttribute("data-applied-result", status.appliedResult);
    element.querySelector("strong")!.textContent = status.title;
    element.querySelector("small")!.textContent = status.detail;
    element.querySelector("small")!.toggleAttribute("hidden", !status.detail);
  }

  private emit(detail: PanelEvent): void {
    if (this.#historical && !["resume-recorded", "select", "discard", "open", "noise-locate", "star-locate"].includes(detail.type)) {
      if (detail.type === "dust-edit" && this.dust.view) {
        const edit = detail.edit;
        if (edit.type === "adjust" || edit.type === "enable" || edit.type === "enableAll") {
          const previous = this.#historicalDustEdits.at(-1);
          if (edit.type === "adjust" && previous?.type === "adjust" && previous.id === edit.id && !previous.keep) this.#historicalDustEdits.pop();
          this.#historicalDustEdits.push(structuredClone(edit));
          for (const zone of this.dust.zones) {
            if (edit.type === "enableAll") zone.enabled = edit.on;
            else if (zone.id === edit.id && edit.type === "enable") zone.enabled = edit.on;
            else if (zone.id === edit.id && edit.type === "adjust") {
              Object.assign(zone, {power:edit.power,soft:edit.soft});
              for (const key of ["x", "y", "radius"] as const) if (edit[key] !== undefined) zone[key] = edit[key]!;
            }
          }
          this.dust.view.changed = true;
        }
      }
      this.updateButton();
      return;
    }
    if (detail.type === "optics-preview" || detail.type === "noise-preview" || detail.type === "star-preview"
      || detail.type === "graxpert-gradient-preview" || detail.type === "gaia" && !detail.apply) {
      this.markPreviewRequested();
    }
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
      && !p.stretched && p.identity?.imageType === "osc" && !this.color.narrowband && !this.color.unresolved;
  }

  get colorUsesGaia(): boolean {
    return this.gaiaAvailable && (this.#colorChoice === "gaia" || (this.#colorChoice === null
      && (this.#step?.state === "todo" || !!this.color.view?.gaiaColors?.length)));
  }

  get starEngineName(): string { return this.starEngine === "sxt" ? "StarXTerminator" : "StarNet"; }
  private get starEngineAvailable(): boolean { return this.starEngine === "sxt" ? this.starEngines.sxt : this.starEngines.starnet; }

  private starNetImageTooSmall(s: StepView): boolean {
    if (this.starEngine !== "starnet" || !this.starEngines.starnet) return false;
    const image = s.frame ?? this.#project;
    return !!image && Math.min(image.width, image.height) < 256;
  }

  private get setupBlocked(): boolean {
    return this.colorUsesGaia && !!this.#project && this.color.needsDeclaration(this.#project);
  }

  private blocked(s: StepView): boolean {
    if (s.number === 4 && this.setupBlocked && this.pendingChanges) return true;
    return (s.number === 8 && (!this.starEngineAvailable || this.starNetImageTooSmall(s))) || (s.number === 11 && !this.nativeOptics && !this.bxtAvailable) || (s.number === 12 && !this.dust.count) || (s.number === 5 && !!this.sharpParams && (this.bxtSettings ? !this.bxtAvailable : !this.sharp?.reliable)) || (s.number === 6 && !this.noiseCanApply()) || this.gradientBlocked(s) || (s.number === 4 && !!this.color.params
      && !this.colorUsesGaia && (this.color.pending || !this.color.view?.canApply));
  }

  private noiseCanApply(): boolean {
    return !!this.noise.params && !this.noise.previewing
      && this.noise.engineAvailable;
  }

  private resumePlan(s: StepView) {
    return s.state === "skipped" && this.#project
      ? variantPlan(this.#project.history, this.#project.restorable, s.number) : null;
  }

  private following(s: StepView): StepView | undefined {
    const steps = this.#project?.steps ?? [];
    const projected = s.state === "todo" && steps.find(step => step.state === "todo"
      && step.availableAfterPrevious && (s.number === 2 && step.number === 12 || s.number === 7 && step.number === 8));
    return projected || nextPendingStep(steps, s.number);
  }

  /** Aucune poussière trouvée ni marquée : il ne reste qu’à poursuivre. */
  private nothingToRemove(s: StepView): boolean {
    return s.number === 12 && s.state === "todo" && this.dust.empty;
  }

  private chooseSky(s: StepView): boolean {
    return s.number === 3 && !this.graxpertGradient && !this.#running && !this.gradient.pending
      && this.gradient.params?.mode === "automatic" && this.gradient.view?.analysis.degree === null
      && !this.gradient.polygonDraft.length;
  }

  private modify(s: StepView): void {
    if (s.number === 1) {
      const field = this.querySelector<HTMLInputElement>("#objName");
      if (field) field.focus();
      else this.querySelector<HTMLButtonElement>('.pen[data-f="object"]')?.click();
    } else if (s.number === 12) {
      this.dust.foldShare(true);
      const zone = this.dust.zone ?? this.dust.zones.find(item => item.enabled) ?? this.dust.zones[0];
      if (zone && zone.id !== this.dust.selected) this.dust.select(zone.id);
      this.querySelector<HTMLElement>("#dust-power")?.focus();
    } else if (this.isCrop(s)) {
      this.#crop.editing = true;
      this.render();
      this.emit({type: "crop"});
    } else if (this.isStretch(s)) {
      this.#stretch.openAdvanced();
    } else if (s.number === 6) {
      this.noise.expanded = true;
      this.render();
      this.querySelector<HTMLElement>("#noise-intensity")?.focus({preventScroll: true});
    } else {
      if (s.number === 4 && this.colorUsesGaia && appliedColor(this.#project?.history ?? []) === "legacy-gaia") {
        this.#legacyGaiaEdit = true;
        this.updateButton();
      }
      const selector = "input:not(:disabled), select:not(:disabled), [aria-pressed]:not(:disabled)";
      const primary = this.querySelector<HTMLElement>("[data-primary-settings]");
      const details = this.querySelector<HTMLDetailsElement>(":scope > details.advanced");
      const direct = primary?.querySelector<HTMLElement>(selector);
      if (!direct && details) details.open = true;
      const field = direct ?? (details ?? this).querySelector<HTMLElement>(selector);
      field?.focus();
      field?.scrollIntoView({block: "nearest"});
    }
  }

  private actions(s: StepView) {
    let state = this.buttonState(s);
    let label = this.actionLabel(s);
    const preview = this.longPreviewEvent;
    const running = this.#running;
    const applied = s.state === "done";
    const advice = this.advice(s);
    const modifying = this.adjusting(s);
    if (this.isExport(s)) label = this.#files.length ? t("steps.stepPanel.exportAgain") : t("steps.stepPanel.export");
    else if (s.number === 1) {
      if (!this.#project?.analysis) {
        label = t("steps.stepPanel.openAnImage");
        if (!running && this.#project) state = "avail";
      } else {
        label = this.#identify.dirty ? t("steps.stepPanel.confirmIdentification") : t("ui.window.identificationConfirmed");
        if (!running) state = this.#identify.hasUnconfirmedObject ? "off" : this.#identify.dirty ? "reco" : "ok";
      }
    } else if (!running && s.state === "skipped") {
      const resume = this.resumePlan(s);
      state = resume ? "avail" : "off";
      label = !resume ? t("ui.app.stepSkipped") : resume.index === this.#project!.history.length - 1
        ? t("steps.stepPanel.reEnableThisStep") : t("steps.stepPanel.reEnableInAVariant");
    } else if (!running && this.chooseSky(s)) {
      state = "avail";
      label = t("steps.stepPanel.chooseWhereToSample");
    } else if (!running && this.nothingToRemove(s)) {
      state = "reco";
      label = t("steps.stepPanel.skip");
    } else if (!running && s.number === 12 && !applied) {
      if (this.dust.count) state = "reco";
    } else if (!running && applied && !modifying && !preview) {
      label = s.number === 9 ? t("steps.stepPanel.objectEnhanced") : t("steps.stepPanel.stepDone", { step: stepName(s) });
    } else if (!running && (preview || modifying)) {
      state = this.blocked(s) ? "off" : "reco";
      label = preview ? this.previewLabel(preview) : this.adjustmentLabel(s);
    }
    const last = this.lastAppliedEntry;
    const engine = s.number === 12 ? "ByeByeDonut" : s.number === 11 ? this.opticsName
      : s.number === 5 && (this.bxtSettings || !s.adjustable && applied && last?.params?.engine === "bxt") ? "BlurXTerminator"
      : s.number === 3 && (this.graxpertGradient || !s.adjustable && applied && last?.params?.engine === "graxpert") ? "GraXpert"
      : s.number === 4 && (this.colorUsesGaia || !s.adjustable && applied && appliedColor(this.#project?.history ?? [])?.includes("gaia")) ? "Gaia DR3"
      : s.number === 6 ? this.noise.engineName : s.number === 8 ? this.starEngineName : "HelloPhotons";
    // Sans fond mesurable ou sans neutralisation, permettre de passer
    // sans choisir arbitrairement un filtre pour l’image.
    const unresolvedColor = s.number === 4 && !this.colorUsesGaia && this.color.unresolved
      && this.color.view?.canApply === false;
    const status = stepStatus({
      applied, skipped: s.state === "skipped", pending: this.pendingChanges, running, cancellable: this.#cancellable,
      changed: this.settingsChanged, previewRequested: this.#previewRequested,
      canModify: s.number === 1 ? !!this.#project?.analysis : s.adjustable && (s.number !== 12 || !!this.dust.zones.length),
      canSkip: !!this.#project && s.state === "todo" && !this.nothingToRemove(s) && (!running || this.#automatic) && !(s.number === 4 && this.color.pending && !this.colorUsesGaia)
        && (this.chooseSky(s) || s.number === 8 && s.advice.level !== "unavailable"
          || advice.level !== "unavailable" && (s.optional || s.skippable && (advice.level === "available" || unresolvedColor))),
      state, label, engine, exportPreview: s.number === 10,
      previewReady: this.#previewReady, inLoupe: this.#previewInLoupe,
      condition: s.number === 8 && !this.starEngineAvailable && (applied || s.advice.level !== "unavailable") ? "missing"
        : this.chooseSky(s) ? "insufficient"
        : s.number === 3 && this.gradient.pending || s.number === 4 && this.color.pending && !this.colorUsesGaia
          || s.number === 5 && !!this.sharpParams && !this.bxtSettings && !this.sharp
          || s.number === 6 && !!this.noise.params && !this.noise.preparation
          || s.number === 12 && !applied && s.advice.level === "available" && !this.dust.view ? "measuring"
        : !applied && (s.advice.level === "unavailable" || s.number === 8 && this.starNetImageTooSmall(s)) ? "unavailable" : "normal",
      previewWork: this.#previewWork || s.number === 6 && this.noise.previewing,
      recorded: applied && !s.adjustable,
      historyLabel: last ? native.history(last).text : "",
      settings: s.number === 5 && this.bxtSettings ? t("steps.stepPanel.bxtSettings", { stars: String(this.bxtSettings.stars), details: String(this.bxtSettings.details) })
        : s.number === 5 && this.sharpParams ? t("steps.stepPanel.sharpnessStrength", { strength: String(htmlNumber(this.sharpParams.strength, 50, 0, 100)) })
        : s.number === 6 && this.noise.params ? t("steps.stepPanel.noiseStrength", { strength: String(this.noise.params.intensity) })
        : s.number === 9 && this.boost.params ? t("steps.stepPanel.finishContrast", { contrast: String(this.boost.params.contrast) }) : "",
      recomputes: s.number === 6 && !!this.#project?.noiseReplaysLater,
    });
    if (this.#historical) {
      status.primary = {state: s.adjustable && this.hasUnappliedDraft ? "reco" : "off", label: t("ui.review.preview")};
      status.right = this.hasUnappliedDraft ? "discard" : null;
      status.title = t("ui.review.saved");
      status.detail = last ? native.history(last).text : "";
      status.message = this.hasUnappliedDraft ? t("ui.review.pending") : "";
      status.condition = "normal";
      status.appliedResult = false;
    }
    return status;
  }

  private get lastAppliedEntry(): ProjectView["history"][number] | undefined {
    return [...(this.#project?.history ?? [])].reverse()
      .find(entry => entry.step === this.#step?.number && entry.action === "applied");
  }

  private updateActions(s: StepView): void {
    const button = this.querySelector<ActionButton>("hp-action-button");
    const secondary = this.querySelector<HTMLButtonElement>("[data-secondary]");
    if (!button || !secondary) return;
    const status = this.actions(s);
    button.label = status.primary.label;
    button.state = status.primary.state;
    button.toggleAttribute("data-preview-action", !this.#running && !!this.longPreviewEvent);
    button.toggleAttribute("data-reactivate-action", s.state === "skipped" && !!this.resumePlan(s));
    button.toggleAttribute("data-sample-action", this.chooseSky(s));
    const right = status.right;
    secondary.hidden = !right;
    secondary.disabled = right === "cancel" && this.#cancelPending;
    secondary.dataset.a = right ?? "";
    secondary.textContent = right === "modify" ? t("steps.identify.editButton") : right === "discard" ? t("steps.stepPanel.discardChanges")
      : right === "skip" ? t("steps.stepPanel.skip") : right === "cancel" ? this.#cancelPending ? t("steps.stepPanel.cancelling") : t("ui.window.cancel") : "";
    secondary.parentElement?.classList.toggle("two", !!right);
    const next = this.following(s);
    const nextButton = this.querySelector("[data-a=next]");
    if (next && nextButton) {
      nextButton.classList.toggle("go", status.nextPrimary);
      nextButton.setAttribute("data-next-step", String(next.number));
      nextButton.querySelector("span")!.textContent = t("steps.stepPanel.nextSummary", {
        action: status.nextPrimary ? t("steps.stepPanel.nextStep") : t("steps.stepPanel.next"),
        number: stepNumber(next.number), step: stepName(next),
      });
    }
    const message = this.querySelector<HTMLElement>(".draft-note")!;
    message.hidden = !status.message || !!this.#error || this.#cancelled;
    message.textContent = status.message;
    if (s.number === 11 || (s.number === 5 && this.bxtSettings)) {
      const warning = this.querySelector(".processing-warning");
      if (!this.opticsWarning) warning?.remove();
      else if (!warning) message.insertAdjacentHTML("afterend", opticsWarningHtml(true));
    }
    this.updateProcessingStatus(status);
  }

  private advice(s: StepView) {
    if (s.number === 12 && (s.state === "done" ? this.dust.view : s.state === "todo" && s.advice.level === "available" && (this.dust.view || !this.#error))) {
      const { zones, found, view } = this.dust;
      const flats = s.state === "done" ? "" : this.flatCoverage === "none" ? t("steps.stepPanel.stackedWithoutFlats")
        : this.flatCoverage === "mixed" ? t("steps.stepPanel.someExposuresLackFlats") : "";
      const title = !view ? t("dust.step.searching") : s.state === "done" ? t("dust.step.removed", { count: this.dust.count })
        : zones.length ? t("dust.step.found", { count: found.length }) : t("dust.step.none");
      const sentence = !view ? t("dust.step.searchingHint")
        : zones.length ? this.dust.summary(s.state === "done") : t("dust.step.noneHint");
      return {level: "available", title, sentence: [flats, sentence].filter(Boolean).join(" · ")} as const;
    }
    if (s.number === 8 && (s.state === "done" || s.advice.level !== "unavailable") && !this.starEngineAvailable) {
      return {level: "unavailable", title: t("steps.stepPanel.unavailable", { engine: String(this.starEngineName) }),
        sentence: s.state === "done" ? t("steps.stepPanel.savedLayersRemainAvailableCheckThe")
          : t("steps.stepPanel.checkTheEngineInSettingsOr")} as const;
    }
    if (s.number === 8 && s.advice.level !== "unavailable" && this.starNetImageTooSmall(s)) {
      return { level: "unavailable", title: t("steps.stepPanel.starNetImageTooSmall"),
        sentence: t("steps.stepPanel.starNetMinimumSize") } as const;
    }
    if (s.number === 11 && !this.nativeOptics && s.state !== "done" && this.bxtAvailable) {
      return { ...adviceText(s.advice), title: "BlurXTerminator · Correct Only" };
    }
    if (s.number === 5 && this.bxtSettings && this.sharpParams) return this.bxtAvailable
      ? {level: "available", title: t("steps.stepPanel.blurxterminatorFullMode"), sentence: t("steps.stepPanel.adjustStarsAndObjectDetailSeparately")} as const
      : {level: "unavailable", title: t("steps.stepPanel.blurxterminatorUnavailable"), sentence: t("steps.stepPanel.checkTheCliAndItsLicence")} as const;
    if (s.number === 5 && this.sharp) return adviceText(this.sharp.advice);
    if (s.number === 6 && this.noise.params?.engine === "graxpert") {
      const replay = this.#project?.noiseReplaysLater;
      const advice = adviceText(replay ? s.advice : this.noise.preparation?.advice ?? s.advice);
      return { ...advice, sentence: replay ? t("steps.noiseForm.linearComparison") : t("steps.noiseForm.compareFaintDetail") };
    }
    if (s.number === 6 && this.noise.preparation && !this.#project?.noiseReplaysLater) return adviceText(this.noise.preparation.advice);
    if (s.number === 3 && this.graxpertGradient) return graxpertAdvice(this.flatCoverage, this.gradient.view?.analysis);
    if (s.number === 3 && this.gradient.view) return adviceText(this.gradient.view.advice);
    if (s.number === 4 && this.color.view && !this.color.pending) {
      if (this.color.view.gaiaColors?.length && s.state === "done" && !this.color.dirty) {
        return {level: "available", title: t("steps.stepPanel.gaiaCalibrationApplied"),
          sentence: appliedColor(this.#project?.history ?? []) === "legacy-gaia"
            ? t("steps.stepPanel.olderCalibrationYouCanCompareThe")
            : t("steps.stepPanel.gaiaReferences", { count: this.color.view.gaiaColors.length })} as const;
      }
      return adviceText(this.color.view.advice);
    }
    if (s.number === 4 && this.colorUsesGaia) return {
      level: "available", title: t("steps.identify.solvedField"),
      sentence: t("steps.stepPanel.gaiaComparesStarColoursInThe"),
    } as const;
    return adviceText(s.advice);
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
    const active = document.activeElement;
    const gradientFocus = active instanceof HTMLElement && this.contains(active)
      && (active.id === "gradient-fineness" || active.id === "gradient-mode") ? active.id : null;
    const opticsExpanded = this.querySelector<HTMLDetailsElement>(".optics-options")?.open;
    const graxpertFocus = this.querySelector("#graxpert-correction:focus, #graxpert-smoothing:focus")?.id;
    const dustFocus = this.querySelector<HTMLElement>("[data-dust-key]:focus")?.dataset.dustKey;
    const objectInput = this.querySelector<HTMLInputElement>("#objName");
    const objectSelection = objectInput && document.activeElement === objectInput
      ? [objectInput.selectionStart, objectInput.selectionEnd] as const : null;
    const project = this.#project;
    const state = this.actions(s).primary.state;
    const advice = this.advice(s);
    const showProgress = this.#running && this.#showBlocks;
    const measuring = s.number === 3 && this.gradient.pending;
    const vignette = s.number === 3 && !measuring && this.gradient.view?.analysis.possibleVignetting;
    const measuringColor = s.number === 4 && this.color.pending && !this.colorUsesGaia;
    const loadingTitle = s.number === 5 && this.sharpParams && !this.bxtSettings && !this.sharp ? t("steps.stepPanel.measuringBlur") : s.number === 6 && this.noise.params && !this.noise.preparation ? t("steps.stepPanel.measuringNoise") : measuring ? t("steps.stepPanel.measuringTheSkyBackground") : measuringColor ? t("steps.stepPanel.analysingColours") : null;
    const next = this.following(s);
    const done = s.state !== "todo";
    const skipped = s.state === "skipped";
    const resume = this.resumePlan(s);
    const direct = resume && resume.index === project!.history.length - 1;

    const why = this.#error
      ? '<p class="why err" role="alert"></p>'
      : this.#running
        ? this.#solvingSky
          ? `<p class="why sky-status" role="status">${this.#catalog ? escapeHtml(t("steps.stepPanel.checkingAstapCatalogue", { catalogue: this.#catalog })) : t("steps.stepPanel.plateSolvingWithAstap")}</p>`
          : this.opticsPreviewState === "running"
            ? `<p class="why" role="status">${escapeHtml(t("steps.stepPanel.fullImageCalculation", { engine: String(this.bxtSettings ? "BlurXTerminator" : this.opticsName), megapixels: project ? display.number(project.width * project.height / 1e6, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : "" }))}</p>`
            : ""
        : this.#cancelled ? `<p class="why" role="status" data-cancelled>${t("steps.stepPanel.processingCancelledTheImageIsUnchanged")}</p>`
        : s.state === "skipped"
          ? !resume ? `<p class="why">${t("steps.stepPanel.theImageBeforeThisStepIs")}</p>`
            : direct ? `<p class="why">${t("steps.stepPanel.returnToTheSettingsWithoutApplying")}</p>`
            : `<p class="why">${t("steps.stepPanel.aVariantWillKeepTheCurrent")}</p>`
          : this.#files.length
            ? this.filesHtml()
            : this.isExport(s) && state === "off"
              ? `<p class="why">${t("steps.stepPanel.selectAtLeastOneFormat")}</p>`
              : "";
    const showingResult = s.state === "done" && !this.adjusting(s) && !this.#running;
    const missingStars = s.number === 8 && !this.starEngineAvailable;
    const identify = s.number === 1 && !!project?.analysis;
    const isLoad = s.number === 1;
    const primary = this.primaryControls(s);

    const helpArticle = stepArticles[s.number];
    const lead = s.number === 3 && this.graxpertGradient ? t("steps.stepPanel.correctVariationsInSkyBackgroundBrightness")
      : !s.lead || sessionLanguage === "fr" ? rich(s.lead)
      : wikiHtml(native.stepLead(s.number, wikiTerm(), s.lead));
    this.style.removeProperty("padding-bottom");
    this.innerHTML = `
      <div class="sh">
        <span class="stile ${state === "ok" || (this.isExport(s) && s.state === "done" && !this.#running) ? "ok" : s.state === "skipped" ? "skip" : ""}">${picto(s.key, "")}</span>
        <div><small>${s.number === 11 || s.number === 12 ? t("steps.stepPanel.afterCropping") : t("steps.stepPanel.stepPosition", { step: String(s.number), phase: String(s.phase) })}</small><h2>${escapeHtml(stepName(s))}</h2></div>
        ${scienceButton(scienceFor(helpArticle))}
      </div>
      <p class="lead">${lead}</p>
      ${project && s.number!==1 ? '<div class="processing-state" role="status" data-processing-state><strong></strong><small hidden></small></div>' : ""}
      ${s.optional && !done && s.number !== 12 ? `<p class="optnote">${t("steps.stepPanel.optionalStepYouCanApplyOr")}</p>` : ""}
      ${isLoad ? this.loadInfo() : showingResult && !missingStars && s.number !== 10 && !(s.number === 12 && this.dust.view)
        ? (this.lastAppliedEntry ? '<div class="diag"><div><b data-applied-diagnostic></b></div></div>' : "")
        : project && (!done || s.adjustable || missingStars)
          ? `<div class="diag${vignette ? " vignette" : ""}"${s.number === 3 && this.flatCoverage ? ` data-flat-coverage="${this.flatCoverage}"` : ""}><div><b>${escapeHtml(loadingTitle ?? advice.title)}</b><small>${loadingTitle ? "" : escapeHtml(advice.sentence)}</small></div></div>` : ""}
      ${s.number === 4 ? this.color.methodHtml() : ""}
      ${s.number === 6 && !showingResult && this.noise.preparation?.snr != null
        ? `<p class="noise-snr">${wikiHtml(messageWithLinks(wikiTerm(), "steps.stepPanel.estimatedSnr"))} · ${display.number(this.noise.preparation.snr, { maximumFractionDigits: 1 })}</p>` : ""}
      ${s.number === 9 && (this.boost.params || s.state === "done")
        ? `<p class="boost-scope">${project?.hasStarLayers ? t("steps.stepPanel.adjustObjectAndStarsSeparately") : t("steps.stepPanel.fullImageStarsProtected")}</p>` : ""}
      ${this.isExport(s) ? this.#export.formatsHtml(this.#running) : ""}
      ${this.engineControls(s)}
      ${missingStars && project?.stretched && !project.history.some(entry => entry.step === 9 && entry.action === "applied")
        ? `<button type="button" class="tb" data-star-settings>${t("ui.settings.tools")}…</button>` : ""}
      ${primary ? `<div data-primary-settings>${primary}</div>` : ""}
      ${s.number === 6 && this.noise.params ? this.noise.feedbackHtml(this.#running) : ""}
      ${s.number === 11 && this.nativeOptics && this.opticsReferences > 0
        ? `<p class="why">${t("steps.stepPanel.referenceStars", { count: this.opticsReferences })}
          ${this.opticsShapeCorrected ? `<br>${t("steps.stepPanel.refinedShapes", { count: this.opticsShapeCorrected })}`
            : this.opticsRefined ? `<br>${t("steps.stepPanel.refinedProfiles", { count: this.opticsRefined })}` : ""}
          ${this.opticsPsfCorrected ? `<br>${t("steps.stepPanel.localPsf", { count: this.opticsPsfCorrected })}` : ""}</p>` : ""}
      ${s.number === 8 && (project?.hasStarLayers || this.starPreviewReady) ? `<div class="gradient-tools" aria-label="${t("steps.stepPanel.displayedLayer")}">
        ${[["original", t("steps.stepPanel.stretchedImage")], ["object", t("steps.stepPanel.starless")], ["stars", t("steps.stepPanel.starsOnly")]].map(([key, text]) =>
          `<button type="button" data-star-layer="${key}" aria-pressed="${this.starLayer === key}">${text}</button>`).join("")}</div>` : ""}
      ${(s.number === 9 || s.number === 10) && project?.hasStarLayers ? `<fieldset class="adv star-adjustments" ${this.#running ? "disabled" : ""}>
        <b>${t("steps.stepPanel.starRecombination")}</b>
        <label for="stars-amount">${t("steps.stepPanel.starAmount")} <output for="stars-amount">${displayPercent(this.starsAmount)}</output></label>
        <input id="stars-amount" type="range" min="0" max="100" value="${this.starsAmount}">
        <label for="stars-size">${t("steps.stepPanel.starSize")} <output for="stars-size">${displayPercent(this.starsSize)}</output></label>
        <input id="stars-size" type="range" min="0" max="100" value="${this.starsSize}">
        <details class="advanced"><summary>${t("steps.stepPanel.fineStarAdjustments")}</summary>
          ${this.starsV2 ? "" : `<p class="why">${t("steps.stepPanel.olderSizeProfileEditingTheseSettings")}</p>`}
          <label for="stars-brightness">${t("steps.stepPanel.brightness")} <output for="stars-brightness">${displayPercent(this.starsV2?.brightness ?? 100)}</output></label>
          <input id="stars-brightness" type="range" min="0" max="200" value="${this.starsV2?.brightness ?? 100}">
          ${this.boost.params?.bands==="mono" || project.channels===1 ? "" : `<label for="stars-saturation">${t("steps.stepPanel.starSaturation")} <output for="stars-saturation">${displayPercent(this.starsV2?.saturation ?? 100)}</output></label>
          <input id="stars-saturation" type="range" min="0" max="200" value="${this.starsV2?.saturation ?? 100}">`}
          <small>${t("steps.stepPanel.theseSettingsAreSharedWithExport")}</small>
        </details>
      </fieldset>` : ""}
      <div class="act" data-s="${state}">
        <div class="duo">
          <hp-action-button ${showProgress ? "hidden" : ""}></hp-action-button>
          ${showProgress ? `<div class="step-progress" role="progressbar"
            aria-label="${t("steps.stepPanel.processingProgress")}" aria-valuemin="0" aria-valuemax="100">
            <div class="step-progress-caption" aria-hidden="true">
              <span class="step-progress-spinner">${SPINNER}</span><span class="step-progress-label"></span>
            </div>
            <span class="step-progress-blocks" aria-hidden="true">${"<span></span>".repeat(10)}</span>
          </div>` : ""}
          <button type="button" class="btn ghost" data-secondary hidden></button>
        </div>
        ${isLoad && project && !this.#running ? `<button type="button" class="btn ghost" data-a="open">${t("steps.stepPanel.openAnotherImage")}</button>` : ""}
        ${why}
        ${s.number === 3 && this.graxpertGradient ? cornerChart(this.graxpertCorners, this.graxpertSettings.division, project?.channels === 1) : ""}
        <p class="draft-note" hidden></p>
        ${s.number === 7 && s.state === "done" && project?.canRestartStretch && !this.#running
          ? `<button type="button" class="btn ghost" data-a="restart-stretch">${t("steps.stepPanel.returnToBeforeStretching")}</button>` : ""}
        ${s.number === 9 && this.boost.params?.paletteReset
          ? `<p class="why">${t("steps.stepPanel.theNaturalPaletteIsSuggestedFor")}</p>` : ""}
        ${localStorage.getItem(DRAFT_PREFERENCE)==="true" ? `<button class="wiki-help" type="button" data-a="draft-preference">${t("steps.stepPanel.askAgainBeforeLeavingAPreview")}</button>` : ""}
        ${next && project && (!this.#running || this.#automatic) ? `<button type="button" class="next" data-a="next">${picto(next.key, "")}<span></span></button>` : ""}
      </div>
      ${s.number === 12 ? this.dust.shareHtml(this.#running) : ""}
      ${project && s.state==="done" && !s.adjustable && variantPlan(project.history,project.restorable,s.number) ? `<button class="btn ghost" type="button" data-a="variant">${t("steps.stepPanel.adjustInAVariant")}</button>` : ""}
      ${helpArticle ? `<button class="wiki-help" type="button" data-wiki-article="${helpArticle}">${t("steps.stepPanel.learnMore")}</button>` : ""}
      ${this.advanced(s)}`;

    if (opticsExpanded) this.querySelector<HTMLDetailsElement>(".optics-options")?.setAttribute("open", "");
    if (gradientFocus) {
      const field = this.querySelector<HTMLElement>("#" + gradientFocus);
      // WebKit doit avoir disposé le détail déplié avant de pouvoir y rendre le focus.
      if (field?.getClientRects().length) field.focus({preventScroll: true});
    }

    if (s.number === 12) this.dust.bind(this);
    if (dustFocus) {
      const fallback = dustFocus.startsWith("share") ? ['[data-dust-key="share"]', ".next"] : [];
      [`[data-dust-key="${dustFocus}"]:not(:disabled)`, ...fallback]
        .map(selector => this.querySelector<HTMLElement>(selector)).find(Boolean)?.focus({preventScroll: true});
    }
    if (graxpertFocus) this.querySelector<HTMLElement>("#" + graxpertFocus)?.focus({preventScroll: true});
    const btn = this.querySelector<ActionButton>("hp-action-button")!;
    this.updateActions(s);
    const recorded = this.querySelector<HTMLElement>("[data-applied-diagnostic]");
    if (recorded && this.lastAppliedEntry) {
      const result = native.history(this.lastAppliedEntry);
      recorded.textContent = result.text;
      if (result.detail) recorded.title = result.detail;
    }
    if (showProgress) this.renderProgress();
    const error = this.querySelector(".act .why.err");
    if (error) error.textContent = this.#error;
    btn.addEventListener("run", () => {
      if (this.#historical) {
        this.emit({type: "resume-recorded"});
      } else if (this.nothingToRemove(s)) {
        this.emit({ type: "skip", step: s.number });
      } else if (skipped) {
        if (resume) this.emit({ type: "variant", step: s.number });
      } else if (this.chooseSky(s)) {
        this.gradient.startManual();
      } else if (isLoad && !identify) {
        this.emit({ type: "open" });
      } else if (this.isExport(s)) {
        this.emit({ type: "export", options: this.finishOptions });
      } else {
        const action = this.longPreviewEvent ?? this.draftApplication;
        if (action) this.emit(action);
      }
    });
    this.querySelector("[data-secondary]")?.addEventListener("click", () => {
      switch (this.actions(s).right) {
        case "cancel": this.emit({type: "cancel"}); break;
        case "skip": this.emit({type: "skip", step: s.number}); break;
        case "modify": this.modify(s); break;
        case "discard": this.emit({type: "discard"}); break;
      }
    });
    this.querySelector('[data-a="draft-preference"]')?.addEventListener("click",()=>{localStorage.removeItem(DRAFT_PREFERENCE);this.render();});
    this.querySelector('[data-a="open"]')?.addEventListener("click", () => this.emit({ type: "open" }));
    if (identify) this.#identify.bind(this);
    this.querySelector('[data-a="variant"]')?.addEventListener("click",()=>this.emit({type:"variant",step:s.number}));
    this.querySelector('[data-a="restart-stretch"]')?.addEventListener("click", () => this.emit({ type: "restart-stretch" }));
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
    this.querySelector('[data-a="next"]')?.addEventListener("click", () => next && this.emit({ type: "select", step: next.number }));
    if (this.isStretch(s)) this.#stretch.bind(this);
    this.querySelector<HTMLButtonElement>("[data-star-settings]")?.addEventListener("click", () => this.emit({ type: "star-locate" }));
    this.querySelectorAll<HTMLButtonElement>("[data-star-engine]").forEach(button => button.addEventListener("click", () => {
      const engine = button.dataset.starEngine;
      if (!engine || engine === this.starEngine) return;
      this.starEngine = engine;
      this.starDirty = true;
      this.starPreviewReady = false;
      this.render();
      this.emit({type: "star-engine"});
    }));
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
    }
    if (this.isCrop(s)) this.#crop.bind(this);
    if (s.number === 3) {
      this.gradient.bind(this);
      this.querySelectorAll<HTMLButtonElement>("[data-gradient-engine]").forEach(button => button.addEventListener("click", () => {
        const external = button.dataset.gradientEngine === "graxpert";
        if (external === this.graxpertGradient) return;
        this.graxpertGradient = external;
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
        if (output) output.textContent = displayPercent(this.graxpertSettings.smoothing);
        this.gradient.dirty = true;
        this.updateButton();
        // Ne pas reconstruire le curseur sous le pointeur pendant le glissement.
        this.emit({type: "gradient-engine", sliding: true});
      });
      this.querySelector("#graxpert-smoothing")?.addEventListener("change", () => this.emit({type: "gradient-engine"}));
    }
    this.querySelectorAll<HTMLInputElement>("[data-optics-param]").forEach(input => input.addEventListener("input", () => {
      const key=input.dataset.opticsParam as keyof BlurOptions;
      // Un champ vide (ou un séparateur en cours de saisie) n'est pas une nouvelle PSF.
      if (input.type === "number" && !Number.isFinite(input.valueAsNumber)) return;
      Object.assign(this.opticsOptions,{[key]:input.type==="checkbox" ? input.checked : input.valueAsNumber});
      this.opticsOptions=blurOptions(this.opticsOptions);
      this.opticsDirty=true;this.sharpDirty ||= s.number===5;this.opticsWarning=false;this.opticsPreviewState="idle";
      if (input.type==="range") {const output=input.previousElementSibling?.querySelector("output");if(output)output.textContent=displayPercent(Number(input.value));}
      if (key === "automaticPsf") {
        const psf = this.querySelector<HTMLInputElement>("#bxt-psf");
        if (psf) psf.disabled = this.#running || this.opticsOptions.automaticPsf;
      }
      if (key === "preserveBackground") {
        const template = document.createElement("template");
        template.innerHTML = opticsOptionsHtml(this.opticsOptions, s.number === 5, this.#running);
        const hint = this.querySelector("[data-optics-background-hint]");
        if (hint) hint.textContent = template.content.querySelector("[data-optics-background-hint]")?.textContent ?? "";
      }
      this.updateButton();this.emit({type:"optics-options"});
    }));
    this.querySelector<HTMLInputElement>("#bxt-psf")?.addEventListener("change", event => {
      // Normaliser seulement à la validation, sans réécrire la saisie à chaque frappe.
      (event.currentTarget as HTMLInputElement).value = String(this.opticsOptions.psfDiameter);
    });
    if (s.number === 4) this.color.bind(this, this.#project);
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
          this.querySelector("output[for=bxt-" + key + "]")!.textContent = displayPercent(Number(input.value));
          this.opticsPreviewState = "idle";
          this.setSharp(key, input.valueAsNumber);
        });
      }
      this.querySelector<HTMLInputElement>("#sharp-strength")?.addEventListener("input", event => {
        const input = event.currentTarget as HTMLInputElement;
        this.setSharp("strength", input.valueAsNumber);
        const value = this.querySelector("output[for=sharp-strength]");
        if (value) value.textContent = displayPercent(Number(input.value));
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
    this.querySelector('[data-a="reveal"]')?.addEventListener("click", () => this.emit({ type: "reveal", path: this.#files[0] }));
    if (objectSelection) {
      const input = this.querySelector<HTMLInputElement>("#objName");
      input?.focus({preventScroll: true});
      input?.setSelectionRange(...objectSelection);
    }
  }

  private engineControls(s: StepView): string {
    const running = this.#running;
    const bxtReason = this.bxtAvailable ? undefined : t("steps.noiseForm.requiresTheRcAstroCliAnd");
    const graxpertReason = this.graxpertAvailable ? undefined : t("steps.noiseForm.installOrConfigureGraxpertInSettings");
    if (s.number === 6) return this.noise.engineHtml(running);
    if (s.number === 3 && this.gradient.params) return engineRow("gradient-engine", [
      {key: "integrated", label: "HelloPhotons", selected: !this.graxpertGradient},
      {key: "graxpert", label: "GraXpert", selected: this.graxpertGradient, reason: graxpertReason},
    ], running);
    if (s.number === 4 && this.color.params && this.#project?.identity?.imageType === "osc") return engineRow("color-method", [
      {key: "integrated", label: "HelloPhotons", selected: !this.colorUsesGaia},
      {key: "gaia", label: "Gaia DR3", selected: this.colorUsesGaia,
        reason: this.gaiaAvailable ? undefined : this.color.unresolved ? t("steps.filter.colorTitle") : this.#project.sky
          ? t("steps.stepPanel.availableForLinearBroadbandColourImages") : t("steps.stepPanel.solveTheFieldInStep")},
    ], running);
    if (s.number === 5 && this.sharpParams || s.number === 11 && (s.state === "todo" || s.adjustable)) {
      const native = s.number === 5 ? !this.bxtSettings : this.nativeOptics;
      return engineRow(s.number === 5 ? "sharp-engine" : "optics-engine", [
        {key: "integrated", label: "HelloPhotons", selected: native},
        {key: "bxt", label: "BlurXTerminator", selected: !native, reason: bxtReason},
      ], running);
    }
    if (s.number === 8 && s.advice.level !== "unavailable" && (s.state === "todo" || s.adjustable)) return engineRow("star-engine", [
      {key: "sxt", label: "StarXTerminator", selected: this.starEngine === "sxt",
        reason: this.starEngines.sxt ? undefined : t("steps.noiseForm.requiresTheRcAstroCliAnd")},
      {key: "starnet", label: "StarNet", selected: this.starEngine === "starnet",
        reason: this.starEngines.starnet ? undefined : t("steps.stepPanel.installStarnetAndAcceptItsLicence")},
    ], running);
    return "";
  }

  private primaryControls(s: StepView): string {
    if (this.isCrop(s)) return this.#crop.primaryHtml(this.#running);
    if (s.number === 3) return this.graxpertGradient && this.gradient.params
      ? this.graxpertOptions(true) : this.gradient.primaryHtml(this.#running);
    if (s.number === 4) return this.color.primaryHtml(this.#running, this.#project, this.colorUsesGaia, !this.#historical);
    if (s.number === 5 && this.sharpParams) {
      const disabled = this.#running ? "disabled" : "";
      const bxt = this.bxtSettings;
      const slider = (key: "stars" | "details", label: string, max: number) => `<label for="bxt-${key}">${label}
        <output for="bxt-${key}">${displayPercent(this.#bxt[key])}</output></label>
        <input id="bxt-${key}" type="range" min="0" max="${max}" value="${this.#bxt[key]}" ${disabled}>`;
      return bxt ? this.bxtAvailable ? `<div class="adv">${slider("stars", t("steps.stepPanel.starSharpening"), 70)}
        ${slider("details", t("steps.stepPanel.objectDetail"), 100)}</div>` : ""
        : this.sharp?.reliable ? `<div class="adv"><label for="sharp-strength">${t("steps.stepPanel.strength")} <output for="sharp-strength">${displayPercent(Number(this.sharpParams.strength))}</output></label>
          <input id="sharp-strength" type="range" min="0" max="100" value="${htmlNumber(this.sharpParams.strength, 50, 0, 100)}" ${disabled}></div>` : "";
    }
    if (s.number === 6) return this.noise.primaryHtml(this.#running);
    if (this.isStretch(s)) return `<div class="ghs-primary">${this.#stretch.html(this.#running, true)}</div>`;
    if (s.number === 9) return this.boost.primaryHtml(this.#running);
    if (s.number === 12) return this.dust.html(this.#running, s.state === "done" && !this.adjusting(s));
    return "";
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
    const names = this.#files.map((f) => `<li>${escapeHtml(f.split(/[\\/]/).pop() ?? f)}</li>`).join("");
    const where = /Mac/i.test(navigator.userAgent) ? t("steps.stepPanel.finder") : /Win/i.test(navigator.userAgent) ? t("steps.stepPanel.fileExplorer") : t("steps.stepPanel.folder");
    return `<div class="done-files" role="status"><p class="why">${t("steps.stepPanel.exportedFiles", { count: n })}</p><ul>${names}</ul>
      <button type="button" class="btn ghost" data-a="reveal">${t("steps.stepPanel.revealFile", { location: where })}</button></div>`;
  }

  private loadInfo(): string {
    const p = this.#project;
    if (!p) return `<div class="diag"><div><b>${t("ui.window.noImageOpen")}</b><small>${t("steps.stepPanel.yourStackedImageInFitsXisf")}</small></div></div>`;
    return this.#identify.html();
  }

  /** Étape faite dont l'utilisateur a changé les réglages : le bouton propose de les appliquer. */
  private adjusting(s: StepView): boolean {
    return s.state === "done" && s.adjustable && this.hasUnappliedDraft;
  }

  /** Les curseurs restent en main pendant la mise à jour des actions. */
  updateButton(): void {
    const s = this.#step;
    if (s && !this.#running) this.keepSliderStill(() => this.updateActions(s));
  }

  /** Les changements au-dessus du réglage et le raccourcissement du panneau en
   * bas de défilement peuvent tous deux déplacer le curseur actif. */
  private keepSliderStill(update: () => void): void {
    const focused = document.activeElement;
    const input = this.querySelector<HTMLInputElement>('input[type="range"]:active')
      ?? (focused instanceof HTMLInputElement && this.contains(focused)
        && (focused.type === "range" || !!focused.closest(".optics-options")) ? focused : null);
    if (!input) return update();
    const before = input.getBoundingClientRect().top;
    update();
    const shift = input.getBoundingClientRect().top - before;
    if (Math.abs(shift) < 0.5 || !input.isConnected) return;
    const rect = this.getBoundingClientRect();
    const scale = rect.width / this.offsetWidth || 1;
    const target = this.scrollTop + shift / scale;
    // Aux limites, garder juste la place nécessaire jusqu’au prochain rendu.
    if (target < 0) {
      const group = input.closest<HTMLElement>("details, [data-primary-settings]") ?? input;
      group.style.marginTop = `${parseFloat(getComputedStyle(group).marginTop) - target}px`;
    } else if (target > this.scrollHeight - this.clientHeight && this.lastElementChild) {
      const space = (rect.bottom - this.lastElementChild.getBoundingClientRect().bottom) / scale;
      this.style.paddingBottom = `${Math.ceil(space + target - this.scrollTop)}px`;
    }
    this.scrollTop = target;
  }

  private adjustmentLabel(s: StepView): string {
    if (s.number === 4) return this.actionLabel(s);
    return s.number === 6 && this.#project?.noiseReplaysLater
      ? t("steps.stepPanel.applyNewSettingsAndRecalculateLater") : t("steps.stepPanel.applyNewSettings");
  }

  private previewLabel(event: PanelEvent): string {
    if (event.type === "optics-preview") return t("steps.stepPanel.previewWithEngine", { engine: String(this.bxtSettings ? "BlurXTerminator" : this.opticsName) });
    if (event.type === "star-preview") return t("steps.stepPanel.previewWithEngine", { engine: String(this.starEngineName) });
    if (event.type === "graxpert-gradient-preview") return t("steps.stepPanel.previewGraxpert");
    if (event.type === "gaia") return this.#legacyGaiaEdit ? t("steps.stepPanel.previewSolarWhite") : t("steps.stepPanel.previewGaiaCalibration");
    return t("steps.stepPanel.previewWithEngine", { engine: String(this.noiseEngineLabel()) });
  }

  private noiseEngineLabel(): string {
    return this.noise.engineName;
  }

  private actionLabel(s: StepView): string {
    if (s.number === 4) return this.colorUsesGaia ? t("steps.stepPanel.calibrateColours")
      : this.color.unresolved ? t("steps.colorForm.neutraliseTheSkyBackground")
      : this.color.narrowband ? t("steps.stepPanel.balanceChannels") : t("steps.stepPanel.balanceColours");
    if (s.number === 12) return t("dust.step.action", { count: this.dust.count });
    const sky = this.gradient.view?.analysis;
    if (s.number === 3 && !this.graxpertGradient && sky?.possibleVignetting && sky.degree === 1) return t("steps.stepPanel.correctLinearGradient");
    return this.isStretch(s) && this.#stretch.params?.custom ? t("steps.stepPanel.applyStretch")
      : sessionLanguage === "fr" ? s.action : native.step(s.number, "action", s.action);
  }

  /** Étape 7 à faire, avec des réglages GHS : on montre l'histogramme et les réglages. */
  private isStretch(s: StepView): boolean {
    return s.number === 7 && (s.state === "todo" || s.adjustable) && Array.isArray(this.#params?.channels);
  }

  private graxpertOptions(primary: boolean): string {
    const { division, smoothing } = this.graxpertSettings;
    const disabled = this.#running || this.gradient.pending ? "disabled" : "";
    if (!primary) return `<details class="advanced">${ADVANCED_SUMMARY}
      <div class="adv graxpert-options">${automaticSettingsButton(this.#running || this.gradient.pending)}
      <label for="graxpert-correction">${t("steps.stepPanel.correction")}</label>
      <select id="graxpert-correction" aria-describedby="graxpert-hint" ${disabled}>
        <option value="subtraction" ${!division ? "selected" : ""}>${t("steps.graxpertGradient.subtraction")}</option>
        <option value="division" ${division ? "selected" : ""}>${t("steps.graxpertGradient.division")}</option>
      </select>
      <small id="graxpert-hint">${correctionHint(division)}</small>
      </div></details>`;
    return `    <div class="adv graxpert-smoothing">
      <label for="graxpert-smoothing">${t("steps.stepPanel.smoothing")} <output for="graxpert-smoothing">${displayPercent(smoothing)}</output></label>
      <input id="graxpert-smoothing" type="range" min="0" max="100" value="${smoothing}" ${disabled}>
    </div>`;
  }

  private advanced(s: StepView): string {
    if (s.number === 1 && this.#project && !this.#project.sky) return `<details class="advanced">
      ${ADVANCED_SUMMARY}
      <div class="adv">
        ${automaticSettingsButton(this.#running)}
        <label>${t("steps.stepPanel.fieldHeightInDegrees")} <input data-sky-height type="number" step="any" min="0.01" max="180" placeholder="${t("steps.gradientForm.automatic")}" ${this.#running ? "disabled" : ""}></label>
        <p class="why">${t("steps.stepPanel.leaveThisBlankToUseThe")}</p>
        <button class="btn ghost" type="button" data-a="solve-sky" ${this.#running ? "disabled" : ""}>${t("steps.stepPanel.solveFieldWithAstap")}</button>
      </div></details>`;
    if ((s.number === 11 && !this.nativeOptics) || (s.number === 5 && !!this.bxtSettings)) return `<details class="advanced optics-options">${ADVANCED_SUMMARY}${automaticSettingsButton(this.#running)}${opticsOptionsHtml(this.opticsOptions,s.number===5,this.#running)}</details>`;
    if (this.isExport(s)) return this.#export.decorationHtml() + this.#export.advancedHtml(this.#running);
    if (s.number === 3 && this.graxpertGradient) return this.graxpertOptions(false);
    if (s.number === 3) return this.gradient.html(this.#running);
    if (s.number === 4) return this.color.html(this.#running, this.colorUsesGaia);
    if (s.number === 5 && this.sharpParams && !this.bxtSettings && this.sharp?.reliable) {
      const disabled = this.#running ? "disabled" : "";
      return `<details class="advanced sharp-options">${ADVANCED_SUMMARY}
        <div class="adv">${automaticSettingsButton(this.#running)}
        <label><input id="sharp-protect" type="checkbox" ${this.sharpParams.protectStars ? "checked" : ""} ${disabled}> ${t("steps.stepPanel.protectBrightStars")}</label></div>
      </details>`;
    }
    if (s.number === 6) return this.noise.advancedHtml(this.#running);
    if (s.number === 9) return this.boost.html(this.#running);
    if (s.number === 12 && (s.state === "todo" || this.adjusting(s))) return this.dust.advancedHtml(this.#running);
    if (this.isCrop(s)) return this.#crop.html(this.#running);
    return this.isStretch(s) ? `<div class="ghs">${this.#stretch.html(this.#running)}</div>` : "";
  }
}

customElements.define("hp-step-panel", StepPanel);
