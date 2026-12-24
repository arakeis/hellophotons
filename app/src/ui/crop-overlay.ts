import { t } from "../i18n/session.ts";
// Le cadre de recadrage, dessiné par-dessus l'image (étape 2, mockup 2).
//
// Le cadre est gardé en pixels de l'image : il reste juste quel que soit le zoom.
// À chaque image d'écran, `place()` le convertit en pixels de l'écran avec la vue courante.
// Les flèches et la souris utilisent la même géométrie pour déplacer le cadre et ses poignées.
// Parallèle PHP : un objet qui garde ses coordonnées « métier » et ne fait que les afficher.

import type { Frame, SideCut } from "./crop-form";

type Grip = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw" | "move";
const GRIP_NAMES = {
  n: t("steps.cropOverlay.topEdgeOfTheCropFrame"),
  s: t("steps.cropOverlay.bottomEdgeOfTheCropFrame"),
  e: t("steps.cropOverlay.rightEdgeOfTheCropFrame"),
  w: t("steps.cropOverlay.leftEdgeOfTheCropFrame"),
  ne: t("steps.cropOverlay.topRightCornerOfTheCrop"),
  nw: t("steps.cropOverlay.topLeftCornerOfTheCrop"),
  se: t("steps.cropOverlay.bottomRightCornerOfTheCrop"),
  sw: t("steps.cropOverlay.bottomLeftCornerOfTheCrop"),
} as const;
const ARROWS: Record<string, [number, number] | undefined> = {
  ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1],
};

export const SIDE_NAMES: Record<string, string> = { top: t("steps.cropForm.top"), bottom: t("steps.cropForm.bottom"), left: t("steps.cropForm.left"), right: t("steps.cropForm.right") };
export const REASON_NAMES: Record<string, string> = {
  empty: t("steps.cropForm.emptyPixels"),
  noisy: t("steps.cropOverlay.noisierThanTheCentre"),
  dark: t("steps.cropForm.abruptDarkEdge"),
};

const SVG = "http://www.w3.org/2000/svg";
/** Plus petit cadre accepté, en pixels de l'image. */
const MIN = 16;

export class CropOverlay {
  readonly el: SVGSVGElement;
  #mask: SVGPathElement;
  #box: SVGRectElement;
  #grips = new Map<Grip, SVGRectElement>();
  /** Les bandes jugées abîmées, colorées selon la raison (sous le cadre). */
  #zones: SVGGElement;
  #sides: SideCut[] = [];
  #frame: Frame | null = null;
  #imgW = 0;
  #imgH = 0;
  /** Rapport largeur / hauteur imposé, ou null (format libre). */
  ratio: number | null = null;
  /** Appelé pendant et après chaque déplacement, avec le nouveau cadre. */
  onChange: (f: Frame, done: boolean) => void = () => {};

  constructor(host: HTMLElement) {
    this.el = document.createElementNS(SVG, "svg");
    this.el.classList.add("crop");
    this.el.setAttribute("role", "group");
    this.el.setAttribute("aria-label", t("steps.cropOverlay.cropFrame"));
    const instructions = document.createElementNS(SVG, "desc");
    instructions.id = "crop-keyboard-help";
    instructions.textContent = t("steps.cropOverlay.useTheArrowKeysToMove");
    this.#mask = document.createElementNS(SVG, "path");
    this.#mask.classList.add("crop-mask");
    this.#box = document.createElementNS(SVG, "rect");
    this.#box.classList.add("crop-box");
    this.nameHandle(this.#box, t("steps.cropOverlay.moveTheCropFrame"));
    this.#zones = document.createElementNS(SVG, "g");
    this.el.append(instructions, this.#mask, this.#zones, this.#box);
    for (const g of Object.keys(GRIP_NAMES) as (keyof typeof GRIP_NAMES)[]) {
      const r = document.createElementNS(SVG, "rect");
      r.classList.add("crop-grip", g.length === 2 ? "corner" : "side");
      this.nameHandle(r, GRIP_NAMES[g]);
      r.dataset.g = g;
      this.el.append(r);
      this.#grips.set(g, r);
    }
    this.el.style.display = "none";
    host.append(this.el);
    this.bindDrag();
    this.el.addEventListener("keydown", event => this.moveWithKeys(event));
  }

  private nameHandle(rect: SVGRectElement, name: string): void {
    rect.setAttribute("tabindex", "0");
    rect.setAttribute("role", "group");
    rect.setAttribute("aria-label", name);
    rect.setAttribute("aria-describedby", "crop-keyboard-help");
  }

  private gripFor(target: EventTarget | null): Grip | undefined {
    return target === this.#box ? "move" : (target as SVGElement | null)?.dataset.g as Grip | undefined;
  }

  private moveWithKeys(event: KeyboardEvent): void {
    const f = this.#frame;
    const grip = this.gripFor(event.target);
    const arrow = ARROWS[event.key];
    if (!f || !grip || !arrow || event.altKey || event.ctrlKey || event.metaKey) return;
    event.preventDefault();
    const distance = event.shiftKey ? 10 : 1;
    let [dx, dy] = [arrow[0] * distance, arrow[1] * distance];
    if (this.ratio && grip.length === 2 && dy) {
      // Pour un coin proportionnel, les flèches verticales déplacent d'abord le bord horizontal.
      dx = dy * this.ratio * (grip.includes("e") === grip.includes("s") ? 1 : -1);
      dy = 0;
    }
    const next = this.moved(f, grip, dx, dy);
    if (f.x === next.x && f.y === next.y && f.width === next.width && f.height === next.height) return;
    this.#frame = next;
    this.onChange(next, true);
  }

  /** Affiche le cadre sur une image de `w` × `h` pixels ; `null` le cache. */
  show(frame: Frame | null, w = 0, h = 0, sides: SideCut[] = []): void {
    this.#frame = frame ? { ...frame } : null;
    this.#sides = sides;
    this.#zones.replaceChildren(
      ...sides.map((s) => {
        const r = document.createElementNS(SVG, "rect");
        r.classList.add("crop-zone", s.reason);
        const t = document.createElementNS(SVG, "title");
        t.textContent = `${SIDE_NAMES[s.side]} : ${REASON_NAMES[s.reason]}`;
        r.append(t);
        return r;
      }),
    );
    this.#imgW = w;
    this.#imgH = h;
    this.el.style.display = frame ? "" : "none";
  }

  get frame(): Frame | null {
    return this.#frame;
  }

  /** Place le cadre à l'écran. `view` : coin haut-gauche de l'écran en pixels d'image, et échelle
   *  (pixels du canvas par pixel d'image) ; `dpr` : pixels du canvas par pixel CSS. */
  place(view: { x: number; y: number; scale: number }, dpr: number): void {
    const f = this.#frame;
    if (!f) return;
    const k = view.scale / dpr;
    const sx = (x: number) => (x - view.x) * k;
    const sy = (y: number) => (y - view.y) * k;
    const [x0, y0, x1, y1] = [sx(f.x), sy(f.y), sx(f.x + f.width), sy(f.y + f.height)];
    const { width: W, height: H } = this.el.getBoundingClientRect();
    // Le voile : tout l'écran, moins le cadre (règle « evenodd »).
    this.#mask.setAttribute("d", `M0 0H${W}V${H}H0Z M${x0} ${y0}V${y1}H${x1}V${y0}Z`);
    for (const [a, v] of [["x", x0], ["y", y0], ["width", x1 - x0], ["height", y1 - y0]] as const) this.#box.setAttribute(a, String(v));
    const mx = (x0 + x1) / 2;
    const my = (y0 + y1) / 2;
    const at: Record<string, [number, number]> = {
      nw: [x0, y0], n: [mx, y0], ne: [x1, y0], e: [x1, my], se: [x1, y1], s: [mx, y1], sw: [x0, y1], w: [x0, my],
    };
    // Les bandes abîmées : sur toute la largeur (ou hauteur) de l'image, de l'épaisseur coupée.
    const [IW, IH] = [this.#imgW, this.#imgH];
    this.#sides.forEach((s, i) => {
      const z = this.#zones.children[i] as SVGRectElement;
      const n = s.lines;
      const [a, b, c, d] =
        s.side === "top" ? [0, 0, IW, n] : s.side === "bottom" ? [0, IH - n, IW, IH] : s.side === "left" ? [0, 0, n, IH] : [IW - n, 0, IW, IH];
      z.setAttribute("x", String(sx(a)));
      z.setAttribute("y", String(sy(b)));
      z.setAttribute("width", String(Math.max(0, sx(c) - sx(a))));
      z.setAttribute("height", String(Math.max(0, sy(d) - sy(b))));
    });
    for (const [g, r] of this.#grips) {
      const [cx, cy] = at[g];
      const size = g.length === 2 ? 14 : 10;
      r.setAttribute("x", String(cx - size / 2));
      r.setAttribute("y", String(cy - size / 2));
      r.setAttribute("width", String(size));
      r.setAttribute("height", String(size));
      // Format imposé : seuls les coins gardent le rapport ; on cache les poignées des côtés.
      r.style.display = this.ratio && g.length === 1 ? "none" : "";
    }
  }

  private bindDrag(): void {
    let drag: { grip: Grip; x: number; y: number; start: Frame; k: number } | null = null;
    this.el.addEventListener("pointerdown", (e) => {
      const grip = this.gripFor(e.target);
      if (!grip || !this.#frame) return;
      e.preventDefault();
      e.stopPropagation();
      this.el.setPointerCapture(e.pointerId);
      const box = this.#box.getBoundingClientRect();
      // Pixels d'image par pixel CSS, d'après la taille du cadre à l'écran.
      const k = this.#frame.width / Math.max(1, box.width);
      drag = { grip, x: e.clientX, y: e.clientY, start: { ...this.#frame }, k };
    });
    this.el.addEventListener("pointermove", (e) => {
      if (!drag) return;
      const dx = (e.clientX - drag.x) * drag.k;
      const dy = (e.clientY - drag.y) * drag.k;
      this.#frame = this.moved(drag.start, drag.grip, dx, dy);
      this.onChange(this.#frame, false);
    });
    const end = () => {
      if (drag && this.#frame) this.onChange(this.#frame, true);
      drag = null;
    };
    this.el.addEventListener("pointerup", end);
    this.el.addEventListener("pointercancel", end);
  }

  /** Le cadre après avoir tiré la poignée `g` de (dx, dy) pixels d'image. Il reste dans l'image. */
  private moved(f: Frame, g: Grip, dx: number, dy: number): Frame {
    const W = this.#imgW;
    const H = this.#imgH;
    if (g === "move") {
      const x = Math.round(Math.min(Math.max(0, f.x + dx), W - f.width));
      const y = Math.round(Math.min(Math.max(0, f.y + dy), H - f.height));
      return { ...f, x, y };
    }
    let [x0, y0, x1, y1] = [f.x, f.y, f.x + f.width, f.y + f.height];
    if (g.includes("w")) x0 = Math.max(0, Math.min(x0 + dx, x1 - MIN));
    if (g.includes("e")) x1 = Math.min(W, Math.max(x1 + dx, x0 + MIN));
    if (g.includes("n")) y0 = Math.max(0, Math.min(y0 + dy, y1 - MIN));
    if (g.includes("s")) y1 = Math.min(H, Math.max(y1 + dy, y0 + MIN));
    if (this.ratio) {
      // On garde la largeur choisie et on en déduit la hauteur, côté du coin tiré.
      // Si la hauteur sort de l'image, c'est elle qui fixe la largeur.
      let w = x1 - x0;
      let h = w / this.ratio;
      const room = g.includes("n") ? y1 : H - y0;
      if (h > room) {
        h = room;
        w = h * this.ratio;
      }
      if (g.includes("w")) x0 = x1 - w;
      else x1 = x0 + w;
      if (g.includes("n")) y0 = y1 - h;
      else y1 = y0 + h;
    }
    const x = Math.round(x0);
    const y = Math.round(y0);
    return { x, y, width: Math.round(x1) - x, height: Math.round(y1) - y };
  }
}
