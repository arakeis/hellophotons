import { native, t } from "../i18n/session.ts";
import { invoke } from "../i18n/ipc.ts";
import { openUrl } from "@tauri-apps/plugin-opener";

export interface ToolStatus {
  available: boolean;
  message: string;
  messageInfo?: unknown;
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
  unchosen: boolean;
}

/** Choisir le programme dans la fenêtre du système vaut accord, enregistré côté natif. */
export function chooseProgram(tool: "rcAstro" | "graxpert" | "starnet", title: string, near?: string | null): Promise<string | null> {
  return invoke<string | null>("choose_external_program", { tool, title, near: near ?? null });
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
      const path = await chooseProgram("graxpert", t("ui.externalTools.chooseTheGraxpertExecutable")).catch(() => {
        this.dialog.querySelector("[data-graxpert-status]")!.textContent = t("ui.externalTools.graxpertSelectionFailed");
        return null;
      });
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
      void openUrl("https://graxpert.com/").catch(() => {
        this.dialog.querySelector("[data-graxpert-status]")!.textContent = t("ui.externalTools.couldNotOpenTheInstallationInstructions");
      });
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
        this.error = t("ui.externalTools.couldNotOpenTheInstallationInstructions");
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
      const file = await chooseProgram("rcAstro", t("ui.externalTools.chooseTheRcAstroExecutable"), this.status?.path);
      if (typeof file !== "string" || this.busy()) return;
      localStorage.setItem(pathKey, file);
      await this.detect();
    } catch {
      this.error = t("ui.externalTools.couldNotSelectTheRcAstro");
      this.render();
    }
  }

  private graxpertRevision = 0;

  async detectGraXpert(): Promise<void> {
    const revision = ++this.graxpertRevision;
    const search = this.dialog.querySelector<HTMLElement>("[data-graxpert-status]")!;
    search.textContent = t("ui.window.checking");
    const status = await invoke<GraXpertStatus>("graxpert_status", {path: localStorage.getItem(graxpertKey)})
      .catch(() => null);
    if (revision !== this.graxpertRevision) return;
    if (!status) {
      this.dialog.querySelector("[data-graxpert-path]")!.textContent = localStorage.getItem(graxpertKey) ?? "—";
      this.dialog.querySelector("[data-graxpert-version]")!.textContent = "—";
      search.textContent = t("ui.externalTools.verificationUnavailable");
      this.onGraXpert({path: null, version: null, gradient: false, noise: false, unchosen: false});
      return;
    }
    this.dialog.querySelector("[data-graxpert-path]")!.textContent = status.path ?? t("ui.externalTools.executableNotFound");
    this.dialog.querySelector("[data-graxpert-version]")!.textContent = status.version ?? t("ui.externalTools.unknown");
    search.textContent = status.unchosen ? t("ui.externalTools.chooseAgain")
      : status.gradient && status.noise ? t("ui.externalTools.gradientAndNoise")
      : status.gradient ? t("ui.externalTools.gradient")
      : status.noise ? t("ui.externalTools.noise") : t("ui.externalTools.noCompatibleCommandDetected");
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
      this.error = t("ui.externalTools.couldNotCheckExternalToolsYou");
    } finally {
      this.pending = false;
      this.render();
    }
  }

  private render(): void {
    const manual = localStorage.getItem(pathKey);
    this.pathMode.textContent = manual ? t("ui.externalTools.manualLocation") : t("ui.window.automaticDetection");
    this.path.textContent = this.pending ? (manual ?? t("ui.window.automaticDetectionPending")) : this.status?.path ?? t("ui.externalTools.executableNotFound");
    this.version.textContent = this.pending ? "…" : this.status?.version ?? t("ui.externalTools.unknown");
    this.showTool(this.noise, this.status?.noise);
    this.showTool(this.optics, this.status?.optics);
    this.showTool(this.dialog.querySelector("[data-sxt]")!, this.status?.stars);
    this.automatic.disabled = !manual || this.pending;
    this.refresh.disabled = this.pending;
    this.choose.disabled = this.pending;
    this.message.textContent = this.error || (this.pending ? t("ui.externalTools.checkingLicences") : "");
  }

  private showTool(element: HTMLElement, tool?: ToolStatus): void {
    const status = tool?.messageInfo ? native.message(tool.messageInfo, tool.message) : null;
    element.textContent = this.pending ? t("ui.window.checking")
      : status?.text ?? tool?.message ?? t("ui.externalTools.verificationUnavailable");
    element.title = !this.pending && status?.detail ? status.detail : "";
    element.classList.toggle("available", !this.pending && tool?.available === true);
  }
}
