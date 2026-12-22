// Étape 7 · l'histogramme et les réglages de l'étirement GHS (mockup 7).
//
// Les réglages trouvés automatiquement par le moteur sont affichés dans « Options avancées ».
// Chaque mouvement de curseur demande un aperçu au moteur : il renvoie la courbe et les
// histogrammes, et l'image à l'écran est redessinée avec la nouvelle courbe (sans recalcul).
// Parallèle PHP : un formulaire dont chaque champ déclenche une requête AJAX d'aperçu.

import { ADVANCED_SUMMARY } from "./icons";
import { invoke } from "@tauri-apps/api/core";
import { rich } from "../wiki/terms";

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
  curve: number[];
  before: number[];
  after: number[];
  shape: { peak: number; straightness: number; secondPeak: boolean };
}

type Key = "stretch" | "sp" | "black" | "b" | "lp" | "hp";

interface Slider {
  key: Key;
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
  { key: "stretch", label: "Force de l’étirement (D)", min: () => 0, max: () => 12, step: 0.05, digits: 2, perChannel: true },
  { key: "sp", label: "Point de symétrie (SP)", min: () => 0, max: (p) => fine(p.channels[0].sp), step: 0.0001, digits: 4, perChannel: true },
  { key: "b", label: "Concentration autour du point (b)", min: () => -3, max: () => 15, step: 0.5, digits: 1, perChannel: false },
  { key: "lp", label: "Protection des ombres (LP)", min: () => 0, max: (p) => fine(p.channels[0].sp), step: 0.0001, digits: 4, perChannel: false },
  { key: "hp", label: "Protection des zones claires (HP)", min: () => 0, max: () => 1, step: 0.01, digits: 2, perChannel: false },
  { key: "black", label: "Point noir", min: () => 0, max: (p) => fine(p.channels[0].black), step: 0.0001, digits: 4, perChannel: true },
];

const num = (v: number, d: number) => v.toLocaleString("fr-FR", { minimumFractionDigits: d, maximumFractionDigits: d });

export class StretchForm {
  #params: GhsParams | null = null;
  #preview: CurvePreview | null = null;
  #channels = 3;
  #skyReference: number | null = null;
  #disabled = false;
  #timer = 0;
  #seq = 0;
  #root: HTMLElement | null = null;
  #open = false;
  #greenApplied: number | null = null;
  #greenDraft = 0;
  onGreenPreview: (intensity: number, compare?: boolean) => void = () => {};
  onGreenApply: (intensity: number) => void = () => {};
  /** Vrai dès que l'utilisateur a changé un réglage depuis le chargement. */
  dirty = false;
  /** Appelé quand un réglage change (le panneau met à jour son bouton). */
  onChange: () => void = () => {};
  /** Appelé quand l'aperçu à l'écran a changé : l'application redessine l'image. */
  onPreview: () => void = () => {};

  /** Nouveaux réglages par défaut (à l'arrivée sur l'étape, ou après « Réglages automatiques »). */
  load(params: GhsParams, channels: number, display = true): void {
    this.#params = structuredClone(params);
    this.#params.extra ??= [];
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
    this.#greenDraft = this.#greenApplied || 35;
    this.refresh();
    this.#root?.querySelector<HTMLInputElement>("#green-strength")?.focus({ preventScroll: true });
    this.onGreenPreview(this.#greenDraft, true);
  }

  unload(): void {
    clearTimeout(this.#timer);
    this.#seq++;
    this.#params = null;
    this.#root = null;
  }

  get greenDraft():number|null {return this.#greenApplied===null?null:this.#greenDraft;}
  set greenDraft(value:number|null){if(value!==null)this.#greenDraft=Math.max(0,Math.min(100,value));}
  get greenDirty():boolean {return this.#greenApplied!==null && this.#greenDraft!==this.#greenApplied;}

  get params(): GhsParams | null {
    return this.#params;
  }

  html(disabled: boolean): string {
    const p = this.#params;
    if (!p) return "";
    this.#disabled = disabled;
    const sky = p.sky?.level ?? this.#skyReference;
    const sliders = SLIDERS.filter((s) => p.linked || !s.perChannel)
      .map((s) => {
        const v = this.value(s.key);
        return `<label for="g-${s.key}"><span>${s.label}</span><output id="o-${s.key}">${num(v, s.digits)}</output></label>
          <input id="g-${s.key}" data-k="${s.key}" type="range" min="${s.min(p)}" max="${Math.max(s.max(p), v)}" step="${s.step}" value="${v}" ${disabled ? "disabled" : ""} />`;
      })
      .join("");
    return `<div class="sky-brightness">
        <label for="g-sky"><span>Luminosité du ciel</span><output id="o-sky">${sky === null ? "Mesure…" : `${num(sky * 100, 1)} %`}</output></label>
        <input id="g-sky" type="range" min="0.5" max="30" step="0.5" value="${(sky ?? 0.14) * 100}" ${disabled || sky === null ? "disabled" : ""} />
        <p class="hint">Vers la gauche : ciel plus sombre. Compare les filaments faibles avant d’appliquer.</p>
        <button type="button" class="btn ghost small" id="g-sky-original" ${disabled || !p.sky ? "disabled" : ""}>Sans ajustement du ciel</button>
      </div>
      <div class="hist7">
        <div class="hh"><span>${rich("[[Histogramme|histogramme]]", true)} · ${rich("[[échelle logarithmique|echelle-log]]", true)}</span></div>
        <canvas id="histo" width="712" height="260" aria-label="Histogramme avant et après l’étirement"></canvas>
        <p class="legend"><i class="lg before"></i>avant <i class="lg after"></i>après <i class="lg curve"></i>courbe <i class="lg slope"></i>pente visée</p>
        <p class="hint" id="shape">${this.shapeText()}</p>
      </div>
      <details class="adv-box" id="ghsAdv" ${this.#open ? "open" : ""}>${ADVANCED_SUMMARY}
        <div class="adv">
          <p class="hint">Réglages de l’étirement ${rich("[[GHS|ghs]]", true)}. <span data-ghs-mode>${p.custom ? "Réglages personnalisés." : "Réglages automatiques."}</span>${p.extra.length ? ` Un second passage est ajouté.` : ""}</p>
          ${sliders}
          ${p.linked ? "" : '<p class="hint">Force, point de symétrie et point noir sont réglés pour chaque couleur.</p>'}
          ${this.#channels === 3 ? `<label class="chk"><input type="checkbox" id="g-sep" ${p.linked ? "" : "checked"} ${disabled ? "disabled" : ""}/> Étirer chaque couleur séparément (bi-bande)</label>` : ""}
          <button type="button" class="btn ghost small" id="g-auto" ${disabled ? "disabled" : ""}>Revenir aux réglages automatiques</button>
          ${this.#greenApplied === null ? "" : `<div class="green-options" role="group" aria-labelledby="green-title">
            <strong id="green-title">Réduire l’excès de vert</strong>
            <label for="green-strength"><span>Intensité de la réduction</span><output id="green-strength-value">${this.#greenDraft} %</output></label>
            <input id="green-strength" type="range" min="0" max="100" value="${this.#greenDraft}"${disabled ? " disabled" : ""}>
            <button type="button" class="btn ghost small" id="green-apply"${disabled || this.#greenDraft === this.#greenApplied ? " disabled" : ""}>Appliquer la réduction</button>
          </div>`}
        </div>
      </details>`;
  }

  /** Branche les curseurs, après que le panneau a inséré `html()`. */
  bind(root: HTMLElement): void {
    this.#root = root;
    const sky = root.querySelector<HTMLInputElement>("#g-sky");
    sky?.addEventListener("input", () => {
      const p = this.#params;
      const reference = p?.sky?.reference ?? this.#skyReference;
      if (!p || reference === null) return;
      p.sky = { reference, level: Number(sky.value) / 100 };
      p.custom = true;
      root.querySelector("#o-sky")!.textContent = `${num(p.sky.level * 100, 1)} %`;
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
    root.querySelectorAll<HTMLInputElement>('input[type="range"][data-k]').forEach((input) =>
      input.addEventListener("input", () => {
        const s = SLIDERS.find((x) => x.key === input.dataset.k)!;
        this.set(s.key, Number(input.value));
        if (this.#params) this.#params.custom = true;
        this.changed();
        root.querySelector(`#o-${s.key}`)!.textContent = num(Number(input.value), s.digits);
        this.schedule(60);
      }),
    );
    root.querySelector<HTMLInputElement>("#g-sep")?.addEventListener("change", (e) =>
      void this.reset(!(e.target as HTMLInputElement).checked),
    );
    root.querySelector("#g-auto")?.addEventListener("click", () => void this.reset());
    const green = root.querySelector<HTMLInputElement>("#green-strength");
    const apply = root.querySelector<HTMLButtonElement>("#green-apply");
    green?.addEventListener("input", () => {
      this.#greenDraft = Number(green.value);
      root.querySelector("#green-strength-value")!.textContent = `${this.#greenDraft} %`;
      if (apply) apply.disabled = this.#greenDraft === this.#greenApplied;
      this.onGreenPreview(this.#greenDraft);
    });
    apply?.addEventListener("click", () => this.onGreenApply(this.#greenDraft));
    this.draw();
  }

  /** Recharge les réglages automatiques, liés ou couleur par couleur. */
  private async reset(linked?: boolean): Promise<void> {
    const p = await invoke<GhsParams>("default_params", { step: 7, linked, automatic: linked === undefined });
    p.custom = linked !== undefined;
    this.load(p, this.#channels);
    this.changed();
    this.refresh();
  }

  /** Redessine le formulaire en place (après un changement de structure). */
  private refresh(): void {
    const box = this.#root?.querySelector(".ghs");
    if (!box) return;
    box.innerHTML = this.html(false);
    this.bind(this.#root!);
  }

  private changed(): void {
    this.dirty = true;
    const mode = this.#root?.querySelector("[data-ghs-mode]");
    if (mode) mode.textContent = this.#params?.custom ? "Réglages personnalisés." : "Réglages automatiques.";
    this.onChange();
  }

  private value(k: Key): number {
    const p = this.#params!;
    if (k === "stretch" || k === "sp" || k === "black") return p.channels[0][k];
    return p[k];
  }

  private set(k: Key, v: number): void {
    const p = this.#params!;
    if (k === "black") {
      // Chaque canal a son point noir (fond neutre) : le curseur les décale tous ensemble.
      const delta = v - p.channels[0].black;
      p.channels.forEach((c) => (c.black = Math.min(0.99, Math.max(0, c.black + delta))));
    } else if (k === "stretch" || k === "sp") p.channels.forEach((c) => (c[k] = v));
    else p[k] = v;
  }

  /** Demande un aperçu au moteur, au plus une fois toutes les `ms` millisecondes. */
  private schedule(ms: number, display = true): void {
    clearTimeout(this.#timer);
    const seq = ++this.#seq;
    this.#timer = window.setTimeout(() => void this.fetch(display, seq), ms);
  }

  private async fetch(display: boolean, seq: number): Promise<void> {
    if (!this.#params) return;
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
        if (output) output.textContent = pv.skyReference === null ? "Fond difficile à isoler" : `${num(pv.skyReference * 100, 1)} %`;
      }
      this.draw();
      const t = this.#root?.querySelector("#shape");
      if (t) t.textContent = this.shapeText();
      if (display) this.onPreview();
    } catch (e) {
      if (seq !== this.#seq) return;
      const t = this.#root?.querySelector("#shape");
      if (t) t.textContent = `Aperçu impossible : ${e}`;
    }
  }

  private shapeText(): string {
    const s = this.#preview?.shape;
    if (!s) return "Calcul de l’aperçu…";
    const slope = s.straightness >= 0.9 ? "pente bien droite" : s.straightness >= 0.75 ? "pente presque droite" : "pente irrégulière";
    return `Sommet à ${num(s.peak, 2)} · ${slope} · ${s.secondPeak ? "second pic : réduis la force" : "pas de second pic"}`;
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
