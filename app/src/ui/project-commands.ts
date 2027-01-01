/** Attendre uniquement à la demande. Relire l’état après les suites asynchrones
 * du calcul (historique, bilan d’empilement, passage à l’étape suivante). */
export async function whenIdle(working: () => boolean): Promise<void> {
  while (working()) await new Promise(resolve => setTimeout(resolve, 40));
}

/** Une rafale de raccourcis pendant un calcul ne doit produire qu’une écriture. */
export class SaveRequests {
  private pending?: Promise<boolean>;
  private asNew = false;
  private working: () => boolean;
  private write: (asNew: boolean) => Promise<boolean>;
  private notify: () => void;

  constructor(working: () => boolean, write: (asNew: boolean) => Promise<boolean>, notify: () => void) {
    this.working = working;
    this.write = write;
    this.notify = notify;
  }

  request(asNew = false): Promise<boolean> {
    this.asNew ||= asNew;
    if (!this.pending) {
      if (this.working()) this.notify();
      this.pending = whenIdle(this.working).then(() => this.write(this.asNew)).finally(() => {
        this.asNew = false;
        this.pending = undefined;
      });
    }
    return this.pending;
  }

  get current(): Promise<boolean> | undefined {
    return this.pending;
  }
}

export async function confirmChanges(
  choose: () => Promise<string>, save: () => Promise<boolean>,
): Promise<boolean> {
  const decision = await choose();
  return decision === "discard" || (decision === "save" && await save());
}

/** Une finition ou une série planétaire ouverte garde la main : elle arrête son
 * calcul ou demande confirmation avant que la fenêtre puisse se fermer. */
export function dismissPlanetary(): boolean {
  const dialog = document.querySelector(".pf-dialog[open], .ps-dialog[open]");
  dialog?.dispatchEvent(new Event("cancel", { cancelable: true }));
  return !!dialog;
}

/** Bloquer immédiatement la fermeture native, puis détruire la fenêtre une seule
 * fois, après les confirmations et la fin effective des écritures. */
export function guardClose(
  canQuit: () => Promise<boolean>, destroy: () => Promise<void>, report: (error: unknown) => void,
) {
  let closing = false;
  return async (event?: { preventDefault(): void }) => {
    event?.preventDefault();
    if (closing) return;
    closing = true;
    try {
      if (await canQuit()) {
        await destroy();
        return;
      }
    } catch (error) {
      report(error);
    }
    closing = false;
  };
}
