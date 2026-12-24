import { sessionLanguage } from "../i18n/session.ts";
import { buildCatalogue } from "./manifest.ts";

const documents = sessionLanguage === "en"
  ? import.meta.glob<string>("../../wiki-en/**/*.md", { eager: true, import: "default", query: "?raw" })
  : {
      ...import.meta.glob<string>("../../wiki/**/*.md", { eager: true, import: "default", query: "?raw" }),
      ...import.meta.glob<string>("../../../docs/fiches/*.md", { eager: true, import: "default", query: "?raw" }),
    };

export const { articles, articlesById, articlesByCatalog } = buildCatalogue(documents, sessionLanguage);
