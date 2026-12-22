// <hp-history> : l'historique des actions, toujours visible, le plus récent en haut.

import type { HistoryLine, ProjectView } from "../types";
import { icon } from "./icons";

const time = (secs: number) =>
  new Date(secs * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

const settingNames = new Map([
  ["zones", "Zones corrigées"], ["diffuse", "Taches diffuses"],
  ["strength", "Intensité"], ["intensity", "Intensité"], ["protection", "Protection des détails"],
  ["protectStars", "Protection des étoiles"], ["engine", "Moteur"],
  ["contrast", "Contraste local"], ["saturation", "Saturation"], ["palette", "Palette"],
  ["channels", "Canaux"], ["degree", "Finesse du modèle"], ["fineness", "Finesse du modèle"], ["mode", "Mode"],
  ["protectedPolygons", "Contours protégés"], ["protected", "Rectangles protégés"],
  ["points", "Points de mesure"], ["boxes", "Zones de mesure"], ["frame", "Cadre"],
  ["formats", "Formats"], ["files", "Fichiers"], ["file", "Fichier"],
  ["responseProfile", "Profil spectral Gaia"], ["referenceCount", "Étoiles de référence"],
]);

function settings(entry: HistoryLine): HTMLDetailsElement | null {
  const fields = Object.entries(entry.params ?? {}).filter(([key]) =>
    entry.step !== 12 || key === "zones" || key === "diffuse");
  if (!fields.length) return null;
  const details = document.createElement("details");
  details.className = "history-settings";
  const summary = document.createElement("summary");
  summary.textContent = "Réglages";
  summary.setAttribute("aria-label", `Réglages · ${entry.label}`);
  details.append(summary);
  details.addEventListener("toggle", () => {
    if (!details.open || details.querySelector("dl")) return;
    const list = document.createElement("dl");
    for (const [key, value] of fields) {
      const field = document.createElement("dt");
      field.textContent = settingNames.get(key) ?? key.replace(/([a-z])([A-Z])/g, "$1 $2").replaceAll("_", " ");
      const data = document.createElement("dd");
      const profile = key === "responseProfile" && value && typeof value === "object" && "name" in value
        && typeof value.name === "string" ? value.name : null;
      data.textContent = profile ?? (value === null ? "—" : value === true ? "Oui" : value === false ? "Non"
        : typeof value === "string" ? value : JSON.stringify(value));
      if (entry.step === 12 && key === "zones" && Array.isArray(value)) {
        data.textContent = value.map(zone => {
          const type = zone?.sign === "bright" ? "Halo clair" : "Ombre";
          const pixels = (v: number) => Number(v).toLocaleString("fr-FR", { maximumFractionDigits: 1 });
          const label = zone?.axis_ratio == null ? "Rayon estimé" : "Rayon extérieur";
          return `${type} · ${label} ${pixels(zone?.radius)} px · centre (${pixels(zone?.x)} / ${pixels(zone?.y)})`;
        }).join(" / ");
      }
      list.append(field, data);
    }
    details.append(list);
  });
  return details;
}

export class History extends HTMLElement {
  set project(project: ProjectView | null) {
    const lines = project?.history ?? [];
    const pending = project?.futureHistory ?? [];
    const n = lines.length;
    this.innerHTML = `<h3 tabindex="-1">Historique <span class="count">${n} action${n > 1 ? "s" : ""}</span></h3><ol role="list"></ol>`;
    const list = this.querySelector("ol")!;
    for (const entry of [...pending].reverse()) list.append(this.row(entry, true));
    for (let i = n - 1; i >= 0; i--) {
      list.append(this.row(lines[i], false, project?.restorable?.includes(i + 1) ? i + 1 : undefined));
    }
  }

  focusHeading(): void {
    this.querySelector("h3")?.focus({preventScroll: true});
  }

  private row(entry: HistoryLine, undone: boolean, index?: number): HTMLLIElement {
      const skipped = entry.action === "skipped";
      const li = document.createElement("li");
      li.className = undone ? "undone" : skipped ? "skip" : "ok";
      li.innerHTML = icon(skipped ? "skip" : "ok");
      const label = document.createElement("span");
      label.textContent = entry.label;
      const at = document.createElement("time");
      at.textContent = time(entry.at);
      li.append(label, at);
      if (undone) label.setAttribute("aria-label", `Annulée · ${entry.label}`);
      const details = settings(entry);
      if (details) li.append(details);
      if (index === undefined) return li;
      const button = document.createElement("button");
      button.type = "button";
      button.className = "tb history-restore";
      button.textContent = "Revenir ici";
      button.setAttribute("aria-label", `Revenir ici · ${entry.label}`);
      button.addEventListener("click", () => this.dispatchEvent(new CustomEvent("restore-history", {detail: index})));
      li.append(button);
      return li;
  }
}

customElements.define("hp-history", History);
