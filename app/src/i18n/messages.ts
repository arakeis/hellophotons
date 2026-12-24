import { locales, type Language } from "./language.ts";

type Fields = Record<string, "text" | "number" | "count" | "index">;
export type Schema = Record<string, Fields>;
type Values<F extends Fields> = { [K in keyof F]: F[K] extends "text" ? string : number };
type ParametersFor<F extends Fields> = keyof F extends never ? [] : [Values<F>];
type Plural = { countBy: string; forms: Record<string, string> };
export type Catalog = Record<string, string | Plural>;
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

/** Contrôle complet des fichiers en test, y compris les variantes rarement affichées. */
export function checkCatalog(schema: Schema, catalog: Catalog) {
  for (const key of new Set([...Object.keys(schema), ...Object.keys(catalog)])) {
    const fail = () => { throw new Error(`Invalid translation: ${key}`); };
    if (!Object.hasOwn(schema, key) || !Object.hasOwn(catalog, key)) fail();
    const fields = schema[key];
    const message = catalog[key];
    const counters = Object.keys(fields).filter(name => fields[name] === "count");
    if (counters.length > 1) fail();
    const [counter] = counters;
    const forms = typeof message === "string" ? { other: message } : message.forms;
    if (typeof message === "string" ? !!counter : !counter || message.countBy !== counter) fail();
    if (!forms.other || (counter && !forms.one)) fail();
    for (const [variant, text] of Object.entries(forms)) {
      if (!/^(zero|one|two|few|many|other|=\d+)$/.test(variant) || typeof text !== "string" || !text.trim()) fail();
      const names = new Set<string>();
      const tokens = parts(text, name => {
        if (!Object.hasOwn(fields, name)) fail();
        names.add(name);
        return "";
      });
      if (tokens.some(token => typeof token === "string" && /[{}]|\[\[|\]\]/.test(token))) fail();
      for (const name of Object.keys(fields)) {
        if (!names.has(name) && !(name === counter && variant.startsWith("="))) fail();
      }
    }
  }
}

export function createTranslator<S extends Schema>(
  language: Language, schema: S, catalogs: Record<Language, Catalog>,
) {
  const locale = locales[language];
  const plurals = new Intl.PluralRules(locale);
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
      const fallback = catalogs[language]["common.unavailable"];
      return [typeof fallback === "string" && fallback ? fallback : "—"];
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

    let message = catalogs[language][key];
    let rules = plurals;
    if (!message) {
      warn();
      message = catalogs.fr[key];
      rules = new Intl.PluralRules(locales.fr);
    }
    if (!message) return unavailable();
    let template: string;
    if (typeof message === "string") template = message;
    else {
      const count = args[message.countBy];
      if (typeof count !== "number") return unavailable();
      template = message.forms["=" + count] ?? message.forms[rules.select(count)] ?? message.forms.other;
    }
    if (!template) return unavailable();
    let invalid = false;
    const tokens = parts(template, name => {
      if (!Object.hasOwn(fields, name)) {
        invalid = true;
        return "";
      }
      const value = args[name];
      return typeof value === "number" ? value.toLocaleString(locale, { useGrouping: fields[name] !== "index" }) : value;
    });
    return invalid ? unavailable() : tokens;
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
