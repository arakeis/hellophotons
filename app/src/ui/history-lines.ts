import { t } from "../i18n/session.ts";
import type { HistoryLine } from "../types";

/** Une ligne affichée : ses actions de la recette, dans l’ordre, et la position après la dernière. */
export interface HistoryGroup {
  entries: HistoryLine[];
  label: string;
  end: number;
}

/** Réunit l’étirement et la réduction du vert appliqués ensemble. La recette garde ses deux actions. */
export function groupHistory(lines: HistoryLine[]): HistoryGroup[] {
  const groups: HistoryGroup[] = [];
  lines.forEach((entry, i) => {
    const last = groups.at(-1);
    if (entry.params?.withStretch === true && last?.end === i && last.entries.length === 1 && last.entries[0].step === entry.step) {
      last.entries.push(entry);
      last.label += " " + t("steps.historyLines.greenReduced", { intensity: String(entry.params.intensity) });
      last.end = i + 1;
    } else groups.push({entries: [entry], label: entry.label, end: i + 1});
  });
  return groups;
}
