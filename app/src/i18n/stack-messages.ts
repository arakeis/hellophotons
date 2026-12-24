import fr from "./fr/stack.json" with { type: "json" };
import en from "./en/stack.json" with { type: "json" };
import { createTranslator } from "./messages.ts";
import { locales, type Language } from "./language.ts";
import { escapeHtml, native, sessionLanguage, t } from "./session.ts";
import { stackSchema } from "./stack-schema.ts";

export const stackCatalogs = { fr, en };
export const stackTranslator = (language: Language) => createTranslator(language, stackSchema, stackCatalogs);
export const st: ReturnType<typeof stackTranslator>["t"] = t;
export const sh: typeof st = (key, ...args) => escapeHtml(st(key, ...args));
export const stackLocale = locales[sessionLanguage];
export const errorText = (error: unknown) => {
  if (error instanceof Error) return error.message;
  const { text, detail } = native.error(error);
  return detail ? `${text} · ${detail}` : text;
};
export const stackList = new Intl.ListFormat(stackLocale);
export const stackNumber = (value: number, precision = 0) =>
  Number.isFinite(value) ? value.toLocaleString(stackLocale, { maximumFractionDigits: precision }) : "—";

export const stackCount = (key: `stack.count.${string}` & keyof typeof stackSchema, count: number) =>
  st(key, { count });

export function civilNight(night: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(night)) return;
  const date = new Date(night + "T12:00:00Z");
  if (Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === night) return date;
}

export function nightDate(night: string, year = true) {
  const date = civilNight(night);
  if (!date) return st("stack.report.unknownDate");
  const parts = new Intl.DateTimeFormat(stackLocale, {
    day: "numeric", month: "long", ...(year ? { year: "numeric" } : {}), timeZone: "UTC",
  }).formatToParts(date);
  return parts.map(part => part.type === "day" && part.value === "1" ? st("stack.date.firstDay") : part.value).join("");
}

export function nightTitle(night: string) {
  return civilNight(night) ? st("stack.date.nightTitle", { date: nightDate(night) }) : st("stack.date.unknownNight");
}

export function filterLabel(filter: string) {
  return filter === "Sans filtre" ? st("stack.calibration.unfiltered") : filter;
}

export function reasonText(reason: { reason: string; reasonMessage?: unknown }) {
  if (reason.reasonMessage) {
    const rendered = native.message(reason.reasonMessage, reason.reason);
    if (!rendered.detail && rendered.text !== reason.reason) return { ...rendered, detail: reason.reason };
    return rendered;
  }
  const original = reason.reason;
  if (original === "Fichier absent. Retrouve l’original pour réutiliser cette sélection.")
    return { text: st("stack.calibration.missingFile") };
  if (original === "Doublon identique") return { text: st("stack.calibration.legacyDuplicate") };
  if (original === "Hors inventaire FITS · à identifier") return { text: st("stack.calibration.legacyNonFitsUnknown") };
  const nonFits = /^Hors inventaire FITS · ([^\r\n]+)$/.exec(original);
  if (nonFits) return { text: st("stack.calibration.legacyNonFits", { author: nonFits[1] }) };
  if (sessionLanguage === "fr") return { text: original };
  return native.message(original);
}
export function reasonDetail(reason: { reason: string; reasonMessage?: unknown }): string {
  const { text, detail } = reasonText(reason);
  return detail && detail !== text ? detail : "";
}
