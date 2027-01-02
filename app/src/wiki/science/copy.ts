import { sessionLanguage } from "../../i18n/session";
import { overlay } from "../../i18n/translations";

const translations = import.meta.glob(["./*/*.json", "!./assets/*", "!./fr/*", "!./en/*"], { eager: true, import: "default" });

/** Textes d’une expérience dans la langue de la session, complétés par l’anglais. */
export function scienceCopy<T>(domain: string, fr: T, en: T, fixed?: readonly string[]): T {
  return sessionLanguage === "fr" ? fr : overlay(en, translations[`./${sessionLanguage}/${domain}.json`], fixed);
}
