import { locales, type Language } from "../i18n/language.ts";
import { constellationArticles } from "./constellations.ts";
import { catalogArticles, parseArticle, translateArticle, type Article } from "./content.ts";

/** `objets/m42.md`, quel que soit le dossier de langue. */
const relative = (path: string) => path.split("/").slice(-2).join("/");

/**
 * `documents` contient toutes les fiches, en français ou en anglais.
 * `translations` remplace une à une les fiches anglaises déjà traduites.
 */
export function buildCatalogue(documents: Record<string, string>, language: Language, translations: Record<string, string> = {}) {
  const translated = new Map(Object.entries(translations).map(([path, text]) => [relative(path), text]));
  const complete = language === "fr" || language === "en";
  function article(path: string, text: string): Article {
    if (complete) return parseArticle(path, text);
    const local = translated.get(relative(path));
    try {
      if (local) return translateArticle(path, text, local);
    } catch (error) {
      console.warn(error);
    }
    return { ...parseArticle(path, text), untranslated: true };
  }
  const articles = Object.entries(documents).map(([path, text]) => article(path, text))
    .concat(constellationArticles(language))
    .sort((a, b) => a.title.localeCompare(b.title, locales[language]));
  const articlesById = new Map(articles.map(article => [article.id, article]));
  if (articlesById.size !== articles.length) throw new Error("Duplicate wiki article ID");
  return { articles, articlesById, articlesByCatalog: catalogArticles(articles) };
}
