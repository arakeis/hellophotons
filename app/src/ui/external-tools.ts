import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";

export interface ToolStatus {
  available: boolean;
  message: string;
}

interface ToolsStatus {
  path: string | null;
  version: string | null;
  noise: ToolStatus;
  optics: ToolStatus;
  stars: ToolStatus;
}

export interface GraXpertStatus {
  path: string | null;
  version: string | null;
  gradient: boolean;
  noise: boolean;
}

const graxpertKey = "hp.graxpertPath";
const pathKey = "hp.rcAstroPath";

export class ExternalTools {
  private status: ToolsStatus | null = null;
  private pending = false;
  private error = "";
  private readonly pathMode: HTMLElement;
  private readonly path: HTMLElement;
  private readonly version: HTMLElement;
  private readonly noise: HTMLElement;
  private readonly optics: HTMLElement;
  private readonly message: HTMLElement;
  private readonly automatic: HTMLButtonElement;
  private readonly refresh: HTMLButtonElement;
  private readonly choose: HTMLButtonElement;

  constructor(
    private readonly dialog: HTMLDialogElement,
    private readonly onStatus: (status: ToolsStatus) => void,
    private readonly busy: () => boolean,
    private readonly onGraXpert: (status: GraXpertStatus) => void,
  ) {
    dialog.querySelector("[data-graxpert-choose]")?.addEventListener("click", async () => {
      if (this.busy()) return;
      const path = await open({ title: "Choisir l’exécutable GraXpert", directory: false, multiple: false }).catch(() => null);
      if (typeof path === "string") {
        localStorage.setItem(graxpertKey, path);
        void this.detectGraXpert();
      }
    });
    dialog.querySelector("[data-graxpert-auto]")?.addEventListener("click", () => {
      if (this.busy()) return;
      localStorage.removeItem(graxpertKey);
      void this.detectGraXpert();
    });
    dialog.querySelector("[data-graxpert-install]")?.addEventListener("click", () => {
      void openUrl("https://graxpert.com/");
    });
    this.pathMode = dialog.querySelector("[data-path-mode]")!;
    this.path = dialog.querySelector("[data-path]")!;
    this.version = dialog.querySelector("[data-version]")!;
    this.noise = dialog.querySelector("[data-noise]")!;
    this.optics = dialog.querySelector("[data-optics]")!;
    this.message = dialog.querySelector("[data-status]")!;
    this.automatic = dialog.querySelector("[data-automatic]")!;
    this.refresh = dialog.querySelector("[data-refresh]")!;
    this.choose = dialog.querySelector("[data-choose]")!;
    this.choose.addEventListener("click", () => { void this.selectPath(); });
    this.automatic.addEventListener("click", () => {
      if (this.busy() || this.pending) return;
      localStorage.removeItem(pathKey);
      void this.detect();
    });
    this.refresh.addEventListener("click", () => {
      if (!this.busy()) void this.detect();
    });
    dialog.querySelector("[data-download]")?.addEventListener("click", () => {
      void openUrl("https://www.rc-astro.com/stand-alone-rc-astro-tools-installation-instructions/").catch(() => {
        this.error = "Impossible d’ouvrir les instructions d’installation.";
        this.render();
      });
    });
  }

  show(): void {
    if (this.busy() || this.dialog.open) return;
    this.render();
    this.dialog.showModal();
  }

  private async selectPath(): Promise<void> {
    if (this.busy() || this.pending) return;
    try {
      const file = await open({ title: "Choisir l’exécutable rc-astro", multiple: false, directory: false });
      if (typeof file !== "string" || this.busy()) return;
      localStorage.setItem(pathKey, file);
      await this.detect();
    } catch {
      this.error = "Impossible de choisir l’exécutable RC Astro.";
      this.render();
    }
  }

  private graxpertRevision = 0;

  async detectGraXpert(): Promise<void> {
    const revision = ++this.graxpertRevision;
    const search = this.dialog.querySelector<HTMLElement>("[data-graxpert-status]")!;
    search.textContent = "Vérification…";
    const status = await invoke<GraXpertStatus>("graxpert_status", {path: localStorage.getItem(graxpertKey)})
      .catch(() => ({path: null, version: null, gradient: false, noise: false}));
    if (revision !== this.graxpertRevision) return;
    this.dialog.querySelector("[data-graxpert-path]")!.textContent = status.path ?? "Exécutable introuvable";
    this.dialog.querySelector("[data-graxpert-version]")!.textContent = status.version ?? "Inconnue";
    const modes = [status.gradient ? "gradient" : "", status.noise ? "bruit" : ""].filter(Boolean);
    search.textContent = modes.length ? modes.join(" et ") : "Aucune commande compatible détectée.";
    this.onGraXpert(status);
  }

  async detect(): Promise<void> {
    if (this.pending) return;
    this.pending = true;
    this.error = "";
    this.render();
    try {
      this.status = await invoke<ToolsStatus>("external_tools", { path: localStorage.getItem(pathKey) });
      this.onStatus(this.status);
    } catch {
      this.error = "Impossible de vérifier les logiciels externes. Tu peux relancer la vérification.";
    } finally {
      this.pending = false;
      this.render();
    }
  }

  private render(): void {
    const manual = localStorage.getItem(pathKey);
    this.pathMode.textContent = manual ? "Emplacement manuel" : "Détection automatique";
    this.path.textContent = this.pending ? (manual ?? "Recherche en cours…") : this.status?.path ?? "Exécutable introuvable";
    this.version.textContent = this.pending ? "…" : this.status?.version ?? "Inconnue";
    this.showTool(this.noise, this.status?.noise);
    this.showTool(this.optics, this.status?.optics);
    this.showTool(this.dialog.querySelector("[data-sxt]")!, this.status?.stars);
    this.automatic.disabled = !manual || this.pending;
    this.refresh.disabled = this.pending;
    this.choose.disabled = this.pending;
    this.message.textContent = this.error || (this.pending ? "Vérification des licences…" : "");
  }

  private showTool(element: HTMLElement, tool?: ToolStatus): void {
    element.textContent = this.pending ? "Vérification…" : tool?.message ?? "Vérification indisponible.";
    element.classList.toggle("available", !this.pending && tool?.available === true);
  }
}
