import { displayPercent, t, escapeHtml } from "../i18n/session.ts";
import type { Origin } from "./stack-model";
import type { GradientView } from "./gradient-form";

type Coverage = Origin["flatCoverage"];
type Analysis = Pick<GradientView["analysis"], "possibleVignetting" | "degree">;
export type CornerGaps = Record<"before" | "division" | "subtraction", number | null>;

export function suggestDivision(coverage: Coverage, sky?: Analysis): boolean {
  return coverage === "none" && sky?.possibleVignetting === true;
}

export function graxpertAdvice(coverage: Coverage, sky?: Analysis) {
  const level = "available" as const;
  if (!sky?.possibleVignetting) {
    return { level, title: t("steps.graxpertGradient.backgroundEstimatedByGraxpert"), sentence: t("steps.graxpertGradient.graxpertAutomaticallySelectsAreasOfSky") };
  }
  const flats = {
    none: t("steps.graxpertGradient.noFlatsWereUsed"),
    mixed: t("steps.graxpertGradient.someExposuresWereFlatFieldCorrected"),
    all: t("steps.graxpertGradient.allExposuresWereFlatFieldCorrected"),
  };
  return {
    level,
    title: sky.degree === 1 ? t("steps.graxpertGradient.linearGradientDetectedPossibleVignetting") : t("steps.graxpertGradient.possibleVignetting"),
    sentence: t("steps.graxpertGradient.allFourCornersAreDarkerBefore") + (coverage ? " " + flats[coverage] : ""),
  };
}

export function correctionHint(division: boolean) {
  return division
    ? t("steps.graxpertGradient.compensateForLightFalloffTowardsThe")
    : t("steps.graxpertGradient.removeGlowFromMoonlightOrLight");
}

/** Seuls les résultats déjà calculés pour le même lissage sont comparables. */
export function cornerChart(gaps: CornerGaps | null, division: boolean, mono: boolean) {
  if (!gaps || gaps.before == null || (gaps.division == null && gaps.subtraction == null)) return "";
  const max = Math.max(gaps.before, gaps.division ?? 0, gaps.subtraction ?? 0);
  const row = (label: string, value: number | null, selected = false) => value == null ? "" :
    `<div class="corner-row${selected ? " selected" : ""}"><span>${label}</span>
      <span class="corner-track" aria-hidden="true"><i style="width:${max ? 100 * value / max : 0}%"></i></span>
      <span>${displayPercent(value, 1)}</span></div>`;
  return `<section class="corner-chart" aria-label="${t("steps.graxpertGradient.maximumDifferenceInTheCorners")}">
    <strong>${t("steps.graxpertGradient.maximumDifferenceInTheCorners")}</strong>
    ${row(t("steps.comparison.before"), gaps.before)}
    ${row(t("steps.graxpertGradient.division"), gaps.division, division)}
    ${row(t("steps.graxpertGradient.subtraction"), gaps.subtraction, !division)}
    <small>${escapeHtml(t("steps.graxpertGradient.theMedianInEachPxCorner", { measurement: String(mono ? t("steps.graxpertGradient.ofTheMonochromeImage") : t("steps.graxpertGradient.ofTheGreenChannel")) }))}</small>
  </section>`;
}
