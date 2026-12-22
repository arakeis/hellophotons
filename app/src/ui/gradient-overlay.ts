import type { Frame } from "./crop-form";
import type { GradientParams, GradientTab, GradientView, SkyPoint } from "./gradient-form";

type Camera = { x: number; y: number; scale: number };

export class GradientOverlay {
  readonly element = document.createElement("canvas");
  private readonly context = this.element.getContext("2d")!;
  private readonly model = document.createElement("canvas");
  private view: GradientView | null = null;
  private params: GradientParams | null = null;
  private tab: GradientTab = "image";
  private draft: Frame | null = null;
  private polygonDraft: readonly SkyPoint[] = [];
  private cursor: SkyPoint | null = null;
  private reticle: SkyPoint | null = null;
  private dirty = true;
  private lastView: Camera | null = null;
  private lastSize = "";

  constructor(container: HTMLElement) {
    this.element.className = "gradient-overlay";
    this.element.setAttribute("aria-hidden", "true");
    this.element.hidden = true;
    container.append(this.element);
  }

  show(tab: GradientTab, view: GradientView | null, params: GradientParams | null, polygon: readonly SkyPoint[]): void {
    this.tab = tab;
    this.params = params;
    this.polygonDraft = polygon;
    this.element.hidden = tab === "image";
    this.dirty = true;
    if (this.view === view) return;
    this.view = view;
    this.model.width = view?.width ?? 0;
    this.model.height = view?.height ?? 0;
    if (view?.preview.length) {
      const pixels = new ImageData(new Uint8ClampedArray(view.preview), view.width, view.height);
      this.model.getContext("2d")!.putImageData(pixels, 0, 0);
    }
  }

  mark(rect: Frame | null): void {
    this.draft = rect;
    this.dirty = true;
  }

  hover(point: SkyPoint | null): void {
    this.cursor = point;
    this.dirty = true;
  }

  aim(point: SkyPoint | null): void {
    this.reticle = point;
    this.dirty = true;
  }

  draw(camera: Camera, imageW: number, imageH: number, w: number, h: number, dpr: number): void {
    if (this.element.hidden) return;
    const size = `${w}:${h}:${dpr}:${imageW}:${imageH}`;
    const last = this.lastView;
    if (!this.dirty && this.lastSize === size && last?.x === camera.x && last.y === camera.y && last.scale === camera.scale) return;
    this.lastView = { ...camera };
    this.lastSize = size;
    this.dirty = false;
    if (this.element.width !== w) this.element.width = w;
    if (this.element.height !== h) this.element.height = h;
    const c = this.context;
    c.clearRect(0, 0, w, h);
    const x = (n: number) => (n - camera.x) * camera.scale;
    const y = (n: number) => (n - camera.y) * camera.scale;
    if (this.tab === "model" && this.view?.preview.length) {
      c.fillStyle = "#04060a";
      c.fillRect(0, 0, w, h);
      c.drawImage(this.model, x(0), y(0), imageW * camera.scale, imageH * camera.scale);
      return;
    }
    if (this.tab !== "sky") return;
    c.save();
    c.beginPath();
    c.rect(x(0), y(0), imageW * camera.scale, imageH * camera.scale);
    c.clip();
    const rect = (r: Frame, color: string, dashed = false) => {
      c.strokeStyle = color;
      c.lineWidth = dpr * (dashed ? 2 : 1);
      c.setLineDash(dashed ? [5 * dpr, 3 * dpr] : []);
      c.strokeRect(x(r.x), y(r.y), r.width * camera.scale, r.height * camera.scale);
    };
    for (const sample of this.view?.analysis.samples ?? []) {
      if (sample.manual || !sample.accepted) continue;
      const r = sample.frame;
      const confirmed = this.view?.analysis.degree != null;
      c.beginPath();
      c.arc(x(r.x + r.width / 2), y(r.y + r.height / 2), (confirmed ? 2 : 3) * dpr, 0, Math.PI * 2);
      if (confirmed) {
        c.fillStyle = "#63df9abe";
        c.fill();
      } else {
        c.setLineDash([]);
        c.strokeStyle = "#10141c";
        c.lineWidth = 3.5 * dpr;
        c.stroke();
        c.strokeStyle = "#e3e7ed";
        c.lineWidth = 1.5 * dpr;
        c.stroke();
      }
    }
    if (this.params?.mode === "manual") {
      for (const r of this.params.points ?? []) {
        c.beginPath();
        c.setLineDash([]);
        c.strokeStyle = "#7ad5ff";
        c.lineWidth = 2 * dpr;
        c.arc(x(r.x + r.width / 2), y(r.y + r.height / 2), 4 * dpr, 0, Math.PI * 2);
        c.stroke();
      }
      for (const r of this.params.boxes ?? []) rect(r, "#7ad5ff", true);
    }
    const trace = (points: readonly SkyPoint[], close: boolean) => {
      c.beginPath();
      for (const [i, p] of points.entries()) {
        if (i === 0) c.moveTo(x(p.x), y(p.y));
        else c.lineTo(x(p.x), y(p.y));
      }
      if (close) c.closePath();
    };
    const protect = (points: readonly SkyPoint[]) => {
      const px = points.map((p) => x(p.x)), py = points.map((p) => y(p.y));
      const [left, right, top, bottom] = [Math.min(...px), Math.max(...px), Math.min(...py), Math.max(...py)];
      if (right < 0 || left > w || bottom < 0 || top > h) return;
      c.save();
      trace(points, true);
      c.clip();
      const start = Math.max(top, 0), end = Math.min(bottom, h);
      const from = Math.max(left, 0) - (end - start);
      const to = Math.min(right, w);
      c.strokeStyle = "#ffcc8277";
      c.lineWidth = dpr;
      c.setLineDash([]);
      c.beginPath();
      for (let i = from; i <= to; i += 9 * dpr) {
        c.moveTo(i, start);
        c.lineTo(i + end - start, end);
      }
      c.stroke();
      c.restore();
      trace(points, true);
      c.strokeStyle = "#ffcc82";
      c.lineWidth = 2 * dpr;
      c.setLineDash([5 * dpr, 3 * dpr]);
      c.stroke();
    };
    for (const r of this.params?.protected ?? []) {
      protect([
        { x: r.x, y: r.y }, { x: r.x + r.width, y: r.y },
        { x: r.x + r.width, y: r.y + r.height }, { x: r.x, y: r.y + r.height },
      ]);
    }
    for (const points of this.params?.protectedPolygons ?? []) protect(points);
    if (this.polygonDraft.length) {
      trace(this.polygonDraft, false);
      c.lineWidth = 2 * dpr;
      c.strokeStyle = "#ffcc82";
      c.setLineDash([]);
      c.stroke();
      const last = this.polygonDraft.at(-1)!;
      if (this.cursor) {
        trace([last, this.cursor], false);
        c.setLineDash([4 * dpr, 4 * dpr]);
        c.stroke();
      }
      c.setLineDash([]);
      for (const [i, p] of this.polygonDraft.entries()) {
        c.beginPath();
        c.fillStyle = "#121722";
        c.arc(x(p.x), y(p.y), (i === 0 ? 6 : 3.5) * dpr, 0, Math.PI * 2);
        c.fill();
        c.stroke();
      }
    }
    if (this.draft) rect(this.draft, "#fff", true);
    if (this.reticle) {
      const px = x(this.reticle.x), py = y(this.reticle.y), arm = 8 * dpr;
      c.beginPath();
      c.moveTo(px - arm, py);
      c.lineTo(px + arm, py);
      c.moveTo(px, py - arm);
      c.lineTo(px, py + arm);
      c.setLineDash([]);
      c.strokeStyle = "#10141c";
      c.lineWidth = 4 * dpr;
      c.stroke();
      c.strokeStyle = "#fff";
      c.lineWidth = 1.5 * dpr;
      c.stroke();
    }
    c.restore();
  }
}
