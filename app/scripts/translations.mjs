// Contrôle et avancement des traductions. Utilisé par `npm run translations` et par les tests.
// Une traduction peut être incomplète. Ce qui est traduit doit garder les clés, les paramètres,
// les liens, les formules et les balises de l’anglais.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import katex from "katex";
import { parse } from "yaml";
import { schema } from "../src/i18n/index.ts";
import { languages } from "../src/i18n/language.ts";
import { catalogEntry, checkCatalog } from "../src/i18n/messages.ts";
import { termId, termPattern, translateArticle } from "../src/wiki/content.ts";
import { constellationSchema } from "../src/wiki/constellation-text.ts";

const app = fileURLToPath(new URL("..", import.meta.url));
/** Identifiants du programme dans les expériences Σ. */
const fixedFields = ["mode", "a", "b"];

const read = path => readFileSync(path, "utf8");
const json = path => parse(read(path), { schema: "json", uniqueKeys: true });
const files = (directory, extension) => existsSync(directory)
  ? readdirSync(directory, { recursive: true }).map(file => String(file).replaceAll("\\", "/")).filter(file => file.endsWith(extension)).sort() : [];
const sorted = values => [...values].sort().join("\n");
const tags = text => sorted([...text.matchAll(/<\/?[a-z][^>]*>/gi)].map(match => match[0].toLowerCase()));

function assertTags(key, source, translated) {
  if (tags(source) !== tags(translated)) throw new Error(`${key} · HTML tags differ from English`);
}

function flatCatalog(rules, english, translated, language) {
  for (const [key, text] of Object.entries(translated)) {
    const entry = catalogEntry(rules, key);
    const source = english[key] ?? (entry && english[entry.key + "_other"]);
    if (source === undefined) throw new Error(`${key} · unknown key`);
    if (entry?.form && !entry.form.startsWith("exact") && entry.form !== "other"
      && !new Intl.PluralRules(language).resolvedOptions().pluralCategories.includes(entry.form)) {
      throw new Error(`${key} · plural form not used in ${language}`);
    }
    if (typeof text === "string" && text.trim()) assertTags(key, source, text);
  }
  checkCatalog(rules, translated, english);
}

/** Objets et listes des expériences Σ et du ciel en relief : même structure que l’anglais. */
function structured(path, english, translated) {
  if (typeof english === "string") {
    if (typeof translated !== "string") throw new Error(`${path} · not a text`);
    if (translated.trim()) assertTags(path, english, translated);
  } else if (english && typeof english === "object") {
    if (!translated || typeof translated !== "object" || Array.isArray(english) !== Array.isArray(translated)) throw new Error(`${path} · structure differs from English`);
    if (Array.isArray(english) && translated.length > english.length) throw new Error(`${path} · extra items`);
    for (const [key, value] of Object.entries(translated)) {
      if (!Object.hasOwn(english, key)) throw new Error(`${path}.${key} · unknown key`);
      if (fixedFields.includes(key) && value !== english[key]) throw new Error(`${path}.${key} · must stay “${english[key]}”`);
      structured(`${path}.${key}`, english[key], value);
    }
  } else if (english !== translated) throw new Error(`${path} · must stay ${english}`);
}

/** Sépare le texte courant et les blocs entre ``` ou ~~~. */
function blocks(text) {
  const prose = [], fenced = [];
  let fence = "";
  for (const line of text.split("\n")) {
    const marker = line.match(/^ {0,3}(`{3,}|~{3,})(.*)$/);
    if (fence) {
      if (marker && marker[1].startsWith(fence) && !marker[2].trim()) fence = "";
      else fenced.at(-1).text += line + "\n";
    } else if (marker) {
      fence = marker[1];
      fenced.push({ kind: marker[2].trim(), text: "" });
    } else prose.push(line);
  }
  return { prose: prose.join("\n").replace(/(`+)[^`]+?\1/g, ""), fenced };
}

/** Formules hors extraits de code. Un `$` de programme n’en est pas une. */
function formulas(text) {
  const { prose, fenced } = blocks(text);
  return [...fenced.filter(block => block.kind === "math").map(block => block.text),
    ...[...prose.matchAll(/\$([^$\n]+)\$/g)].map(match => match[1])];
}
/** Les mots et les séparateurs décimaux d’une formule se traduisent, pas ses commandes. */
const commands = text => sorted(formulas(text).flatMap(formula => formula.match(/\\[a-zA-Z]+/g) ?? []));

export function checkMarkdown(english, translated) {
  const compare = (what, values) => {
    if (sorted(values(english)) !== sorted(values(translated))) throw new Error(`${what} differ from English`);
  };
  compare("links [[…|id]]", text => [...text.matchAll(termPattern)].map(match => termId(match[1], match[2])));
  compare("addresses", text => [...text.matchAll(/\]\(([^ )]+)\)/g)].map(match => match[1]));
  compare("code fences", text => blocks(text).fenced.map(block => block.kind));
  compare("HTML tags", text => [tags(blocks(text).prose)]);
  compare("separators ---", text => text.match(/^---$/gm) ?? []);
  if (formulas(english).length !== formulas(translated).length) throw new Error("number of formulas differs from English");
  if (commands(english) !== commands(translated)) throw new Error("formula commands differ from English");
  for (const formula of formulas(translated)) katex.renderToString(formula, { throwOnError: true, strict: "ignore" });
}

const header = raw => parse(raw.match(/^---\r?\n([\s\S]*?)\r?\n---/)?.[1] ?? "") ?? {};
const fixedHeader = data => JSON.stringify([data.rubrique, data.catalogue, data.abreviation,
  Object.entries(data.image ?? {}).filter(([key]) => !["constellation", "distance", "telescope", "license"].includes(key))]);

export function checkArticle(path, english, translated) {
  translateArticle(path, english, translated);
  if (fixedHeader(header(english)) !== fixedHeader(header(translated))) {
    throw new Error("header: only titre, resume, mots and the image constellation, distance, telescope and license can be translated");
  }
  checkMarkdown(english, translated);
}

/** Textes traduits et total, un pluriel comptant pour un seul texte. */
function progress(rules, english, translated, language) {
  const plurals = new Intl.PluralRules(language);
  const keys = new Set(Object.keys(english).map(entry => catalogEntry(rules, entry)).filter(Boolean)
    .filter(entry => !entry.form?.startsWith("exact")).map(entry => entry.key));
  const filled = entry => !!translated[entry]?.trim();
  const needed = [...new Set([...Array(201).keys()].map(count => plurals.select(count)))];
  const done = [...keys].filter(key => filled(key) || filled(key + "_other") || needed.every(form => filled(`${key}_${form}`)));
  return { done: done.length, total: keys.size };
}

/** Langues présentes dans les dossiers, déclarées ou non. Le français et l’anglais sont la référence. */
export function translatedLanguages(root = app) {
  const names = [
    ...readdirSync(join(root, "src/i18n"), { withFileTypes: true }).filter(item => item.isDirectory()).map(item => item.name),
    ...readdirSync(root).flatMap(name => name.match(/^wiki-(.+)$/)?.[1] ?? []),
    ...readdirSync(join(root, "src/wiki/science"), { withFileTypes: true }).filter(item => item.isDirectory() && item.name !== "assets").map(item => item.name),
    ...files(join(root, "src/wiki/relief"), ".json").map(name => name.slice(0, -5)),
  ];
  return [...new Set(names)].filter(name => name !== "fr" && name !== "en").sort();
}

/** `reference` reste celle du projet, même pour contrôler un dossier d’essai. */
export function inspect(language, root = app, reference = app) {
  const errors = [], domains = [];
  const at = (base, file) => join(base, file);
  const attempt = (file, check) => {
    try { check(); } catch (error) { errors.push(`${file} · ${error.message}`); }
  };
  try {
    if (new Intl.Locale(language).toString() !== language) throw new Error();
  } catch { errors.push(`${language} · not a standard language code, for example “es” or “pt-BR”`); return { language, errors, domains }; }

  const interfaceFiles = files(at(reference, "src/i18n/en"), ".json");
  const own = files(at(root, `src/i18n/${language}`), "");
  for (const file of own.filter(file => !interfaceFiles.includes(file))) errors.push(`src/i18n/${language}/${file} · unknown file`);
  for (const file of interfaceFiles) {
    const english = json(at(reference, `src/i18n/en/${file}`)), path = `src/i18n/${language}/${file}`;
    let translated = {};
    if (own.includes(file)) attempt(path, () => {
      const content = json(at(root, path));
      flatCatalog(schema, english, content, language);
      translated = content;
    });
    domains.push({ group: "interface", name: file.slice(0, -5), ...progress(schema, english, translated, language) });
  }

  const wiki = `wiki-${language}`, articles = files(at(reference, "wiki-en"), ".md");
  let done = 0;
  for (const file of files(at(root, wiki), ".md")) attempt(`${wiki}/${file}`, () => {
    if (!articles.includes(file)) throw new Error("unknown article");
    checkArticle(file, read(at(reference, "wiki-en/" + file)), read(at(root, `${wiki}/${file}`)));
    done++;
  });
  domains.push({ group: "wiki", name: "articles", done, total: articles.length });
  for (const file of files(at(root, wiki), ".json")) attempt(`${wiki}/${file}`, () => {
    const translated = json(at(root, `${wiki}/${file}`)), english = json(at(reference, "wiki-en/" + file));
    if (file === "constellation-text.json") flatCatalog(constellationSchema, english, translated, language);
    else structured(file, english, translated);
  });

  const science = `src/wiki/science/${language}`;
  for (const file of files(at(root, science), "")) attempt(`${science}/${file}`, () => {
    const english = at(reference, `src/wiki/science/en/${file}`);
    if (!existsSync(english)) throw new Error("unknown file");
    const translated = at(root, `${science}/${file}`);
    if (file.endsWith(".json")) structured(file, json(english), json(translated));
    else checkMarkdown(read(english), read(translated));
  });
  const relief = `src/wiki/relief/${language}.json`;
  if (existsSync(at(root, relief))) attempt(relief, () => structured("relief", json(at(reference, "src/wiki/relief/en.json")), json(at(root, relief))));
  return { language, errors, domains };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = translatedLanguages();
  if (!found.length) console.log("French and English are complete. No other translation yet.");
  let failed = false;
  for (const language of found) {
    const { errors, domains } = inspect(language);
    const shown = domains.filter(item => item.group === "interface");
    const done = shown.reduce((sum, item) => sum + item.done, 0), total = shown.reduce((sum, item) => sum + item.total, 0);
    const state = !Object.hasOwn(languages, language) ? "not declared in language.ts"
      : languages[language].published ? "published" : "not published";
    console.log(`\n${language} · interface ${Math.floor(100 * done / total)} % · ${state}`);
    for (const item of domains) console.log(`  ${item.name.padEnd(10)} ${String(item.done).padStart(5)} / ${item.total}`);
    for (const error of errors) console.error("  ✖ " + error);
    failed ||= errors.length > 0;
  }
  if (failed) process.exitCode = 1;
}
