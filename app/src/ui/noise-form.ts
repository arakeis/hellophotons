import { displayPercent, t } from "../i18n/session.ts";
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
  snr: number | null;
  advice: Advice;
  suggested: Omit<NoiseParams, "engine">;
}

export interface NoiseWarning {
  risk: "smoothSky" | "unevenGrain";
  frame: Frame;
  intensity: number;
}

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
  private warning: NoiseWarning | null = null;
  onChange: () => void = () => {};
  onEngine: () => void = () => {};
  onLocate: () => void = () => {};
  onGentler: (warning: NoiseWarning) => void = () => {};

  load(params: NoiseParams | null): void {
    this.alternatives.clear();
    this.params = params && { ...params, engine: params.engine ?? "integrated" };
    this.dirty = this.previewing = this.previewReady = false;
    this.preparation = null;
    this.warning = null;
  }

  prepare(data: NoisePreparation, applied: boolean): void {
    this.preparation = data;
    if (this.params && !applied && !this.dirty) Object.assign(this.params, data.suggested);
  }

  showWarning(root: HTMLElement, warning: NoiseWarning | null): void {
    this.warning = warning;
    const box = root.querySelector<HTMLElement>(".noise-warning");
    if (!box) return;
    box.hidden = !warning;
    if (!warning) return;
    const uneven = warning.risk === "unevenGrain";
    box.querySelector("strong")!.textContent = uneven ? t("steps.noiseForm.unevenGrain") : t("steps.noiseForm.heavySmoothing");
    box.querySelector("p")!.textContent = uneven
      ? t("steps.noiseForm.theBackgroundIsMuchSmootherThan")
      : this.params?.engine === "graxpert" ? t("steps.noiseForm.checkFaintDetail")
      : t("steps.noiseForm.grainIsMarkedlyReducedInSeveral");
    const button = box.querySelector("button")!;
    button.textContent = t("steps.noiseForm.tryAt", { strength: String(warning.intensity) });
    button.onclick = () => this.onGentler(warning);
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
      <input id="noise-${key}" type="range" min="0" max="100" value="${this.params[key]}" data-noise-param="${key}"
        ${running || this.previewing ? "disabled" : ""}>`;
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

  bind(root: HTMLElement): void {
    this.showWarning(root, this.warning);
    root.querySelector<HTMLDetailsElement>(".noise-options")?.addEventListener("toggle", event => {
      this.expanded = (event.target as HTMLDetailsElement).open;
    });
    root.querySelectorAll<HTMLButtonElement>("[data-noise-engine]").forEach(button => {
      button.addEventListener("click", () => {
        if (!this.params || this.params.engine === button.dataset.noiseEngine) return;
        this.alternatives.set(this.params.engine,{...this.params});
        const engine=button.dataset.noiseEngine === "nxt" ? "nxt" : button.dataset.noiseEngine === "graxpert" ? "graxpert" : "integrated";
        this.params={...(this.alternatives.get(engine)??this.params),engine};
        this.dirty = true;
        this.onEngine();
      });
    });
    root.querySelector("[data-noise-locate]")?.addEventListener("click", () => this.onLocate());
    root.querySelectorAll<HTMLInputElement>("[data-noise-param]").forEach(input => {
      input.addEventListener("input", () => {
        if (!this.params) return;
        const key = input.dataset.noiseParam === "protection" ? "protection" : "intensity";
        this.params[key] = Number(input.value);
        input.previousElementSibling!.querySelector("output")!.textContent = displayPercent(Number(input.value));
        this.dirty = true;
        this.onChange();
      });
    });
  }
}
