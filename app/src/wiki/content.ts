import { parse } from "yaml";

export const categories = ["Dictionnaire", "Traitements", "Objets", "Parcours"] as const;
export type Category = typeof categories[number];
export const sectionNames = { idea: "L’idée", maths: "Les maths", exercise: "Exercice" };
export type Section = keyof typeof sectionNames;

export const stepArticles: Readonly<Partial<Record<number, string>>> = {
  1: "02-reconnaitre-le-type-d-image",
  2: "05-recadrer-bords-abimes",
  3: "06-retirer-le-gradient",
  4: "07-equilibrer-couleurs",
  5: "nettete",
  6: "10-reduire-le-bruit",
  7: "03-etirement-ghs",
  8: "separer-les-etoiles",
  9: "08-sublimer-objet",
  10: "04-de-32-bits-a-8-bits",
  11: "corriger-les-aberrations",
  12: "retirer-les-poussieres",
};

export interface ObjectImage {
  file: string;
  catalog: string;
  kind: "galaxie" | "nébuleuse" | "amas";
  constellation: string;
  distance: string;
  dec: string;
  sky: "nord" | "sud" | "les deux";
  telescope: string;
  agency: "NASA" | "ESA";
  credit: string;
  license: string;
  licenseUrl: string;
  source: string;
}

export interface Article {
  id: string;
  category: Category;
  title: string;
  summary: string;
  related: string[];
  abbreviation?: string;
  catalog?: string;
  image?: ObjectImage;
  sections: Partial<Record<Section, string>>;
}

export const termPattern = /\[\[([^\]|\n]+)(?:\|([a-z0-9-]+))?\]\]/g;

export function plainText(text: string): string {
  return text.replace(termPattern, "$1");
}

export function normalize(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").replace(/’/g, "'").toLowerCase();
}

export function termId(label: string, id?: string): string {
  return id ?? normalize(label).replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
}

export function catalogKey(name: string): string {
  return normalize(name).replace(/[^a-z0-9]+/g, "");
}

export function catalogArticles(articles: readonly Article[]): Map<string, Article> {
  const index = new Map<string, Article>();
  for (const article of articles) {
    const designations = article.catalog ?? article.image?.catalog;
    for (const name of designations?.split("·") ?? []) {
      const key = catalogKey(name);
      if (!key) continue;
      if (index.has(key) && index.get(key) !== article) throw new Error(`Duplicate catalogue designation: ${name}`);
      index.set(key, article);
    }
  }
  return index;
}

export function parseArticle(path: string, raw: string): Article {
  const match = raw.match(/^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)([\s\S]*)$/);
  const id = path.split("/").at(-1)!.replace(/\.md$/, "");
  if (!match) throw new Error(`Mini-wiki : en-tête absent dans ${path}`);
  const { rubrique, titre, resume, mots = [], abreviation, catalogue, image } = parse(match[1]);
  if (!categories.includes(rubrique) || typeof titre !== "string" || !titre.trim()
      || typeof resume !== "string" || !resume.trim() || Array.from(resume).length >= 200
      || !Array.isArray(mots) || mots.some(word => typeof word !== "string")
      || (catalogue !== undefined && typeof catalogue !== "string")
      || (image != null && [image.source, image.licenseUrl].some(url => typeof url !== "string" || !url.startsWith("https://")))) {
    throw new Error(`Mini-wiki : en-tête invalide dans ${path}`);
  }
  const sections: Article["sections"] = { idea: "" };
  let section: Section = "idea";
  const body = match[2].trim().replace(/^# [^\n]+\n?/, "");
  let fence = "";
  for (const line of body.split("\n")) {
    const marker = line.match(/^ {0,3}(`{3,}|~{3,})/)?.[1];
    if (marker && !fence) fence = marker;
    else if (marker && marker.startsWith(fence) && line.trim() === marker) fence = "";
    const heading = !fence && line.match(/^## (L['’]idée|Les maths|Exercice|The idea|The maths|Exercise)\s*$/);
    if (heading) {
      section = ["Les maths", "The maths"].includes(heading[1]) ? "maths" : ["Exercice", "Exercise"].includes(heading[1]) ? "exercise" : "idea";
      sections[section] ??= "";
    } else {
      const content = /^## /.test(line) && !fence ? "#" + line : line;
      sections[section] += content + "\n";
    }
  }
  return { id, category: rubrique, title: titre, summary: resume, related: mots, abbreviation: abreviation, catalog: catalogue, image, sections };
}

export function searchArticles(articles: readonly Article[], query: string, category?: Category): Article[] {
  const words = normalize(query).trim().split(/\s+/).filter(Boolean);
  const designation = catalogKey(query);
  return articles.filter(article => {
    if (category && article.category !== category) return false;
    const text = normalize(plainText([article.title, article.summary, article.abbreviation, article.catalog, article.image?.catalog, ...article.related].join(" ")));
    return words.every(word => text.includes(word)) || (!!designation && (article.catalog ?? article.image?.catalog ?? "")
      .split("·").some(name => catalogKey(name) === designation));
  });
}
