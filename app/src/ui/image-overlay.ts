/** Position de l’image dans la zone d’affichage. */
export interface Camera { x: number; y: number; scale: number }

/** Outils de tracé d’une image, en pixels d’écran. `x` et `y` convertissent les pixels de l’image. */
export interface Painter {
  c: CanvasRenderingContext2D;
  x: (n: number) => number;
  y: (n: number) => number;
  scale: number;
  dpr: number;
  w: number;
  h: number;
  imageW: number;
  imageH: number;
}

/** Tracé posé sur l’image, redessiné seulement si la vue ou son contenu change. */
export abstract class ImageOverlay {
  readonly element = document.createElement("canvas");
  protected dirty = true;
  private readonly context = this.element.getContext("2d")!;
  private last = "";

  constructor(container: HTMLElement) {
    this.element.className = "gradient-overlay";
    this.element.setAttribute("aria-hidden", "true");
    this.element.hidden = true;
    container.append(this.element);
  }

  protected abstract paint(painter: Painter): void;

  draw(camera: Camera, imageW: number, imageH: number, w: number, h: number, dpr: number): void {
    if (this.element.hidden) return;
    const seen = [camera.x, camera.y, camera.scale, w, h, dpr, imageW, imageH].join(":");
    if (!this.dirty && this.last === seen) return;
    this.last = seen;
    this.dirty = false;
    if (this.element.width !== w) this.element.width = w;
    if (this.element.height !== h) this.element.height = h;
    this.context.clearRect(0, 0, w, h);
    this.paint({
      c: this.context, scale: camera.scale, dpr, w, h, imageW, imageH,
      x: n => (n - camera.x) * camera.scale,
      y: n => (n - camera.y) * camera.scale,
    });
  }
}

/** Croix blanche bordée de sombre, lisible sur le ciel comme sur l’objet. */
export function drawReticle({c, x, y, dpr}: Painter, point: {x: number; y: number}): void {
  const px = x(point.x), py = y(point.y), arm = 8 * dpr;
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
