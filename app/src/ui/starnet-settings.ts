import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { invoke } from "../i18n/ipc.ts";
import { sessionLanguage, t } from "../i18n/session.ts";
import { chooseProgram } from "./external-tools.ts";

const pathKey = "hp.starnetPath";
const statusText = {
  missing: "ui.starnet.missing",
  unchosen: "ui.externalTools.chooseAgain",
  unsupported: "ui.starnet.unsupported",
  incomplete: "ui.starnet.incomplete",
  unverified: "ui.starnet.unverified",
  pending: "ui.starnet.pending",
  changed: "ui.starnet.changed",
  ready: "ui.starnet.ready",
} as const;
const issueText = {
  invalidFile: "ui.starnet.invalidFile",
  downloadFailed: "ui.starnet.downloadFailed",
  saveFailed: "ui.starnet.saveFailed",
  stale: "ui.starnet.stale",
  conflict: "ui.starnet.conflict",
  bundledTerms: "ui.starnet.bundledTerms",
} as const;

type Condition = keyof typeof statusText;
type Request = { action: "check" | "download" } | { action: "import"; file: string } | { action: "accept"; token: string };
type Pane = "config" | "recover" | "licence";
interface Status {
  condition: Condition;
  path: string | null;
  version: string | null;
  terms: { text: string; token: string; revision: string } | null;
  acceptedAt: number | null;
  downloadBytes: number | null;
  issue: keyof typeof issueText | null;
}

export class StarNetSettings {
  private status: Status | null = null;
  private pane: Pane | null = null;
  private pending: Request["action"] | null = null;
  private checking: Promise<void> | null = null;
  private failure = "";
  private trigger: HTMLElement | null = null;
  private closing = 0;

  constructor(
    private readonly root: HTMLElement,
    private readonly onAvailable: (available: boolean) => void,
    private readonly busy: () => boolean,
  ) {
    this.button("open").onclick = () => this.open(this.nextPane(), this.button("open"));
    this.button("change").onclick = () => this.open("config", this.button("change"));
    this.button("reread").onclick = () => this.open("licence", this.button("reread"));
    this.button("restore-program").onclick = () => {
      this.pane = "config";
      this.render();
      this.focusPane();
    };
    this.button("choose").onclick = () => void this.pick(false);
    this.button("choose-licence").onclick = () => void this.pick(true);
    this.button("auto").onclick = () => void this.changePath(null);
    this.button("download").onclick = () => void this.recover();
    this.button("cancel").onclick = () => {
      if (this.pending === "download") void invoke("cancel_starnet_download").catch(() => undefined);
    };
    this.button("accept").onclick = async () => {
      const token = this.status?.terms?.token;
      if (!token || this.pane !== "licence" || this.pending || this.busy()) return;
      await this.update({ action: "accept", token });
      if (this.isReady()) this.close(true);
    };
    root.querySelectorAll<HTMLButtonElement>("[data-star-back]").forEach(button => {
      button.onclick = () => this.close(true);
    });
    this.button("official").onclick = () => {
      void openUrl("https://starnetastro.com/cli-tools/starnet/").catch(() => {
        this.failure = t("ui.starnet.openFailed");
        this.render();
      });
    };
    root.closest("dialog")?.addEventListener("close", () => {
      this.closing++;
      if (this.pending === "download") void invoke("cancel_starnet_download").catch(() => undefined);
      this.close(false);
    });
    this.render();
  }

  get downloading(): boolean {
    return this.pending === "download";
  }

  refresh(): Promise<void> {
    if (this.checking) return this.checking;
    if (this.pending) return Promise.resolve();
    this.checking = this.update({ action: "check" }).finally(() => { this.checking = null; });
    return this.checking;
  }

  private part<T extends HTMLElement = HTMLElement>(key: string): T {
    return this.root.querySelector<T>(`[data-star="${key}"]`)!;
  }

  private button(key: string): HTMLButtonElement { return this.part<HTMLButtonElement>(key); }
  private isReady(): boolean { return this.status?.condition === "ready"; }

  private nextPane(): Pane {
    const condition = this.status?.condition;
    if (!condition || condition === "missing" || condition === "unchosen" || condition === "unsupported" || condition === "incomplete") return "config";
    return condition === "unverified" ? "recover" : "licence";
  }

  private open(pane: Pane, trigger: HTMLElement): void {
    if (this.pending || this.busy()) return;
    this.pane = pane;
    this.trigger = trigger;
    this.failure = "";
    this.render();
    this.focusPane();
  }

  private focusPane(): void {
    if (!this.pane) return;
    const heading = this.part(this.pane).querySelector<HTMLElement>("h4");
    heading?.focus({ preventScroll: true });
    heading?.scrollIntoView({ block: "start" });
    if (this.pane === "licence") this.part("text").scrollTop = 0;
  }

  private close(focus: boolean): void {
    this.pane = null;
    this.failure = "";
    this.render();
    if (!focus) return;
    if (this.trigger && !this.trigger.hidden && this.trigger.offsetParent) this.trigger.focus();
    else this.part("title").focus();
  }

  private async pick(licence: boolean): Promise<void> {
    if (this.pending || this.busy()) return;
    const closing = this.closing;
    try {
      const path = licence
        ? await open({ title: t("ui.starnet.chooseLicence"), multiple: false, directory: false })
        : await chooseProgram("starnet", t("ui.starnet.chooseProgram"), this.status?.path);
      if (typeof path !== "string" || this.busy() || this.closing !== closing) return;
      if (licence) await this.update({ action: "import", file: path });
      else await this.changePath(path);
    } catch {
      this.failure = t("ui.starnet.openFailed");
      this.render();
    }
  }

  private async changePath(path: string | null): Promise<void> {
    if (this.pending || this.busy()) return;
    if (path === null) localStorage.removeItem(pathKey);
    else localStorage.setItem(pathKey, path);
    await this.update({ action: "check" }, true);
  }

  private async recover(): Promise<void> {
    if (this.pending || this.busy() || !this.status?.downloadBytes) return;
    await this.update({ action: "download" });
  }

  private async update(request: Request, pathChanged = false): Promise<void> {
    if (this.pending) return;
    this.pending = request.action;
    this.failure = "";
    const previous = this.pane;
    const closing = this.closing;
    this.render();
    try {
      this.status = await invoke<Status>("star_engines", { path: localStorage.getItem(pathKey), request });
      this.onAvailable(this.isReady());
      if (this.closing === closing && previous === this.pane && previous) {
        if (pathChanged && this.isReady()) this.close(true);
        else if (pathChanged || request.action !== "check" || previous !== "config") this.pane = this.nextPane();
      }
    } catch {
      this.status = null;
      this.onAvailable(false);
      this.failure = t("ui.starnet.checkFailed");
      if (this.pane) this.pane = "config";
    } finally {
      this.pending = null;
      this.render();
      if (this.pane && previous !== this.pane) this.focusPane();
    }
  }

  private render(): void {
    const status = this.status;
    const condition = status?.condition;
    const ready = this.isReady();
    const statusLine = this.part("status");
    statusLine.textContent = this.pending === "check" ? t("ui.window.checking")
      : condition ? t(statusText[condition]) : this.failure || t("ui.window.externalToolSearch");
    this.part("presentation").classList.toggle("available", ready && !this.pending);
    this.button("open").textContent = this.nextPane() === "config" ? t("ui.starnet.configure") : t("ui.starnet.activate");
    this.button("open").hidden = ready || this.pane !== null || (!status && !this.failure);
    this.part("path").textContent = status?.path ?? "—";
    this.part("version").textContent = status?.version ?? "—";
    this.part("receipt").hidden = status?.acceptedAt == null;
    this.part("date-label").hidden = status?.acceptedAt == null;
    if (status?.acceptedAt != null) {
      this.part("receipt").textContent = new Intl.DateTimeFormat(sessionLanguage, { dateStyle: "medium" }).format(new Date(status.acceptedAt * 1000));
    }
    this.part("config-help").textContent = t(condition === "incomplete" ? "ui.starnet.incompleteHelp"
      : condition === "unsupported" ? "ui.starnet.unsupportedHelp" : "ui.starnet.chooseHelp");
    const restore = status?.issue === "conflict" || status?.issue === "bundledTerms";
    this.part("recover-help").textContent = t(status?.issue === "conflict" ? "ui.starnet.conflictHelp"
      : status?.issue === "bundledTerms" ? "ui.starnet.bundledTerms" : "ui.starnet.recoverHelp");
    this.part("size").textContent = status?.downloadBytes
      ? t("ui.starnet.downloadSize", { size: Math.round(status.downloadBytes / 1_000_000) }) : "";
    const terms = this.part("text");
    const text = status?.terms?.text ?? "";
    if (terms.textContent !== text) terms.textContent = text;
    this.part("revision").textContent = status?.terms ? t("ui.starnet.revision", { revision: status.terms.revision }) : "";
    this.part("feedback").textContent = this.failure || (status?.issue && !restore ? t(issueText[status.issue]) : "");
    for (const pane of ["config", "recover", "licence"] as const) this.part(pane).hidden = this.pane !== pane;
    this.part("consent").hidden = ready;
    this.part("read-back").hidden = !ready;
    this.button("reread").hidden = !ready;
    this.button("change").hidden = !ready;
    this.button("download").hidden = !status?.downloadBytes || this.pending === "download";
    this.button("choose-licence").hidden = !status?.downloadBytes;
    this.button("restore-program").hidden = !restore;
    this.button("cancel").hidden = this.pending !== "download";
    this.part("downloading").hidden = this.pending !== "download";
    this.root.querySelectorAll<HTMLButtonElement>("button").forEach(button => {
      button.disabled = !!this.pending && button !== this.button("cancel");
    });
  }
}
