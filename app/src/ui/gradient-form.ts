import { displayPercent, t } from "../i18n/session.ts";
import { htmlNumber } from "./html-number.ts";
import { ADVANCED_SUMMARY, automaticSettingsButton } from "./icons";
import type { Advice } from "../types";
import type { Frame } from "./crop-form";

export interface SkyPoint { x: number; y: number }

type ProtectionShape = "rectangle" | "polygon";

export type SkyTool = "point" | "box" | "protect";
export type GradientTab = "image" | "model" | "sky";
type Fineness = "simple" | "normal" | "fine";

export interface GradientParams {
  intensity: number;
  fineness: Fineness;
  mode: "automatic" | "manual";
  points: Frame[];
  boxes: Frame[];
  protected: Frame[];
  protectedPolygons: SkyPoint[][];
}

export interface GradientView {
  advice: Advice;
  analysis: {
    samples: { frame: Frame; manual: boolean; accepted: boolean }[];
    degree: number | null;
    possibleVignetting: boolean;
    mode: "automatic" | "manual";
  };
  preview: number[];
  width: number;
  height: number;
}

const samplingTools: readonly (readonly [Exclude<SkyTool, "protect">, string, string])[] = [
  ["point", t("steps.gradientForm.placePoints"), t("steps.gradientForm.clickOnEmptySkyAwayFrom")],
  ["box", t("steps.gradientForm.drawBoxes"), t("steps.gradientForm.drawARectangleOnAnArea")],
];

const protectionShapes: readonly (readonly [ProtectionShape, string])[] = [
  ["rectangle", t("steps.gradientForm.drawARectangle")], ["polygon", t("steps.gradientForm.drawAnOutline")],
];
const cross = (a: SkyPoint, b: SkyPoint, c: SkyPoint) => (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
function intersects(a: SkyPoint, b: SkyPoint, c: SkyPoint, d: SkyPoint): boolean {
  const overlap = (a: number, b: number, c: number, d: number) =>
    Math.min(a, b) <= Math.max(c, d) && Math.min(c, d) <= Math.max(a, b);
  return overlap(a.x, b.x, c.x, d.x) && overlap(a.y, b.y, c.y, d.y)
    && Math.sign(cross(a, b, c)) * Math.sign(cross(a, b, d)) <= 0
    && Math.sign(cross(c, d, a)) * Math.sign(cross(c, d, b)) <= 0;
}

export class GradientForm {
  params: GradientParams | null = null;
  view: GradientView | null = null;
  tool: SkyTool | null = null;
  protectionShape: ProtectionShape = "rectangle";
  polygonDraft: SkyPoint[] = [];
  private polygonError = "";
  pending = false;
  dirty = false;
  expanded = false;
  onChange: (controlsUnchanged?: boolean) => void = () => {};
  onTool: (focusImage?: boolean) => void = () => {};
  private edits: ("points" | "boxes" | "protected" | "protectedPolygons")[] = [];

  load(params: GradientParams | null): void {
    this.params = params;
    if (params) params.protectedPolygons ??= [];
    this.polygonDraft = [];
    this.polygonError = "";
    this.protectionShape = "rectangle";
    this.view = null;
    this.tool = null;
    this.pending = !!params;
    this.dirty = false;
    this.expanded = false;
    this.edits = [];
  }

  add(tool: SkyTool, frame: Frame): void {
    const p = this.params;
    if (!p || this.markCount >= 200) return;
    const field = tool === "protect" ? "protected" : tool === "point" ? "points" : "boxes";
    p[field].push(frame);
    this.edits.push(field);
    this.changed();
  }

  private get markCount(): number {
    const p = this.params;
    return p ? p.points.length + p.boxes.length + p.protected.length + p.protectedPolygons.length : 0;
  }

  startManual(): void {
    if (!this.params) return;
    this.params.mode = "manual";
    this.tool = "point";
    this.expanded = true;
    this.changed();
    this.onTool(true);
  }

  get tracingPolygon(): boolean {
    return this.tool === "protect" && this.protectionShape === "polygon";
  }

  polygonVertex(point: SkyPoint): void {
    if (!this.params || this.markCount >= 200 || !this.tracingPolygon) return;
    const points = this.polygonDraft;
    const last = points.at(-1);
    if (points.length >= 64) {
      this.polygonError = t("steps.gradientForm.theOutlineHasReachedVerticesClose");
    } else if (points.some((p) => p.x === point.x && p.y === point.y)
      || (last && points.slice(0, -2).some((p, i) => intersects(last, point, p, points[i + 1])))) {
      this.polygonError = t("steps.gradientForm.chooseAVertexThatDoesNot");
    } else {
      this.polygonError = "";
      points.push(point);
    }
    this.onTool();
  }

  closePolygon(): void {
    const points = this.polygonDraft;
    const first = points[0];
    const last = points.at(-1);
    if (!this.params || this.markCount >= 200 || points.length < 3 || !last) return;
    const area = points.reduce((sum, p, i) => sum + cross(first, p, points[(i + 1) % points.length]), 0);
    if (!area || points.slice(1, -2).some((p, i) => intersects(last, first, p, points[i + 2]))) {
      this.polygonError = t("steps.gradientForm.theOutlineCannotCloseHereAdd");
      this.onTool();
      return;
    }
    this.params.protectedPolygons.push(points);
    this.edits.push("protectedPolygons");
    this.polygonDraft = [];
    this.polygonError = "";
    this.changed();
  }

  cancelPolygon(): void {
    this.polygonDraft = [];
    this.polygonError = "";
    this.onTool();
  }

  private changed(controlsUnchanged = false): void {
    this.dirty = true;
    this.pending = true;
    this.onChange(controlsUnchanged);
  }

  primaryHtml(running: boolean): string {
    const p = this.params;
    if (!p) return "";
    return `<fieldset class="adv"${running ? " disabled" : ""}>
          <label for="gradient-strength">${t("steps.gradientForm.strength")} <output id="gradient-strength-value">${displayPercent(p.intensity)}</output></label>
          <input id="gradient-strength" type="range" min="0" max="100" value="${htmlNumber(p.intensity, 100, 0, 100)}">
    </fieldset>`;
  }

  html(running: boolean): string {
    const p = this.params;
    if (!p) return "";
    const disabled = running ? " disabled" : "";
    const options: [Fineness, string][] = [["simple", t("steps.gradientForm.simpleTiltedPlane")], ["normal", t("steps.gradientForm.normalAutomatic")], ["fine", t("steps.gradientForm.fineIfSkyConditionsAllow")]];
    const sampleHint = samplingTools.find(([tool]) => tool === this.tool)?.[2] ?? "";
    const limit = this.markCount >= 200;
    const valid = this.view?.analysis.samples.filter((sample) => sample.manual && sample.accepted).length ?? 0;
    return `
      <details class="gradient-options"${this.expanded ? " open" : ""}>
        ${ADVANCED_SUMMARY}
        <fieldset${disabled}>
          ${automaticSettingsButton(running)}
          <label for="gradient-fineness">${t("steps.gradientForm.modelDetail")}</label>
          <select id="gradient-fineness">${options.map(([id, label]) => `<option value="${id}"${p.fineness === id ? " selected" : ""}>${label}</option>`).join("")}</select>
          <div class="gradient-mark-group" role="group" aria-labelledby="gradient-sample-title">
          <strong id="gradient-sample-title">${t("steps.gradientForm.indicateWhereToSample")}</strong>
          <label for="gradient-mode" class="gradient-visually-hidden">${t("steps.gradientForm.skyBackgroundMeasurement")}</label>
          <select id="gradient-mode" aria-describedby="gradient-mode-hint">
            <option value="automatic"${p.mode === "automatic" ? " selected" : ""}>${t("steps.gradientForm.automatic")}</option>
            <option value="manual"${p.mode === "manual" ? " selected" : ""}>${t("steps.gradientForm.manual")}</option>
          </select>
          <small id="gradient-mode-hint">${p.mode === "manual"
            ? this.view?.analysis.degree != null && !this.pending
              ? t("steps.gradientForm.validSamplesOpenImageToSee", { count: valid })
              : t("steps.gradientForm.placeAtLeastThreeSkyMarkers")
            : t("steps.gradientForm.theAppSamplesTheSkyAutomatically")}</small>
            <div class="gradient-tools">
              ${samplingTools.map(([id, label]) => `<button type="button" data-sky-tool="${id}" aria-describedby="gradient-sample-hint" aria-pressed="${this.tool === id}"${limit ? " disabled" : ""}>${label}</button>`).join("")}
            </div>
            <small id="gradient-sample-hint">${p.mode === "manual" || this.tool === "point" || this.tool === "box" ? sampleHint : ""}</small>
          </div>
          <div class="gradient-mark-group" role="group" aria-labelledby="gradient-protect-title">
            <strong id="gradient-protect-title">${t("steps.gradientForm.protectAnArea")}</strong>
            <small>${t("steps.gradientForm.thisAreaIsExcludedFromSky")}</small>
            <div class="gradient-tools">
              ${protectionShapes.map(([shape, label]) => `<button type="button" class="gradient-shape-button" data-sky-tool="protect" data-sky-shape="${shape}" aria-describedby="gradient-protect-hint" aria-pressed="${this.tool === "protect" && this.protectionShape === shape}"${limit ? " disabled" : ""}><i class="gradient-shape ${shape}" aria-hidden="true"></i>${label}</button>`).join("")}
            </div>
            <small id="gradient-protect-hint">${this.tracingPolygon
              ? t("steps.gradientForm.clickAroundTheObjectThenClick")
              : this.tool === "protect" ? t("steps.gradientForm.dragOnTheImageToOutline") : ""}</small>
            ${this.polygonDraft.length ? `<div class="gradient-tools gradient-polygon-actions">
              <button type="button" data-gradient-close${this.polygonDraft.length < 3 ? " disabled" : ""}>${t("steps.gradientForm.closeOutline")}</button>
              <button type="button" data-gradient-cancel>${t("steps.gradientForm.cancelOutline")}</button>
            </div>` : ""}
            ${this.polygonError ? `<small class="gradient-shape-error" role="status">${this.polygonError}</small>` : ""}
          </div>
          ${limit ? `<p class="why" role="status">${t("steps.gradientForm.theLimitOfMarkersHasBeen")}</p>` : ""}
          ${this.tool ? `<small>${t("steps.gradientForm.useTheArrowKeysToMove")}</small>` : ""}
          <div class="gradient-tools">
            <button type="button" data-gradient-undo${this.edits.length || this.polygonDraft.length ? "" : " disabled"}>${this.polygonDraft.length ? t("steps.gradientForm.undoLastVertex") : t("steps.gradientForm.undoLastMarker")}</button>
            <button type="button" data-gradient-reset${p.mode === "manual" || this.markCount || this.polygonDraft.length ? "" : " disabled"}>${t("steps.gradientForm.clearMarkers")}</button>
          </div>
        </fieldset>
      </details>`;
  }

  bind(root: HTMLElement): void {
    const p = this.params;
    if (!p) return;
    const options = root.querySelector<HTMLDetailsElement>(".gradient-options");
    options?.addEventListener("toggle", () => { if (options.isConnected) this.expanded = options.open; });
    const slider = root.querySelector<HTMLInputElement>("#gradient-strength");
    slider?.addEventListener("input", () => {
      root.querySelector("#gradient-strength-value")!.textContent = displayPercent(Number(slider.value));
      p.intensity = Number(slider.value);
      this.changed(true);
    });
    const select = root.querySelector<HTMLSelectElement>("#gradient-fineness");
    select?.addEventListener("change", () => {
      this.expanded = options?.open ?? this.expanded;
      p.fineness = select.value as Fineness;
      this.changed(true);
    });
    const mode = root.querySelector<HTMLSelectElement>("#gradient-mode");
    mode?.addEventListener("change", () => {
      this.expanded = options?.open ?? this.expanded;
      p.mode = mode.value === "manual" ? "manual" : "automatic";
      if (p.mode === "automatic" && this.tool !== "protect") this.tool = null;
      this.changed();
    });
    for (const button of root.querySelectorAll<HTMLButtonElement>("[data-sky-tool]")) {
      button.addEventListener("click", (event) => {
        const tool = button.dataset.skyTool as SkyTool;
        const shape = button.dataset.skyShape as ProtectionShape | undefined;
        const alreadySelected = this.tool === tool && (!shape || this.protectionShape === shape);
        this.tool = alreadySelected ? null : tool;
        if (shape) this.protectionShape = shape;
        this.polygonDraft = [];
        this.polygonError = "";
        this.expanded = options?.open ?? this.expanded;
        if (this.tool && this.tool !== "protect" && p.mode === "automatic") {
          p.mode = "manual";
          this.changed();
        }
        this.onTool(event.detail === 0);
      });
    }
    root.querySelector("[data-gradient-close]")?.addEventListener("click", () => this.closePolygon());
    root.querySelector("[data-gradient-cancel]")?.addEventListener("click", () => this.cancelPolygon());
    root.querySelector("[data-gradient-undo]")?.addEventListener("click", () => {
      if (this.polygonDraft.length) {
        this.polygonDraft.pop();
        this.polygonError = "";
        this.onTool();
        return;
      }
      const field = this.edits.pop();
      if (!field) return;
      p[field].pop();
      this.changed();
    });
    root.querySelector("[data-gradient-reset]")?.addEventListener("click", () => {
      p.mode = "automatic";
      p.points = [];
      p.boxes = [];
      p.protected = [];
      p.protectedPolygons = [];
      this.polygonDraft = [];
      this.polygonError = "";
      this.edits = [];
      this.tool = null;
      this.changed();
    });
  }
}
