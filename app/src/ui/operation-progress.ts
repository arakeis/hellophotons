/** Progression d’un calcul ; les retours d’un ancien calcul sont ignorés. */
export class OperationProgress {
  generation = 0;
  kind: "preview" | "apply" | null = null;
  value: number | null = null;

  start(kind: "preview" | "apply", determinate: boolean): number {
    this.kind = kind;
    this.value = determinate ? 0 : null;
    return ++this.generation;
  }

  report(value: number, generation = this.generation): void {
    if (!this.kind || generation !== this.generation || !Number.isFinite(value)) return;
    this.value = Math.max(this.value ?? 0, Math.min(1, Math.max(0, value)));
  }

  finish(generation = this.generation): void {
    if (generation !== this.generation) return;
    this.kind = null;
    this.value = null;
  }
}
