// Compteur de performances : garde les mesures et fabrique le rapport à copier.

/** Une série de mesures (en millisecondes ou en images par seconde). */
export class Series {
  private values: number[] = [];
  add(v: number): void {
    this.values.push(v);
    if (this.values.length > 500) this.values.shift();
  }
  get count(): number {
    return this.values.length;
  }
  get last(): number | undefined {
    return this.values[this.values.length - 1];
  }
  /** Valeur au rang `p` (0,5 = médiane, 0,95 = presque le pire). */
  quantile(p: number): number | undefined {
    if (!this.values.length) return undefined;
    const s = [...this.values].sort((a, b) => a - b);
    return s[Math.min(s.length - 1, Math.floor(p * s.length))];
  }
  clear(): void {
    this.values = [];
  }
}

/** Mesure les images par seconde pendant les interactions (zoom, déplacement, comparateur). */
export class FrameMeter {
  private lastFrame = 0;
  private interactingUntil = 0;
  /** Durées entre deux images d'écran, pendant une interaction. */
  readonly frameMs = new Series();

  /** À appeler quand l'utilisateur bouge quelque chose. */
  poke(): void {
    this.interactingUntil = performance.now() + 250;
  }
  /** À appeler à chaque image d'écran. */
  frame(now: number): void {
    if (this.lastFrame && now < this.interactingUntil) this.frameMs.add(now - this.lastFrame);
    this.lastFrame = now;
  }
  /** Images par seconde, d'après la médiane (ou un quantile) des durées. */
  fps(p = 0.5): number | undefined {
    const q = this.frameMs.quantile(p);
    return q ? 1000 / q : undefined;
  }
}

export const fmt = (v: number | undefined, unit: string, digits = 0): string =>
  v === undefined ? "—" : `${v.toFixed(digits)} ${unit}`;
