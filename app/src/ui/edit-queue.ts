/**
 * Envoie les réglages un par un, dans l’ordre.
 * Un essai (`passing`) que le suivant remplace n’est jamais calculé : le curseur reste fluide.
 */
export class EditQueue<T> {
  #waiting: { edit: T; passing: boolean }[] = [];
  #running: Promise<void> | null = null;
  #run: (edit: T, last: () => boolean) => Promise<void>;

  constructor(run: (edit: T, last: () => boolean) => Promise<void>) {
    this.#run = run;
  }

  push(edit: T, passing = false): void {
    if (this.#waiting.at(-1)?.passing) this.#waiting.pop();
    this.#waiting.push({ edit, passing });
    this.#running ??= this.#drain();
  }

  /** Attend que tous les réglages demandés soient pris en compte. */
  async idle(): Promise<void> {
    while (this.#running) await this.#running;
  }

  async #drain(): Promise<void> {
    try {
      for (let next = this.#waiting.shift(); next; next = this.#waiting.shift()) {
        await this.#run(next.edit, () => !this.#waiting.length);
      }
    } finally {
      this.#running = null;
    }
  }
}
