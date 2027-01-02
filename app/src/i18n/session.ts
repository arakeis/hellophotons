import { formatters } from "./format.ts";
import { translator } from "./index.ts";
import { languages, readPreference, resolveLanguage, systemLanguage, type Language } from "./language.ts";
import { nativeTranslator } from "./native.ts";

// Tous les domaines embarqués partagent la langue résolue pour cette session.
export const applicationLanguageEnabled = true;
// Les scénarios de fenêtre peuvent aussi ouvrir une langue déclarée mais pas encore publiée.
const requested = (globalThis as typeof globalThis & { __HP_TEST_LANG__?: string }).__HP_TEST_LANG__;
const forced = requested && Object.hasOwn(languages, requested) ? requested as Language : undefined;
const choice = forced ?? readPreference();
const system = systemLanguage();
export const sessionLanguage = forced ?? resolveLanguage(choice, system);
export const languageSelection = { choice, system, language: sessionLanguage } as const;
export const { t, rich } = translator(sessionLanguage);
export const display = formatters(sessionLanguage);
export const native = nativeTranslator(sessionLanguage);

/** Reçoit la valeur affichée sur l’échelle 0–100 des curseurs. */
export function displayPercent(value: number, precision = 0): string {
  const formatted = display.number(value, { minimumFractionDigits: precision, maximumFractionDigits: precision });
  return t("common.percent", { value: formatted });
}

export function nativeText(message: { text: string; detail?: string; detailLabel?: string }): string {
  return message.detail ? `${message.text} · ${message.detailLabel} · ${message.detail}` : message.text;
}

export function errorText(error: unknown): string {
  return sessionLanguage === "fr" ? String(error) : nativeText(native.error(error));
}

export function escapeHtml(text: string): string {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;").replaceAll("'", "&#39;");
}
