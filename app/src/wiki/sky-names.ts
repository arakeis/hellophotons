import type { Language } from "../i18n/language.ts";
import { wikiTranslation } from "../i18n/translations.ts";
import sky from "../../wiki/constellations.json" with { type: "json" };
import frenchCodes from "../../wiki/catalogue-constellations.json" with { type: "json" };
import englishObjects from "../../wiki-en/catalogue-object-names.json" with { type: "json" };

const corrections: Record<string, string> = { Cha: "Chamaeleon", Oph: "Ophiuchus", PsA: "Piscis Austrinus" };
const latin = new Map(sky.map(item => [item.key, corrections[item.key] ?? item.name.trim()]));
const codes = new Map(Object.entries(frenchCodes));
const objects = new Map(Object.entries(englishObjects));

export function constellationLabel(raw: string, language: Language): string {
  return language === "fr" ? raw : latin.get(codes.get(raw) ?? raw) ?? raw;
}

/** Only for names from the built-in catalogue. User-supplied names are displayed verbatim. */
export function catalogueObjectLabel(raw: string, language: Language): string {
  if (language === "fr") return raw;
  const translated = language === "en" ? undefined : wikiTranslation(language, "catalogue-object-names")[raw];
  return translated?.trim() || (objects.get(raw) ?? raw);
}
