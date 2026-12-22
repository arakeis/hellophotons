// Étape 2 · les réglages du recadrage (mockup 2) : format, rotation, miroir.
//
// Le cadre lui-même se règle sur l'image, avec les poignées (voir crop-overlay.ts).
// Ce formulaire garde les réglages et calcule le cadre d'un format imposé.
// Parallèle PHP : un objet « formulaire » qui valide et convertit ses champs avant l'envoi.


import { ADVANCED_SUMMARY } from "./icons";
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
  { id: "free", label: "Libre", value: null },
  { id: "3:2", label: "3:2", value: 3 / 2 },
  { id: "4:3", label: "4:3", value: 4 / 3 },
  { id: "16:9", label: "16:9", value: 16 / 9 },
  { id: "1:1", label: "1:1", value: 1 },
];

const num = (n: number) => n.toLocaleString("fr-FR");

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
    return `Image finale : ${num(w)} × ${num(h)} px`;
  }

  /** La liste des côtés coupés automatiquement, avec la raison et la couleur de la zone. */
  sidesHtml(): string {
    const sides = this.#p?.sides ?? [];
    if (!sides.length) return "";
    const names: Record<string, string> = { top: "En haut", bottom: "En bas", left: "À gauche", right: "À droite" };
    const unit = (s: SideCut) => (s.side === "left" || s.side === "right" ? "colonnes" : "lignes");
    const why = (s: SideCut) =>
      s.reason === "empty"
        ? "pixels vides"
        : s.reason === "noisy"
          ? `bruit ${s.noiseRatio.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} × celui du centre`
          : "marche sombre";
    const rows = sides
      .map((s) => `<li><i class="sw ${s.reason}" aria-hidden="true"></i>${names[s.side]} : ${num(s.lines)} ${unit(s)} · ${why(s)}</li>`)
      .join("");
    return `<ul class="cuts" aria-label="Bords coupés automatiquement">${rows}</ul>`;
  }

  html(disabled: boolean): string {
    const p = this.#p;
    if (!p) return "";
    const d = disabled ? "disabled" : "";
    const seg = RATIOS.map(
      (r) => `<button type="button" role="radio" data-r="${r.id}" aria-checked="${p.ratio === r.id}" tabindex="${p.ratio === r.id ? 0 : -1}" ${d}>${r.label}</button>`,
    ).join("");
    const deg = p.rotate ? ` · tournée de ${p.rotate}°` : "";
    const flip = p.mirror ? " · retournée" : "";
    return `
      ${this.sidesHtml()}
      <p class="hint" id="cropSum">${this.summary()}${deg}${flip}</p>
      <details class="adv-box" id="cropAdv" ${this.#open ? "open" : ""}>${ADVANCED_SUMMARY}
        <div class="adv">
          <p class="hint">Tire les poignées du cadre sur l’image. Au clavier, sélectionne le cadre ou une poignée avec Tab, puis utilise les flèches. Maj déplace de 10 pixels.</p>
          <span class="lab">Format</span>
          <div class="seg" role="radiogroup" aria-label="Format">${seg}</div>
          <span class="lab">Rotation</span>
          <div class="seg">
            <button type="button" data-rot="-90" ${d} title="Tourner d'un quart de tour vers la gauche">↺ 90°</button>
            <button type="button" data-rot="90" ${d} title="Tourner d'un quart de tour vers la droite">↻ 90°</button>
            <button type="button" data-flip aria-pressed="${p.mirror}" ${d}>Retourner</button>
          </div>
          <p class="hint">La rotation et le retournement s’appliquent avec le recadrage.</p>
          <button type="button" class="btn ghost" data-a="auto" ${d}>Revenir au cadre automatique</button>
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
    root.querySelector('[data-a="auto"]')?.addEventListener("click", () => {
      p.ratio = "free";
      p.frame = { ...p.auto };
      p.rotate = 0;
      p.mirror = false;
      change('[data-a="auto"]');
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
