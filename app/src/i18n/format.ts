import { locales, type Language } from "./language.ts";

/** Affichage uniquement. Les unités et la précision appartiennent à chaque mesure. */
export function formatters(language: Language) {
  const locale = locales[language];
  const number = (value: number | null, options?: Intl.NumberFormatOptions) =>
    value !== null && Number.isFinite(value) ? value.toLocaleString(locale, options) : "—";

  function civilDate(iso: string) {
    if (!/^\d{4}-\d{2}-\d{2}$/.test(iso)) return "—";
    const date = new Date(iso + "T00:00:00Z");
    if (!Number.isFinite(date.getTime()) || date.toISOString().slice(0, 10) !== iso) return "—";
    const text = date.toLocaleDateString(locale, { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
    return language === "fr" ? text.replace(/^1 /, "1er ") : text;
  }

  return {
    number,
    percent: (fraction: number | null, maximumFractionDigits = 0) =>
      number(fraction, { style: "percent", maximumFractionDigits }),
    civilDate,
    time: (milliseconds: number, options?: Intl.DateTimeFormatOptions) => {
      const date = new Date(milliseconds);
      return Number.isFinite(date.getTime()) ? date.toLocaleTimeString(locale, options) : "—";
    },
  };
}

/** « , » ou « . » selon la langue, à l’affichage comme à la saisie. */
export function decimalSeparator(language: Language): string {
  return new Intl.NumberFormat(locales[language]).formatToParts(1.5).find(part => part.type === "decimal")?.value ?? ".";
}

/** Champ décimal libre, sans séparateur de milliers. Bornes et pas restent au champ. */
export function parseDecimal(text: string, language: Language): number | undefined {
  const input = text.trim().replace(/^−/, "-");
  const canonical = decimalSeparator(language) === "," ? input.replace(",", ".") : input;
  if (!/^[+-]?\d+(?:\.\d+)?$/.test(canonical)) return;
  const value = Number(canonical);
  return Number.isFinite(value) ? value : undefined;
}
