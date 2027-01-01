import { escapeHtml, t } from "../../i18n/session.ts";
import { stepArticles } from "../content.ts";

/** Articles principaux, dans l’ordre du parcours. Les clés servent aussi à charger les expériences. */
export const scienceArticles = {
  calibration: "calibration",
  empilement: "empilement",
  drizzle: "drizzle",
  gradient: stepArticles[3]!,
  couleurs: stepArticles[4]!,
  deconvolution: stepArticles[5]!,
  debruitage: stepArticles[6]!,
  etirement: stepArticles[7]!,
  etoiles: stepArticles[8]!,
  finition: stepArticles[9]!,
} as const;
export type ScienceTopic = keyof typeof scienceArticles;
export const scienceTopics = Object.keys(scienceArticles) as ScienceTopic[];

const related = new Map<string, ScienceTopic>([
  ...scienceTopics.map((topic) => [scienceArticles[topic], topic] as const),
  ["dark", "calibration"],
  ["dark-flat", "calibration"],
  ["flat", "calibration"],
  ["gradient", "gradient"],
  ["balance-blancs", "couleurs"],
  ["fwhm", "deconvolution"],
  ["reduire-le-bruit", "debruitage"],
  ["ghs", "etirement"],
  ["etirement", "etirement"],
  ["saturation", "finition"],
]);

export const scienceFor = (article?: string) => (article ? related.get(article) : undefined);
export const scienceTitle = (topic: ScienceTopic) => t(`wiki.science.${topic}`);

export function scienceButton(topic?: ScienceTopic) {
  if (!topic) return "";
  const label = escapeHtml(t("wiki.science.open", { topic: scienceTitle(topic) }));
  return `<button type="button" class="science-open" data-science="${topic}" aria-haspopup="dialog"
    aria-label="${label}" title="${label}"><span aria-hidden="true">Σ</span></button>`;
}
