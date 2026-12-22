import { ADVANCED_SUMMARY } from "./icons";
import { flatProfile, profileGraph, profileMean, ProfileGraph, setProfileMean, type HueProfiles, type Profile } from "./boost-profile";

type Point = [number, number];
type Palette = "natural" | "sho" | "hoo";
export interface BoostParams {
  finishV2?: {filaments:number; broad:number; colorProtection:number; diffuse:number};
  contrast: number;
  saturation: number;
  hues: number[];
  contrastProfile?: Profile | null;
  saturationProfile?: Profile | null;
  hueProfiles?: HueProfiles | null;
  curve: Point[];
  palette: Palette;
  bands: "mono" | "broadband" | "dual" | "sho" | "hoo";
  wide: boolean;
  paletteReset?: boolean;
}

export interface BoostPreparation {
  suggested: BoostParams;
  histograms: number[][];
}

const HUES = [
  ["Rouges", "#ec6571"], ["Jaunes", "#e8c46a"], ["Verts", "#60c888"],
  ["Cyans", "#64d2d7"], ["Bleus", "#739aff"], ["Magentas", "#d681df"],
] as const;
const COLORS = [["Générale", "#edf3ff"], ...HUES] as const;
type EditableParams = BoostParams & { contrastProfile: Profile; saturationProfile: Profile; hueProfiles: HueProfiles };
const WIDTH = 224, HEIGHT = 114, PAD = 8;
const GAP = 0.015;
const screenX = (x: number) => PAD + WIDTH * x;
const screenY = (y: number) => PAD + HEIGHT * (1 - y);
const clamp = (x: number, min: number, max: number) => Math.min(max, Math.max(min, x));

/** Même courbe d'Hermite monotone que le moteur, exprimée en segments SVG. */
function curvePath(points: Point[]): string {
  const secant = points.slice(1).map(([x, y], i) => (y - points[i][1]) / (x - points[i][0]));
  const slopes = points.map((_, i) => i === 0 ? secant[0] : i === secant.length
    ? secant[i - 1] : (secant[i - 1] + secant[i]) / 2);
  for (const [i, d] of secant.entries()) {
    if (d === 0) slopes[i] = slopes[i + 1] = 0;
    else {
      const n = Math.hypot(slopes[i] / d, slopes[i + 1] / d);
      if (n > 3) {
        slopes[i] *= 3 / n;
        slopes[i + 1] *= 3 / n;
      }
    }
  }
  return points.slice(1).reduce((path, [x, y], i) => {
    const [left, bottom] = points[i];
    const third = (x - left) / 3;
    return path + ` C${screenX(left + third)} ${screenY(bottom + third * slopes[i])}, ${screenX(x - third)} ${screenY(y - third * slopes[i + 1])}, ${screenX(x)} ${screenY(y)}`;
  }, `M${screenX(0)} ${screenY(0)}`);
}

export class BoostForm {
  params: EditableParams | null = null;
  dirty = false;
  mask: number | null = null;
  private expanded = false;
  private selectedHue = 0;
  private preparation: BoostPreparation | null = null;
  private refreshPreparation = () => {};
  onChange = () => {};
  onReset = () => {};

  load(params: BoostParams | null) {
    this.mask = null;
    this.params = params && this.editable(params);
    this.dirty = params?.paletteReset === true;
    this.expanded = false;
    this.selectedHue = 0;
    this.preparation = null;
    this.refreshPreparation = () => {};
  }

  setPreparation(data: BoostPreparation): void {
    this.preparation = data;
    this.refreshPreparation();
  }

  private editable(input: BoostParams): EditableParams {
    const params = structuredClone(input);
    return {
      ...params,
      contrastProfile: params.contrastProfile ?? flatProfile(params.contrast / 100),
      saturationProfile: params.saturationProfile ?? flatProfile(params.saturation / 100),
      hueProfiles: params.hueProfiles ?? [
        flatProfile(params.hues[0] / 100), flatProfile(params.hues[1] / 100), flatProfile(params.hues[2] / 100),
        flatProfile(params.hues[3] / 100), flatProfile(params.hues[4] / 100), flatProfile(params.hues[5] / 100),
      ],
    };
  }

  private changed() {
    this.dirty = true;
    this.onChange();
  }

  html(running: boolean): string {
    const p = this.params;
    if (!p) return "";
    const disabled = running ? "disabled" : "";
    const range = (id: string, label: string, profile: Profile) => {
      const value = Math.round(profileMean(profile) * 100);
      return `<label class="boost-slider" for="boost-${id}"><span>${label}</span>
        <output for="boost-${id}">${value} %</output></label>
        <input id="boost-${id}" type="range" min="0" max="100" value="${value}" ${disabled}>`;
    };
    const supportsHoo = ["dual", "hoo", "sho"].includes(p.bands);
    const paletteHint = p.bands === "broadband" ? "Les palettes SHO et HOO sont réservées aux images à bandes étroites."
      : p.bands !== "sho" ? "Le SHO nécessite une couche distincte de soufre (S II)." : "";
    return `
      <div class="adv boost-controls">
        ${range("contrast", "Contraste local", p.contrastProfile)}
        ${p.bands==="mono" ? "" : range("saturation", "Saturation", p.saturationProfile)}
      </div>
      <details class="advanced boost-explanation">
        <summary>Comprendre la finition</summary>
        <dl>
          <dt>Contraste local</dt>
          <dd>Il accentue l’écart entre une structure et ses voisines. Un filament clair ressort davantage et les creux autour se marquent. Si le grain ou les halos deviennent trop visibles, réduis le contraste.</dd>
          ${p.bands !== "mono" ? `<dt>Saturation</dt>
          <dd>Elle intensifie les couleurs déjà présentes. Pour renforcer uniquement les rouges, sélectionne « Rouges » dans le graphe.</dd>` : ""}
          <dt>Lire les graphes</dt>
          <dd>Sur les graphes d’intensité, la gauche correspond aux ombres, la droite aux hautes lumières. Monter un point renforce l’effet dans ces tons. L’histogramme indique où se trouvent les pixels concernés. La courbe de luminosité, elle, éclaircit ou assombrit les tons.</dd>
        </dl>
        <p>Pour comparer, ajuste l’image à la fenêtre et bouge un seul curseur à la fois. Le traitement atténue son effet sur le fond du ciel et autour des étoiles.</p>
      </details>
      <details class="advanced boost-options" ${this.expanded ? "open" : ""}>
        ${ADVANCED_SUMMARY}
        <div class="boost-controls">
          <button type="button" class="boost-reset boost-reset-all" data-boost-reset-all ${disabled} ${this.preparation ? "" : "disabled"}>
            Rétablir les réglages proposés
          </button>
          ${p.finishV2 ? `<section class="boost-group">
            ${([["filaments","Filaments",200],["broad","Structures larges",200],["diffuse","Inclure les structures faibles",100],["colorProtection","Protection du bruit coloré",100]] as const).map(([key,title,max]) =>
              key==="colorProtection" && p.bands==="mono" ? "" : `<label class="boost-slider" for="boost-${key}">${title}<output for="boost-${key}">${p.finishV2![key]} %</output></label>
              <input id="boost-${key}" type="range" max="${max}" value="${p.finishV2![key]}" ${disabled}>`).join("")}
            <label for="boost-mask">Diagnostic des protections</label>
            <select id="boost-mask" ${disabled}><option value="">Image</option><option value="0">Ciel protégé en noir</option><option value="1">Structures fiables en blanc</option>${p.bands==="mono"?"":'<option value="2">Couleurs fiables en blanc</option>'}</select>
            <small>Le diagnostic reste à l’écran uniquement. À 0 %, la protection du bruit coloré est désactivée.</small>
          </section>` : '<small>Recette ancienne. Rétablis les réglages proposés pour utiliser les nouvelles protections.</small>'}
          <section class="boost-group">
            <b id="boost-contrast-title">Contraste local</b>

            ${profileGraph("contrast")}
            <small id="boost-contrast-help">Déplace les points pour doser l’effet selon la clarté. Le fond du graphe montre la répartition des pixels concernés avant finition.</small>
          </section>
          ${p.bands === "mono" ? "" : `
            <section class="boost-group boost-colors">
              <b id="boost-saturation-title" tabindex="-1"><i class="boost-color-icon" aria-hidden="true"></i>Saturation par couleur</b>

              <div class="boost-color-picker" role="group" aria-label="Courbe à modifier">
                ${COLORS.map(([name, color], i) => `
                  <button type="button" aria-pressed="${i === this.selectedHue}" data-boost-hue="${i}"
                    style="--hue:${color}" ${disabled}>${name}</button>
                `).join("")}
              </div>
              ${profileGraph("saturation")}
              <div data-boost-hue-range ${this.selectedHue === 0 ? "hidden" : ""}>
                ${range("hue", COLORS[this.selectedHue][0], p.hueProfiles[Math.max(0, this.selectedHue - 1)])}
              </div>
              <small id="boost-saturation-help">L’histogramme relatif montre les pixels concernés dans la teinte sélectionnée, avant finition. La courbe générale agit sur toutes les couleurs.</small>
            </section>
          `}
          <div class="boost-group">
            <span id="boost-curve-title">Courbe de luminosité</span>
            <div class="boost-curve-actions">
              <button type="button" class="boost-reset" data-boost-add-point aria-controls="boost-luminance-curve" ${disabled}>Ajouter un point</button>
              <button type="button" class="boost-reset" data-boost-reset ${disabled}>Redresser la courbe</button>
            </div>
            <svg id="boost-luminance-curve" class="boost-curve" viewBox="0 0 240 130" aria-labelledby="boost-curve-title" aria-describedby="boost-curve-help boost-curve-keys">
              <path class="boost-grid" d="M8 8H232V122H8ZM64 8V122M120 8V122M176 8V122M8 36.5H232M8 65H232M8 93.5H232"/>
              <path class="boost-diagonal" d="M8 122L232 8"/>
              <path data-boost-curve-line class="boost-line"/>
              <g data-boost-points></g>
            </svg>
            <small id="boost-curve-help">Clique pour ajouter un point, tire pour le déplacer. Double-clique pour le retirer.</small>
            <small id="boost-curve-keys">Les flèches déplacent le point. Maj accélère le déplacement. Suppr retire le point.</small>
          </div>
          ${p.bands === "mono" ? "" : `
            <fieldset class="boost-group boost-palettes">
              <legend>Palette</legend>
              ${([["natural", "Naturelle", true], ["sho", "SHO", p.bands === "sho"], ["hoo", "HOO", supportsHoo]] as const)
                .map(([id, name, supported]) => `<label><input type="radio" name="boost-palette" value="${id}" ${p.palette === id ? "checked" : ""} ${!supported || running ? "disabled" : ""}><span>${name}</span></label>`).join("")}
              ${paletteHint ? `<small>${paletteHint}</small>` : ""}
            </fieldset>
          `}
        </div>
      </details>
      ${p.bands !== "mono" ? `<button type="button" class="boost-color-jump btn ghost" data-boost-color-jump ${disabled}>
        <i class="boost-color-icon" aria-hidden="true"></i> Saturation par couleur
      </button>` : ""}`;
  }

  bind(root: HTMLElement, running: boolean) {
    const p = this.params;
    const details = root.querySelector<HTMLDetailsElement>(".boost-options");
    if (!details || !p) return;
    const mask = root.querySelector<HTMLSelectElement>("#boost-mask");
    if (mask) {
      mask.value = this.mask === null ? "" : String(this.mask);
      mask.onchange = () => {
        this.mask = mask.value === "" ? null : Number(mask.value);
        this.onChange();
      };
    }
    for (const key of ["filaments","broad","diffuse","colorProtection"] as const) {
      const input = root.querySelector<HTMLInputElement>("#boost-" + key);
      if (input && p.finishV2) input.oninput = () => {
        p.finishV2![key] = input.valueAsNumber;
        root.querySelector<HTMLOutputElement>(`output[for="${input.id}"]`)!.value = input.value + " %";
        this.changed();
      };
    }
    details.ontoggle = () => { if (details.isConnected) this.expanded = details.open; };
    root.querySelector("[data-boost-color-jump]")?.addEventListener("click", () => {
      details.open = true;
      const title = root.querySelector<HTMLElement>("#boost-saturation-title");
      title?.focus({ preventScroll: true });
      title?.scrollIntoView({ block: "nearest" });
    });
    const resetAll = root.querySelector<HTMLButtonElement>("[data-boost-reset-all]")!;
    resetAll.onclick = () => {
      if (!this.preparation || running) return;
      this.mask = null;
      this.params = this.editable(this.preparation.suggested);
      this.expanded = true;
      this.dirty = true;
      this.onReset();
      this.changed();
    };
    const contrastInput = root.querySelector<HTMLInputElement>("#boost-contrast")!;
    const reflect = (input: HTMLInputElement, values: Profile) => {
      const level = Math.round(profileMean(values) * 100);
      input.value = String(level);
      root.querySelector<HTMLOutputElement>(`output[for="${input.id}"]`)!.value = `${level} %`;
      return level;
    };
    const contrast = new ProfileGraph(root.querySelector<SVGSVGElement>('[data-profile="contrast"]')!,
      [{ name: "Contraste local", color: "#82c5ff", values: p.contrastProfile }], running, () => {
        p.contrast = reflect(contrastInput, p.contrastProfile);
        this.changed();
      });
    contrastInput.oninput = () => {
      setProfileMean(p.contrastProfile, contrastInput.valueAsNumber / 100);
      p.contrast = reflect(contrastInput, p.contrastProfile);
      contrast.draw();
      this.changed();
    };

    const saturationInput = root.querySelector<HTMLInputElement>("#boost-saturation");
    let colors: ProfileGraph | undefined;
    if (saturationInput) {
      const hueInput = root.querySelector<HTMLInputElement>("#boost-hue")!;
      const hueRange = root.querySelector<HTMLElement>("[data-boost-hue-range]")!;
      const profiles = [p.saturationProfile, ...p.hueProfiles];
      const sync = () => {
        p.saturation = reflect(saturationInput, p.saturationProfile);
        const hue = this.selectedHue - 1;
        hueRange.hidden = hue < 0;
        if (hue >= 0) {
          hueRange.querySelector("label span")!.textContent = HUES[hue][0];
          p.hues[hue] = reflect(hueInput, p.hueProfiles[hue]);
        }
      };
      const colorGraph = new ProfileGraph(root.querySelector<SVGSVGElement>('[data-profile="saturation"]')!,
        COLORS.map(([name, color], i) => ({ name, color, values: profiles[i] })), running, () => {
          sync();
          this.changed();
        });
      colors = colorGraph;
      colorGraph.active = this.selectedHue;
      colorGraph.draw();
      sync();
      const choices = root.querySelectorAll<HTMLButtonElement>("[data-boost-hue]");
      choices.forEach((button, i) => {
        button.onclick = () => {
          this.selectedHue = colorGraph.active = i;
          choices.forEach((choice, index) => choice.setAttribute("aria-pressed", String(i === index)));
          colorGraph.draw();
          sync();
        };
      });
      const change = (input: HTMLInputElement, profile: Profile) => {
        setProfileMean(profile, input.valueAsNumber / 100);
        colorGraph.draw();
        sync();
        this.changed();
      };
      saturationInput.oninput = () => change(saturationInput, p.saturationProfile);
      hueInput.oninput = () => { if (this.selectedHue > 0) change(hueInput, profiles[this.selectedHue]); };
    }
    root.querySelectorAll<HTMLInputElement>('[name="boost-palette"]').forEach((input) => {
      input.addEventListener("change", () => {
        if (input.checked) {
          p.palette = input.value as Palette;
          this.changed();
        }
      });
    });
    this.refreshPreparation = () => {
      if (!details.isConnected) return;
      resetAll.disabled = running || !this.preparation;
      const histograms = this.preparation?.histograms ?? [];
      contrast.setHistograms(histograms);
      colors?.setHistograms(histograms);
    };
    this.refreshPreparation();
    this.bindCurve(root, p, running);
  }

  private bindCurve(root: HTMLElement, p: BoostParams, running: boolean) {
    const svg = root.querySelector<SVGSVGElement>("#boost-luminance-curve")!;
    const line = svg.querySelector("[data-boost-curve-line]")!;
    const handles = svg.querySelector("[data-boost-points]")!;
    const addButton = root.querySelector<HTMLButtonElement>("[data-boost-add-point]")!;
    const redraw = () => {
      addButton.disabled = running || p.curve.length >= 12;
      line.setAttribute("d", curvePath(p.curve));
      handles.innerHTML = p.curve.map(([x, y], i) => {
        const movable = !running && i > 0 && i < p.curve.length - 1;
        return `<circle class="boost-point" cx="${screenX(x)}" cy="${screenY(y)}" r="4.5"
          ${movable ? `data-point="${i}" tabindex="0" role="slider" aria-orientation="vertical"
            aria-label="Point ${i} · entrée ${Math.round(x * 100)} %" aria-describedby="boost-curve-keys"
            aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(y * 100)}"
            aria-valuetext="Sortie ${Math.round(y * 100)} %"` : ""}/>`;
      }).join("");
    };
    redraw();
    if (running) return;

    const focusPoint = (i: number) => {
      (svg.querySelector<SVGElement>(`[data-point="${i}"]`) ?? addButton).focus();
    };
    const insert = (i: number, x: number, y: number) => {
      p.curve.splice(i, 0, [x, clamp(y, p.curve[i - 1][1], p.curve[i][1])]);
      redraw();
      this.changed();
    };
    addButton.onclick = () => {
      if (addButton.disabled) return;
      const gap = (i: number) => p.curve[i][0] - p.curve[i - 1][0];
      let widest = 1;
      for (let i = 2; i < p.curve.length; i++) {
        if (gap(i) > gap(widest)) widest = i;
      }
      const [x0, y0] = p.curve[widest - 1], [x1, y1] = p.curve[widest];
      insert(widest, (x0 + x1) / 2, (y0 + y1) / 2);
      focusPoint(widest);
    };
    const remove = (i: number) => {
      p.curve.splice(i, 1);
      redraw();
      this.changed();
    };
    const move = (i: number, x: number, y: number) => {
      const before = p.curve[i - 1], after = p.curve[i + 1];
      p.curve[i] = [clamp(x, before[0] + GAP, after[0] - GAP), clamp(y, before[1], after[1])];
      redraw();
      this.changed();
    };
    const coords = (e: MouseEvent): Point => {
      const pos = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM()!.inverse());
      return [(pos.x - PAD) / WIDTH, 1 - (pos.y - PAD) / HEIGHT];
    };
    const selected = (target: EventTarget | null) => Number((target as Element | null)?.getAttribute("data-point") ?? 0);
    let drag: { pointer: number; index: number } | null = null;
    svg.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || drag) return;
      let i = selected(e.target);
      if (!i) {
        if (p.curve.length >= 12) return;
        const [x, y] = coords(e);
        i = p.curve.findIndex((point) => point[0] > x);
        if (i < 1 || x < p.curve[i - 1][0] + GAP || x > p.curve[i][0] - GAP) return;
        insert(i, x, y);
      }
      drag = { pointer: e.pointerId, index: i };
      svg.setPointerCapture(e.pointerId);
    });
    svg.addEventListener("pointermove", (e) => {
      if (drag?.pointer === e.pointerId) move(drag.index, ...coords(e));
    });
    svg.addEventListener("lostpointercapture", () => { drag = null; });
    svg.addEventListener("dblclick", (e) => {
      const [x, y] = coords(e);
      const i = selected(e.target) || p.curve.findIndex(([px, py], index) =>
        index > 0 && index < p.curve.length - 1 && Math.hypot((px - x) * WIDTH, (py - y) * HEIGHT) <= 7);
      if (i > 0) remove(i);
    });
    svg.addEventListener("keydown", (e) => {
      const i = selected(e.target);
      if (!i) return;
      const [x, y] = p.curve[i];
      const step = e.shiftKey ? 0.05 : 0.01;
      if (e.key === "Delete" || e.key === "Backspace") remove(i);
      else if (e.key === "ArrowLeft") move(i, x - step, y);
      else if (e.key === "ArrowRight") move(i, x + step, y);
      else if (e.key === "ArrowDown") move(i, x, y - step);
      else if (e.key === "ArrowUp") move(i, x, y + step);
      else return;
      e.preventDefault();
      focusPoint(Math.min(i, p.curve.length - 2));
    });
    root.querySelector("[data-boost-reset]")?.addEventListener("click", () => {
      p.curve = [[0, 0], [1, 1]];
      redraw();
      this.changed();
    });
  }
}
