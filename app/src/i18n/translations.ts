/**
 * Traductions facultatives, découvertes dans les dossiers : ajouter un fichier suffit.
 * Le français et l’anglais sont importés explicitement dans `index.ts`, car ils doivent être complets.
 * Node n’a pas `import.meta.glob`. Les tests fournissent alors les fichiers et leur langue fictive.
 */
interface TestTranslations {
  languages?: Record<string, { name: string; locale: string; published: boolean }>;
  files?: Record<string, unknown>;
}
const test = (globalThis as typeof globalThis & { __HP_TEST_TRANSLATIONS__?: TestTranslations }).__HP_TEST_TRANSLATIONS__;

export const testLanguages = test?.languages;

const files: Record<string, unknown> = import.meta.env
  ? {
      ...import.meta.glob(["./*/*.json", "!./fr/*.json", "!./en/*.json"], { eager: true, import: "default" }),
      ...import.meta.glob(["../../wiki-*/*.json", "!../../wiki-en/*.json"], { eager: true, import: "default" }),
    }
  : test?.files ?? {};

/** Un fichier par domaine : `./es/ui.json`. */
export function translationFile(language: string, domain: string): Record<string, string> {
  return (files[`./${language}/${domain}.json`] ?? {}) as Record<string, string>;
}

/** Données du mini-wiki hors fiches : `wiki-es/constellation-text.json`. */
export function wikiTranslation(language: string, name: string): Record<string, string> {
  return (files[`../../wiki-${language}/${name}.json`] ?? {}) as Record<string, string>;
}

/** Tous les domaines présents d’une langue, réunis. */
export function translation(language: string): Record<string, string> {
  return Object.assign({}, ...Object.entries(files)
    .filter(([path]) => path.startsWith(`./${language}/`)).map(([, content]) => content));
}

/**
 * Traduction par-dessus l’anglais, texte par texte, pour les contenus structurés.
 * Les champs `fixed` sont des identifiants du programme et gardent toujours leur valeur.
 */
export function overlay<T>(english: T, translated: unknown, fixed: readonly string[] = []): T {
  if (typeof english === "string") return (typeof translated === "string" && translated.trim() ? translated : english) as T;
  if (Array.isArray(english)) return english.map((item, i) => overlay(item, Array.isArray(translated) ? translated[i] : undefined, fixed)) as T;
  if (english && typeof english === "object") {
    const source = translated && typeof translated === "object" ? translated as Record<string, unknown> : {};
    return Object.fromEntries(Object.entries(english).map(([key, value]) =>
      [key, overlay(value, Object.hasOwn(source, key) && !fixed.includes(key) ? source[key] : undefined, fixed)])) as T;
  }
  return english;
}
