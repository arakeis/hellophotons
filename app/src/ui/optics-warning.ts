/** Cette alerte n'intervient jamais dans l'état des actions ni la navigation. */
export function opticsWarningHtml(visible: boolean): string {
  return visible ? `<aside class="processing-warning" role="status">
    <strong>Fond du ciel à vérifier</strong>
    <p>L’analyse signale des variations inhabituelles du fond. Des plaques ou des raccords peuvent subsister. Compare l’avant / après ; tu peux appliquer le résultat et continuer.</p>
  </aside>` : "";
}

export function savedOpticsWarning(history: readonly { step: number; params?: unknown }[], step: number): boolean {
  const latest = [...history].reverse().find(entry => entry.step === step);
  return !!latest?.params && typeof latest.params === "object"
    && (latest.params as Record<string, unknown>).backgroundWarning === true;
}
