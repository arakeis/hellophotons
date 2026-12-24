import { t } from "../i18n/session.ts";
/** Cette alerte n'intervient jamais dans l'état des actions ni la navigation. */
export function opticsWarningHtml(visible: boolean): string {
  return visible ? `<aside class="processing-warning" role="status">
    <strong>${t("steps.opticsWarning.checkTheSkyBackground")}</strong>
    <p>${t("steps.opticsWarning.theAnalysisDetectedUnusualBackgroundVariations")}</p>
  </aside>` : "";
}

export function savedOpticsWarning(history: readonly { step: number; params?: unknown }[], step: number): boolean {
  const latest = [...history].reverse().find(entry => entry.step === step);
  return !!latest?.params && typeof latest.params === "object"
    && (latest.params as Record<string, unknown>).backgroundWarning === true;
}
