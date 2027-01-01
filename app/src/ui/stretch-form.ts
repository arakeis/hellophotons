import { displayPercent, display, errorText, rich, t } from "../i18n/session.ts";
import { htmlNumber } from "./html-number.ts";
// Étape 7 · l'histogramme et les réglages de l'étirement GHS (maquettes 7 et 43).
//
// Les réglages trouvés automatiquement par le moteur sont affichés dans « Options avancées ».
// Chaque mouvement de curseur demande un aperçu au moteur : il renvoie la courbe et les
// histogrammes, et l'image à l'écran est redessinée avec la nouvelle courbe (sans recalcul).
// Parallèle PHP : un formulaire dont chaque champ déclenche une requête AJAX d'aperçu.

import { bindFineSlider, fineSliderButtons } from "./fine-slider.ts";
import { adjustStretch, stretchValue, type StretchKey } from "./stretch-adjustment.ts";
import { sameSettings } from "./step-status.ts";
import { ADVANCED_SUMMARY, automaticSettingsButton } from "./icons";
import { invoke } from "../i18n/ipc.ts";
import { wikiHtml, wikiTerm } from "./wiki-text.ts";

/** Miroir de `hp_process::ghs::GhsParams`. */
export interface GhsParams {
  linked: boolean;
  custom?: boolean;
  b: number;
  lp: number;
  hp: number;
  channels: { black: number; sp: number; stretch: number }[];
  extra: { stretch: number; b: number; sp: number }[];
  target: number;
  sky?: { reference: number; level: number };
}

interface CurvePreview {
  skyReference: number | null;
  blackFraction: number | null;
  curve: number[];
  before: number[];
  after: number[];
  shape: { peak: number; straightness: number; secondPeak: boolean };
}

interface Slider {
  key: StretchKey;
  label: string;
  min: (p: GhsParams) => number;
  max: (p: GhsParams) => number;
  step: number;
  digits: number;
  /** Réglé couleur par couleur : masqué quand les canaux ne sont pas liés. */
  perChannel: boolean;
}

const fine = (v: number) => Math.max(0.02, Math.ceil(v * 400) / 100);

const SLIDERS: Slider[] = [
  { key: "black", label: t("steps.stretchForm.blackPoint"), min: () => 0, max: (p) => Math.min(.99, fine(p.channels[0].black)), step: 0.0001, digits: 4, perChannel: true },
  { key: "stretch", label: t("steps.stretchForm.stretchStrengthD"), min: () => 0, max: () => 12, step: 0.05, digits: 2, perChannel: true },
  { key: "sp", label: t("steps.stretchForm.symmetryPointSp"), min: () => 0, max: (p) => Math.min(1, fine(p.channels[0].sp)), step: 0.0001, digits: 4, perChannel: true },
  { key: "b", label: t("steps.stretchForm.concentrationAroundThePointB"), min: () => -3, max: () => 15, step: 0.5, digits: 1, perChannel: false },
  { key: "lp", label: t("steps.stretchForm.shadowProtectionLp"), min: () => 0, max: (p) => Math.min(1, fine(p.channels[0].sp)), step: 0.0001, digits: 4, perChannel: false },
  { key: "hp", label: t("steps.stretchForm.highlightProtectionHp"), min: () => 0, max: () => 1, step: 0.01, digits: 2, perChannel: false },
];

const num = (v: number, d: number) => display.number(v, { minimumFractionDigits: d, maximumFractionDigits: d });

export class StretchForm {
  #params: GhsParams | null = null;
  #origin: GhsParams | null = null;
  #bindings = new AbortController();
  #preview: CurvePreview | null = null;
  displayReady = false;
  #channels = 3;
  #skyReference: number | null = null;
  #disabled = false;
  #timer = 0;
  #runningPreview: Promise<void> = Promise.resolve();
  #seq = 0;
  #root: HTMLElement | null = null;
  #open = false;
  #greenApplied: number | null = null;
  #greenDraft = 0;
  onGreenPreview: (intensity: number, compare?: boolean) => void = () => {};
  /** Vrai dès que l'utilisateur a changé un réglage depuis le chargement. */
  dirty = false;
  /** Appelé quand un réglage change (le panneau met à jour son bouton). */
  onChange: () => void = () => {};
  /** Appelé quand l'aperçu à l'écran a changé : l'application redessine l'image. */
  onPreview: () => void = () => {};
  recorded = false;

  /** Référence précise conservée avec le brouillon, jamais dans la recette. */
  get origin(): GhsParams | null { return this.#origin; }

  /** L’aperçu initial est mis en file dès load(), avant le retour au projet. */
  get initialPreview(): Promise<void> { return this.#runningPreview; }

  load(params: GhsParams, channels: number, display = true, origin?: GhsParams | null): void {
    this.#bindings.abort();
    this.#params = structuredClone(params);
    this.#params.extra ??= [];
    this.#origin = structuredClone(origin ?? this.#params);
    this.dirty = false;
    this.#channels = channels;
    this.#preview = null;
    this.#skyReference = params.sky?.reference ?? null;
    this.schedule(0, display);
  }

  configureGreen(intensity: number | null): void {
    this.#greenApplied = intensity;
    this.#greenDraft = intensity ?? 0;
  }

  openAdvanced(): void {
    const details = this.#root?.querySelector<HTMLDetailsElement>("#ghsAdv");
    if (!details) return;
    this.#open = details.open = true;
    details.querySelector<HTMLElement>("summary")?.focus({ preventScroll: true });
    details.scrollIntoView({ block: "nearest" });
  }

  openGreen(): void {
    if (this.#greenApplied === null) return;
    this.#open = true;
    this.#greenDraft ||= this.#greenApplied || 35;
    this.refresh();
    this.#root?.querySelector<HTMLInputElement>("#green-strength")?.focus({ preventScroll: true });
    this.onGreenPreview(this.#greenDraft, true);
  }

  unload(): void {
    this.#bindings.abort();
    this.#origin = null;
    clearTimeout(this.#timer);
    this.#seq++;
    this.displayReady = false;
    this.#params = null;
    this.#root = null;
  }

  get greenDraft():number|null {return this.#greenApplied===null?null:this.#greenDraft;}
  set greenDraft(value:number|null){if(value!==null)this.#greenDraft=Math.max(0,Math.min(100,value));}
  get greenDirty():boolean {return this.#greenApplied!==null && this.#greenDraft!==this.#greenApplied;}

  get params(): GhsParams | null {
    return this.#params;
  }

  html(disabled: boolean, primary = false): string {
    const p = this.#params;
    if (!p) return "";
    this.#disabled = disabled;
    const sky = p.sky?.level ?? this.#skyReference;
    const sliders = SLIDERS.filter((s) => p.linked || !s.perChannel)
      .map((s) => {
        const v = htmlNumber(stretchValue(p, s.key));
        const origin = this.#origin!;
        const max = Math.max(s.max(origin), stretchValue(origin, s.key), v);
        const buttons = fineSliderButtons(s.key, s.label, num(s.step, s.digits), num(v, s.digits), disabled);
        return `<div class="fine-slider">
          <div class="fine-head"><label for="g-${s.key}">${s.label}</label>${buttons}</div>
          <div class="fine-track"><input id="g-${s.key}" data-k="${s.key}" type="range" min="${s.min(origin)}" max="${max}" step="${s.step}" value="${v}" aria-valuetext="${num(v, s.digits)}" ${disabled ? "disabled" : ""} /></div>
          ${s.key === "black" ? `<p class="hint black-estimate" role="status" title="${t("steps.stretchForm.blackSample")}"></p>` : ""}
        </div>`;
      })
      .join("");
    if (primary) return `<div class="sky-brightness">
        <label for="g-sky"><span>${t("steps.stretchForm.skyBrightness")}</span><output id="o-sky">${sky === null ? t("steps.stretchForm.measuring") : displayPercent(sky * 100, 1)}</output></label>
        <input id="g-sky" type="range" min="0.5" max="30" step="0.5" value="${(sky ?? 0.14) * 100}" ${disabled || sky === null ? "disabled" : ""} />
        <p class="hint">${t("steps.stretchForm.moveLeftForADarkerSky")}</p>
        <button type="button" class="btn ghost small" id="g-sky-original" ${disabled || !p.sky ? "disabled" : ""}>${t("steps.stretchForm.noSkyAdjustment")}</button>
      </div>`;
    return `<div class="hist7">
        <div class="hh"><span>${wikiHtml(rich(wikiTerm(true), "steps.stretchForm.histogram"))} · ${wikiHtml(rich(wikiTerm(true), "steps.stretchForm.logarithmicScale"))}</span></div>
        <canvas id="histo" width="712" height="260" aria-label="${t("steps.stretchForm.histogramBeforeAndAfterStretching")}"></canvas>
        <p class="legend"><i class="lg before"></i>${t("steps.stretchForm.before")} <i class="lg after"></i>${t("steps.stretchForm.after")} <i class="lg curve"></i>${t("steps.stretchForm.curve")} <i class="lg slope"></i>${t("steps.stretchForm.targetSlope")}</p>
        <p class="hint" id="shape">${this.shapeText()}</p>
      </div>
      <details class="adv-box" id="ghsAdv" ${this.#open ? "open" : ""}>${ADVANCED_SUMMARY}
        <div class="adv">
          ${automaticSettingsButton(disabled)}
          <p class="hint">${wikiHtml(rich(wikiTerm(true), "steps.stretchForm.ghsSettings"))} <span data-ghs-mode>${p.custom ? t("steps.stretchForm.customSettings") : t("steps.stretchForm.automaticSettings")}</span>${p.extra.length ? " " + t("steps.stretchForm.aSecondPassIsAdded") : ""}</p>
          ${sliders}
          <p class="hint">${t("steps.fineSlider.hint")}</p>
          ${p.linked ? "" : `<p class="hint">${t("steps.stretchForm.strengthSymmetryPointAndBlackPoint")}</p>`}
          ${this.#channels === 3 ? `<label class="chk"><input type="checkbox" id="g-sep" ${p.linked ? "" : "checked"} ${disabled ? "disabled" : ""}/> ${t("steps.stretchForm.stretchEachColourSeparatelyDualBand")}</label>` : ""}
          ${this.#greenApplied === null ? "" : `<div class="green-options" role="group" aria-labelledby="green-title">
            <strong id="green-title">${t("ui.window.reduceExcessGreen")}</strong>
            <label for="green-strength"><span>${t("steps.stretchForm.reductionStrength")}</span><output id="green-strength-value">${displayPercent(this.#greenDraft)}</output></label>
            <input id="green-strength" type="range" min="0" max="100" value="${this.#greenDraft}"${disabled ? " disabled" : ""}>
          </div>`}
        </div>
      </details>`;
  }

  /** Branche les curseurs, après que le panneau a inséré `html()`. */
  bind(root: HTMLElement): void {
    this.#root = root;
    this.#bindings.abort();
    this.#bindings = new AbortController();
    this.updateBlackEstimate();
    const sky = root.querySelector<HTMLInputElement>("#g-sky");
    sky?.addEventListener("input", () => {
      const p = this.#params;
      const reference = p?.sky?.reference ?? this.#skyReference;
      if (!p || reference === null) return;
      p.sky = { reference, level: Number(sky.value) / 100 };
      p.custom = true;
      root.querySelector("#o-sky")!.textContent = displayPercent(p.sky.level * 100, 1);
      const original = root.querySelector<HTMLButtonElement>("#g-sky-original");
      if (original) original.disabled = false;
      this.changed();
      this.schedule(60);
    });
    root.querySelector("#g-sky-original")?.addEventListener("click", () => {
      if (!this.#params) return;
      delete this.#params.sky;
      this.#params.custom = true;
      this.changed();
      this.schedule(0);
      this.refresh();
    });
    root.querySelector<HTMLDetailsElement>("#ghsAdv")?.addEventListener("toggle", (e) => {
      this.#open = (e.target as HTMLDetailsElement).open;
    });
    root.querySelectorAll<HTMLInputElement>('input[type="range"][data-k]').forEach((input) => {
      const s = SLIDERS.find((x) => x.key === input.dataset.k)!;
      bindFineSlider(input, this.#bindings.signal);
      input.addEventListener("input", () => {
        const p = this.#params, origin = this.#origin;
        if (!p || !origin || input.disabled) return;
        this.keepSlidersStill(() => {
          adjustStretch(p, origin, s.key, input.valueAsNumber, Number(input.min), Number(input.max), s.step);
          // Un aller-retour complet retrouve aussi le mode automatique éventuel.
          if (origin.custom === undefined) delete p.custom;
          else p.custom = origin.custom;
          if (!sameSettings(p, origin)) p.custom = true;
          const text = num(stretchValue(p, s.key), s.digits);
          root.querySelector(`#o-${s.key}`)!.textContent = text;
          input.setAttribute("aria-valuetext", text);
          this.changed();
          this.schedule(60);
        });
      }, { signal: this.#bindings.signal });
    });
    root.querySelector<HTMLInputElement>("#g-sep")?.addEventListener("change", (e) =>
      void this.reset(!(e.target as HTMLInputElement).checked),
    );
    const green = root.querySelector<HTMLInputElement>("#green-strength");
    green?.addEventListener("input", () => {
      this.#greenDraft = Number(green.value);
      root.querySelector("#green-strength-value")!.textContent = displayPercent(this.#greenDraft);
      this.onGreenPreview(this.#greenDraft);
    });
    this.draw();
  }

  /** Recharge les réglages automatiques, liés ou couleur par couleur. */
  async reset(linked?: boolean, stillActive = () => true): Promise<void> {
    const p = await invoke<GhsParams>("default_params", { step: 7, linked, automatic: linked === undefined, recorded: this.recorded });
    if (!stillActive()) return;
    p.custom = linked !== undefined;
    if (linked === undefined) this.#greenDraft = 0;
    this.load(p, this.#channels);
    this.changed();
    this.refresh();
    if (linked === undefined && this.#greenApplied !== null) this.onGreenPreview(this.#greenDraft);
  }

  /** Redessine le formulaire en place (après un changement de structure). */
  private refresh(): void {
    const box = this.#root?.querySelector(".ghs");
    if (!box) return;
    box.innerHTML = this.html(false);
    const primary = this.#root?.querySelector(".ghs-primary");
    if (primary) primary.innerHTML = this.html(false, true);
    this.bind(this.#root!);
  }

  private changed(): void {
    this.dirty = true;
    const mode = this.#root?.querySelector("[data-ghs-mode]");
    if (mode) mode.textContent = this.#params?.custom ? t("steps.stretchForm.customSettings") : t("steps.stretchForm.automaticSettings");
    this.onChange();
  }

  /** Les messages au-dessus des réglages peuvent changer de hauteur après un clic ou un aperçu. */
  private keepSlidersStill(update: () => void): void {
    const root = this.#root;
    const anchor = root?.querySelector<HTMLElement>("#ghsAdv[open] .fine-slider");
    if (!root || !anchor) return update();
    const before = anchor.getBoundingClientRect().top;
    update();
    const shift = anchor.getBoundingClientRect().top - before;
    if (shift && anchor.isConnected) root.scrollTop += shift / (root.getBoundingClientRect().width / root.offsetWidth || 1);
  }

  private updateBlackEstimate(): void {
    const row = this.#root?.querySelector<HTMLElement>(".black-estimate");
    if (!row) return;
    const fraction = this.#preview?.blackFraction;
    const warning = fraction != null && fraction >= .001;
    row.classList.toggle("warning", warning);
    const label = warning ? t("steps.stretchForm.clippedShadows") : t("steps.stretchForm.blackPixels");
    const rate = fraction == null ? "—" : fraction > 0 && fraction < .0001
      ? "< " + displayPercent(.01, 2) : "≈ " + displayPercent(100 * fraction, 2);
    row.textContent = (warning ? "⚠ " : "") + label + " · " + rate;
  }

  /** Regroupe les clics rapprochés. Une seule requête native à la fois, même en appui long. */
  private schedule(ms: number, display = true): void {
    this.displayReady = false;
    clearTimeout(this.#timer);
    const seq = ++this.#seq;
    if (this.recorded) { this.onChange(); return; }
    const enqueue = () => {
      this.#runningPreview = this.#runningPreview.then(() => {
        if (seq === this.#seq) return this.fetch(display, seq);
      });
    };
    if (ms === 0) enqueue();
    else this.#timer = window.setTimeout(enqueue, ms);
  }

  private async fetch(display: boolean, seq: number): Promise<void> {
    if (!this.#params || this.recorded) return;
    try {
      const pv = await invoke<CurvePreview>("preview_step", { step: 7, params: this.#params, display });
      if (seq !== this.#seq) return; // une demande plus récente est partie entre-temps
      this.#preview = pv;
      this.#skyReference = pv.skyReference;
      const sky = this.#root?.querySelector<HTMLInputElement>("#g-sky");
      if (sky && !this.#params.sky) {
        sky.disabled = this.#disabled || pv.skyReference === null;
        if (pv.skyReference !== null) sky.value = String(pv.skyReference * 100);
        const output = this.#root?.querySelector("#o-sky");
        if (output) output.textContent = pv.skyReference === null ? t("steps.stretchForm.backgroundDifficultToIsolate") : displayPercent(pv.skyReference * 100, 1);
      }
      this.draw();
      const shape = this.#root?.querySelector("#shape");
      this.keepSlidersStill(() => {
        if (shape) shape.textContent = this.shapeText();
        this.updateBlackEstimate();
      });
      this.displayReady = display;
      if (display) this.onPreview();
    } catch (e) {
      if (seq !== this.#seq) return;
      const shape = this.#root?.querySelector("#shape");
      this.#preview = null;
      this.keepSlidersStill(() => {
        if (shape) shape.textContent = t("steps.stretchForm.couldNotPreview", { detail: errorText(e) });
        this.updateBlackEstimate();
      });
    }
  }

  private shapeText(): string {
    const s = this.#preview?.shape;
    if (!s) return t("steps.stretchForm.calculatingPreview");
    const slope = s.straightness >= 0.9 ? t("steps.stretchForm.veryStraightSlope") : s.straightness >= 0.75 ? t("steps.stretchForm.nearlyStraightSlope") : t("steps.stretchForm.unevenSlope");
    return t("steps.stretchForm.histogramPeak", { peak: String(num(s.peak, 2)), slope: String(slope), secondaryPeak: String(s.secondPeak ? t("steps.stretchForm.secondPeakReduceTheStrength") : t("steps.stretchForm.noSecondPeak")) });
  }

  /** Histogrammes (échelle log verticale), courbe et pente visée. */
  private draw(): void {
    const cv = this.#root?.querySelector<HTMLCanvasElement>("#histo");
    const pv = this.#preview;
    if (!cv) return;
    const g = cv.getContext("2d")!;
    const { width: W, height: H } = cv;
    g.clearRect(0, 0, W, H);
    g.fillStyle = "#0b0e14";
    g.fillRect(0, 0, W, H);
    g.strokeStyle = "#232b3c";
    g.lineWidth = 1;
    for (let i = 1; i < 4; i++) {
      g.beginPath();
      g.moveTo((W * i) / 4, 0);
      g.lineTo((W * i) / 4, H);
      g.stroke();
    }
    if (!pv) return;
    const top = Math.log1p(Math.max(...pv.before, ...pv.after));
    const y = (c: number) => H - (Math.log1p(c) / top) * (H - 8);
    const x = (i: number, n: number) => (i / (n - 1)) * W;
    const area = (h: number[], fill: string) => {
      g.beginPath();
      g.moveTo(0, H);
      h.forEach((c, i) => g.lineTo(x(i, h.length), y(c)));
      g.lineTo(W, H);
      g.closePath();
      g.fillStyle = fill;
      g.fill();
    };
    area(pv.before, "rgba(160, 170, 190, .45)");
    area(pv.after, "rgba(88, 166, 255, .55)");
    // Pente visée : une droite du sommet jusqu'à la fin de l'histogramme.
    const h = pv.after;
    const peak = h.indexOf(Math.max(...h));
    let end = h.length - 1;
    while (end > peak && h[end] === 0) end--;
    g.setLineDash([6, 5]);
    g.strokeStyle = "#e6e9ef";
    g.lineWidth = 2;
    g.beginPath();
    g.moveTo(x(peak, h.length), y(h[peak]));
    g.lineTo(x(end, h.length), y(1));
    g.stroke();
    g.setLineDash([]);
    // La courbe : en x le niveau avant, en y le niveau après.
    g.strokeStyle = "#f5b83d";
    g.lineWidth = 3;
    g.beginPath();
    pv.curve.forEach((v, i) => (i ? g.lineTo : g.moveTo).call(g, x(i, pv.curve.length), H - v * (H - 4) - 2));
    g.stroke();
  }
}
