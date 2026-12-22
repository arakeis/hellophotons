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
    return { level, title: "Fond estimé par GraXpert", sentence: "GraXpert choisit automatiquement les zones de ciel à mesurer." };
  }
  const flats = {
    none: "Aucun flat n’a été utilisé.",
    mixed: "Une partie des poses a été corrigée par flat.",
    all: "Toutes les poses ont été corrigées par flat.",
  };
  return {
    level,
    title: sky.degree === 1 ? "Pente détectée · vignettage possible" : "Vignettage possible",
    sentence: "Les quatre coins sont plus sombres avant correction." + (coverage ? " " + flats[coverage] : ""),
  };
}

export function correctionHint(division: boolean) {
  return division
    ? "Pour compenser une perte de lumière vers les bords."
    : "Pour retirer une lueur ajoutée par la Lune ou la pollution lumineuse.";
}

/** Seuls les résultats déjà calculés pour le même lissage sont comparables. */
export function cornerChart(gaps: CornerGaps | null, division: boolean, mono: boolean) {
  if (!gaps || gaps.before == null || (gaps.division == null && gaps.subtraction == null)) return "";
  const max = Math.max(gaps.before, gaps.division ?? 0, gaps.subtraction ?? 0);
  const row = (label: string, value: number | null, selected = false) => value == null ? "" :
    `<div class="corner-row${selected ? " selected" : ""}"><span>${label}</span>
      <span class="corner-track" aria-hidden="true"><i style="width:${max ? 100 * value / max : 0}%"></i></span>
      <span>${value.toFixed(1).replace(".", ",")} %</span></div>`;
  return `<section class="corner-chart" aria-label="Écart maximal dans les coins">
    <strong>Écart maximal dans les coins</strong>
    ${row("Avant", gaps.before)}
    ${row("Division", gaps.division, division)}
    ${row("Soustraction", gaps.subtraction, !division)}
    <small>Médiane ${mono ? "de l’image mono" : "du vert"} sur 128 × 128 px par coin, comparée à celle du champ. Cet écart mesure l’uniformité du fond.</small>
  </section>`;
}
