import { t } from "../i18n/session.ts";
import type { ButtonState } from "./action-button";

export function sameSettings(left: unknown, right: unknown): boolean {
  const serialize = (value: unknown) => JSON.stringify(value, (_key, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(Object.keys(item).sort().map(key => [key, item[key]]))
      : item,
  );
  return serialize(left) === serialize(right);
}

interface StepStatusInput {
  applied: boolean;
  skipped: boolean;
  pending: boolean;
  previewRequested: boolean;
  changed: boolean;
  running: boolean;
  cancellable: boolean;
  canModify: boolean;
  canSkip: boolean;
  state: ButtonState;
  label: string;
  engine: string;
  previewReady: boolean;
  inLoupe: boolean;
  exportPreview: boolean;
  condition: "normal" | "measuring" | "insufficient" | "missing" | "unavailable";
  previewWork: boolean;
  recorded: boolean;
  settings: string;
  historyLabel: string;
  recomputes: boolean;
}

export function stepStatus(input: StepStatusInput) {
  const hasDraft = input.changed || input.previewRequested;
  const right = input.running ? (input.canSkip ? "skip" : input.cancellable ? "cancel" : null)
    : input.applied && hasDraft && input.canModify ? "discard"
    : input.applied && input.canModify ? "modify"
    : input.canSkip ? "skip" : null;
  const engine = input.engine;
  const title = input.exportPreview ? t("steps.stepStatus.exportImagePreview")
    : input.running ? `${input.previewWork ? t("steps.stepStatus.calculatingPreview") : t("steps.stepStatus.applying")} · ${engine}`
    : input.skipped ? t("ui.app.stepSkipped")
    : input.condition === "missing" ? t("steps.stepStatus.engineUnavailable", { engine: String(engine) })
    : input.recorded ? t("steps.stepStatus.savedResult")
    : input.applied && !input.pending ? t("steps.stepStatus.appliedResult", { engine: String(engine) })
    : input.condition === "insufficient" ? t("steps.stepStatus.insufficientMeasurement", { engine: String(engine) })
    : input.condition === "measuring" ? t("steps.stepStatus.measuring", { engine: String(engine) })
    : input.condition === "unavailable" ? t("steps.stepStatus.stepUnavailable")
    : input.pending && input.previewReady ? t("steps.stepComparison.previewEngine", { engine: String(engine) })
    : input.pending ? `${input.applied ? t("steps.stepStatus.changedSettings") : t("steps.stepStatus.suggestedSettings")} · ${engine}`
    : t("steps.stepStatus.imageUnchanged");
  const detail = input.recorded ? input.historyLabel : [
    input.settings,
    input.pending && input.previewReady && input.inLoupe ? t("steps.stepStatus.previewInTheLoupe") : "",
  ].filter(Boolean).join(" · ");
  const message = !hasDraft || input.running ? ""
    : input.recomputes ? t("steps.stepStatus.aCopyOfTheCurrentVersion")
    : t("steps.stepStatus.unappliedSettingsTheNextStepUses");
  return {
    hasDraft,
    right,
    title,
    condition: input.condition,
    appliedResult: input.applied && !input.pending && !input.running && !input.recorded,
    detail,
    message,
    primary: {state: input.state, label: input.label},
    nextPrimary: (input.applied || input.skipped) && !hasDraft,
  };
}

export function appliedStarEngine(history: readonly {step: number; params?: Record<string, unknown> | null; action: string}[]): "sxt" | "starnet" | null {
  const engine = [...history].reverse().find(item => item.step === 8 && item.action === "applied")?.params?.engine;
  return engine === "sxt" || engine === "starnet" ? engine : null;
}
