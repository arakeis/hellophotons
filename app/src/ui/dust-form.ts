import { display, displayPercent, escapeHtml, t } from "../i18n/session.ts";
import { answered, decisionText, shareHtml, type DustShare, type ShareAction, type ShareReply } from "./dust-share.ts";
import { ADVANCED_SUMMARY, automaticSettingsButton } from "./icons.ts";

export type DustDisplay = "color" | "mono" | "sky";

/** Un point trouvé ou marqué, en pixels de l’image (miroir de `ZoneView` côté Rust). */
export interface DustZone {
  id: number;
  name: string;
  kind: "dark" | "bright" | "pair";
  x: number;
  y: number;
  radius: number;
  axisRatio: number;
  angle: number;
  /** Décalage du halo pour une paire. */
  halo: [number, number] | null;
  power: number;
  maxPower: number;
  soft: number | null;
  enabled: boolean;
  /** Décoché, sur la place d’un point coché : « Tout cocher » le laisse ainsi. */
  blocked: boolean;
  /** Déduit d’un autre couple et pas encore coché. */
  suggested: boolean;
  removable: boolean;
  limits: [number, number];
}

export interface DustView {
  zones: DustZone[];
  diffuse: boolean;
  changed: boolean;
  canUndo: boolean;
}

export type DustSearch = { type: "open" | "automatic" | "discard" } | { type: "diffuse"; on: boolean };

export type DustEdit =
  | { type: "enable"; id: number; on: boolean }
  | { type: "enableAll"; on: boolean }
  | { type: "adjust"; id: number; power: number; soft: number; x?: number; y?: number; radius?: number; keep: boolean }
  | { type: "mark"; x: number; y: number }
  | { type: "remove"; id: number }
  | { type: "undo" };

export type DustNotice =
  | { kind: "added" | "known" | "manual"; id: number; name: string }
  | { kind: "refused"; reason: string; visible?: number; point?: string };

export function noticeText(notice: DustNotice): string {
  switch (notice.kind) {
    case "added": return t("dust.step.addedMeasured", { point: notice.name });
    case "manual": return t("dust.step.addedUnmeasured", { point: notice.name });
    case "known": return t("dust.point.matched", { point: notice.name });
  }
  switch (notice.reason) {
    case "signal": return t("dust.reason.signal");
    case "skySectors": return t("dust.reason.skySectors", { visible: String(notice.visible ?? 0) });
    case "lowContrast": return t("dust.reason.lowContrast");
    case "twoEdges": return t("dust.reason.twoEdges");
    case "overlap": return t("dust.reason.overlap", { point: notice.point ?? "" });
    case "unstable": return t("dust.reason.uncertainProfile");
    case "bright": return t("dust.reason.uncertainMeasurement");
    case "position": return t("dust.error.tuningPosition");
    case "tooManyPoints": return t("dust.error.tooManyPoints");
    case "tooFewPixels": return t("dust.error.insufficientPixels");
    case "controls": return t("dust.error.tuningInvalid");
    case "pairTogether": return t("dust.error.pairTogether");
    case "pairSign": return t("dust.error.pairSign");
    default: return t("dust.error.measurement");
  }
}

const pixels = (value: number) => t("dust.unit.pixels", { value: display.number(Math.round(value)) });

/** Étape 2 bis : la liste des points, leurs réglages et le pointage d’un anneau manqué. */
export class DustForm {
  view: DustView | null = null;
  selected: number | null = null;
  marking = false;
  message = "";
  onEdit: (edit: DustEdit) => void = () => {};
  onSearch: (what: DustSearch) => void = () => {};
  onShare: (action: ShareAction) => void = () => {};
  /** Demande de partage en cours. Tout nouveau réglage l’abandonne. */
  share: DustShare | null = null;
  /** Le point choisi ou le pointage a changé. */
  onFocus: () => void = () => {};
  private fine = false;
  private advanced = false;

  get zones(): DustZone[] { return this.view?.zones ?? []; }
  get zone(): DustZone | null { return this.zones.find(zone => zone.id === this.selected) ?? null; }
  /** Points trouvés ou retenus, sans les simples suggestions. */
  get found(): DustZone[] { return this.zones.filter(zone => !zone.suggested); }
  get count(): number { return this.zones.filter(zone => zone.enabled).length; }
  /** « Tout cocher » laisse les suggestions à vérifier une par une. */
  private get allTicked(): boolean { return this.found.every(zone => zone.enabled || zone.blocked); }
  /** Place des extraits à montrer sur l’image. */
  get cutouts(): readonly { id: number; area: [number, number, number, number] }[] {
    return this.share?.state === "open" ? this.share.parcel.points : [];
  }
  /** Recherche terminée, sans rien à montrer. */
  get empty(): boolean { return !!this.view && !this.zones.length; }

  update(view: DustView | null): void {
    this.view = view;
    if (!this.zone) this.selected = null;
  }

  /** Quitter l’étape. Les réglages restent gardés par Rust. */
  reset(): void {
    this.view = this.selected = null;
    this.marking = false;
    this.message = "";
    this.share = null;
  }

  /** Les réglages affichés viennent d’être appliqués. */
  settled(): void {
    if (this.view) this.view = { ...this.view, changed: false, canUndo: false };
    this.selected = null;
    this.marking = false;
    this.message = "";
  }

  answer(reply: ShareReply): void {
    const open = !!this.cutouts.length;
    this.share = answered(this.share, reply);
    if (open !== !!this.cutouts.length) this.release();
  }

  /** Repli sur la question, ou retrait de la demande. */
  foldShare(keep: boolean): void {
    if (!this.share) return;
    const open = !!this.cutouts.length;
    if (!keep) this.share = null;
    else if (open || this.share.state === "offer") this.share = { state: "offer" };
    if (open) this.release();
  }

  private release(): void {
    this.selected = null;
    this.onFocus();
  }

  private shareClick(key: string): void {
    if (key === "decline") {
      this.foldShare(false);
      this.onFocus();
    } else if (key === "open" && this.share?.state === "offer") {
      this.share = { state: "offer", asked: true };
      this.onShare("prepare");
    } else if (key === "send" && this.share?.state === "open") {
      this.share = { state: "open", parcel: this.share.parcel, sending: true };
      this.onShare("send");
    }
  }

  /** Choisir un point déjà choisi le relâche. */
  select(id: number | null): void {
    this.selected = id === this.selected ? null : id;
    this.message = "";
    this.onFocus();
  }

  mark(on: boolean): void {
    this.marking = on;
    this.message = "";
    if (on) this.selected = null;
    this.onFocus();
  }

  receive(notice: DustNotice | null): void {
    if (!notice) return;
    this.message = noticeText(notice);
    if (notice.kind === "refused") return;
    this.marking = false;
    this.selected = notice.id;
  }

  /** Nouveau réglage d’un point. Sans `keep`, il est seulement montré. */
  adjust(change: Partial<Pick<DustZone, "power" | "soft" | "x" | "y" | "radius">>, keep: boolean): void {
    const zone = this.zone;
    if (!zone) return;
    this.message = "";
    const moved = "x" in change || "radius" in change;
    Object.assign(zone, change);
    this.onEdit({
      type: "adjust", id: zone.id, power: zone.power, soft: zone.soft ?? 0, keep,
      ...(moved ? { x: zone.x, y: zone.y, radius: zone.radius } : {}),
    });
  }

  /** « 2 ombres · 1 halo clair ». */
  summary(applied: boolean): string {
    const count = (kind: DustZone["kind"]) => this.found.filter(zone => zone.kind === kind && (zone.enabled || !applied)).length;
    const toCheck = applied ? 0 : this.zones.length - this.found.length;
    const [dark, bright, pair] = [count("dark"), count("bright"), count("pair")];
    return [
      dark ? t("dust.findings.shadows", { count: dark }) : "",
      bright ? t("dust.findings.halos", { count: bright }) : "",
      pair ? t("dust.step.pairs", { count: pair }) : "",
      toCheck ? t("dust.step.toCheckCount", { count: String(toCheck) }) : "",
    ].filter(Boolean).join(" · ");
  }

  private detailHtml(zone: DustZone, disabled: string): string {
    const slider = (key: "power" | "radius" | "soft", label: string, value: string, min: number, max: number, step: number, now: number) => `
      <label for="dust-${key}">${label} <output for="dust-${key}">${value}</output></label>
      <input id="dust-${key}" data-dust-slider="${key}" type="range" min="${min}" max="${max}" step="${step}" value="${now}"
        aria-valuetext="${value}" ${disabled}>`;
    const [low, high] = zone.limits;
    return `<div class="adv dust-detail">
      ${slider("power", t("dust.correction.strength"), displayPercent(zone.power), 0, zone.maxPower, zone.power % 5 ? 1 : 5, zone.power)}
      <details class="dust-fine" ${this.fine ? "open" : ""}><summary>${t("dust.step.fine")}</summary>
        ${slider("radius", t("dust.correction.outerRadius"), pixels(zone.radius), Math.ceil(low), Math.floor(high), 1, zone.radius)}
        ${zone.soft === null ? "" : slider("soft", t("dust.correction.softness"), displayPercent(zone.soft), 0, 75, zone.soft % 5 ? 1 : 5, zone.soft)}
      </details>
      ${zone.removable ? `<button type="button" class="wiki-help" data-dust-remove data-dust-key="remove" ${disabled}>${t("dust.step.removeMarker")}</button>` : ""}
    </div>`;
  }

  private pointButton(zone: DustZone, attributes: string, note: string): string {
    return `<button type="button" data-dust-select="${zone.id}" data-dust-key="select-${zone.id}" ${attributes}>
      <b>${escapeHtml(zone.name)} · ${t(`dust.kind.${zone.kind}`)}</b><small>${note}</small></button>`;
  }

  shareHtml(running: boolean): string {
    // Une suggestion jamais cochée n’a pas été jugée : elle ne part pas.
    const rows = this.found.map(zone => `<li class="${zone.enabled ? "" : "off"}"><div class="dust-row">${
      this.pointButton(zone, `aria-pressed="${zone.id === this.selected}" ${running ? "disabled" : ""}`, decisionText(this.share, zone.id))}</div></li>`);
    return shareHtml(this.share, this.found.length, rows.join(""), running);
  }

  html(running: boolean, applied: boolean): string {
    // Pendant la demande de partage, la même liste y montre les statuts.
    if (!this.view || this.cutouts.length) return "";
    const disabled = running ? "disabled" : "";
    const all = this.allTicked;
    const rows = this.zones.map(zone => {
      const open = zone.id === this.selected;
      return `<li class="${zone.enabled ? "" : "off"}">
        <div class="dust-row">
          <label><input type="checkbox" data-dust-enable="${zone.id}" data-dust-key="enable-${zone.id}" ${zone.enabled ? "checked" : ""}
            aria-label="${escapeHtml(t("dust.step.correctPoint", { point: zone.name }))}" ${disabled}></label>
          ${this.pointButton(zone, `aria-expanded="${open}" ${disabled}`,
            `${zone.suggested ? t("dust.step.toCheck") + " · " : ""}${zone.power === 100 ? "" : displayPercent(zone.power) + " · "}${t("dust.point.radius", { radius: pixels(zone.radius) })}`)}
        </div>${open ? this.detailHtml(zone, disabled) : ""}</li>`;
    }).join("");
    return `<div class="dust-points">
      ${rows ? `<div class="dust-head"><b>${t("dust.step.points")}</b>
        <span>${applied ? t("dust.step.corrected", { count: this.count }) : t("dust.point.selected", { count: String(this.count) })}</span>
        <button type="button" class="wiki-help" data-dust-all data-dust-key="all" ${disabled}>${all ? t("dust.point.deselectAll") : t("dust.point.selectAll")}</button>
      </div><ul>${rows}</ul>` : ""}
      <button type="button" class="btn ghost" data-dust-mark data-dust-key="mark" aria-pressed="${this.marking}" ${disabled}>${
        this.marking ? t("dust.step.markStop") : t("dust.point.mark")}</button>
      <p class="why" role="status">${escapeHtml(this.message)}</p>
    </div>`;
  }

  advancedHtml(running: boolean): string {
    if (!this.view) return "";
    return `<details class="advanced dust-options" ${this.advanced ? "open" : ""}>${ADVANCED_SUMMARY}
      <div class="adv">${automaticSettingsButton(running)}
        <div class="chk"><label><input type="checkbox" data-dust-diffuse data-dust-key="diffuse" ${this.view.diffuse ? "checked" : ""} ${running ? "disabled" : ""}>
          ${t("dust.step.diffuse")}</label></div>
      </div></details>`;
  }

  bind(root: HTMLElement): void {
    root.querySelectorAll<HTMLInputElement>("[data-dust-enable]").forEach(input => input.addEventListener("change", () =>
      this.onEdit({ type: "enable", id: Number(input.dataset.dustEnable), on: input.checked })));
    root.querySelectorAll<HTMLElement>("[data-dust-select]").forEach(button => button.addEventListener("click", () =>
      this.select(Number(button.dataset.dustSelect))));
    root.querySelector("[data-dust-all]")?.addEventListener("click", () =>
      this.onEdit({ type: "enableAll", on: !this.allTicked }));
    root.querySelector("[data-dust-mark]")?.addEventListener("click", () => this.mark(!this.marking));
    root.querySelector("[data-dust-remove]")?.addEventListener("click", () => {
      if (this.zone) this.onEdit({ type: "remove", id: this.zone.id });
    });
    root.querySelectorAll<HTMLElement>("[data-dust-share]").forEach(button => button.addEventListener("click", () =>
      this.shareClick(button.dataset.dustShare!)));
    root.querySelector<HTMLInputElement>("[data-dust-diffuse]")?.addEventListener("change", event =>
      this.onSearch({ type: "diffuse", on: (event.currentTarget as HTMLInputElement).checked }));
    root.querySelector<HTMLDetailsElement>(".dust-fine")?.addEventListener("toggle", event => {
      this.fine = (event.target as HTMLDetailsElement).open;
    });
    root.querySelector<HTMLDetailsElement>(".dust-options")?.addEventListener("toggle", event => {
      this.advanced = (event.target as HTMLDetailsElement).open;
    });
    root.querySelectorAll<HTMLInputElement>("[data-dust-slider]").forEach(input => {
      const key = input.dataset.dustSlider as "power" | "radius" | "soft";
      input.dataset.dustKey = key;
      const send = (keep: boolean) => {
        // Une intensité nulle se demande en décochant le point.
        const value = key === "power" ? Math.max(1, input.valueAsNumber) : input.valueAsNumber;
        const text = key === "radius" ? pixels(value) : displayPercent(value);
        input.setAttribute("aria-valuetext", text);
        root.querySelector(`output[for=dust-${key}]`)!.textContent = text;
        this.adjust({ [key]: value }, keep);
      };
      input.addEventListener("input", () => send(false));
      input.addEventListener("change", () => send(true));
    });
  }
}
