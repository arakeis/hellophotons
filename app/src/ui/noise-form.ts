import type { Advice } from "../types";
import type { ToolStatus } from "./external-tools";
import type { Frame } from "./crop-form";
import { ADVANCED_SUMMARY } from "./icons";
import { OperationProgress } from "./operation-progress";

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
  readonly progress = new OperationProgress();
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
    this.progress.finish();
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
    box.querySelector("strong")!.textContent = uneven ? "Grain irrégulier" : "Lissage marqué";
    box.querySelector("p")!.textContent = uneven
      ? "Le fond est beaucoup plus lisse que le voisinage des étoiles."
      : "Le grain baisse fortement dans plusieurs zones de fond. Vérifie les détails faibles dans la loupe.";
    const button = box.querySelector("button")!;
    button.textContent = `Essayer à ${warning.intensity} %`;
    button.onclick = () => this.onGentler(warning);
  }

  engineHtml(running: boolean): string {
    if (!this.params) return "";
    const nxt = this.params.engine === "nxt";
    const graxpert = this.params.engine === "graxpert";
    const locked = running || this.previewing ? "disabled" : "";
    const offline = this.rc?.available ? "" : "disabled";
    return `
      <div class="noise-engine">
        <b id="noise-engine-label">Moteur</b>
        <div class="gradient-tools" role="group" aria-labelledby="noise-engine-label">
          <button type="button" data-noise-engine="integrated" aria-pressed="${!nxt && !graxpert}" ${locked}>HelloPhotons</button>
          <button type="button" data-noise-engine="nxt" aria-pressed="${nxt}" ${locked} ${offline}>NoiseXTerminator</button>
          <button type="button" data-noise-engine="graxpert" aria-pressed="${graxpert}" ${locked} ${this.graxpertAvailable ? "" : "disabled"}>GraXpert</button>
        </div>
        ${this.rc?.available ? "" : `<small>${this.rc?.message ?? "Recherche du CLI RC Astro…"}</small>
          <button class="btn ghost" type="button" data-noise-locate ${locked}>Réglages des logiciels externes…</button>`}
        ${this.engineAvailable ? `<small>${!nxt && !graxpert ? "L’aperçu s’actualise automatiquement dans la loupe." : this.previewReady ? "Aperçu conservé pour ces réglages pendant la session." : "Prévisualiser calcule l’image entière ; Appliquer réutilise cet aperçu."} Même intensité entre moteurs ; leur effet peut différer.</small>` : ""}
      </div>`;
  }

  beginProgress(root: HTMLElement, kind: "preview" | "apply", determinate: boolean): number {
    const generation = this.progress.start(kind, determinate);
    this.updateProgress(root);
    return generation;
  }

  endProgress(root: HTMLElement, generation = this.progress.generation): void {
    this.progress.finish(generation);
    this.updateProgress(root);
  }

  updateProgress(root: HTMLElement, value?: number, generation = this.progress.generation): void {
    if (value !== undefined) this.progress.report(value, generation);
    const box = root.querySelector<HTMLElement>(".noise-progress");
    if (!box) return;
    box.hidden = !this.progress.kind;
    box.querySelector(".noise-progress-label")!.textContent = this.progressLabel();
    box.querySelector("output")!.textContent = this.progress.value === null ? "Calcul…" : `${Math.round(this.progress.value * 100)} %`;
    const bar = box.querySelector("progress")!;
    bar.setAttribute("aria-label", this.progressLabel());
    if (this.progress.value === null) bar.removeAttribute("value");
    else bar.value = this.progress.value;
  }

  private progressLabel(): string {
    return `${this.progress.kind === "apply" ? "Réduction du bruit" : "Prévisualisation"} · ${this.engineName}`;
  }

  progressHtml(): string {
    const value = this.progress.value;
    return `<div class="noise-progress" ${this.progress.kind ? "" : "hidden"}>
      <div><strong class="noise-progress-label">${this.progressLabel()}</strong>
      <output>${value === null ? "Calcul…" : `${Math.round(value * 100)} %`}</output></div>
      <progress max="1" ${value === null ? "" : `value="${value}"`} aria-label="${this.progressLabel()}"></progress>
    </div>`;
  }

  advancedHtml(running: boolean): string {
    const params = this.params;
    if (!params) return "";
    const slider = (key: "intensity" | "protection", label: string) => `
      <label for="noise-${key}">${label} <output>${params[key]} %</output></label>
      <input id="noise-${key}" type="range" min="0" max="100" value="${params[key]}" data-noise-param="${key}"
        ${running || this.previewing ? "disabled" : ""}>`;
    return `
      <details class="advanced noise-options" ${this.expanded ? "open" : ""}>
        ${ADVANCED_SUMMARY}
        <div class="adv">
          ${slider("intensity", "Intensité")}
          ${params.engine === "integrated" ? slider("protection", "Protection des détails") : ""}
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
        input.previousElementSibling!.querySelector("output")!.textContent = `${input.value} %`;
        this.dirty = true;
        this.onChange();
      });
    });
  }
}
