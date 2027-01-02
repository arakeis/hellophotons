import { sessionLanguage } from "../i18n/session.ts";
import { buildCatalogue } from "./manifest.ts";

const documents = sessionLanguage === "fr"
  ? {
      ...import.meta.glob<string>("../../wiki/**/*.md", { eager: true, import: "default", query: "?raw" }),
      ...import.meta.glob<string>("../../../docs/fiches/*.md", { eager: true, import: "default", query: "?raw" }),
    }
  : import.meta.glob<string>("../../wiki-en/**/*.md", { eager: true, import: "default", query: "?raw" });

// Les autres langues partent des fiches anglaises et remplacent celles qui sont traduites.
const translations = Object.fromEntries(Object.entries(
  import.meta.glob<string>(["../../wiki-*/**/*.md", "!../../wiki-en/**"], { eager: true, import: "default", query: "?raw" }),
).filter(([path]) => path.startsWith(`../../wiki-${sessionLanguage}/`)));

export const { articles, articlesById, articlesByCatalog } = buildCatalogue(documents, sessionLanguage, translations);
