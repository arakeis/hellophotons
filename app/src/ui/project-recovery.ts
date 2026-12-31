import type { ProjectView } from "../types.ts";

interface Work {
  starsAmount: number;
  starsSize: number;
  starsV2?: unknown;
  export?: unknown;
  stackOrigin?: unknown;
  drafts?: unknown[];
}

/** La vue accompagne une sauvegarde, mais la consulter ne modifie pas le projet. */
export function workState(project: ProjectView, view: Work): string {
  return JSON.stringify([
    project.name, project.revision, project.history, project.identity, project.sky,
    view.starsAmount, view.starsSize, view.starsV2, view.export, view.stackOrigin, view.drafts,
  ]);
}

export interface RecoveryCopy {
  id: string;
  name: string | null;
  modified: number;
}

/** Une copie appartient à un seul document. Attendre la fin de son écriture
 * avant de la retirer, même si on ouvre entre-temps une autre image. */
export class ProjectRecovery {
  private id: string | null = null;
  private written = "";
  private modified?: number;
  private writing?: Promise<void>;
  private restoredName?: string;

  get pending() { return this.writing; }
  get title() { return this.restoredName; }

  async backup(
    state: string, saved: string, write: (id: string | null) => Promise<string>,
    report: (error: unknown, lastSuccess?: number) => void,
  ): Promise<void> {
    if (this.writing || !state || state === saved || state === this.written) return;
    this.writing = write(this.id).then(id => {
      this.id = id;
      this.written = state;
      this.modified = Date.now();
    }).catch(error => report(error, this.modified)).finally(() => { this.writing = undefined; });
    await this.writing;
  }

  restored(state: string): void {
    this.written = state;
  }

  async replace(remove: (id: string) => Promise<void>, copy?: RecoveryCopy): Promise<void> {
    await this.writing;
    const previous = this.id;
    this.id = copy?.id ?? null;
    this.restoredName = copy?.name ?? undefined;
    this.modified = copy?.modified;
    this.written = "";
    if (previous && previous !== this.id) await remove(previous);
  }
}
