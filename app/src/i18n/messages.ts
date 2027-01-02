import { locales, type Language } from "./language.ts";

type Fields = Record<string, "text" | "number" | "count" | "index">;
export type Schema = Record<string, Fields>;
type Values<F extends Fields> = { [K in keyof F]: F[K] extends "text" ? string : number };
type ParametersFor<F extends Fields> = keyof F extends never ? [] : [Values<F>];
/** Un pluriel occupe une entrée par forme : `cle_one`, `cle_other`, et `cle_exact0` pour une valeur précise. */
export type Catalog = Record<string, string>;
/** Clés attendues dans un catalogue complet, vérifiées à la compilation. */
export type CompleteCatalog<S extends Schema> = {
  [K in keyof S & string as "count" extends S[K][keyof S[K]] ? `${K}_one` | `${K}_other` : K]: string;
};
/** L’anglais complète toutes les autres langues. */
export type Catalogs = { en: Catalog } & Partial<Record<Language, Catalog>>;
type Term = { id: string; label: string };
type Part = string | Term;

// Seul le modèle est analysé. Un paramètre contenant du HTML ou un lien wiki reste du texte.
function parts(template: string, value: (name: string) => string): Part[] {
  const result: Part[] = [];
  let start = 0;
  for (const match of template.matchAll(/\{([a-z][a-zA-Z0-9]*)\}|\[\[([^\[\]{}|\n]+)\|([a-z0-9-]+)\]\]/g)) {
    result.push(template.slice(start, match.index));
    result.push(match[1] ? value(match[1]) : { label: match[2], id: match[3] });
    start = match.index! + match[0].length;
  }
  result.push(template.slice(start));
  return result;
}

const counterOf = (fields: Fields) => Object.keys(fields).find(name => fields[name] === "count");

/** Retrouve la clé du schéma et, pour un pluriel, la forme portée par une entrée du catalogue. */
export function catalogEntry(schema: Schema, entry: string): { key: string; form?: string } | undefined {
  if (Object.hasOwn(schema, entry)) return counterOf(schema[entry]) ? undefined : { key: entry };
  const match = /^(.+)_(zero|one|two|few|many|other|exact\d+)$/.exec(entry);
  if (match && Object.hasOwn(schema, match[1]) && counterOf(schema[match[1]])) return { key: match[1], form: match[2] };
}

const termIds = (text: string) => parts(text, () => "")
  .flatMap(part => typeof part === "string" ? [] : part.id).sort().join(" ");

/**
 * Contrôle des fichiers en test, y compris les variantes rarement affichées.
 * Avec `reference`, la traduction peut être incomplète, mais ce qui est traduit garde
 * les paramètres et les liens de l’anglais.
 */
export function checkCatalog(schema: Schema, catalog: Catalog, reference?: Catalog) {
  const fail = (key: string, why: string): never => { throw new Error(`Invalid translation: ${key} · ${why}`); };
  for (const [entry, text] of Object.entries(catalog)) {
    const found = catalogEntry(schema, entry) ?? fail(entry, "unknown key");
    if (typeof text !== "string") fail(entry, "not a text");
    if (!text.trim()) {
      if (reference) continue;
      fail(entry, "empty");
    }
    const fields = schema[found.key];
    const names = new Set<string>();
    const tokens = parts(text, name => {
      if (!Object.hasOwn(fields, name)) fail(entry, `unknown parameter {${name}}`);
      names.add(name);
      return "";
    });
    if (tokens.some(token => typeof token === "string" && /[{}]|\[\[|\]\]/.test(token))) fail(entry, "malformed braces or link");
    for (const name of Object.keys(fields)) {
      if (!names.has(name) && !(fields[name] === "count" && found.form?.startsWith("exact"))) fail(entry, `missing parameter {${name}}`);
    }
    if (reference) {
      const source = reference[entry] ?? reference[found.key + "_other"];
      if (source && termIds(source) !== termIds(text)) fail(entry, "changed link target");
    }
  }
  if (reference) return;
  for (const [key, fields] of Object.entries(schema)) {
    const needed = counterOf(fields) ? [key + "_one", key + "_other"] : [key];
    for (const entry of needed) if (!Object.hasOwn(catalog, entry)) fail(entry, "missing");
  }
}

export function createTranslator<S extends Schema>(language: Language, schema: S, catalogs: Catalogs) {
  const locale = locales[language];
  // Une langue peut être incomplète. Chaque texte absent vient de l’anglais, avec ses propres pluriels.
  const sources = [...new Set<Language>([language, "en"])].flatMap(code => {
    const catalog = catalogs[code];
    return catalog ? [{ code, catalog, plurals: new Intl.PluralRules(locales[code]) }] : [];
  });
  const reported = new Set<string>();

  function render(key: string, args: Record<string, string | number> = {}): Part[] {
    const known = Object.hasOwn(schema, key);
    const warn = () => {
      const id = known ? key : "unknown";
      if (!reported.has(id)) console.warn(`i18n: ${language}/${id}`);
      reported.add(id);
    };
    const unavailable = () => {
      warn();
      return [sources.map(source => source.catalog["common.unavailable"]).find(Boolean) ?? "—"];
    };
    if (!known || !args || typeof args !== "object" || Array.isArray(args)) return unavailable();
    const fields = schema[key];
    if (Object.keys(fields).length !== Object.keys(args).length) return unavailable();
    for (const [name, type] of Object.entries(fields)) {
      if (!Object.hasOwn(args, name)) return unavailable();
      const v = args[name];
      if (type === "text" ? typeof v !== "string" : !Number.isFinite(v)) return unavailable();
      if ((type === "count" || type === "index") && (!Number.isSafeInteger(v) || Number(v) < 0)) return unavailable();
    }

    const counter = counterOf(fields);
    for (const { code, catalog, plurals } of sources) {
      const count = counter && Number(args[counter]);
      const template = count === undefined ? catalog[key]
        : catalog[`${key}_exact${count}`] || catalog[`${key}_${plurals.select(Number(count))}`] || catalog[key + "_other"];
      // Un texte à traduire n’est pas une anomalie. Un texte manquant en français ou en anglais en est une.
      if (typeof template !== "string" || !template.trim()) {
        if (code === "fr") warn();
        continue;
      }
      let invalid = false;
      const tokens = parts(template, name => {
        if (!Object.hasOwn(fields, name)) {
          invalid = true;
          return "";
        }
        const value = args[name];
        return typeof value === "number" ? value.toLocaleString(locale, { useGrouping: fields[name] !== "index" }) : value;
      });
      if (!invalid) return tokens;
      warn();
    }
    return unavailable();
  }

  return {
    /** Texte brut pour textContent, Option et attributs textuels. */
    t<K extends keyof S & string>(key: K, ...args: ParametersFor<S[K]>) {
      return render(key, args[0]).map(part => typeof part === "string" ? part : part.label).join("");
    },
    /** Le résolveur ne reçoit que les cibles explicites du catalogue, jamais les paramètres. */
    rich<K extends keyof S & string>(term: (id: string, label: string) => Node | null, key: K, ...args: ParametersFor<S[K]>) {
      const fragment = document.createDocumentFragment();
      for (const part of render(key, args[0])) {
        fragment.append(typeof part === "string" ? part : term(part.id, part.label) ?? part.label);
      }
      return fragment;
    },
  };
}
