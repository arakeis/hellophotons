import { applyFilterChoice, resolveFilter } from "./filter-model.ts";
import { FilterForm } from "./filter-form.ts";
import { display, escapeHtml, native, rich, sessionLanguage, t } from "../i18n/session.ts";
// Étape 1 · « Voici ce que j'ai trouvé » : la proposition de l'appli, modifiable au crayon.
//
// Seules les lignes que l'utilisateur peut corriger ont un crayon : l'objet, le type d'objet et
// le type d'image. Le filtre a son propre formulaire et garde le nom lu dans le fichier.
// Parallèle PHP : un petit formulaire pré-rempli, dont on garde le brouillon tant qu'il n'est pas validé.

import { invoke } from "../i18n/ipc.ts";
import type { Analysis, Identity, ImageType, ObjectKind, ObjectMatch, ProjectView } from "../types";
import { catalogueObjectLabel, constellationLabel } from "../wiki/sky-names.ts";
import { wikiHtml, wikiTerm } from "./wiki-text.ts";

const KINDS: [ObjectKind, string][] = [
  ["galaxy", t("steps.identify.galaxy")],
  ["nebula", t("steps.identify.nebula")],
  ["cluster", t("steps.exportForm.clusters")],
];

const TYPES = {
  osc: "steps.identify.osc",
  biband: "steps.identify.dualBand",
  mono: "steps.identify.mono",
} as const;

/** Ce que le parcours adapte selon le type d'objet (en lien avec les étapes déjà codées). */
const ADAPT: Record<ObjectKind, string> = {
  galaxy: t("steps.identify.galaxyWorkflowStretchingTakesTheBright"),
  nebula: t("steps.identify.nebulaWorkflowStretchingLooksForFaint"),
  cluster: t("steps.identify.clusterWorkflowItKeepsStarsSmall"),
  unknown: t("steps.identify.chooseTheObjectTypeToAdapt"),
};

const PEN =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/></svg>';

type Field = "object" | "kind" | "type";

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const num = (v: number, d = 1) => display.number(v, { maximumFractionDigits: d });
const kindLabel = (k: ObjectKind) => KINDS.find(([x]) => x === k)?.[1] ?? t("steps.identify.toConfirm");

/** « 4 h 05 min », « 25 min », « 40 s ». */
export function duration(s: number): string {
  const m = Math.round(s / 60);
  if (s < 60) return `${num(s, 0)} s`;
  if (m < 60) return `${m} min`;
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min`;
}

export class IdentifyForm {
  #filter = new FilterForm();
  #project: ProjectView | null = null;
  #draft: Identity | null = null;
  #match: ObjectMatch | null = null;
  #editing: Field | null = null;
  #objectText = "";
  /** Appelé quand le brouillon change : le panneau se redessine. */
  onChange: () => void = () => {};
  onDraftInput: () => void = () => {};

  constructor() {
    this.#filter.onChange = () => this.onChange();
    this.#filter.onSave = choice => {
      if (!this.#draft) return;
      applyFilterChoice(this.#draft, choice);
      this.onChange();
    };
  }

  reset(): void {
    this.#filter.reset();
    this.#project = null;
    this.#draft = null;
    this.#match = null;
    this.#editing = null;
    this.#objectText = "";
  }

  /** Nouveau projet ou nouvelle identification : on repart de ce que le moteur connaît. */
  load(p: ProjectView): void {
    const fresh = p.identity ?? p.proposed;
    const previous = this.#project;
    const same = previous?.name === p.name && JSON.stringify(previous.identity) === JSON.stringify(p.identity);
    const newProposal = same && !p.identity && JSON.stringify(previous.proposed) !== JSON.stringify(p.proposed);
    this.#project = p;
    if (same && this.#draft) {
      if (newProposal && p.proposed && previous.proposed) {
        const old = previous.proposed;
        if (this.#draft.object === old.object) {
          this.#draft.object = p.proposed.object;
          this.#match = p.analysis?.object ?? null;
          if (this.#objectText === old.object) this.#objectText = this.#draft.object;
        }
        if (this.#draft.objectKind === old.objectKind) this.#draft.objectKind = p.proposed.objectKind;
        if (this.#draft.imageType === old.imageType) this.#draft.imageType = p.proposed.imageType;
      }
      return;
    }
    this.#draft = fresh ? { ...fresh } : { object: "", objectKind: "unknown", imageType: p.channels === 3 ? "osc" : "mono" };
    this.#match = p.analysis?.object ?? null;
    this.#editing = null;
    if (p.identity && p.identity.object !== p.proposed?.object) void this.lookup(p.identity.object, false);
  }

  get draft(): Identity | null {
    // Une nouvelle collision peut apparaître pendant l’édition de la bibliothèque.
    // Ne jamais confirmer implicitement l’ancienne proposition devenue ambiguë.
    const d = this.#draft, c = d?.filterChoice;
    if (d && c && !this.#project?.identity && !c.confirmed) {
      const match = resolveFilter(c.raw);
      if (match.status === "ambiguous" && match.kind === "unknown") {
        return { ...d, filterChoice: { raw:c.raw, name:c.raw.slice(0,66), kind:"unknown", confirmed:false } };
      }
    }
    return this.#draft;
  }

  get hasUnconfirmedObject(): boolean {
    return this.#filter.pending || (this.#editing === "object" && this.#objectText.trim() !== this.#draft?.object);
  }

  /** Vrai tant que le brouillon n'est pas celui que le moteur a enregistré. */
  get dirty(): boolean {
    return JSON.stringify(this.#draft) !== JSON.stringify(this.#project?.identity ?? null);
  }

  html(): string {
    const p = this.#project;
    const a = p?.analysis;
    const d = this.#draft;
    if (!p || !a || !d) return "";
    this.#filter.load(p.name, d.filterChoice?.raw ?? a.header.filter, d.filterChoice, t("steps.filter.scopeImage"));
    return `<div class="found">
      <h3>${t("steps.identify.hereSWhatIFound")}</h3>
      <p class="hint">${t("steps.identify.checkTheDetailsUseThePencil")}</p>
      ${this.objectCard(a, d)}
      <dl class="id">
        ${this.row(t("steps.identify.objectType"), this.kindValue(d), "kind")}
        ${this.row(t("steps.identify.imageType"), this.typeValue(a, d), "type")}
        ${this.row(t("steps.identify.sensor"), this.read(a.header.camera))}
        ${this.exposure(a)}
        ${this.row(wikiHtml(rich(wikiTerm(true), "steps.identify.field")), this.field(a))}
        ${p.sky ? this.row(t("steps.identify.solvedField"), t("steps.identify.solvedCoordinates", { ra: display.number(p.sky.center[0], { minimumFractionDigits: 4, maximumFractionDigits: 4, useGrouping: false }), dec: display.number(p.sky.center[1], { minimumFractionDigits: 4, maximumFractionDigits: 4, useGrouping: false }), scale: display.number(p.sky.scale, { minimumFractionDigits: 2, maximumFractionDigits: 2, useGrouping: false }), rotation: display.number(p.sky.rotation, { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false }) })) : ""}
      </dl>
      ${this.#filter.html()}
      <p class="adapt">${ADAPT[d.objectKind]}</p>
    </div>`;
  }

  /** Branche les crayons et les choix, après que le panneau a inséré `html()`. */
  bind(root: HTMLElement): void {
    this.#filter.bind(root);
    root.querySelectorAll<HTMLButtonElement>(".found .pen").forEach((b) =>
      b.addEventListener("click", () => {
        const f = b.dataset.f as Field;
        this.#editing = this.#editing === f ? null : f;
        if (this.#editing === "object") this.#objectText = this.#draft?.object ?? "";
        this.onChange();
        if (f === "object") root.querySelector<HTMLInputElement>("#objName")?.focus();
      }),
    );
    root.querySelectorAll<HTMLButtonElement>(".found .seg button").forEach((b) =>
      b.addEventListener("click", () => {
        if (!this.#draft) return;
        if (b.dataset.k) this.#draft.objectKind = b.dataset.k as ObjectKind;
        if (b.dataset.t) this.#draft.imageType = b.dataset.t as ImageType;
        this.#editing = null;
        this.onChange();
      }),
    );
    const input = root.querySelector<HTMLInputElement>("#objName");
    input?.addEventListener("input", () => {
      this.#objectText = input.value;
      this.onDraftInput();
    });
    input?.addEventListener("keydown", (e) => {
      if (e.key === "Enter") void this.lookup(input.value, true);
      if (e.key === "Escape") {
        this.#editing = null;
        this.onChange();
      }
    });
    root.querySelector<HTMLButtonElement>("#objOk")?.addEventListener("click", () => input && void this.lookup(input.value, true));
  }

  /** Cherche le nom dans le catalogue ; s'il est trouvé, le type d'objet suit. */
  private async lookup(text: string, apply: boolean): Promise<void> {
    const draft = this.#draft;
    const m = text.trim() ? await invoke<ObjectMatch | null>("lookup_object", { text }) : null;
    if (this.#draft !== draft) return;
    this.#match = m;
    if (apply && this.#draft) {
      this.#draft.object = m?.designation ?? text.trim();
      if (m && m.kind !== "unknown") this.#draft.objectKind = m.kind;
      this.#editing = null;
    }
    this.onChange();
  }

  private objectCard(a: Analysis, d: Identity): string {
    const m = this.#match;
    const editing = this.#editing === "object";
    let title: string;
    let lines: string[];
    if (m) {
      const designation = catalogueObjectLabel(m.designation, sessionLanguage);
      const name = m.name ? catalogueObjectLabel(m.name, sessionLanguage) : "";
      title = name && name !== designation ? `${designation}, ${name}` : `${designation}${!name && m.other ? ` (${m.other})` : ""}`;
      const source = m.designation === a.object?.designation
        ? a.objectFromSky || (this.#project?.sky && !a.header.object)
          ? t("steps.identify.suggestedFromTheFieldPosition")
          : wikiHtml(rich(wikiTerm(), "steps.identify.headerMatch"))
        : t("steps.identify.identifiedInTheBuiltInCatalogue");
      const nature = "natureMessage" in m ? native.message(m.natureMessage, m.nature).text : m.nature;
      const description = rich(wikiTerm(), "steps.identify.objectDescription", {
        nature: nature.charAt(0).toUpperCase() + nature.slice(1), name: constellationLabel(m.constellation, sessionLanguage),
      });
      lines = [wikiHtml(description), source];
    } else if (d.object) {
      title = d.object;
      lines = [t("steps.identify.missingFromTheBuiltInCatalogue")];
    } else {
      title = t("steps.identify.noObjectSpecified");
      lines = [wikiHtml(rich(wikiTerm(), "steps.identify.unnamedHeader"))];
    }
    const form = editing
      ? `<div class="objedit"><input id="objName" type="text" value="${esc(this.#objectText)}" placeholder="${t("steps.identify.mNgcHorseheadNebula")}" aria-label="${t("steps.identify.objectName")}" autocomplete="off" />
          <button type="button" class="btn ghost" id="objOk">OK</button></div>`
      : "";
    return `<div class="obj"><div class="otxt"><b>${esc(title)}</b>${lines.map((l) => `<small>${l}</small>`).join("")}</div>
      ${this.pen("object", t("steps.identify.editObject"))}</div>${form}`;
  }

  private kindValue(d: Identity): string {
    if (this.#editing === "kind") return this.seg(KINDS.map(([k, l]) => [k, l, d.objectKind === k]), "k");
    return kindLabel(d.objectKind);
  }

  private typeValue(a: Analysis, d: Identity): string {
    if (this.#editing === "type") return this.seg((Object.keys(TYPES) as ImageType[]).map(type => [type, t(TYPES[type]), d.imageType === type]), "t");
    const g = a.imageType;
    const reason = "reasonMessage" in g ? native.message(g.reasonMessage, g.reason).text : g.reason;
    const why = d.imageType === g.kind ? `<small>${esc(reason)}${g.sure ? "" : " " + t("steps.identify.pleaseCheck")}</small>` : `<small>${t("steps.identify.manuallyCorrected")}</small>`;
    return `${wikiHtml(rich(wikiTerm(true), TYPES[d.imageType]))}${why}`;
  }

  private read(v: string | null): string {
    return v ? `${esc(v)}<small>${wikiHtml(rich(wikiTerm(true), "steps.identify.fromHeader"))}</small>` : `<span class="mute">${t("steps.identify.notSpecified")}</span>`;
  }

  private exposure(a: Analysis): string {
    const h = a.header;
    if (!h.totalS && !h.exposureS) return "";
    const value = h.totalS
      ? `${duration(h.totalS)}${h.frames && h.exposureS ? `<small>${escapeHtml(t("steps.identify.framesOfS", { count: h.frames, seconds: String(num(h.exposureS, 0)) }))}</small>` : ""}`
      : `${escapeHtml(t("steps.identify.exposurePerFrame", { seconds: String(num(h.exposureS!, 0)) }))}<small>${t("steps.identify.unknownFrameCount")}</small>`;
    return this.row(wikiHtml(rich(wikiTerm(true), "steps.identify.totalExposure")), value);
  }

  private field(a: Analysis): string {
    if (!a.fieldDeg || !a.scaleArcsec) {
      return `<span class="mute">${t("steps.identify.unknown")}</span><small>${wikiHtml(rich(wikiTerm(true), "steps.identify.missingScale"))}</small>`;
    }
    const [w, h] = a.fieldDeg;
    return `${num(w)}° × ${num(h)}°<small>${wikiHtml(rich(wikiTerm(true), "steps.identify.imageScale", { scale: num(a.scaleArcsec, 2) }))}</small>`;
  }

  private row(label: string, value: string, edit?: Field): string {
    return `<dt>${label}</dt><dd>${value}</dd><dd class="ed">${edit ? this.pen(edit, t("steps.identify.edit", { label: String(label) })) : ""}</dd>`;
  }

  private pen(f: Field, label: string): string {
    const on = this.#editing === f;
    return `<button type="button" class="pen${on ? " on" : ""}" data-f="${f}" title="${t("steps.identify.editButton")}" aria-label="${esc(label.replace(/<[^>]+>/g, ""))}" aria-pressed="${on}">${PEN}</button>`;
  }

  private seg(options: [string, string, boolean][], attr: "k" | "t"): string {
    return `<div class="seg" role="group">${options
      .map(([v, l, on]) => `<button type="button" data-${attr}="${v}" aria-pressed="${on}">${l}</button>`)
      .join("")}</div>`;
  }
}
