import type { StepView } from "../types";

/** Ignore les étapes déjà traitées, passées ou indisponibles dans cette version. */
export const stepOrder = (number: number): number => number === 12 ? 2.25 : number === 11 ? 2.5 : number;
export const stepNumber = (number: number): string => number === 12 ? "2 bis" : number === 11 ? "2 ter" : String(number);

export function nextPendingStep(steps: readonly StepView[], after = 0): StepView | undefined {
  return [...steps].sort((a, b) => stepOrder(a.number) - stepOrder(b.number))
    .find((step) => stepOrder(step.number) > stepOrder(after) && step.state === "todo" && step.advice.level !== "unavailable");
}

/** Les traitements restent visibles ; seules l’identification et les étapes passées avancent seules. */
export function completedTransition(steps: readonly StepView[], number: number) {
  const completed = steps.find(step => step.number === number);
  const next = nextPendingStep(steps, number);
  return completed && completed.state !== "todo" && next
    ? { completed, next, automatic: completed.state === "skipped" || number === 1 }
    : null;
}
