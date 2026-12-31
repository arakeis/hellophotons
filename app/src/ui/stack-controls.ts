import { escapeHtml } from "../i18n/session.ts";

/** Les empreintes lues dans une archive restent des données, même dans un attribut. */
export const stackCheck = (id: string, title: string, value: boolean) =>
  `<label class="sk-check"><input type="checkbox" data-field="${escapeHtml(id)}" ${value ? "checked" : ""}> ${escapeHtml(title)}</label>`;
