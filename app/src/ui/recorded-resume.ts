import { escapeHtml, t } from "../i18n/session.ts";
import type { HistoryLine } from "../types";

export function hasFollowingResults(history: readonly HistoryLine[], step: number): boolean {
  const index = history.map(entry => entry.step).lastIndexOf(step);
  return index >= 0 && history.slice(index + 1).some(entry => entry.action === "applied" && entry.step !== 1 && entry.step !== 10);
}

export type ResumeChoice = "variant" | "resume" | "cancel";
export function resumeChoice(value: string): ResumeChoice {
  return value === "variant" || value === "resume" ? value : "cancel";
}

export function askRecordedResume(names: string[]): Promise<ResumeChoice> {
  const dialog = document.createElement("dialog");
  dialog.className = "recorded-resume-dialog";
  dialog.innerHTML = `<form method="dialog"><h2>${t("ui.review.title")}</h2>
    <p>${t("ui.review.warning")}</p><ul>${names.map(name => `<li>${escapeHtml(name)}</li>`).join("")}</ul>
    <div class="recorded-resume-choices">
      <button value="variant"><strong>${t("ui.review.variant")}</strong><small>${t("ui.review.variantHint")}</small></button>
      <button value="resume" class="resume"><strong>${t("ui.review.resume")}</strong><small>${t("ui.review.resumeHint")}</small></button>
    </div><div class="draft-actions"><button class="btn ghost" value="cancel" autofocus>${t("ui.window.cancel")}</button></div></form>`;
  document.body.append(dialog);
  return new Promise(resolve => {
    dialog.addEventListener("close", () => {
      const choice = resumeChoice(dialog.returnValue);
      dialog.remove();
      resolve(choice);
    }, {once: true});
    dialog.showModal();
  });
}
