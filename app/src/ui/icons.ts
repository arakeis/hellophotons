import { t } from "../i18n/session.ts";
// Icônes de l'appli, reprises des mockups validés.
// Une forme d'icône par état (pour les daltoniens), toujours associée à la même couleur.

/** Symboles d'état, insérés une fois dans la page et réutilisés par `<use href="#i-…">`. */
const SPRITE = `<svg width="0" height="0" style="position:absolute" aria-hidden="true">
  <symbol id="i-ok" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="currentColor"/><path d="M7 12.5l3.2 3.2L17 9" fill="none" stroke="#0b0e14" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-todo" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/></symbol>
  <symbol id="i-reco" viewBox="0 0 24 24"><path d="M12 2.8l2.7 5.6 6.1.8-4.5 4.2 1.1 6.1L12 16.6l-5.4 2.9 1.1-6.1-4.5-4.2 6.1-.8z" fill="currentColor"/></symbol>
  <symbol id="i-off" viewBox="0 0 24 24"><rect x="5" y="10.5" width="14" height="10" rx="2" fill="currentColor"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5" fill="none" stroke="currentColor" stroke-width="2.2"/></symbol>
  <symbol id="i-settings" viewBox="0 0 24 24"><path d="M10 3h4l.5 2.5a7 7 0 0 1 1.7 1l2.4-.8 2 3.5-1.9 1.7a7 7 0 0 1 0 2.2l1.9 1.7-2 3.5-2.4-.8a7 7 0 0 1-1.7 1L14 21h-4l-.5-2.5a7 7 0 0 1-1.7-1l-2.4.8-2-3.5 1.9-1.7a7 7 0 0 1 0-2.2L3.4 9.2l2-3.5 2.4.8a7 7 0 0 1 1.7-1z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"/><circle cx="12" cy="12" r="2.7" fill="none" stroke="currentColor" stroke-width="1.7"/></symbol>
  <symbol id="i-skip" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2" stroke-dasharray="3 3"/><path d="M8 12h7m-3-3l3 3-3 3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-book" viewBox="0 0 24 24"><path d="M12 5c-3-2-6-2-10-1v15c4-1 7-1 10 1 3-2 6-2 10-1V4c-4-1-7-1-10 1zm0 0v15" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-expand" viewBox="0 0 24 24"><path d="M9 9 3 3m0 5V3h5m7 6 6-6m-5 0h5v5M9 15l-6 6m5 0H3v-5m12-1 6 6m0-5v5h-5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></symbol>
</svg>`;

export function installSprite(): void {
  document.body.insertAdjacentHTML("afterbegin", SPRITE);
}

export type IconId = "ok" | "todo" | "reco" | "off" | "skip" | "settings";

export function icon(id: IconId, cls = "i"): string {
  return `<svg class="${cls}" aria-hidden="true"><use href="#i-${id}"/></svg>`;
}

export const ADVANCED_SUMMARY = `<summary class="advanced-summary">${icon("settings")}${t("steps.icons.advancedOptions")}</summary>`;
export function automaticSettingsButton(disabled: boolean): string {
  return `<button type="button" class="btn ghost small" data-reset-settings ${disabled ? "disabled" : ""}>${t("steps.icons.restoreAutomaticSettings")}</button>`;
}

interface EngineChoice {
  key: string;
  label: string;
  selected: boolean;
  reason?: string;
}

export function engineRow(attribute: string, choices: EngineChoice[], running: boolean): string {
  const buttons = choices.map(({key, label, selected, reason}) => `<button type="button" data-${attribute}="${key}"
    aria-pressed="${selected}" ${reason ? `aria-describedby="${attribute}-${key}-reason"` : ""}
    ${running || reason ? "disabled" : ""}>${label}</button>`).join("");
  const reasons = choices.filter(choice => choice.reason).map(({key, label, reason}) =>
    `<small id="${attribute}-${key}-reason">${label} · ${reason}</small>`).join("");
  return `<div class="engine-row"><b>${t("steps.history.engine")}</b><div class="gradient-tools" role="group" aria-label="${t("steps.history.engine")}">${buttons}</div>${reasons}</div>`;
}


/** Anneau qui tourne : l'état « en cours ». */
export const SPINNER = `<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" stroke-width="2.6" opacity=".3"/><path class="spin" d="M12 3.5a8.5 8.5 0 0 1 8.5 8.5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"/></svg>`;

/** Pictogrammes des étapes (40 × 40, trait = couleur du texte). */
const PICTO: Record<string, string> = {
  load: '<rect x="5" y="8" width="30" height="24" rx="3"/><circle cx="20" cy="20" r="6"/><path d="M20 10v4M20 26v4M10 20h4M26 20h4"/>',
  crop: '<path d="M11 4v25h25"/><path d="M4 11h25v25"/><circle cx="20" cy="20" r="2.5" fill="currentColor" stroke="none"/>',
  dust: '<circle cx="17" cy="21" r="12"/><circle cx="17" cy="21" r="6" stroke-dasharray="2 3"/><path d="M29 4v10M24 9h10"/><circle cx="33" cy="30" r="2"/>',
  grad: '<rect x="5" y="7" width="30" height="26" rx="3"/><path d="M5 26 35 14" stroke-dasharray="3 3"/><path d="M24 30l9-9" stroke-width="3"/><circle cx="14" cy="17" r="2.5" fill="currentColor" stroke="none"/>',
  color: '<circle cx="15" cy="16" r="8"/><circle cx="25" cy="16" r="8"/><circle cx="20" cy="25" r="8"/>',
  sharp: '<circle cx="11" cy="20" r="7" stroke-dasharray="2 2.5"/><path d="M19 20h5m-2-2.5 2.5 2.5-2.5 2.5"/><circle cx="31" cy="20" r="3.5" fill="currentColor"/>',
  noise:
    '<rect x="5" y="7" width="30" height="26" rx="3"/>' +
    [[10, 12], [16, 15], [13, 21], [19, 26], [10, 28], [22, 11]]
      .map(([x, y]) => `<circle cx="${x}" cy="${y}" r="1.3" fill="currentColor" stroke="none"/>`)
      .join("") +
    '<path d="M25 19c3 0 6 2 7 5"/>',
  stretch: '<path d="M5 34h30M5 34V6"/><path d="M5 34C12 34 13 9 35 7"/><path d="M8 34 11 26 14 30 17 18 20 29 23 31 26 33" stroke-width="1.5" opacity=".6"/>',
  stars: '<path d="M10 9l1.5 3.3 3.5.4-2.6 2.4.7 3.5L10 16.9l-3.1 1.7.7-3.5L5 12.7l3.5-.4z" fill="currentColor" stroke="none"/><circle cx="12" cy="29" r="2" fill="currentColor" stroke="none"/><path d="M20 20h6m-2-2.5 2.5 2.5-2.5 2.5"/><ellipse cx="33" cy="20" rx="4" ry="7" opacity=".9"/>',
  boost: '<ellipse cx="18" cy="22" rx="11" ry="7" transform="rotate(-20 18 22)"/><circle cx="18" cy="22" r="2.5" fill="currentColor" stroke="none"/><path d="M31 5v8M27 9h8"/>',
  export: '<path d="M8 22v10h24V22"/><path d="M20 26V7m-6 6 6-6 6 6"/>',
};

export function picto(key: string, cls = "p"): string {
  return `<svg class="${cls}" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${PICTO[key] ?? ""}</svg>`;
}
