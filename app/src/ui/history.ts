import { display, native, sessionLanguage, t } from "../i18n/session.ts";
// <hp-history> : l'historique des actions, toujours visible, le plus récent en haut.

import type { ProjectView } from "../types";
import { type HistoryGroup, groupHistory } from "./history-lines";
import { icon } from "./icons";

const time = (secs: number) =>
  display.time(secs * 1000, { hour: "2-digit", minute: "2-digit" });

const settingNames = new Map([
  ["zones", t("steps.history.correctedAreas")], ["diffuse", t("steps.history.diffuseSpots")],
  ["strength", t("steps.gradientForm.strength")], ["intensity", t("steps.gradientForm.strength")], ["protection", t("steps.history.detailProtection")],
  ["protectStars", t("steps.history.starProtection")], ["engine", t("steps.history.engine")],
  ["contrast", t("steps.boostForm.localContrast")], ["saturation", t("steps.boostForm.mainSaturation")], ["palette", t("steps.boostForm.palette")],
  ["channels", t("steps.history.channels")], ["degree", t("steps.gradientForm.modelDetail")], ["fineness", t("steps.gradientForm.modelDetail")], ["mode", t("steps.history.mode")],
  ["protectedPolygons", t("steps.history.protectedOutlines")], ["protected", t("steps.history.protectedRectangles")],
  ["points", t("steps.history.samplePoints")], ["boxes", t("steps.history.sampleAreas")], ["frame", t("steps.history.frame")],
  ["formats", t("steps.exportForm.formats")], ["files", t("steps.history.files")], ["file", t("ui.appMenu.file")],
  ["responseProfile", t("steps.colorForm.gaiaSpectralProfile")], ["referenceCount", t("ui.app.referenceStars")],
]);

const settingOptions = new Map<string, ReadonlyMap<string, string>>([
  ["engine", new Map([
    ["integrated", "HelloPhotons"], ["graxpert", "GraXpert"], ["nxt", "NoiseXTerminator"],
    ["bxt", "BlurXTerminator"], ["sxt", "StarXTerminator"], ["starnet", "StarNet"], ["gaia", "Gaia DR3"],
  ])],
  ["mode", new Map([["automatic", t("steps.gradientForm.automatic")], ["manual", t("steps.gradientForm.manual")]])],
  ["fineness", new Map([
    ["simple", t("steps.gradientForm.simpleTiltedPlane")],
    ["normal", t("steps.gradientForm.normalAutomatic")],
    ["fine", t("steps.gradientForm.fineIfSkyConditionsAllow")],
  ])],
  ["palette", new Map([["natural", t("steps.boostForm.natural")], ["sho", "SHO"], ["hoo", "HOO"]])],
  ["imageType", new Map([
    ["osc", t("steps.identify.osc")], ["biband", t("steps.identify.dualBand")], ["mono", t("steps.identify.mono")],
  ])],
]);

function settingValue(key: string, value: unknown): string {
  if (value === null) return "—";
  if (typeof value === "boolean") return t(value ? "steps.history.yes" : "steps.history.no");
  if (sessionLanguage === "en") {
    if (typeof value === "number") return display.number(value, { maximumSignificantDigits: 15 });
    if (typeof value === "string") return settingOptions.get(key)?.get(value) ?? value;
  }
  return typeof value === "string" ? value : JSON.stringify(value);
}

function settings(entries: HistoryGroup["entries"], label: string, displayed: ReturnType<typeof native.history>[]): HTMLDetailsElement | null {
  const fields = entries.flatMap(entry => Object.entries(entry.params ?? {})
    .filter(([key]) => key !== "withStretch" && (entry.step !== 12 || key === "zones" || key === "diffuse"))
    .map(([key, value]) => [key, value, entry] as const));
  const originals = displayed.filter(message => message.detail);
  if (!fields.length && !originals.length) return null;
  const details = document.createElement("details");
  details.className = "history-settings";
  const summary = document.createElement("summary");
  summary.textContent = t("ui.window.settings");
  summary.setAttribute("aria-label", t("steps.history.settingsForEntry", { label: String(label) }));
  details.append(summary);
  details.addEventListener("toggle", () => {
    if (!details.open || details.querySelector("dl")) return;
    const list = document.createElement("dl");
    for (const original of originals) {
      const field = document.createElement("dt");
      field.textContent = original.detailLabel ?? "";
      const data = document.createElement("dd");
      data.textContent = original.detail ?? "";
      list.append(field, data);
    }
    for (const [key, value, entry] of fields) {
      const field = document.createElement("dt");
      field.textContent = entries.length > 1 && key === "intensity" ? t("steps.history.greenReduction") : settingNames.get(key) ?? key.replace(/([a-z])([A-Z])/g, "$1 $2").replaceAll("_", " ");
      const data = document.createElement("dd");
      const profile = key === "responseProfile" && value && typeof value === "object" && "name" in value
        && typeof value.name === "string" ? value.name : null;
      data.textContent = profile ?? settingValue(key, value);
      if (entry.step === 12 && key === "zones" && Array.isArray(value)) {
        data.textContent = value.map(zone => {
          const type = zone?.sign === "bright" ? t("steps.history.brightHalo") : t("steps.history.shadow");
          const pixels = (v: number) => display.number(Number(v), { maximumFractionDigits: 1 });
          const label = zone?.axis_ratio == null ? t("steps.history.estimatedRadius") : t("steps.history.outerRadius");
          return t("steps.history.dustZone", { kind: String(type), radiusLabel: String(label), radius: String(pixels(zone?.radius)), x: String(pixels(zone?.x)), y: String(pixels(zone?.y)) });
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
    const lines = groupHistory(project?.history ?? []);
    const pending = groupHistory(project?.futureHistory ?? []);
    const n = lines.length;
    this.innerHTML = `<h3 tabindex="-1">${t("ui.window.history")} <span class="count">${t("steps.history.actionCount", { count: n })}</span></h3><ol role="list"></ol>`;
    const list = this.querySelector("ol")!;
    for (const entry of [...pending].reverse()) list.append(this.row(entry, true));
    for (let i = n - 1; i >= 0; i--) {
      const {end} = lines[i];
      list.append(this.row(lines[i], false, project?.restorable?.includes(end) ? end : undefined));
    }
  }

  focusHeading(): void {
    this.querySelector("h3")?.focus({preventScroll: true});
  }

  private row(group: HistoryGroup, undone: boolean, index?: number): HTMLLIElement {
      const entry = group.entries[0];
      const skipped = entry.action === "skipped";
      const li = document.createElement("li");
      li.className = undone ? "undone" : skipped ? "skip" : "ok";
      li.innerHTML = icon(skipped ? "skip" : "ok");
      const label = document.createElement("span");
      const displayed = group.entries.map(entry => native.history(entry));
      const text = sessionLanguage === "fr" ? group.label : displayed.map(message => message.text).join(" · ");
      label.textContent = text;
      const at = document.createElement("time");
      at.textContent = time(entry.at);
      li.append(label, at);
      if (undone) label.setAttribute("aria-label", t("steps.history.undoneEntry", { label: text }));
      const details = settings(group.entries, text, displayed);
      if (details) li.append(details);
      if (index === undefined) return li;
      const button = document.createElement("button");
      button.type = "button";
      button.className = "tb history-restore";
      button.textContent = t("steps.history.restoreThisPoint");
      button.setAttribute("aria-label", t("steps.history.restoreEntry", { label: text }));
      button.addEventListener("click", () => this.dispatchEvent(new CustomEvent("restore-history", {detail: index})));
      li.append(button);
      return li;
  }
}

customElements.define("hp-history", History);
