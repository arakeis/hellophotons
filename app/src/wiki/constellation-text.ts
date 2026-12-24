import fr from "../../wiki/constellation-text.json" with { type: "json" };
import en from "../../wiki-en/constellation-text.json" with { type: "json" };
import { createTranslator } from "../i18n/messages.ts";
import type { Language } from "../i18n/language.ts";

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

export const constellationCatalogs = { fr, en };
export const constellationTranslator = (language: Language) => createTranslator(language, constellationSchema, constellationCatalogs);
