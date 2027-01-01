import { display, t, escapeHtml } from "../i18n/session.ts";
import { htmlNumber } from "./html-number.ts";
// Étape 2 · les réglages du recadrage (mockup 2) : format, rotation, miroir.
//
// Le cadre lui-même se règle sur l'image, avec les poignées (voir crop-overlay.ts).
// Ce formulaire garde les réglages et calcule le cadre d'un format imposé.
// Parallèle PHP : un objet « formulaire » qui valide et convertit ses champs avant l'envoi.


import { ADVANCED_SUMMARY, automaticSettingsButton } from "./icons";
/** Miroir de `hp_analyze::Frame` : un rectangle en pixels de l'image. */
export interface Frame {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Miroir de `hp_analyze::SideCut` : ce qui est coupé d'un côté, et pourquoi. */
export interface SideCut {
  side: "top" | "bottom" | "left" | "right";
  lines: number;
  reason: "empty" | "noisy" | "dark";
  noiseRatio: number;
}

/** Miroir de `hp_process::crop::CropParams`. */
export interface CropParams {
  frame: Frame;
  auto: Frame;
  ratio: string;
  rotate: number;
  mirror: boolean;
  /** Pour l'affichage seulement : le détail des bords coupés automatiquement. */
  sides?: SideCut[];
}

const RATIOS: { id: string; label: string; value: number | null }[] = [
  { id: "free", label: t("steps.cropForm.free"), value: null },
  { id: "3:2", label: "3:2", value: 3 / 2 },
  { id: "4:3", label: "4:3", value: 4 / 3 },
  { id: "16:9", label: "16:9", value: 16 / 9 },
  { id: "1:1", label: "1:1", value: 1 },
];

const num = (n: number) => display.number(n);

/** Le plus grand cadre de rapport `r` (largeur / hauteur), centré dans `f`. */
export function fitRatio(f: Frame, r: number): Frame {
  let w = f.width;
  let h = w / r;
  if (h > f.height) {
    h = f.height;
    w = h * r;
  }
  w = Math.floor(w);
  h = Math.floor(h);
  return { x: f.x + Math.floor((f.width - w) / 2), y: f.y + Math.floor((f.height - h) / 2), width: w, height: h };
}

export class CropForm {
  #p: CropParams | null = null;
  #open = false;
  /** Vrai : le cadre est affiché sur l'image et se modifie. */
  editing = true;
  /** Vrai dès que l'utilisateur a changé quelque chose depuis le chargement. */
  dirty = false;
  /** Appelé quand le cadre ou un réglage change : l'application redessine le cadre. */
  onChange: () => void = () => {};

  load(p: CropParams, editing: boolean): void {
    this.#p = structuredClone(p);
    this.editing = editing;
    this.dirty = false;
  }

  get params(): CropParams | null {
    return this.#p;
  }

  /** Le rapport imposé (largeur / hauteur, dans le sens du cadre automatique), ou null. */
  get ratio(): number | null {
    const p = this.#p;
    const r = RATIOS.find((x) => x.id === p?.ratio)?.value ?? null;
    if (!p || !r) return null;
    return p.auto.width >= p.auto.height ? r : 1 / r;
  }

  /** Le cadre a été tiré sur l'image. */
  setFrame(f: Frame): void {
    if (!this.#p) return;
    this.#p.frame = f;
    this.dirty = true;
  }

  /** Une ligne qui décrit le cadre, mise à jour pendant qu'on tire les poignées. */
  summary(): string {
    const p = this.#p;
    if (!p) return "";
    const turned = p.rotate % 180 === 90;
    const [w, h] = turned ? [p.frame.height, p.frame.width] : [p.frame.width, p.frame.height];
    return t("steps.cropForm.finalImagePx", { width: String(num(w)), height: String(num(h)) });
  }

  /** La liste des côtés coupés automatiquement, avec la raison et la couleur de la zone. */
  sidesHtml(): string {
    const sides = this.#p?.sides ?? [];
    if (!sides.length) return "";
    const names: Record<string, string> = { top: t("steps.cropForm.top"), bottom: t("steps.cropForm.bottom"), left: t("steps.cropForm.left"), right: t("steps.cropForm.right") };
    const size = (s: SideCut) => t(s.side === "left" || s.side === "right"
      ? "steps.cropForm.croppedColumns" : "steps.cropForm.croppedRows", { count: htmlNumber(s.lines, 0, 0) });
    const why = (s: SideCut) =>
      s.reason === "empty"
        ? t("steps.cropForm.emptyPixels")
        : s.reason === "noisy"
          ? t("steps.cropForm.noiseTimesThatOfTheCentre", { ratio: display.number(s.noiseRatio, { maximumFractionDigits: 1 }) })
          : t("steps.cropForm.abruptDarkEdge");
    const rows = sides
      .map((s) => `<li><i class="sw ${s.reason === "empty" ? "empty" : s.reason === "noisy" ? "noisy" : "dark"}" aria-hidden="true"></i>${escapeHtml(t("steps.cropForm.croppedEdge", { side: names[s.side] ?? "", size: size(s), reason: why(s) }))}</li>`)
      .join("");
    return `<ul class="cuts" aria-label="${t("steps.cropForm.automaticallyCroppedEdges")}">${rows}</ul>`;
  }

  primaryHtml(disabled: boolean): string {
    const p = this.#p;
    if (!p) return "";
    const angle = htmlNumber(p.rotate, 0, 0, 270);
    const orientation = angle ? " " + escapeHtml(t("steps.cropForm.rotated", { angle: String(angle) })) : "";
    const mirrored = p.mirror ? " " + t("steps.cropForm.flipped") : "";
    const formats = RATIOS.map(r => `<button type="button" role="radio" data-r="${r.id}"
      aria-checked="${p.ratio === r.id}" tabindex="${p.ratio === r.id ? 0 : -1}" ${disabled ? "disabled" : ""}>${r.label}</button>`).join("");
    return `<p class="hint" id="cropSum">${this.summary()}${orientation}${mirrored}</p>
      <span class="lab">${t("steps.cropForm.aspectRatio")}</span>
      <div class="seg" role="radiogroup" aria-label="${t("steps.cropForm.aspectRatio")}">${formats}</div>`;
  }

  resetAutomatic(): void {
    const p = this.#p;
    if (!p) return;
    Object.assign(p, {ratio: "free", frame: {...p.auto}, rotate: 0, mirror: false});
    this.changed();
  }

  html(disabled: boolean): string {
    const p = this.#p;
    if (!p) return "";
    const d = disabled ? "disabled" : "";
    return `
      <details class="adv-box" id="cropAdv" ${this.#open ? "open" : ""}>${ADVANCED_SUMMARY}
        <div class="adv">
          ${automaticSettingsButton(disabled)}
          ${this.sidesHtml()}
          <p class="hint">${t("steps.cropForm.dragTheCropHandlesOnThe")}</p>
          <span class="lab">${t("steps.cropForm.rotation")}</span>
          <div class="seg">
            <button type="button" data-rot="-90" ${d} title="${t("steps.cropForm.rotateAQuarterTurnLeft")}">↺ 90°</button>
            <button type="button" data-rot="90" ${d} title="${t("steps.cropForm.rotateAQuarterTurnRight")}">↻ 90°</button>
            <button type="button" data-flip aria-pressed="${p.mirror}" ${d}>${t("steps.cropForm.flip")}</button>
          </div>
          <p class="hint">${t("steps.cropForm.rotationAndFlippingAreAppliedWith")}</p>
        </div>
      </details>`;
  }

  bind(root: HTMLElement): void {
    const p = this.#p;
    if (!p) return;
    const details = root.querySelector<HTMLDetailsElement>("#cropAdv")!;
    const change = (selector: string) => {
      const restoreFocus = root.contains(document.activeElement);
      this.#open = details.open;
      this.changed();
      if (restoreFocus) root.querySelector<HTMLButtonElement>(selector)?.focus();
    };
    const formats = Array.from(root.querySelectorAll<HTMLButtonElement>("[data-r]"));
    formats.forEach((b, i) => {
      b.addEventListener("click", () => {
        p.ratio = b.dataset.r!;
        const r = this.ratio;
        p.frame = r ? fitRatio(p.auto, r) : { ...p.auto };
        change(`[data-r="${p.ratio}"]`);
      });
      b.addEventListener("keydown", (event) => {
        const last = formats.length - 1;
        const next = event.key === "Home" ? 0 : event.key === "End" ? last
          : event.key === "ArrowRight" || event.key === "ArrowDown" ? (i + 1) % formats.length
          : event.key === "ArrowLeft" || event.key === "ArrowUp" ? (i + last) % formats.length : null;
        if (next === null) return;
        event.preventDefault();
        formats[next].click();
      });
    });
    root.querySelectorAll<HTMLButtonElement>("[data-rot]").forEach((b) =>
      b.addEventListener("click", () => {
        p.rotate = (((p.rotate + Number(b.dataset.rot)) % 360) + 360) % 360;
        change(`[data-rot="${b.dataset.rot}"]`);
      }),
    );
    root.querySelector("[data-flip]")?.addEventListener("click", () => {
      p.mirror = !p.mirror;
      change("[data-flip]");
    });
    details.addEventListener("toggle", () => {
      if (details.isConnected) this.#open = details.open;
    });
  }

  private changed(): void {
    this.dirty = true;
    this.editing = true;
    this.onChange();
  }
}
