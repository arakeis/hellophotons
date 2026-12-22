export interface BlurOptions {
  preserveBackground: boolean;
  protectBorders: boolean;
  overlap: number;
  automaticPsf: boolean;
  psfDiameter: number;
}
export const DEFAULT_BLUR_OPTIONS: Readonly<BlurOptions> = Object.freeze({
  preserveBackground: true, protectBorders: true, overlap: 50, automaticPsf: true, psfDiameter: 3,
});
export function blurOptions(value: unknown): BlurOptions {
  const v = value && typeof value === "object" ? value as Record<string, unknown> : {};
  const bool = (key: keyof BlurOptions) => typeof v[key] === "boolean" ? v[key] as boolean : DEFAULT_BLUR_OPTIONS[key] as boolean;
  return { preserveBackground: bool("preserveBackground"), protectBorders: bool("protectBorders"), automaticPsf: bool("automaticPsf"),
    overlap: typeof v.overlap === "number" && Number.isFinite(v.overlap) ? Math.round(Math.max(0, Math.min(50,v.overlap))) : 50,
    psfDiameter: typeof v.psfDiameter === "number" && Number.isFinite(v.psfDiameter) ? Math.max(.1,Math.min(8,v.psfDiameter)) : 3 };
}
export function opticsOptionsHtml(options: BlurOptions, sharpen: boolean, running: boolean): string {
  const d = running ? "disabled" : "";
  return `<div class="adv">
    <label class="chk"><input type="checkbox" data-optics-param="preserveBackground" ${options.preserveBackground ? "checked" : ""} ${d}>Préserver le fond du ciel</label>
    <small>${options.preserveBackground ? "Correction automatique des décalages du fond activée." : "Résultat du moteur sans correction supplémentaire du fond."} L’alerte reste active dans les deux cas.</small>
    <label class="chk"><input type="checkbox" data-optics-param="protectBorders" ${options.protectBorders ? "checked" : ""} ${d}>Protéger les bords</label>
    <label for="bxt-overlap">Recouvrement des tuiles <output>${options.overlap} %</output></label>
    <input id="bxt-overlap" type="range" min="0" max="50" value="${options.overlap}" data-optics-param="overlap" ${d}>
    ${sharpen ? `<label class="chk"><input type="checkbox" data-optics-param="automaticPsf" ${options.automaticPsf ? "checked" : ""} ${d}>Estimer automatiquement le flou</label>
    <label for="bxt-psf">Largeur des étoiles (FWHM), en pixels</label>
    <input id="bxt-psf" type="number" min="0.1" max="8" step="0.1" value="${options.psfDiameter}" data-optics-param="psfDiameter" ${running || options.automaticPsf ? "disabled" : ""}>` : ""}
  </div>`;
}
