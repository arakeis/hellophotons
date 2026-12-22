// Étape 1 · « Voici ce que j'ai trouvé » : la proposition de l'appli, modifiable au crayon.
//
// Seules les lignes que l'utilisateur peut corriger ont un crayon : l'objet, le type d'objet et
// le type d'image. Les autres (capteur, filtre, pose, champ) sont lues dans le fichier.
// Parallèle PHP : un petit formulaire pré-rempli, dont on garde le brouillon tant qu'il n'est pas validé.

import { invoke } from "@tauri-apps/api/core";
import type { Analysis, Identity, ImageType, ObjectKind, ObjectMatch, ProjectView } from "../types";
import { rich } from "../wiki/terms";

const KINDS: [ObjectKind, string][] = [
  ["galaxy", "Galaxie"],
  ["nebula", "Nébuleuse"],
  ["cluster", "Amas"],
];

const TYPES: [ImageType, string][] = [
  ["osc", "Couleur classique ([[OSC|osc]])"],
  ["biband", "[[Bi-bande|filtre-bi-bande]] (Hα + OIII)"],
  ["mono", "[[Mono|mono]] (une couche)"],
];

/** Ce que le parcours adapte selon le type d'objet (en lien avec les étapes déjà codées). */
const ADAPT: Record<ObjectKind, string> = {
  galaxy: "Parcours adapté aux galaxies : à l’étirement, on surveille le cœur brillant.",
  nebula: "Parcours adapté aux nébuleuses : à l’étirement, on cherche les zones faibles.",
  cluster: "Parcours adapté aux amas : on garde les étoiles fines et colorées.",
  unknown: "Précise le type d’objet : le parcours s’y adaptera.",
};

const PEN =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/></svg>';

type Field = "object" | "kind" | "type";

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const num = (v: number, d = 1) => v.toLocaleString("fr-FR", { maximumFractionDigits: d });
/** « [[Bi-bande|filtre-bi-bande]] » → « Bi-bande » : le texte sans les liens du mini-wiki. */
const plain = (s: string) => s.replace(/\[\[([^\]|]+)(?:\|[^\]]+)?\]\]/g, "$1");
const kindLabel = (k: ObjectKind) => KINDS.find(([x]) => x === k)?.[1] ?? "À préciser";
const typeLabel = (t: ImageType) => TYPES.find(([x]) => x === t)![1];

/** « 4 h 05 min », « 25 min », « 40 s ». */
export function duration(s: number): string {
  const m = Math.round(s / 60);
  if (s < 60) return `${num(s, 0)} s`;
  if (m < 60) return `${m} min`;
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min`;
}

export class IdentifyForm {
  #project: ProjectView | null = null;
  #draft: Identity | null = null;
  #match: ObjectMatch | null = null;
  #editing: Field | null = null;
  #objectText = "";
  /** Appelé quand le brouillon change : le panneau se redessine. */
  onChange: () => void = () => {};

  reset(): void {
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
    return this.#draft;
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
    return `<div class="found">
      <h3>Voici ce que j’ai trouvé</h3>
      <p class="hint">Vérifie d’un coup d’œil, corrige au crayon si besoin, puis valide.</p>
      ${this.objectCard(a, d)}
      <dl class="id">
        ${this.row("Type d’objet", this.kindValue(d), "kind")}
        ${this.row("Type d’image", this.typeValue(a, d), "type")}
        ${this.row("Capteur", this.read(a.header.camera))}
        ${this.row("Filtre", this.read(a.header.filter))}
        ${this.exposure(a)}
        ${this.row(rich("[[Champ|champ]]", true), this.field(a))}
        ${p.sky ? this.row("Champ résolu", `AD ${p.sky.center[0].toFixed(4)}° · Déc. ${p.sky.center[1].toFixed(4)}° · ${p.sky.scale.toFixed(2)}″/px · ${p.sky.rotation.toFixed(1)}°`) : ""}
      </dl>
      <p class="adapt">${ADAPT[d.objectKind]}</p>
    </div>`;
  }

  /** Branche les crayons et les choix, après que le panneau a inséré `html()`. */
  bind(root: HTMLElement): void {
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
    input?.addEventListener("input", () => { this.#objectText = input.value; });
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
      title = m.name ? `${m.designation}, ${m.name}` : `${m.designation}${m.other ? ` (${m.other})` : ""}`;
      const source = m.designation === a.object?.designation
        ? a.objectFromSky || (this.#project?.sky && !a.header.object)
          ? "Proposée à partir de la position du champ."
          : `Reconnue grâce au nom écrit dans l’${rich("[[en-tête du fichier|en-tete]]")}.`
        : "Reconnue dans le catalogue intégré.";
      lines = [
        `${m.nature[0].toUpperCase()}${m.nature.slice(1)} · ${rich("[[Constellation|constellation]]")} : ${esc(m.constellation)}`,
        source,
      ];
    } else if (d.object) {
      title = d.object;
      lines = ["Absent du catalogue intégré : précise le type d’objet."];
    } else {
      title = "Objet non indiqué";
      lines = [`L’${rich("[[en-tête du fichier|en-tete]]")} ne donne pas de nom. Tu peux l’écrire avec le crayon.`];
    }
    const form = editing
      ? `<div class="objedit"><input id="objName" type="text" value="${esc(this.#objectText)}" placeholder="M 51, NGC 7000, Tête de Cheval…" aria-label="Nom de l’objet" autocomplete="off" />
          <button type="button" class="btn ghost" id="objOk">OK</button></div>`
      : "";
    return `<div class="obj"><div class="otxt"><b>${esc(title)}</b>${lines.map((l) => `<small>${l}</small>`).join("")}</div>
      ${this.pen("object", "Modifier l’objet")}</div>${form}`;
  }

  private kindValue(d: Identity): string {
    if (this.#editing === "kind") return this.seg(KINDS.map(([k, l]) => [k, l, d.objectKind === k]), "k");
    return kindLabel(d.objectKind);
  }

  private typeValue(a: Analysis, d: Identity): string {
    if (this.#editing === "type") return this.seg(TYPES.map(([t, l]) => [t, plain(l), d.imageType === t]), "t");
    const g = a.imageType;
    const why = d.imageType === g.kind ? `<small>${esc(g.reason)}${g.sure ? "" : " À vérifier."}</small>` : "<small>Corrigé par toi.</small>";
    return `${rich(typeLabel(d.imageType), true)}${why}`;
  }

  private read(v: string | null): string {
    return v ? `${esc(v)}<small>Lu dans l’${rich("[[en-tête|en-tete]]", true)}</small>` : '<span class="mute">Non indiqué</span>';
  }

  private exposure(a: Analysis): string {
    const h = a.header;
    if (!h.totalS && !h.exposureS) return "";
    const value = h.totalS
      ? `${duration(h.totalS)}${h.frames && h.exposureS ? `<small>${h.frames} images de ${num(h.exposureS, 0)} s</small>` : ""}`
      : `${num(h.exposureS!, 0)} s par image<small>Nombre d’images inconnu</small>`;
    return this.row(rich("[[Pose totale|temps-de-pose]]", true), value);
  }

  private field(a: Analysis): string {
    if (!a.fieldDeg || !a.scaleArcsec) {
      return `<span class="mute">Inconnu</span><small>Il faut la ${rich("[[focale]]", true)} et la taille des pixels dans l’en-tête.</small>`;
    }
    const [w, h] = a.fieldDeg;
    return `${num(w)}° × ${num(h)}°<small>${rich("[[Échelle|echelle]]", true)} : ${num(a.scaleArcsec, 2)}″ par pixel</small>`;
  }

  private row(label: string, value: string, edit?: Field): string {
    return `<dt>${label}</dt><dd>${value}</dd><dd class="ed">${edit ? this.pen(edit, `Modifier : ${label}`) : ""}</dd>`;
  }

  private pen(f: Field, label: string): string {
    const on = this.#editing === f;
    return `<button type="button" class="pen${on ? " on" : ""}" data-f="${f}" title="Modifier" aria-label="${esc(label.replace(/<[^>]+>/g, ""))}" aria-pressed="${on}">${PEN}</button>`;
  }

  private seg(options: [string, string, boolean][], attr: "k" | "t"): string {
    return `<div class="seg" role="group">${options
      .map(([v, l, on]) => `<button type="button" data-${attr}="${v}" aria-pressed="${on}">${l}</button>`)
      .join("")}</div>`;
  }
}
