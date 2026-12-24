/** Le premier retour de progression confirme que Rust a enregistré cette tâche. */
export class OpticsPreviewCancellation {
  stopping = false;
  #started = false;
  #finished = false;
  #request: Promise<boolean> | null = null;
  #cancel: () => Promise<boolean>;

  constructor(cancel: () => Promise<boolean>) {
    this.#cancel = cancel;
  }

  started(): void {
    this.#started = true;
    this.cancelIfRunning();
  }

  stop(): void {
    this.stopping = true;
    this.cancelIfRunning();
  }

  async finished(): Promise<void> {
    this.#finished = true;
    // Le prochain traitement attend aussi la réponse de cancel_step.
    await this.#request;
  }

  private cancelIfRunning(): void {
    if (this.#started && this.stopping && !this.#finished && !this.#request) {
      this.#request = this.#cancel().catch(() => false);
    }
  }
}
