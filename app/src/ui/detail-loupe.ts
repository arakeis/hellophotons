import { displayPercent, t } from "../i18n/session.ts";
import { bindDivider, divider, dragDivider, position } from "./comparison";
import type { Viewer } from "../viewer";
import type { Frame } from "./crop-form";

type View = Viewer["view"];
const zoomLevels = [50, 75, 100, 150, 200, 300, 400] as const;
type Zoom = typeof zoomLevels[number];
interface Point { x: number; y: number }

/** Deux vues synchronisées sur le même rectangle, en pixels de l'image. */
export class DetailLoupe {
  readonly element = document.createElement("section");
  readonly marker = document.createElement("button");
  frame: Frame | null = null;
  picking = false;
  onMove: () => void = () => {};
  onLocate: (frame: Frame) => void = () => {};
  private keyboardOrigin: Point | null = null;
  private width = 0;
  private height = 0;
  private view: View | null = null;
  private readonly image: HTMLCanvasElement;
  private readonly after: HTMLCanvasElement;
  private readonly status: HTMLElement;
  private readonly location: HTMLElement;
  private readonly splitter: HTMLElement;
  private fraction = .5;
  private readonly pick: HTMLButtonElement;
  private readonly center: HTMLButtonElement;
  private readonly window: HTMLElement;
  private readonly zoomOut: HTMLButtonElement;
  private readonly zoomIn: HTMLButtonElement;
  private readonly zoomReset: HTMLButtonElement;
  private zoom: Zoom = 100;
  private wheelDelta = 0;

  constructor(private readonly parent: HTMLElement) {
    this.element.className = "detail-loupe";
    this.element.hidden = true;
    this.element.setAttribute("aria-label", t("steps.detailLoupe.comparisonLoupe"));
    this.element.innerHTML = `
      <header><strong>${t("steps.detailLoupe.loupe")}</strong>
        <div class="detail-loupe-zoom" role="group" aria-label="${t("steps.detailLoupe.loupeZoom")}">
          <button type="button" class="tb" data-zoom-out aria-label="${t("steps.detailLoupe.zoomOutInTheLoupe")}" title="${t("steps.detailLoupe.zoomOutInTheLoupe")}">−</button>
          <button type="button" class="tb" data-zoom-reset title="${t("steps.detailLoupe.returnTo")}">${displayPercent(100)}</button>
          <button type="button" class="tb" data-zoom-in aria-label="${t("steps.detailLoupe.zoomInOnTheLoupe")}" title="${t("steps.detailLoupe.zoomInOnTheLoupe")}">+</button>
        </div>
        <button type="button" class="tb" data-pick aria-pressed="false">${t("steps.detailLoupe.chooseAnArea")}</button>
        <button type="button" class="tb" data-center aria-label="${t("steps.detailLoupe.returnToTheSuggestedArea")}" title="${t("steps.detailLoupe.returnToTheSuggestedArea")}">⟲</button>
      </header>
      <div class="detail-loupe-view">
        <canvas></canvas><canvas></canvas>
        ${divider()}
      </div>
      <p class="detail-loupe-status" role="status"></p>
      <p class="detail-loupe-status" id="detail-loupe-location" role="status"></p>`;
    [this.image, this.after] = this.element.querySelectorAll("canvas");
    this.splitter = this.element.querySelector(".split")!;
    this.splitter.hidden = true;
    this.status = this.element.querySelector(".detail-loupe-status")!;
    this.location = this.element.querySelector("#detail-loupe-location")!;
    this.pick = this.element.querySelector("[data-pick]")!;
    this.center = this.element.querySelector("[data-center]")!;
    this.window = this.element.querySelector(".detail-loupe-view")!;
    this.zoomOut = this.element.querySelector("[data-zoom-out]")!;
    this.zoomIn = this.element.querySelector("[data-zoom-in]")!;
    this.zoomReset = this.element.querySelector("[data-zoom-reset]")!;
    this.marker.type = "button";
    this.marker.className = "detail-loupe-marker";
    this.marker.hidden = true;
    this.marker.setAttribute("aria-label", t("steps.detailLoupe.moveTheLoupeWithTheArrow"));
    this.marker.setAttribute("aria-describedby", "detail-loupe-location");
    this.marker.title = t("steps.detailLoupe.dragTheAreaToInspect");
    parent.append(this.marker, this.element);

    bindDivider(this.splitter, () => this.fraction, x => this.split(x));
    dragDivider(this.window, this.splitter, x => this.split(x));
    this.zoomOut.addEventListener("click", () => this.stepZoom(-1));
    this.zoomIn.addEventListener("click", () => this.stepZoom(1));
    this.zoomReset.addEventListener("click", () => this.changeZoom(100));
    this.window.addEventListener("wheel", event => {
      event.preventDefault();
      this.wheelDelta += event.deltaY * (event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1);
      if (Math.abs(this.wheelDelta) < 40) return;
      const rect = this.window.getBoundingClientRect();
      this.stepZoom(this.wheelDelta < 0 ? 1 : -1, {
        x: (event.clientX - rect.left) / rect.width,
        y: (event.clientY - rect.top) / rect.height,
      });
      this.wheelDelta = 0;
    }, { passive: false });
    new ResizeObserver(() => {
      const frame = this.frame;
      if (frame) this.layout({ x: frame.x + frame.width / 2, y: frame.y + frame.height / 2 });
    }).observe(parent);
    this.pick.addEventListener("click", event => {
      const frame = this.frame;
      if (!frame) return;
      if (this.picking) {
        this.setPicking(false);
        return;
      }
      if (event.detail === 0) this.keyboardOrigin = this.frameCenter(frame);
      this.setPicking(true);
      if (this.keyboardOrigin) {
        this.onLocate(frame);
        this.marker.focus({ preventScroll: true });
      }
    });
    this.center.addEventListener("click", () => {
      if (this.centerPoint) this.move(this.centerPoint.x, this.centerPoint.y);
    });
    let drag: { x: number; y: number; centerX: number; centerY: number } | null = null;
    this.marker.addEventListener("pointerdown", event => {
      if (event.button !== 0 || !this.frame) return;
      this.marker.setPointerCapture(event.pointerId);
      drag = { x: event.clientX, y: event.clientY,
        centerX: this.frame.x + this.frame.width / 2, centerY: this.frame.y + this.frame.height / 2 };
    });
    this.marker.addEventListener("pointermove", event => {
      if (!drag || !this.view) return;
      const scale = window.devicePixelRatio / this.view.scale;
      this.move(drag.centerX + (event.clientX - drag.x) * scale, drag.centerY + (event.clientY - drag.y) * scale);
    });
    this.marker.addEventListener("lostpointercapture", () => { drag = null; });
    this.marker.addEventListener("blur", () => {
      if (this.keyboardOrigin) this.setPicking(false);
    });
    this.marker.addEventListener("keydown", event => {
      if (!this.frame || event.altKey || event.ctrlKey || event.metaKey) return;
      if (this.keyboardOrigin && ["Escape", "Enter", " "].includes(event.key)) {
        event.preventDefault();
        event.stopPropagation();
        const origin = this.keyboardOrigin;
        this.setPicking(false);
        if (event.key === "Escape") {
          this.move(origin.x, origin.y);
          this.onLocate(this.frame);
        }
        this.pick.focus({ preventScroll: true });
        return;
      }
      const offsets: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
      const offset = offsets[event.key];
      if (!offset) return;
      event.preventDefault();
      const step = event.shiftKey ? 48 : 12;
      this.move(this.frame.x + this.frame.width / 2 + offset[0] * step,
        this.frame.y + this.frame.height / 2 + offset[1] * step);
      this.onLocate(this.frame);
    });
  }

  private centerPoint: Point | null = null;

  private frameCenter({x, y, width, height}: Frame): Point {
    return { x: x + width / 2, y: y + height / 2 };
  }

  private updateLocation(): void {
    const center = this.keyboardOrigin && this.frame ? this.frameCenter(this.frame) : null;
    this.location.textContent = center
      ? t("steps.detailLoupe.areaCentredOnPxEnterConfirms", { x: String(Math.round(center.x)), y: String(Math.round(center.y)) }) : "";
  }

  show(width: number, height: number, sky: Frame): void {
    this.width = width;
    this.height = height;
    this.frame = null;
    this.zoom = 100;
    this.wheelDelta = 0;
    this.centerPoint = { x: sky.x + sky.width / 2, y: sky.y + sky.height / 2 };
    this.element.hidden = false;
    this.split(.5);
    this.layout(this.centerPoint);
  }

  private viewport(): { width: number; height: number } {
    const dpr = window.devicePixelRatio || 1;
    return {
      width: Math.min(this.width, 768, Math.max(1, Math.round(Math.min(300, this.parent.clientWidth - 46) * dpr))),
      height: Math.min(this.height, 520, Math.max(1, Math.round(Math.min(200, this.parent.clientHeight - 106) * dpr))),
    };
  }

  /** Source en pixels entiers, ancrée sous le pointeur pour le zoom à la molette. */
  private layout(point: Point, anchor: Point = { x: 0.5, y: 0.5 }, zoomChanged = false): void {
    const viewport = this.viewport();
    const dpr = window.devicePixelRatio || 1;
    const scale = this.zoom / 100;
    const width = Math.min(this.width, Math.max(1, Math.round(viewport.width / scale)));
    const height = Math.min(this.height, Math.max(1, Math.round(viewport.height / scale)));
    const x = Math.max(0, Math.min(this.width - width, Math.round(point.x - anchor.x * width)));
    const y = Math.max(0, Math.min(this.height - height, Math.round(point.y - anchor.y * height)));
    this.element.style.setProperty("--loupe-width", `${Math.min(viewport.width, width * scale) / dpr}px`);
    this.element.style.setProperty("--loupe-height", `${Math.min(viewport.height, height * scale) / dpr}px`);
    this.zoomReset.textContent = displayPercent(this.zoom);
    this.zoomReset.setAttribute("aria-label", t("steps.detailLoupe.loupeZoomAtReturnTo", { zoom: String(this.zoom) }));
    this.zoomOut.disabled = this.zoom === zoomLevels[0];
    this.zoomIn.disabled = this.zoom === zoomLevels.at(-1);
    const old = this.frame;
    if (!zoomChanged && old?.x === x && old.y === y && old.width === width && old.height === height) return;
    this.frame = { x, y, width, height };
    this.updateLocation();
    this.onMove();
  }

  private stepZoom(direction: -1 | 1, anchor?: Point): void {
    const zoom = zoomLevels[zoomLevels.indexOf(this.zoom) + direction];
    if (zoom) this.changeZoom(zoom, anchor);
  }

  private changeZoom(zoom: Zoom, anchor: Point = { x: 0.5, y: 0.5 }): void {
    const frame = this.frame;
    if (!frame || this.zoom === zoom) return;
    this.zoom = zoom;
    this.layout({ x: frame.x + frame.width * anchor.x, y: frame.y + frame.height * anchor.y }, anchor, true);
  }

  rasterSize(frame: Frame): { width: number; height: number } {
    const viewport = this.viewport();
    const scale = Math.min(1, this.zoom / 100);
    return {
      width: Math.max(1, Math.min(viewport.width, Math.floor(frame.width * scale))),
      height: Math.max(1, Math.min(viewport.height, Math.floor(frame.height * scale))),
    };
  }

  hide(): void {
    this.element.hidden = this.marker.hidden = true;
    this.frame = null;
    this.setPicking(false);
    this.clear("");
  }

  setPicking(picking: boolean): void {
    this.picking = picking;
    if (!picking) this.keyboardOrigin = null;
    this.pick.setAttribute("aria-pressed", String(picking));
    this.pick.textContent = !picking ? t("steps.detailLoupe.chooseAnArea") : this.keyboardOrigin ? t("steps.detailLoupe.moveTheFrame") : t("steps.detailLoupe.clickTheImage");
    this.element.parentElement?.classList.toggle("loupe-picking", picking);
    this.updateLocation();
  }

  move(x: number, y: number): void {
    const frame = this.frame;
    if (!frame) return;
    this.layout({ x, y });
  }

  place(view: View): void {
    this.view = view;
    this.marker.hidden = !this.frame || this.element.hidden;
    if (!this.frame) return;
    const scale = view.scale / window.devicePixelRatio;
    const f = this.frame;
    this.marker.style.transform = `translate(${(f.x - view.x) * scale}px, ${(f.y - view.y) * scale}px)`;
    this.marker.style.width = `${f.width * scale}px`;
    this.marker.style.height = `${f.height * scale}px`;
  }

  clear(message: string): void {
    this.image.width = this.after.width = 0;
    this.splitter.hidden = this.after.hidden = true;
    this.message(message);
  }

  message(message: string): void {
    if (this.status.textContent !== message) this.status.textContent = message;
  }

  paint({ width, height }: { width: number; height: number }, bytes: ArrayBuffer) {
    const planeSize = width * height * 4;
    for (const [index, layer] of [this.image, this.after].entries()) {
      if (index * planeSize >= bytes.byteLength) break;
      layer.width = width;
      layer.height = height;
      const pixels = new Uint8ClampedArray(bytes, index * planeSize, planeSize);
      layer.getContext("2d")?.putImageData(new ImageData(pixels, width, height), 0, 0);
    }
    const compare = bytes.byteLength >= 2 * planeSize;
    this.splitter.hidden = this.after.hidden = !compare;
    return compare ? { before: this.image, after: this.after } : null;
  }

  private split(x: number): void {
    this.fraction = position(this.splitter, x);
    this.element.style.setProperty("--loupe-split", `${this.fraction * 100}%`);
  }
}
