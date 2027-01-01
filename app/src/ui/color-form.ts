import { display, escapeHtml, sessionLanguage, t } from "../i18n/session.ts";
import { opticalDialog } from "./optical-dialog";
import { setupDecision, setupText, type ResponseProfile } from "./optical-setup.ts";
import { profileKeys, readProfile } from "./filter-profile.ts";
import type { FilterChoice } from "./filter-model.ts";
import type { Advice, HeaderInfo, ProjectView } from "../types";
import { ADVANCED_SUMMARY, automaticSettingsButton } from "./icons";
import { ImageOverlay, type Painter } from "./image-overlay";
import { FilterForm } from "./filter-form.ts";
import { closeButton } from "./planetary/dialog.ts";

const filters = [
  ["unknown", t("steps.filter.kind.unknown")],
  ["multiband", t("steps.filter.kind.multiband")],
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
  private choice?: FilterChoice | null;
  private capture: HeaderInfo | null = null;
  profileStorage?: Storage;
  private suggested: ResponseProfile | null = null;
  private dialog?: HTMLDialogElement;
  private filterEditable = true;
  onChange = () => {};
  onMethod = (_method: "gaia" | "integrated") => {};
  onFilter = (_choice: FilterChoice) => {};

  load(params: ColorParams | null, measure: boolean, capture: HeaderInfo | null, useSaved: boolean, choice?: FilterChoice | null) {
    this.dialog?.close();
    this.choice = choice;
    this.params = params;
    this.capture = capture;
    // Le cache propose un fichier sans jamais autoriser le calcul.
    this.suggested = params && useSaved && !params.responseProfile ? this.savedProfile() : null;
    this.view = null;
    this.dirty = this.expanded = false;
    this.pending = measure;
  }

  private profileKeys() {
    return this.params ? profileKeys(this.capture?.camera, this.capture?.filter, this.params.filter, this.choice) : [];
  }

  private savedProfile(): ResponseProfile | null {
    try {
      const file = readProfile(this.profileStorage ?? localStorage, this.profileKeys());
      if (!file || typeof file.name !== "string" || !Array.isArray(file.rows)) return null;
      return {...file, filterInRgb: undefined};
    }
    catch { return null; }
  }

  private saveProfile(profile: ResponseProfile | null) {
    const [key, fallback] = this.profileKeys();
    if (!key) return;
    try {
      const storage = this.profileStorage ?? localStorage;
      if (profile || fallback) storage.setItem(key, JSON.stringify(profile));
      else storage.removeItem(key);
    } catch { /* Le profil reste utilisable pour cette image. */ }
  }

  get unresolved() { return this.params?.filter === "unknown" || this.params?.filter === "multiband"; }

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
        <b>${this.unresolved ? t("steps.colorForm.neutraliseTheSkyBackground") : view.gaiaProfile ? t("steps.colorForm.gaiaCalibrationWithSpectralProfile") : view.gaiaSolar ? t("steps.colorForm.gaiaSolarWhite") : view.gaiaColors?.length ? t("steps.colorForm.gaiaColourCalibration") : this.narrowband ? t("steps.colorForm.channelBalancing") : t("steps.colorForm.colourBalancing")}</b>
        ${view?.sky && view.sky[1] > 0 ? `<small>${escapeHtml(t("steps.colorForm.measuredBackground", { ratios: String(ratios(view.sky)) }))}</small>` : ""}
        ${view?.canApply ? `<small>${escapeHtml(t("steps.colorForm.gains", { red: String(decimal(view.gains[0])), blue: String(decimal(view.gains[2])) }))}</small>` : ""}
        ${view?.gaiaColors?.length ? gaiaChart(view.gaiaColors, view.gains, view.gaiaSolar) : ""}
      </div>`;
  }

  needsDeclaration(project: ProjectView) {
    const p = this.params;
    if (!p) return false;
    const d = setupDecision(project, p.filter, p.responseProfile);
    return d.primary === "filter" || (!!p.responseProfile && d.primary !== "use");
  }

  private filterName(p: ColorParams) {
    if (this.choice?.confirmed) return this.choice.name || filters.find(([id]) => id === p.filter)?.[1] || "—";
    return this.choice?.name || this.capture?.filter || filters.find(([id]) => id === p.filter)?.[1] || "—";
  }

  primaryHtml(running: boolean, project: ProjectView | null, gaia: boolean, filterEditable = true): string {
    this.filterEditable = filterEditable;
    const p = this.params;
    if (!p || !project) return "";
    const d = setupDecision(project, p.filter, gaia ? p.responseProfile : null);
    const proposed = d.title === "solar" ? this.suggested : null;
    const skyOnly = !gaia && this.unresolved;
    const status = skyOnly ? t("steps.colorForm.neutraliseTheSkyBackground") : gaia || d.primary === "filter" || d.primary === "balance"
      ? setupText(d.title) : t(this.narrowband ? "steps.colorForm.channelBalancing" : "steps.colorForm.colourBalancing");
    return `<button class="btn ghost" data-color-filter-edit type="button" aria-haspopup="dialog" ${running || !filterEditable ? "disabled" : ""}>${t("steps.filter.editHere")}</button>
    <button class="setup-summary" data-optical-setup type="button" aria-haspopup="dialog" ${running ? "disabled" : ""}>
      <strong>${setupText("title")} · ${escapeHtml(this.filterName(p))}</strong>
      <span>${status}</span>
      ${gaia && p.responseProfile ? `<small>${escapeHtml(p.responseProfile.name)}</small>` : ""}
      ${proposed ? `<small>${setupText("remembered")} · ${escapeHtml(proposed.name)}</small>` : ""}
    </button>
    ${skyOnly ? "" : d.primary === "filter" || d.primary === "balance" || (gaia && (d.tone === "warn" || d.tone === "stop"))
      ? `<p class="filter-warning">${setupText(d.reason)}</p>` : ""}
    <label class="color-neutral"><input data-color-sky type="checkbox" ${p.neutralize ? "checked" : ""} ${running ? "disabled" : ""}> ${t("steps.colorForm.neutraliseTheSkyBackground")}</label>`;
  }

  html(running: boolean, gaia: boolean): string {
    const p = this.params;
    if (!p) return "";
    return `<details class="advanced color-options" ${this.expanded ? "open" : ""}>
      ${ADVANCED_SUMMARY}
      ${automaticSettingsButton(running)}
      <label ${gaia ? "hidden" : ""}>${t("steps.colorForm.filter")}<select data-color-filter ${running ? "disabled" : ""}>
        ${filters.map(([id, title]) => `<option value="${id}" ${id === p.filter ? "selected" : ""}>${title}</option>`).join("")}
      </select></label>
      <p>${t("steps.colorForm.camera")} <span data-color-camera></span></p>
    </details>`;
  }

  bind(root: HTMLElement, project: ProjectView | null): void {
    const p = this.params;
    if (!p) return;
    const details = root.querySelector<HTMLDetailsElement>(".color-options");
    if (details) details.ontoggle = () => { if (details.isConnected) this.expanded = details.open; };
    const camera = root.querySelector("[data-color-camera]");
    if (camera) camera.textContent = p.camera ?? t("steps.colorForm.unspecified");
    const setup = root.querySelector<HTMLButtonElement>("[data-optical-setup]");
    const editFilter = () => this.openFilter(root, project!);
    if (project) root.querySelector<HTMLButtonElement>("[data-color-filter-edit]")?.addEventListener("click", editFilter);
    if (setup && project) setup.onclick = () => {
      this.dialog = opticalDialog(project, p, this.filterName(p), this.suggested, ({action, profile, removed}) => {
        if (p !== this.params) return;
        if (action === "filter") { if (this.filterEditable) editFilter(); return; }
        if (removed || profile) {
          this.saveProfile(profile);
          this.suggested = null;
        } else if (p.responseProfile) {
          this.suggested = {...p.responseProfile, filterInRgb: undefined};
        }
        if (profile) p.responseProfile = profile;
        else delete p.responseProfile;
        this.dirty = true;
        this.onMethod(action === "balance" ? "integrated" : "gaia");
        root.querySelector<HTMLElement>("[data-optical-setup]")?.focus({preventScroll: true});
      }, this.filterEditable);
    };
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
      delete p.responseProfile;
      this.suggested = this.savedProfile();
      change();
      root.querySelector<HTMLElement>("[data-color-filter]")?.focus();
    });
  }

  private openFilter(root: HTMLElement, project: ProjectView) {
    const params = this.params;
    const form = new FilterForm();
    form.load(`color:${project.revision}`, this.capture?.filter, this.choice, t("steps.filter.scopeColours"));
    const dialog = document.createElement("dialog");
    dialog.className = "filter-picker color-filter-dialog";
    dialog.setAttribute("aria-labelledby", "color-filter-title");
    dialog.innerHTML = `<div class="fp-row"><h2 id="color-filter-title">${t("steps.filter.editHere")}</h2>${closeButton()}</div><div data-color-filter-form></div>`;
    const body = dialog.querySelector<HTMLElement>("[data-color-filter-form]")!;
    const render = () => { body.innerHTML = form.html(); form.bind(body); };
    form.onChange = () => {
      if (!form.pending && dialog.open) dialog.close();
      else render();
    };
    form.onSave = choice => {
      if (params !== this.params) return;
      dialog.close();
      this.onFilter(choice);
    };
    dialog.querySelector<HTMLButtonElement>("[data-close]")!.onclick = () => dialog.close();
    dialog.onclose = () => {
      dialog.remove();
      root.querySelector<HTMLButtonElement>("[data-color-filter-edit]")?.focus({preventScroll: true});
    };
    this.dialog?.close();
    this.dialog = dialog;
    render();
    document.body.append(dialog);
    dialog.showModal();
    body.querySelector<HTMLButtonElement>("[data-filter-edit]")?.click();
    const picker = document.querySelector<HTMLDialogElement>(".filter-picker:not(.color-filter-dialog)[open]");
    picker?.addEventListener("close", () => {
      if (!form.pending && dialog.open) dialog.close();
    }, {once: true});
  }
}

export class ReferenceOverlay extends ImageOverlay {
  private stars: ReferenceStar[] = [];
  private colors: GaiaColor[] = [];
  private mouse: { x: number; y: number } | null = null;
  private readonly caption = document.createElement("p");

  constructor(parent: HTMLElement, controls: HTMLElement, image: HTMLCanvasElement) {
    super(parent);
    this.caption.className = "gradient-legend";
    this.caption.hidden = true;
    controls.append(this.caption);
    image.addEventListener("pointermove", e => {
      this.mouse = { x: e.offsetX, y: e.offsetY };
      this.dirty = true;
    });
    image.addEventListener("pointerleave", () => {
      this.mouse = null;
      this.dirty = true;
    });
  }

  show(stars: ReferenceStar[], colors: GaiaColor[] = []) {
    this.stars = stars;
    this.colors = colors;
    this.element.hidden = this.caption.hidden = stars.length === 0;
    this.dirty = true;
  }

  protected paint({c: ctx, x: toX, y: toY, scale, w: width, h: height, dpr}: Painter): void {
    let hovered: ReferenceStar | undefined;
    let hoveredColor: GaiaColor | undefined;
    let distance = 10 * dpr;
    for (const [index, star] of this.stars.entries()) {
      const x = toX(star.x), y = toY(star.y);
      if (x < 0 || y < 0 || x > width || y > height) continue;
      const r = Math.max(5 * dpr, star.fwhm * scale);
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
