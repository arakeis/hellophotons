export const locales = { fr: "fr-FR", en: "en-GB" } as const;
export type Language = keyof typeof locales;
const preferenceKey = "hp.language";
export type Preferences = Pick<Storage, "getItem" | "setItem" | "removeItem">;

function supported(value: unknown): value is Language {
  return typeof value === "string" && Object.hasOwn(locales, value);
}

export function resolveLanguage(preference: unknown, system?: string | null): Language {
  if (supported(preference)) return preference;
  if (system) {
    try {
      const language = new Intl.Locale(system.trim().replaceAll("_", "-")).language;
      if (supported(language)) return language;
    } catch { /* Langue système non reconnue. */ }
  }
  return "en";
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
