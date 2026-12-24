import { t as wt } from "../i18n/session.ts";
import type { Category, ObjectImage, Section } from "./content.ts";

export { wt };

const categoryKeys = { Dictionnaire: "wiki.dictionary", Traitements: "wiki.processing", Objets: "wiki.objects", Parcours: "wiki.guides" } as const;
const kindKeys = { "galaxie": "wiki.galaxy", "nébuleuse": "wiki.nebula", "amas": "wiki.cluster" } as const;
export const categoryLabel = (category: Category) => wt(categoryKeys[category]);
export const kindLabel = (kind: ObjectImage["kind"]) => wt(kindKeys[kind]);
export const sectionLabel = (section: Section) => wt(`wiki.${section}`);
