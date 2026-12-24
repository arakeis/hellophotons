import { display, errorText, escapeHtml, sessionLanguage, t } from "../i18n/session.ts";
import { invoke } from "../i18n/ipc.ts";
import type { Advice, HeaderInfo } from "../types";
import { ADVANCED_SUMMARY, automaticSettingsButton } from "./icons";

const filters = [
  ["broadband", t("steps.colorForm.noneBroadband")],
  ["uv-ir", t("steps.colorForm.uvIrCut")],
  ["light-pollution", t("steps.colorForm.broadbandLightPollutionFilter")],
  ["dual-band", t("steps.colorForm.dualBandHOiii")],
  ["sho", "SHO (SII, Hα, OIII)"],
  ["hoo", "HOO (Hα, OIII, OIII)"],
] as const;

export interface ColorParams {
  neutralize: boolean;
  filter: typeof filters[number][0];
  camera: string | null;
  responseProfile?: ResponseProfile | null;
}

interface ResponseProfile {
  name: string;
  rows: number[][];
}

export interface ReferenceStar {
  x: number;
  y: number;
  fwhm: number;
  flux: number[];
}

interface GaiaColor {
  catalog: number;
  measured: number;
}

export interface ColorView {
  stars: ReferenceStar[];
  gaiaColors?: GaiaColor[];
  gaiaProfile?: string | null;
  gaiaSolar?: { whiteBr: number; slope: number };
  sky: [number, number, number] | null;
  gains: [number, number, number];
  narrowband: boolean;
  advice: Advice;
  canApply: boolean;
}

const decimal = (n: number) => display.number(n, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const ratios = (values: number[]) =>
  values.map((value, c) => `${["R", sessionLanguage === "fr" ? "V" : "G", "B"][c]} ${decimal(value / values[1])}`).join(" · ");

function gaiaChart(colors: GaiaColor[], gains: ColorView["gains"], solar: ColorView["gaiaSolar"]): string {
  const values = colors.flatMap(({ catalog, measured }) => [catalog, measured]);
  const low = Math.floor(Math.min(...values) * 2 - 0.1) / 2;
  const high = Math.ceil(Math.max(...values) * 2 + 0.1) / 2;
  const x = (value: number) => 51 + 132 * (value - low) / (high - low);
  const y = (value: number) => 144 - 132 * (value - low) / (high - low);
  const offset = 2.5 * Math.log10(gains[2] / gains[0]);
  const slope = solar?.slope ?? 1;
  const pivot = solar?.whiteBr ?? 0;
  const fitted = (value: number) => slope * (value - pivot) + offset;
  const start = Math.max(low, pivot + (low - offset) / slope);
  const end = Math.min(high, pivot + (high - offset) / slope);
  return `<figure class="gaia-chart">
    <figcaption>${escapeHtml(t("steps.colorForm.gaiaMatchedStars", { count: colors.length }))}</figcaption>
    <svg viewBox="0 0 220 181" role="img" aria-label="${t("steps.colorForm.measuredColourOnTheVerticalAxis")}">
      <path class="gaia-axis" d="M51 12V144H183" fill="none"/>
      ${start < end ? `<line class="gaia-fit" x1="${x(start)}" y1="${y(fitted(start))}" x2="${x(end)}" y2="${y(fitted(end))}"/>` : ""}
      ${colors.map(c => `<circle class="gaia-point" cx="${x(c.catalog)}" cy="${y(c.measured)}" r="2.6"/>`).join("")}
      <text x="46" y="16" text-anchor="end">${decimal(high)}</text>
      <text x="46" y="147" text-anchor="end">${decimal(low)}</text>
      <text x="51" y="158" text-anchor="middle">${decimal(low)}</text>
      <text x="183" y="158" text-anchor="middle">${decimal(high)}</text>
      <text x="117" y="176" text-anchor="middle">Gaia (mag)</text>
      <text x="12" y="78" text-anchor="middle" transform="rotate(-90 12 78)">${t("steps.colorForm.measuredMag")}</text>
    </svg>
    <small>${solar ? t("steps.colorForm.theFittedLineShowsTheCamera") : t("steps.colorForm.theLineShowsTheOffsetCorrected")}</small>
  </figure>`;
}

export class ColorForm {
  params: ColorParams | null = null;
  view: ColorView | null = null;
  pending = false;
  dirty = false;
  private expanded = false;
  private capture: HeaderInfo | null = null;
  onChange = () => {};

  load(params: ColorParams | null, measure: boolean, capture: HeaderInfo | null, useSaved: boolean) {
    this.params = params;
    this.capture = capture;
    if (params && useSaved && !params.responseProfile) params.responseProfile = this.savedProfile();
    this.view = null;
    this.dirty = this.expanded = false;
    this.pending = measure;
  }

  private profileKey(): string | null {
    const camera = this.capture?.camera?.trim().toLowerCase();
    if (!camera || !this.params) return null;
    return "hp.color.response." + JSON.stringify([camera, this.capture?.filter?.trim().toLowerCase() ?? "", this.params.filter]);
  }

  private savedProfile(): ResponseProfile | null {
    const key = this.profileKey();
    if (!key) return null;
    try { return JSON.parse(localStorage.getItem(key) ?? "null") as ResponseProfile | null; }
    catch { return null; }
  }

  private saveProfile(profile: ResponseProfile | null) {
    const key = this.profileKey();
    if (!key) return;
    try {
      if (profile) localStorage.setItem(key, JSON.stringify(profile));
      else localStorage.removeItem(key);
    } catch { /* Le profil reste utilisable pour cette image. */ }
  }

  get narrowband() {
    return this.params
      ? ["dual-band", "sho", "hoo"].includes(this.params.filter)
      : this.view?.narrowband === true;
  }

  methodHtml(): string {
    const view = this.pending ? null : this.view;
    if (!view) return "";
    return `
      <div class="color-method">
        <b>${view.gaiaProfile ? t("steps.colorForm.gaiaCalibrationWithSpectralProfile") : view.gaiaSolar ? t("steps.colorForm.gaiaSolarWhite") : view.gaiaColors?.length ? t("steps.colorForm.gaiaColourCalibration") : this.narrowband ? t("steps.colorForm.channelBalancing") : t("steps.colorForm.colourBalancing")}</b>
        ${view?.sky && view.sky[1] > 0 ? `<small>${escapeHtml(t("steps.colorForm.measuredBackground", { ratios: String(ratios(view.sky)) }))}</small>` : ""}
        ${view?.canApply ? `<small>${escapeHtml(t("steps.colorForm.gains", { red: String(decimal(view.gains[0])), blue: String(decimal(view.gains[2])) }))}</small>` : ""}
        ${view?.gaiaColors?.length ? gaiaChart(view.gaiaColors, view.gains, view.gaiaSolar) : ""}
      </div>`;
  }

  primaryHtml(running: boolean): string {
    const p = this.params;
    if (!p) return "";
    return `<label class="color-neutral"><input data-color-sky type="checkbox" ${p.neutralize ? "checked" : ""} ${running ? "disabled" : ""}> ${t("steps.colorForm.neutraliseTheSkyBackground")}</label>`;
  }

  html(running: boolean, gaiaAvailable: boolean): string {
    const p = this.params;
    if (!p) return "";
    return `<details class="advanced color-options" ${this.expanded ? "open" : ""}>
      ${ADVANCED_SUMMARY}
      ${automaticSettingsButton(running)}
      <label>${t("steps.colorForm.filter")}<select data-color-filter ${running ? "disabled" : ""}>
        ${filters.map(([id, title]) => `<option value="${id}" ${id === p.filter ? "selected" : ""}>${title}</option>`).join("")}
      </select></label>
      <p>${t("steps.colorForm.camera")} <span data-color-camera></span></p>
      ${gaiaAvailable ? `<fieldset class="color-profile">
        <legend>${t("steps.colorForm.gaiaSpectralProfile")}</legend>
        <p data-color-profile-name></p>
        <p>${t("steps.colorForm.commaSeparatedCsvWithDecimalPoints")} <code>nm,r,v,b</code>${t("steps.colorForm.then")} <code>transmission</code> ${t("steps.colorForm.ifUsingASeparateFilterResponse")}</p>
        <p>${t("steps.colorForm.calibrationWithThisProfileMayDownload")}</p>
        <input data-color-profile-file type="file" accept=".csv,text/csv" hidden>
        <button data-color-profile-import class="btn ghost" type="button" ${running ? "disabled" : ""}>${t("steps.colorForm.importACsvProfile")}</button>
        ${p.responseProfile ? `<button data-color-profile-remove class="btn ghost" type="button" ${running ? "disabled" : ""}>${t("steps.colorForm.removeProfile")}</button>` : ""}
        <p data-color-profile-error role="alert"></p>
      </fieldset>` : ""}
    </details>`;
  }

  bind(root: HTMLElement): void {
    const p = this.params;
    if (!p) return;
    const details = root.querySelector<HTMLDetailsElement>(".color-options");
    if (details) details.ontoggle = () => { if (details.isConnected) this.expanded = details.open; };
    const camera = root.querySelector("[data-color-camera]");
    if (camera) camera.textContent = p.camera ?? t("steps.colorForm.unspecified");
    const name = root.querySelector("[data-color-profile-name]");
    if (name) name.textContent = p.responseProfile?.name ?? t("steps.colorForm.genericBGRReference");
    const change = () => {
      this.expanded = true;
      this.dirty = this.pending = true;
      this.onChange();
    };
    root.querySelector<HTMLInputElement>("[data-color-sky]")?.addEventListener("change", (e) => {
      p.neutralize = (e.currentTarget as HTMLInputElement).checked;
      change();
      root.querySelector<HTMLElement>("[data-color-sky]")?.focus();
    });
    root.querySelector<HTMLSelectElement>("[data-color-filter]")?.addEventListener("change", (e) => {
      p.filter = (e.currentTarget as HTMLSelectElement).value as ColorParams["filter"];
      p.responseProfile = this.savedProfile();
      change();
      root.querySelector<HTMLElement>("[data-color-filter]")?.focus();
    });
    const input = root.querySelector<HTMLInputElement>("[data-color-profile-file]");
    root.querySelector("[data-color-profile-import]")?.addEventListener("click", () => input?.click());
    input?.addEventListener("change", async () => {
      const file = input.files?.[0];
      input.value = "";
      if (!file) return;
      const filter = p.filter;
      try {
        if (file.size > 64 * 1024) throw Error(t("steps.colorForm.theProfileMustBeNoLarger"));
        const profile = await invoke<ResponseProfile>("import_color_profile", {
          name: file.name, csv: await file.text(),
        });
        if (this.params !== p || p.filter !== filter) return;
        p.responseProfile = profile;
        this.saveProfile(profile);
        change();
        root.querySelector<HTMLElement>("[data-color-profile-import]")?.focus();
      } catch (error) {
        if (this.params !== p || p.filter !== filter) return;
        const alert = root.querySelector("[data-color-profile-error]");
        if (alert) alert.textContent = errorText(error);
      }
    });
    root.querySelector("[data-color-profile-remove]")?.addEventListener("click", () => {
      p.responseProfile = null;
      this.saveProfile(null);
      change();
      root.querySelector<HTMLElement>("[data-color-profile-import]")?.focus();
    });
  }
}

export class ReferenceOverlay {
  private readonly canvas = document.createElement("canvas");
  private stars: ReferenceStar[] = [];
  private colors: GaiaColor[] = [];
  private mouse: { x: number; y: number } | null = null;
  private previous: number[] = [];
  private readonly caption = document.createElement("p");

  constructor(parent: HTMLElement, controls: HTMLElement, image: HTMLCanvasElement) {
    this.canvas.className = "gradient-overlay";
    this.canvas.hidden = true;
    this.canvas.setAttribute("aria-hidden", "true");
    parent.append(this.canvas);
    this.caption.className = "gradient-legend";
    this.caption.hidden = true;
    controls.append(this.caption);
    image.addEventListener("pointermove", e => {
      this.mouse = { x: e.offsetX, y: e.offsetY };
      this.previous = [];
    });
    image.addEventListener("pointerleave", () => {
      this.mouse = null;
      this.previous = [];
    });
  }

  show(stars: ReferenceStar[], colors: GaiaColor[] = []) {
    this.stars = stars;
    this.colors = colors;
    this.canvas.hidden = this.caption.hidden = stars.length === 0;
    this.previous = [];
  }

  draw(view: { x: number; y: number; scale: number }, width: number, height: number, dpr: number) {
    if (this.canvas.hidden) return;
    const signature = [view.x, view.y, view.scale, width, height, dpr];
    if (signature.every((v, i) => v === this.previous[i])) return;
    this.previous = signature;
    if (this.canvas.width !== width) this.canvas.width = width;
    if (this.canvas.height !== height) this.canvas.height = height;
    const ctx = this.canvas.getContext("2d")!;
    ctx.clearRect(0, 0, width, height);
    let hovered: ReferenceStar | undefined;
    let hoveredColor: GaiaColor | undefined;
    let distance = 10 * dpr;
    for (const [index, star] of this.stars.entries()) {
      const x = (star.x - view.x) * view.scale, y = (star.y - view.y) * view.scale;
      if (x < 0 || y < 0 || x > width || y > height) continue;
      const r = Math.max(5 * dpr, star.fwhm * view.scale);
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.lineWidth = 2.5 * dpr;
      ctx.strokeStyle = "#13253c";
      ctx.stroke();
      ctx.lineWidth = 1.2 * dpr;
      ctx.strokeStyle = "#82d8ff";
      ctx.stroke();
      if (this.mouse) {
        const d = Math.hypot(x - this.mouse.x * dpr, y - this.mouse.y * dpr);
        if (d < distance) {
          hovered = star;
          hoveredColor = this.colors[index];
          distance = d;
        }
      }
    }
    const caption = hoveredColor
      ? t("steps.colorForm.gaiaMeasuredColour", { measured: String(decimal(hoveredColor.measured)), catalogue: String(decimal(hoveredColor.catalog)) })
      : hovered
      ? t("steps.colorForm.measuredFlux", { ratios: String(ratios(hovered.flux)) })
      : t("steps.colorForm.referenceStarsHint", { count: String(this.stars.length), value: String(this.colors.length ? t("steps.colorForm.itsColour") : t("steps.colorForm.itsFlux")) });
    if (this.caption.textContent !== caption) this.caption.textContent = caption;
  }
}
