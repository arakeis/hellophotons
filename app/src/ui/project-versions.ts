import { t } from "../i18n/session.ts";

export interface ProjectVersion { id: string; name: string; path: string }
export interface VersionFamily { id: string; current: string; members: ProjectVersion[] }

/** Les liens d'un fichier projet ne déclenchent jamais d'ouverture automatique. */
export function readVersions(value: unknown, path: string | null): VersionFamily | null {
  if (!value || typeof value !== "object") return null;
  const family = value as VersionFamily;
  if (typeof family.id !== "string" || family.id.length > 100 || typeof family.current !== "string"
    || !Array.isArray(family.members) || family.members.length > 64) return null;
  const members = family.members.filter(member => member && typeof member.id === "string"
    && member.id.length <= 100 && typeof member.name === "string" && member.name.length <= 150
    && typeof member.path === "string" && member.path.length <= 4096 && /\.hellophotons$/i.test(member.path));
  if (members.length !== family.members.length || new Set(members.map(m => m.id)).size !== members.length
    || new Set(members.map(m => m.path)).size !== members.length
    || !members.some(member => member.id === family.current && (path === null || member.path === path))) return null;
  return structuredClone({id: family.id, current: family.current, members});
}

export class ProjectVersions {
  family: VersionFamily | null = null;
  private root: HTMLDetailsElement;
  private select: (version: ProjectVersion) => void;
  constructor(root: HTMLDetailsElement, select: (version: ProjectVersion) => void) {
    this.root = root;
    this.select = select;
    document.addEventListener("click", event => {
      if (!root.contains(event.target as Node)) root.open = false;
    });
    document.addEventListener("keydown", event => { if (event.key === "Escape") root.open = false; });
  }
  load(value: unknown, path: string | null): void {
    const saved = readVersions(value, path);
    // Une reprise n'a pas encore de chemin d'enregistrement. Le lien du projet
    // d'origine sert uniquement à retrouver les autres variantes.
    const original = saved?.members.find(member => member.id === saved.current)?.path;
    let cached: VersionFamily | null = null;
    try {
      const value = JSON.parse(localStorage.getItem("hp.versions:" + saved?.id) ?? "null");
      cached = saved && value && original ? readVersions({...value,current:saved.current}, original) : null;
    } catch { /* réglage ancien ou absent */ }
    this.family = cached && saved && cached.members.length >= saved.members.length ? cached : saved;
    this.render();
  }
  remember(): void {
    if (this.family) {
      // La liste locale retrouve aussi les variantes créées depuis un fichier
      // plus récent que celui que l'on vient de rouvrir.
      try { localStorage.setItem("hp.versions:" + this.family.id, JSON.stringify(this.family)); } catch { /* le projet garde ses liens */ }
    }
    this.render();
  }
  render(): void {
    const family = this.family;
    this.root.hidden = !family || family.members.length < 2;
    this.root.open = false;
    this.root.replaceChildren();
    if (this.root.hidden || !family) return;
    const summary = document.createElement("summary");
    summary.className = "tb";
    const current = family.members.find(member => member.id === family.current)!;
    summary.textContent = t("ui.review.versions") + " · " + current.name + " ▾";
    const menu = document.createElement("div");
    menu.className = "project-versions-list";
    for (const member of family.members) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = member.name;
      button.setAttribute("aria-current", member.id === family.current ? "true" : "false");
      button.addEventListener("click", () => { this.root.open = false; if (member.id !== family.current) this.select(member); });
      menu.append(button);
    }
    this.root.append(summary, menu);
  }
}
