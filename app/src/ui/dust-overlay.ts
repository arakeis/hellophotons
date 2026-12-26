import type { DustZone } from "./dust-form.ts";
import { drawReticle, ImageOverlay, type Painter } from "./image-overlay.ts";

type Point = { x: number; y: number };

const handle = (zone: DustZone): Point => ({
  x: zone.x + zone.radius * Math.cos(zone.angle),
  y: zone.y + zone.radius * Math.sin(zone.angle),
});

/** Ce qui se trouve sous le pointeur. `reach` est la tolérance, en pixels de l’image. */
export function dustAt(zones: readonly DustZone[], selected: number | null, point: Point, reach: number):
  { zone: DustZone; part: "radius" | "centre" | "ring" } | null {
  const near = (p: Point, within: number) => Math.hypot(p.x - point.x, p.y - point.y) <= within;
  const chosen = zones.find(zone => zone.id === selected);
  if (chosen && near(handle(chosen), reach)) return { zone: chosen, part: "radius" };
  if (chosen && near(chosen, reach)) return { zone: chosen, part: "centre" };
  const inside = zones.filter(zone => near(zone, Math.max(zone.radius, reach)))
    .sort((a, b) => a.radius - b.radius)[0];
  return inside ? { zone: inside, part: "ring" } : null;
}

/** Contours et noms des points, posés sur l’image. */
export class DustOverlay extends ImageOverlay {
  private zones: readonly DustZone[] = [];
  private selected: number | null = null;
  private reticle: Point | null = null;
  private cutouts: readonly { area: [number, number, number, number] }[] = [];

  /** `cutouts` : cadres des extraits proposés au partage. */
  show(zones: readonly DustZone[], selected: number | null, cutouts: DustOverlay["cutouts"] = []): void {
    this.zones = zones;
    this.cutouts = cutouts;
    this.selected = selected;
    this.refresh();
  }

  aim(point: Point | null): void {
    this.reticle = point;
    this.refresh();
  }

  private refresh(): void {
    this.element.hidden = !this.zones.length && !this.reticle;
    this.dirty = true;
  }

  protected paint(painter: Painter): void {
    const { c, x, y, scale, dpr } = painter;
    c.textAlign = "center";
    c.textBaseline = "middle";
    c.font = `600 ${12.5 * dpr}px system-ui, sans-serif`;
    c.strokeStyle = "#fff";
    c.lineWidth = 1.3 * dpr;
    for (const { area: [left, top, width, height] } of this.cutouts) c.strokeRect(x(left), y(top), width * scale, height * scale);
    for (const zone of this.zones) {
      const chosen = zone.id === this.selected;
      const color = chosen ? "#fff" : zone.enabled ? "#5aa8ff" : "#9aa4b8";
      const px = x(zone.x), py = y(zone.y), r = zone.radius * scale;
      c.strokeStyle = color;
      if (zone.halo) {
        c.beginPath();
        c.setLineDash([3 * dpr, 5 * dpr]);
        c.lineWidth = 1.3 * dpr;
        c.arc(x(zone.x + zone.halo[0]), y(zone.y + zone.halo[1]), r, 0, Math.PI * 2);
        c.stroke();
      }
      c.beginPath();
      c.setLineDash(zone.enabled ? [] : [5 * dpr, 4 * dpr]);
      c.lineWidth = (chosen ? 2 : 1.6) * dpr;
      c.ellipse(px, py, r, r * zone.axisRatio, zone.angle, 0, Math.PI * 2);
      c.stroke();
      c.setLineDash([]);
      if (chosen) {
        drawReticle(painter, zone);
      }
      // Sans poignée pendant le partage : la correction ne se règle plus.
      if (chosen && !this.cutouts.length) {
        const grip = handle(zone);
        c.beginPath();
        c.arc(x(grip.x), y(grip.y), 6 * dpr, 0, Math.PI * 2);
        c.fillStyle = "#fff";
        c.fill();
        c.strokeStyle = "#0b0e14";
        c.lineWidth = dpr;
        c.stroke();
      }
      // Le nom se place à l’extérieur, à droite pour un halo et à gauche pour une ombre.
      const side = zone.kind === "bright" ? 1 : -1;
      const lx = px + side * (r * Math.SQRT1_2 + 11 * dpr), ly = py - r * Math.SQRT1_2 - 11 * dpr;
      c.beginPath();
      c.arc(lx, ly, 11 * dpr, 0, Math.PI * 2);
      c.fillStyle = "#0b0e14e6";
      c.fill();
      c.strokeStyle = c.fillStyle = color;
      c.lineWidth = dpr;
      c.stroke();
      c.fillText(zone.name, lx, ly + dpr * 0.5);
    }
    if (this.reticle) drawReticle(painter, this.reticle);
  }
}
