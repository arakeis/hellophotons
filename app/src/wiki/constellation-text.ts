import fr from "../../wiki/constellation-text.json" with { type: "json" };
import en from "../../wiki-en/constellation-text.json" with { type: "json" };
import { createTranslator, type Catalogs } from "../i18n/messages.ts";
import { languageCodes, type Language } from "../i18n/language.ts";
import { wikiTranslation } from "../i18n/translations.ts";

export const constellationSchema = {
  "constellations.summary": { name: "text", abbreviation: "text", minimum: "text", maximum: "text" },
  "constellations.horizon": { latitude: "text", altitude: "text" },
  "constellations.latitudePrompt": {},
  "constellations.meridian": { month: "text" },
  "constellations.stars": {},
  "constellations.objects": {},
  "constellations.messier": { objects: "text" },
  "constellations.selection": {},
  "constellations.entry": { name: "text", magnitude: "text" },
} as const;

export const constellationCatalogs: Catalogs = {
  ...Object.fromEntries(languageCodes.map(code => [code, wikiTranslation(code, "constellation-text")])), fr, en,
};
export const constellationTranslator = (language: Language) => createTranslator(language, constellationSchema, constellationCatalogs);
