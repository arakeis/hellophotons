import { locales, type Language } from "../i18n/language.ts";
import { constellationArticles } from "./constellations.ts";
import { catalogArticles, parseArticle } from "./content.ts";

export function buildCatalogue(documents: Record<string, string>, language: Language) {
  const articles = Object.entries(documents).map(([path, text]) => parseArticle(path, text))
    .concat(constellationArticles(language))
    .sort((a, b) => a.title.localeCompare(b.title, locales[language]));
  const articlesById = new Map(articles.map(article => [article.id, article]));
  if (articlesById.size !== articles.length) throw new Error("Duplicate wiki article ID");
  return { articles, articlesById, articlesByCatalog: catalogArticles(articles) };
}
