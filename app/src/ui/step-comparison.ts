import { t } from "../i18n/session.ts";
interface ImageComparison {
  title: string;
  state: "todo" | "done" | "skipped";
  appliedAvailable: boolean;
  previewEngine: string | null;
  stretchCustom?: boolean;
  unavailable?: string;
}

export function comparisonPresentation(input: ImageComparison) {
  const preview = input.previewEngine ? t("steps.stepComparison.previewEngine", { engine: String(input.previewEngine) }) : null;
  const applied = input.state === "done" && input.appliedAvailable;
  const reason = input.unavailable ?? (!preview && !applied
    ? input.state === "todo" ? t("ui.window.availableAfterPreviewing")
      : input.state === "skipped" ? t("ui.app.stepSkipped") : t("steps.stepComparison.comparisonImageUnavailable")
    : "");
  const labels = reason ? null : typeof input.stretchCustom === "boolean"
    ? input.stretchCustom
      ? [t("steps.stepComparison.automaticStretch"), t("steps.stepComparison.customStretch")]
      : [t("steps.stepComparison.beforeStretch"), t("steps.stepComparison.automaticStretch")]
    : [t("steps.stepComparison.beforeStep", { step: String(input.title) }), preview ?? t("steps.stepComparison.afterStep", { step: String(input.title) })];
  return { labels, reason, badge: preview };
}
