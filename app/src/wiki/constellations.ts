import { constellationLabel } from "./sky-names.ts";
import data from "../../wiki/constellations.json" with { type: "json" };
import type { Article } from "./content";
import { locales, type Language } from "../i18n/language.ts";
import { constellationTranslator } from "./constellation-text.ts";

const sign = (value: number, language: Language) => value.toLocaleString(locales[language], {
  minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false, signDisplay: "exceptZero",
});

export function constellationArticles(language: Language = "fr"): Article[] {
  const { t } = constellationTranslator(language);
  return data.map(item => {
    const name = language === "fr" ? item.name : constellationLabel(item.key, language);
    return {
      id: `constellation-${item.key.toLowerCase()}`,
      category: "Objets",
      title: name,
      summary: t("constellations.summary", {
        name, abbreviation: item.key, minimum: sign(item.min, language), maximum: sign(item.max, language),
      }),
      abbreviation: item.key,
      related: ["constellation", ...item.objects, ...item.stars.map(star => star.name), ...item.deepSky.map(object => object.name)],
      sections: { idea: "" },
    };
  });
}

export function constellationSection(id: string, rawLatitude: string | null, language: Language = "fr"): string | undefined {
  const item = data.find(item => id === `constellation-${item.key.toLowerCase()}`);
  if (!item) return;
  const { t } = constellationTranslator(language);
  const magnitude = new Intl.NumberFormat(locales[language], { maximumFractionDigits: 2 });
  const catalogList = (items: { name: string; mag: number }[]) => items
    .map(({ name, mag }) => t("constellations.entry", { name, magnitude: magnitude.format(mag) })).join("\n");
  const latitude = rawLatitude?.trim() ? Number(rawLatitude) : NaN;
  const horizon = Number.isFinite(latitude) && Math.abs(latitude) <= 90
    ? t("constellations.horizon", { latitude: sign(latitude, language), altitude: (90 - Math.abs(latitude - Math.max(item.min, Math.min(item.max, latitude)))).toFixed(0) })
    : t("constellations.latitudePrompt");
  const monthIndex = Math.round(((item.ra + 12) % 24) / 2) % 12;
  const month = new Date(Date.UTC(2026, monthIndex + 2, 1)).toLocaleDateString(locales[language], { month: "long", timeZone: "UTC" });
  return [
    t("constellations.meridian", { month }),
    horizon,
    t("constellations.stars"),
    catalogList(item.stars),
    t("constellations.objects"),
    ...(item.objects.length ? [t("constellations.messier", { objects: item.objects.join(", ") })] : []),
    t("constellations.selection"),
    catalogList(item.deepSky),
  ].join("\n\n");
}
