import { displayPercent, t } from "../i18n/session.ts";
export type Profile = [number, number, number, number, number];
export type HueProfiles = [Profile, Profile, Profile, Profile, Profile, Profile];

export const flatProfile = (value: number): Profile => [value, value, value, value, value];
export const profileMean = (values: Profile): number => values.reduce((sum, value) => sum + value, 0) / values.length;
const clamp = (value: number): number => Math.min(1, Math.max(0, value));

export function setProfileMean(values: Profile, target: number): void {
  const mean = profileMean(values);
  if (target === mean) return;
  for (const [i, value] of values.entries()) {
    // Atteint la nouvelle moyenne sans écraser la forme aux limites.
    const next = target < mean ? (value * target) / mean
      : value + (1 - value) * (target - mean) / (1 - mean);
    values[i] = clamp(next);
  }
}

interface Series {
  name: string;
  color: string;
  values: Profile;
}

const WIDTH = 184, HEIGHT = 82, LEFT = 40, TOP = 12;
const TEXT = [t("steps.boostProfile.shadows"), t("steps.boostProfile.quarterTones"), t("steps.boostProfile.midtones"), t("steps.boostProfile.threeQuarterTones"), t("steps.boostProfile.highlights")];
const percent = (value: number) => Math.round(value * 100);
const pointX = (index: number) => LEFT + WIDTH * index / 4;
const pointY = (value: number) => TOP + HEIGHT * (1 - value);

export function profileGraph(id: string): string {
  return `<svg class="boost-curve boost-profile" data-profile="${id}" viewBox="0 0 240 118"
    aria-labelledby="boost-${id}-title" aria-describedby="boost-${id}-help">
    <path class="boost-profile-hist" data-profile-histogram aria-hidden="true"/>
    <path class="boost-grid" d="M40 12H224V94H40ZM86 12V94M132 12V94M178 12V94M40 53H224"/>
    <g class="boost-profile-labels" aria-hidden="true">
      <text x="34" y="15" text-anchor="end">${displayPercent(100)}</text><text x="34" y="97" text-anchor="end">${displayPercent(0)}</text>
      <text x="40" y="110">${t("steps.boostProfile.shadows")}</text><text x="224" y="110" text-anchor="end">${t("steps.boostProfile.highlights")}</text>
    </g>
    <g data-profile-lines></g><g data-profile-points></g>
  </svg>`;
}

export class ProfileGraph {
  active = 0;
  private drag: { pointer: number; index: number } | null = null;
  private histograms: number[][] = [];

  constructor(
    private readonly svg: SVGSVGElement,
    private readonly series: Series[],
    private readonly running: boolean,
    private readonly changed: () => void,
  ) {
    this.draw();
    if (running) return;
    svg.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || this.drag) return;
      const coords = this.coords(e);
      if (!coords) return;
      this.drag = { pointer: e.pointerId, index: Math.round(clamp((coords.x - LEFT) / WIDTH) * 4) };
      svg.setPointerCapture(e.pointerId);
      this.move(this.drag.index, 1 - (coords.y - TOP) / HEIGHT);
    });
    svg.addEventListener("pointermove", (e) => {
      if (e.pointerId !== this.drag?.pointer) return;
      const coords = this.coords(e);
      if (coords) this.move(this.drag.index, 1 - (coords.y - TOP) / HEIGHT);
    });
    svg.addEventListener("lostpointercapture", () => { this.drag = null; });
    svg.addEventListener("keydown", (e) => {
      const point = (e.target as Element).getAttribute("data-profile-point");
      if (point === null) return;
      const index = Number(point);
      const old = this.series[this.active].values[index];
      const step = e.shiftKey ? 0.10 : 0.01;
      const next = e.key === "ArrowUp" ? old + step : e.key === "ArrowDown" ? old - step
        : e.key === "Home" ? 0 : e.key === "End" ? 1 : null;
      if (next === null) return;
      e.preventDefault();
      this.move(index, next);
      svg.querySelector<SVGElement>(`[data-profile-point="${index}"]`)?.focus();
    });
  }

  setHistograms(histograms: number[][]): void {
    this.histograms = histograms;
    this.drawHistogram();
  }

  private drawHistogram(): void {
    const bins = this.histograms[this.active] ?? [];
    const peak = Math.max(0, ...bins);
    const path = this.svg.querySelector<SVGPathElement>("[data-profile-histogram]")!;
    if (peak === 0) {
      path.removeAttribute("d");
      return;
    }
    const dx = WIDTH / bins.length;
    const steps = bins.map((value, i) => `V${pointY(0.94 * value / peak)}H${LEFT + (i + 1) * dx}`).join("");
    path.setAttribute("d", `M${LEFT} ${pointY(0)}${steps}V${pointY(0)}Z`);
    path.setAttribute("fill", this.series[this.active].color);
  }

  draw(): void {
    this.drawHistogram();
    const active = this.series[this.active];
    const ordered = this.series.filter((series) => series !== active).concat(active);
    this.svg.querySelector("[data-profile-lines]")!.innerHTML = ordered.map(({ color, values }) => `
      <polyline stroke="${color}" class="boost-profile-line${values === active.values ? " selected" : ""}"
        points="${values.map((v, i) => `${pointX(i)},${pointY(v)}`).join(" ")}"/>
    `).join("");
    this.svg.querySelector("[data-profile-points]")!.innerHTML = active.values.map((v, i) => `
      <circle class="boost-profile-point" fill="${active.color}" cx="${pointX(i)}" cy="${pointY(v)}" r="4.3"
        ${this.running ? "" : `data-profile-point="${i}" tabindex="0" role="slider" aria-orientation="vertical"
          aria-label="${active.name} · ${TEXT[i]}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${percent(v)}"`}/>
    `).join("");
  }

  private coords(e: PointerEvent): DOMPoint | undefined {
    const transform = this.svg.getScreenCTM();
    if (transform) return new DOMPoint(e.clientX, e.clientY).matrixTransform(transform.inverse());
  }

  private move(index: number, value: number): void {
    const values = this.series[this.active].values;
    const next = Math.round(clamp(value) * 100) / 100;
    if (values[index] === next) return;
    values[index] = next;
    this.draw();
    this.changed();
  }
}
