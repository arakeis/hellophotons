import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "../../i18n/ipc.ts";
import { t, display, escapeHtml } from "../../i18n/session.ts";
import { type Inspection, sampleIndices, utc } from "./model.ts";
import "./inspection.css";

function message(error: unknown): string {
  switch (error) {
    case "invalidHeader": case "unsupportedFormat": case "sizeOverflow": case "noUsableFrames":
    case "outOfRange": case "missingSource":
      return t(`ui.planetary.${error}` as const);
    default: return t("ui.planetary.unreadableFrame");
  }
}

function workspace({name, description: d}: Inspection): string {
  const format = {mono8: "Mono", mono16: "Mono", rggb8: "RGGB", grbg8: "GRBG", bgr8: "BGR"}[d.format];
  const parts = d.readable < d.declared;
  const row = (key: string, value: string) => `<div><dt>${key}</dt><dd>${value}</dd></div>`;
  return `<div class="pv-grid">
    <figure>
      <div class="pv-photo"><img data-photo alt="" hidden></div>
      <div data-controls ${parts ? "hidden" : ""}>
        <figcaption><strong data-number></strong><span data-utc></span></figcaption>
        <div class="pv-seek">
          <button type="button" data-prev aria-label="${t("ui.planetary.previous")}">‹</button>
          <input type="range" min="0" max="${d.readable-1}" value="0" aria-label="${t("ui.planetary.position")}">
          <button type="button" data-next aria-label="${t("ui.planetary.next")}">›</button>
        </div>
        <div class="pv-strip">${sampleIndices(d.readable).map(i => `
          <button type="button" data-index="${i}"><img alt="" hidden>${display.number(i+1)}</button>`).join("")}</div>
      </div>
    </figure>
    <aside>
      <h3>${escapeHtml(name)}</h3>
      <p>${escapeHtml(d.camera)}</p>
      <dl>
        ${row(t("ui.planetary.frames"), display.number(d.readable))}
        ${row(t("ui.planetary.format"), t("ui.planetary.bits", {format, depth: d.format === "mono16" ? "16" : "8"}))}
        ${row(t("ui.planetary.size"), d.width+" × "+d.height)}
      </dl>
      ${parts ? `<p class="pv-alert">${t("ui.planetary.partial", {readable: display.number(d.readable), declared: display.number(d.declared)})}</p>
        <button class="btn reco" type="button" data-recover>${t("ui.planetary.recover")}</button>` : ""}
      ${d.timeTable === "partial" || d.timeTable === "invalid" ? `<p class="pv-alert">${d.timeTable === "partial" ? t("ui.planetary.partialTimes") : t("ui.planetary.invalidTimes")}</p>` : ""}
      <details><summary>${t("ui.planetary.details")}</summary>
        <p>${t("ui.planetary.header")}<br>${d.headerUtcTicks ? utc(BigInt(d.headerUtcTicks)) : "—"}</p>
        ${d.format === "mono16" ? `<p>${t("ui.planetary.order")} · <span data-order></span></p>
          <label><input type="checkbox" data-swap> ${t("ui.planetary.swap")}</label>` : ""}
      </details>
    </aside>
  </div>`;
}

/** Le dialogue ne remplace jamais le projet de traitement ouvert. */
export class Planetary {
  private dialog = document.createElement("dialog");
  private status = document.createElement("p");
  private content = document.createElement("div");
  private session?: Inspection;
  private generation = 0;
  private opening = false;
  private urls = new Set<string>();

  constructor() {
    this.dialog.className = "external-dialog pv-dialog";
    this.dialog.setAttribute("aria-labelledby","pv-title");
    this.dialog.innerHTML = `<header><h2 id="pv-title">${t("ui.planetary.title")}</h2>
      <button type="button" class="tb" data-close>${t("common.close")}</button></header>`;
    this.status.setAttribute("role", "status");
    const choose = document.createElement("button");
    choose.className = "tb";
    choose.textContent = t("ui.planetary.choose");
    choose.onclick = () => void this.show();
    this.dialog.append(this.status, this.content, choose);
    this.dialog.querySelector<HTMLButtonElement>("[data-close]")!.onclick = () => this.dialog.close();
    this.dialog.onclose = () => this.clear();
    document.body.append(this.dialog);
  }

  private clear() {
    this.generation++;
    if (this.session) void invoke("planetary_close", {sessionId: this.session.sessionId});
    this.session = undefined;
    this.content.replaceChildren();
    for (const url of this.urls) URL.revokeObjectURL(url);
    this.urls.clear();
  }

  async show(path?: string) {
    if (this.opening) return;
    this.opening = true;
    const generation = this.generation;
    try {
      const file = path ?? await open({multiple:false, title:t("ui.planetary.open"), filters:[{name:"SER",extensions:["ser","SER"]}]});
      if (!file || generation !== this.generation) return;
      if (!this.dialog.open) this.dialog.showModal();
      this.status.textContent = t("ui.planetary.loading");
      const info = await invoke<Inspection>("planetary_inspect", {path:file});
      if (generation !== this.generation || !this.dialog.open) {
        await invoke("planetary_close", {sessionId:info.sessionId});
        return;
      }
      this.clear();
      this.session = info;
      this.status.textContent = "";
      this.content.innerHTML = workspace(info);
      const recover = this.content.querySelector<HTMLButtonElement>("[data-recover]");
      if (recover) {
        recover.onclick = () => {
          recover.remove();
          this.content.querySelector<HTMLElement>("[data-controls]")!.hidden = false;
          this.navigate(info, true);
        };
        recover.focus();
      } else this.navigate(info, false);
    } catch (error) {
      if (generation === this.generation) {
        if (!this.dialog.open) this.dialog.showModal();
        this.status.textContent = message(error);
      }
    } finally { this.opening = false; }
  }

  private navigate(info: Inspection, recover: boolean) {
    const d = info.description;
    const get = <T extends HTMLElement>(selector:string) => this.content.querySelector<T>(selector)!;
    const slider = get<HTMLInputElement>("[type=range]");
    const photo = get<HTMLImageElement>("[data-photo]");
    const previous = get<HTMLButtonElement>("[data-prev]");
    const next = get<HTMLButtonElement>("[data-next]");
    const swap = this.content.querySelector<HTMLInputElement>("[data-swap]");
    const samples = [...this.content.querySelectorAll<HTMLButtonElement>("[data-index]")];
    let pending = false;
    let desired = 0;
    let version = 0;
    let thumbs = [...samples];
    const current = () => this.session === info && this.dialog.open;

    // Un seul appel en vol. La dernière position demandée passe avant les miniatures.
    const pump = async () => {
      if (pending) return;
      pending = true;
      try {
        while (current() && (desired >= 0 || thumbs.length)) {
          const thumb = desired < 0 ? thumbs.shift() : undefined;
          const index = thumb ? Number(thumb.dataset.index) : desired;
          const request = version;
          const reverse = !!swap?.checked;
          desired = -1;
          const stale = () => !current() || reverse !== !!swap?.checked || (!thumb && request !== version);
          try {
            const bytes = await invoke<ArrayBuffer>("planetary_frame", {sessionId:info.sessionId, index, side:thumb ? 144 : 1280, recover, swap:reverse});
            if (stale()) continue;
            const ticks = new DataView(bytes).getBigUint64(0,true);
            const url = URL.createObjectURL(new Blob([new Uint8Array(bytes,8)],{type:"image/png"}));
            const test = new Image();
            test.src = url;
            try { await test.decode(); }
            catch (error) { URL.revokeObjectURL(url); throw error; }
            if (stale()) { URL.revokeObjectURL(url); continue; }
            const img = thumb ? thumb.querySelector("img")! : photo;
            if (this.urls.delete(img.src)) URL.revokeObjectURL(img.src);
            this.urls.add(url);
            img.src = url;
            img.hidden = false;
            if (!thumb) {
              this.status.textContent = "";
              const label = t("ui.planetary.frame", {index:display.number(index+1),total:display.number(d.readable)});
              photo.alt = label;
              photo.dataset.frame = String(index);
              get("[data-number]").textContent = label;
              get("[data-utc]").textContent = ticks ? utc(ticks) : t("ui.planetary.noTime");
              for (const button of samples) button.setAttribute("aria-pressed", String(Number(button.dataset.index)===index));
            }
          } catch (error) {
            if (!stale()) this.status.textContent = message(error);
          }
        }
      } finally { pending = false; }
    };
    const seek = (index:number) => {
      desired = Math.min(d.readable-1, Math.max(0,index));
      version++;
      slider.value = String(desired);
      slider.setAttribute("aria-valuetext", t("ui.planetary.frame",{index:display.number(desired+1),total:display.number(d.readable)}));
      previous.disabled = !desired;
      next.disabled = desired === d.readable-1;
      void pump();
    };
    slider.oninput = () => seek(slider.valueAsNumber);
    previous.onclick = () => seek(slider.valueAsNumber-1);
    next.onclick = () => seek(slider.valueAsNumber+1);
    for (const button of samples) button.onclick = () => seek(Number(button.dataset.index));
    if (swap) {
      const order = () => {get("[data-order]").textContent = (d.endianFlag === 1) !== swap.checked ? t("ui.planetary.big") : t("ui.planetary.little");};
      order();
      swap.onchange = () => { order(); thumbs = [...samples]; seek(slider.valueAsNumber); };
    }
    seek(0);
    slider.focus();
  }
}
