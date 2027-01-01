import { displayPercent, t } from "../i18n/session.ts";
import { htmlNumber } from "./html-number.ts";
import type { Advice } from "../types";
import type { ToolStatus } from "./external-tools";
import type { Frame } from "./crop-form";
import { ADVANCED_SUMMARY, automaticSettingsButton, engineRow } from "./icons";

export interface NoiseParams {
  engine: "integrated" | "nxt" | "graxpert";
  intensity: number;
  protection: number;
}

export interface NoisePreparation {
  sky: Frame;
  reliable: boolean;
  snr: number | null;
  advice: Advice;
  suggested: Omit<NoiseParams, "engine">;
}

export interface NoiseWarning {
  risk: "smoothSky" | "unevenGrain";
  frame: Frame;
  intensity: number;
}

type NoiseFeedback = NoiseWarning | null | "pending" | "unavailable" | "preview";

export class NoiseForm {
  private alternatives = new Map<NoiseParams["engine"],NoiseParams>();
  get drafts(): NoiseParams[] {return [...this.alternatives.values()].map(v=>({...v}));}
  set drafts(values: NoiseParams[]) {this.alternatives=new Map(values.map(v=>[v.engine,{...v}]));}
  params: NoiseParams | null = null;
  preparation: NoisePreparation | null = null;
  rc: ToolStatus | null = null;
  graxpertAvailable = false;

  get engineName(): string {
    return this.params?.engine === "nxt" ? "NoiseXTerminator" : this.params?.engine === "graxpert" ? "GraXpert" : "HelloPhotons";
  }

  get engineAvailable(): boolean {
    return this.params?.engine === "nxt" ? this.rc?.available === true
      : this.params?.engine === "graxpert" ? this.graxpertAvailable : true;
  }

  dirty = false;
  previewing = false;
  previewReady = false;
  expanded = false;
  private feedback: NoiseFeedback = "pending";
  onChange: () => void = () => {};
  onEngine: () => void = () => {};
  onLocate: () => void = () => {};
  onGentler: (warning: NoiseWarning) => void = () => {};

  load(params: NoiseParams | null): void {
    this.alternatives.clear();
    this.params = params && { ...params, engine: params.engine ?? "integrated" };
    this.dirty = this.previewing = this.previewReady = false;
    this.preparation = null;
    this.feedback = "pending";
  }

  prepare(data: NoisePreparation, applied: boolean): void {
    this.preparation = data;
    if (this.params && !applied && !this.dirty) Object.assign(this.params, data.suggested);
  }

  feedbackHtml(running: boolean): string {
    return `<div class="noise-warning">
      <div id="noise-feedback" role="status" aria-atomic="true"><strong></strong><p></p></div>
      <button type="button" class="btn ghost" hidden ${running ? "disabled" : ""}></button>
    </div>`;
  }

  showWarning(root: HTMLElement, feedback: NoiseFeedback): void {
    this.feedback = feedback;
    const box = root.querySelector<HTMLElement>(".noise-warning");
    if (!box) return;
    const warning = typeof feedback === "object" ? feedback : null;
    const uneven = warning?.risk === "unevenGrain";
    const title = warning ? (uneven ? t("steps.noiseForm.unevenGrain") : t("steps.noiseForm.heavySmoothing"))
      : feedback === "pending" ? t("steps.noiseForm.checking")
      : feedback === "preview" ? t("steps.noiseForm.previewFirst")
      : feedback === "unavailable" ? t("steps.noiseForm.unavailable")
      : t("steps.noiseForm.noWarning");
    const detail = feedback === null ? t("steps.noiseForm.verifyDetails")
      : !warning ? t("steps.noiseForm.compareFaintDetail")
      : uneven ? t("steps.noiseForm.theBackgroundIsMuchSmootherThan")
      : this.params?.engine === "graxpert" ? t("steps.noiseForm.checkFaintDetail")
      : t("steps.noiseForm.grainIsMarkedlyReducedInSeveral");
    const label = box.querySelector("strong")!;
    const hint = box.querySelector("p")!;
    if (label.textContent !== title) label.textContent = title;
    if (hint.textContent !== detail) hint.textContent = detail;
    box.dataset.state = warning ? "warning" : feedback === null ? "clear" : "neutral";
    const button = box.querySelector("button")!;
    button.hidden = !warning;
    button.onclick = warning ? () => this.onGentler(warning) : null;
    if (warning) button.textContent = t("steps.noiseForm.tryAt", { strength: String(warning.intensity) });
  }

  engineHtml(running: boolean): string {
    if (!this.params) return "";
    const locked = running || this.previewing;
    return engineRow("noise-engine", [
      {key: "integrated", label: "HelloPhotons", selected: this.params.engine === "integrated"},
      {key: "nxt", label: "NoiseXTerminator", selected: this.params.engine === "nxt",
        reason: this.rc?.available ? undefined : t("steps.noiseForm.requiresTheRcAstroCliAnd")},
      {key: "graxpert", label: "GraXpert", selected: this.params.engine === "graxpert",
        reason: this.graxpertAvailable ? undefined : t("steps.noiseForm.installOrConfigureGraxpertInSettings")},
    ], locked) + (this.rc?.available && this.graxpertAvailable ? "" :
      `<button class="btn ghost" type="button" data-noise-locate ${locked ? "disabled" : ""}>${t("steps.noiseForm.externalToolSettings")}</button>`);
  }

  private slider(key: "intensity" | "protection", label: string, running: boolean): string {
    if (!this.params) return "";
    return `<label for="noise-${key}">${label} <output>${displayPercent(this.params[key])}</output></label>
      <input id="noise-${key}" type="range" min="0" max="100" value="${htmlNumber(this.params[key], 0, 0, 100)}" data-noise-param="${key}" aria-describedby="noise-feedback"
        ${running || this.previewing || (!this.preparation && this.feedback === "pending") ? "disabled" : ""}>`;
  }

  primaryHtml(running: boolean): string {
    return this.params ? `<div class="adv">${this.slider("intensity", t("steps.gradientForm.strength"), running)}</div>` : "";
  }

  advancedHtml(running: boolean): string {
    if (!this.params) return "";
    return `<details class="advanced noise-options" ${this.expanded ? "open" : ""}>
      ${ADVANCED_SUMMARY}
      <div class="adv">
        ${automaticSettingsButton(running || this.previewing || !this.preparation)}
        ${this.params.engine === "integrated" ? this.slider("protection", t("steps.history.detailProtection"), running) : ""}
      </div>
    </details>`;
  }

  setSlider(input: HTMLInputElement, value: number): void {
    if (!this.params) return;
    const key = input.dataset.noiseParam === "protection" ? "protection" : "intensity";
    this.params[key] = input.valueAsNumber = value;
    input.previousElementSibling!.querySelector("output")!.textContent = displayPercent(value);
    this.previewReady = false;
    this.dirty = true;
  }

  bind(root: HTMLElement): void {
    this.showWarning(root, this.feedback);
    root.querySelector<HTMLDetailsElement>(".noise-options")?.addEventListener("toggle", event => {
      this.expanded = (event.target as HTMLDetailsElement).open;
    });
    root.querySelectorAll<HTMLButtonElement>("[data-noise-engine]").forEach(button => {
      button.addEventListener("click", () => {
        if (!this.params || this.params.engine === button.dataset.noiseEngine) return;
        this.alternatives.set(this.params.engine,{...this.params});
        const engine=button.dataset.noiseEngine === "nxt" ? "nxt" : button.dataset.noiseEngine === "graxpert" ? "graxpert" : "integrated";
        this.params={...(this.alternatives.get(engine)??this.params),engine};
        this.feedback = "pending";
        this.previewReady = false;
        this.dirty = true;
        this.onEngine();
      });
    });
    root.querySelector("[data-noise-locate]")?.addEventListener("click", () => this.onLocate());
    root.querySelectorAll<HTMLInputElement>("[data-noise-param]").forEach(input => {
      input.addEventListener("input", () => {
        this.setSlider(input, input.valueAsNumber);
        this.onChange();
      });
    });
  }
}
