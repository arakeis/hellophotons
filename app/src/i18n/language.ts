import { testLanguages } from "./translations.ts";

interface LanguageInfo {
  /** Nom affiché dans les réglages, écrit dans la langue elle-même. */
  name: string;
  /** Nombres, dates, pluriels et tri. */
  locale: string;
  /** Une langue non publiée n’est ni proposée ni choisie d’après le système. */
  published: boolean;
}

/**
 * Seul endroit où déclarer une langue. Le code est aussi le nom de ses dossiers de traduction :
 * `i18n/es`, `wiki-es`, `wiki/science/es`. Les textes absents s’affichent en anglais.
 * Le français et l’anglais sont toujours complets.
 */
const declared = {
  fr: { name: "Français", locale: "fr-FR", published: true },
  en: { name: "English", locale: "en-GB", published: true },
} as const satisfies Record<string, LanguageInfo>;

export type Language = keyof typeof declared;
export const languages: Record<Language, LanguageInfo> = { ...declared, ...testLanguages };
export const languageCodes = Object.keys(languages) as Language[];
export const publishedLanguages = languageCodes.filter(code => languages[code].published);
export const locales = Object.fromEntries(
  languageCodes.map(code => [code, languages[code].locale]),
) as Record<Language, string>;

const preferenceKey = "hp.language";
export type Preferences = Pick<Storage, "getItem" | "setItem" | "removeItem">;

function supported(value: unknown): value is Language {
  return typeof value === "string" && publishedLanguages.includes(value as Language);
}

/** Langue publiée la plus proche : code exact, puis même langue dans une autre région. */
function closest(tag: string): Language | undefined {
  try {
    const wanted = new Intl.Locale(tag.trim().replaceAll("_", "-"));
    const same = publishedLanguages.filter(code => new Intl.Locale(code).language === wanted.language);
    return same.find(code => new Intl.Locale(code).baseName === wanted.baseName)
      ?? same.find(code => new Intl.Locale(code).maximize().script === wanted.maximize().script);
  } catch { /* Langue système non reconnue. */ }
}

export function resolveLanguage(preference: unknown, system?: string | null): Language {
  if (supported(preference)) return preference;
  return (system ? closest(system) : undefined) ?? "en";
}

export function readPreference(storage?: Preferences): Language | null {
  try {
    const saved = (storage ?? localStorage).getItem(preferenceKey);
    return supported(saved) ? saved : null;
  } catch {
    return null;
  }
}

/** null rétablit le suivi du système. Ne jamais enregistrer le résultat automatique. */
export function savePreference(choice: Language | null, storage?: Preferences): boolean {
  try {
    const target = storage ?? localStorage;
    if (choice === null) target.removeItem(preferenceKey);
    else if (supported(choice)) target.setItem(preferenceKey, choice);
    else return false;
    return true;
  } catch {
    return false;
  }
}

export function systemLanguage() {
  return globalThis.navigator?.languages?.[0] ?? globalThis.navigator?.language;
}

export function startupLanguage(storage?: Preferences, system = systemLanguage()) {
  return resolveLanguage(readPreference(storage), system);
}
