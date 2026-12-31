import { formatters } from "./format.ts";
import { translator } from "./index.ts";
import { readPreference, resolveLanguage, systemLanguage } from "./language.ts";
import { nativeTranslator } from "./native.ts";

// Tous les domaines embarqués partagent la langue résolue pour cette session.
export const applicationLanguageEnabled = true;
const choice = (globalThis as typeof globalThis & { __HP_TEST_LANG__?: "fr" | "en" }).__HP_TEST_LANG__ ?? readPreference();
const system = systemLanguage();
export const sessionLanguage = resolveLanguage(choice, system);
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
