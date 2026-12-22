import { catalogArticles, parseArticle } from "./content";
import { constellations } from "./constellations";

const documents = {
  ...import.meta.glob<string>("../../wiki/**/*.md", { eager: true, import: "default", query: "?raw" }),
  ...import.meta.glob<string>("../../../docs/fiches/*.md", { eager: true, import: "default", query: "?raw" }),
};

export const articles = Object.entries(documents)
  .map(([path, raw]) => parseArticle(path, raw))
  .concat(constellations)
  .sort((a, b) => a.title.localeCompare(b.title, "fr"));

export const articlesById = new Map(articles.map(article => [article.id, article]));
export const articlesByCatalog = catalogArticles(articles);
