export type DraftDecision = "apply" | "continue" | "cancel";
export const DRAFT_PREFERENCE = "hp.drafts.continueWithoutAsking";
/** La fermeture par Échap équivaut à rester sur l’étape. */
export function draftDecision(value: string): DraftDecision {
  return value === "apply" || value === "continue" ? value : "cancel";
}
export function askDraftNavigation(canApply: boolean): Promise<DraftDecision> {
  if (localStorage.getItem(DRAFT_PREFERENCE) === "true") return Promise.resolve("continue");
  const dialog = document.createElement("dialog");
  dialog.className = "draft-dialog";
  dialog.innerHTML = `<form method="dialog"><h2>Réglages non appliqués</h2>
    <p>La suite utilisera le dernier résultat appliqué. Ton brouillon et les aperçus calculés restent disponibles pendant cette session.</p>
    <label><input type="checkbox" name="remember"> Toujours continuer sans appliquer ni demander</label>
    <div class="draft-actions"><button class="btn ghost" value="cancel">Rester ici</button>
    <button class="btn ghost" value="continue">Continuer sans les appliquer</button>
    <button class="btn" value="apply" ${canApply ? "" : "disabled"}>Appliquer ces réglages</button></div></form>`;
  document.body.append(dialog);
  return new Promise(resolve => {
    dialog.addEventListener("close", () => {
      const choice = draftDecision(dialog.returnValue);
      if (choice === "continue" && dialog.querySelector<HTMLInputElement>("[name=remember]")?.checked) localStorage.setItem(DRAFT_PREFERENCE,"true");
      dialog.remove(); resolve(choice);
    }, {once:true});
    dialog.showModal();
  });
}
