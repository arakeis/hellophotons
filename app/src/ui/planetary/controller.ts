import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "../../i18n/ipc.ts";
import { t, display, displayPercent, escapeHtml } from "../../i18n/session.ts";
import { type Resume, type Inspection, type CaptureCorrection, captureCorrections, correctedTicks, offsetSeconds, sampleIndices, utc } from "./model.ts";
import "./inspection.css";
import { importedStack } from "./finish-import.ts";
import { openFinish, type FinishFiles } from "./finish.ts";
import { planetaryWorkflow } from "./workflow.ts";

function message(error: unknown): string {
  switch (error) {
    case "invalidSession": return t("ui.planetary.sessionError");
    case "sourceChanged": return t("ui.planetary.wrongSource");
    case "invalidHeader": case "unsupportedFormat": case "sizeOverflow": case "noUsableFrames":
    case "outOfRange": case "missingSource":
      return t(`ui.planetary.${error}` as const);
    default: return t("ui.planetary.unreadableFrame");
  }
}

function workspace({name, description: d}: Inspection): string {
  const format = {mono8: "Mono", mono16: "Mono", rggb8: "RGGB", rggb16: "RGGB", grbg8: "GRBG",
    bgr8: "BGR", rgb16: "RGB", bgr16: "BGR"}[d.format];
  const wide = d.format.endsWith("16");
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
      <p data-camera>${escapeHtml(d.camera) || t("ui.planetary.unknown")}</p>
      <p>${t("ui.planetary.filter")} · <span data-filter>${t("ui.planetary.unknown")}</span></p>
      <dl>
        ${row(t("ui.planetary.frames"), display.number(d.readable))}
        ${row(t("ui.planetary.format"), t("ui.planetary.bits", {format, depth: wide ? "16" : "8"}))}
        ${row(t("ui.planetary.size"), d.width+" × "+d.height)}
      </dl>
      ${parts ? `<p class="pv-alert">${t("ui.planetary.partial", {readable: display.number(d.readable), declared: display.number(d.declared)})}</p>
        <button class="btn reco" type="button" data-recover>${t("ui.planetary.recover")}</button>` : ""}
      ${d.timeTable === "partial" || d.timeTable === "invalid" ? `<p class="pv-alert">${d.timeTable === "partial" ? t("ui.planetary.partialTimes") : t("ui.planetary.invalidTimes")}</p>` : ""}
      <details><summary>${t("ui.planetary.details")}</summary>
        <p>${t("ui.planetary.sourceCamera")}<br>${escapeHtml(d.camera) || "—"}</p>
        <p>${t("ui.planetary.observer")}<br>${escapeHtml(d.observer) || "—"}</p>
        <p>${t("ui.planetary.telescope")}<br>${escapeHtml(d.telescope) || "—"}</p>
        <p>${t("ui.planetary.header")}<br>${d.headerUtcTicks ? utc(BigInt(d.headerUtcTicks)) : "—"}</p>
        <p>${t("ui.planetary.localHeader")}<br>${d.headerLocalTicks ? utc(BigInt(d.headerLocalTicks)).replace(" UTC", "") : "—"}</p>
        <p data-time-source></p>
        <p data-raw-time></p>
        <form data-metadata>
          <p>${t("ui.planetary.sessionOnly")}</p>
          <label>${t("ui.planetary.camera")}<input name="camera" maxlength="160" value="${escapeHtml(d.camera)}"></label>
          <label>${t("ui.planetary.filter")}<input name="filter" maxlength="160"></label>
          <label>${t("ui.planetary.offset")}<input name="offset" type="text" value="0" required maxlength="24" ${d.frameUtcBounds ? "" : "disabled"}></label>
          <label>${t("ui.planetary.reason")}<input name="reason" maxlength="500"></label>
          <p data-metadata-error role="alert"></p>
          <button type="submit" class="tb">${t("ui.planetary.applyMetadata")}</button>
          <button type="reset" class="tb">${t("ui.planetary.resetMetadata")}</button>
          <p data-provenance></p>
        </form>
        ${wide ? `<p>${t("ui.planetary.order")} · <span data-order></span></p>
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
  private disposeWorkflow?: () => void;
  private generation = 0;
  private opening = false;
  private urls = new Set<string>();
  private corrections: CaptureCorrection[] = [];

  constructor() {
    this.dialog.className = "external-dialog pv-dialog";
    this.dialog.setAttribute("aria-labelledby","pv-title");
    this.dialog.innerHTML = `<header><h2 id="pv-title">${t("ui.planetary.title")}</h2>
      <button type="button" class="tb" data-close>${t("common.close")}</button></header>`;
    this.status.setAttribute("role", "status");
    const choose = document.createElement("button");
    choose.className = "tb";
    choose.textContent = t("ui.planetary.openSession");
    choose.onclick = () => void this.show();
    this.dialog.append(this.status, this.content, choose);
    this.dialog.querySelector<HTMLButtonElement>("[data-close]")!.onclick = () => this.dialog.close();
    this.dialog.onclose = () => this.clear();
    document.body.append(this.dialog);
  }

  private clear() {
    this.disposeWorkflow?.();
    this.disposeWorkflow = undefined;
    this.generation++;
    if (this.session) void invoke("planetary_close", {sessionId: this.session.sessionId});
    this.session = undefined;
    this.corrections = [];
    this.content.replaceChildren();
    for (const url of this.urls) URL.revokeObjectURL(url);
    this.urls.clear();
  }

  async series(paths?: string[]) {
    const { openSeries } = await import("./series.ts");
    await openSeries(paths);
  }

  async show(path?: string, resume?: string, chooseDirectory?:()=>Promise<string|null>, files?:FinishFiles) {
    if (this.opening) return;
    this.opening = true;
    const generation = this.generation;
    try {
      const selected = path ?? await open({
        multiple: !resume,
        title: t(resume ? "ui.planetary.resume" : "ui.planetary.openSession"),
        filters: [{name: resume ? "SER" : "SER / TIFF / FITS / JSON / HelloPhotons",
          extensions: resume ? ["ser","SER"] : ["ser","SER","tif","tiff","fit","fits","fts","json","hellophotons"]}]
      });
      if (!selected || generation !== this.generation) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      const file = paths[0];
      if (!file) return;
      if (!resume && (paths.length > 1 || /(?:^|[\\/])series\.json$/i.test(file))) {
        await this.series(paths);
        return;
      }
      if (!resume && file.toLowerCase().endsWith(".hellophotons")) {
        await openFinish({kind:"project",path:file},files);
        return;
      }
      if (!this.dialog.open) this.dialog.showModal();
      this.status.textContent = t("ui.planetary.loading");
      if (!resume && /\.(?:tiff?|fits?|fts)$/i.test(file)) {
        this.clear();
        this.status.textContent="";
        importedStack(this.content,file,openFinish,files);
        return;
      }
      if (!resume && file.toLowerCase().endsWith(".json")) {
        const saved = await invoke<{name:string; count:number; percent:number; preview:string; corrections:Resume["corrections"]}>("planetary_session",{path:file});
        if (generation !== this.generation || !this.dialog.open) return;
        this.clear();
        this.status.textContent = "";
        const title = t("ui.planetary.offline",{count:display.number(saved.count),rate:displayPercent(saved.percent)});
        this.content.innerHTML = `<div class="pv-grid"><figure><div class="pv-photo"><img data-offline alt=""></div>
          <figcaption>${title}</figcaption></figure><aside><h3>${escapeHtml(saved.name)}</h3>
          <p>${t("ui.planetary.offlineHelp")}</p>
          ${saved.corrections.map(c=>`<p>${escapeHtml(c.original??"—")} → ${escapeHtml(c.value)} · ${escapeHtml(c.reason)}</p>`).join("")}
          <button class="btn reco" data-finish>${t("ui.pfinish.start")}</button>
          <button class="tb" data-resume>${t("ui.planetary.resume")}</button></aside></div>`;
        const image=this.content.querySelector<HTMLImageElement>("[data-offline]")!;
        image.src="data:image/png;base64,"+saved.preview;
        image.alt=title;
        this.content.querySelector<HTMLButtonElement>("[data-finish]")!.onclick=()=>void openFinish({kind:"session",path:file},files);
        this.content.querySelector<HTMLButtonElement>("[data-resume]")!.onclick=()=>void this.show(undefined,file);
        return;
      }
      const info = await invoke<Inspection>("planetary_inspect", {path:file,resume:resume??null});
      if (generation !== this.generation || !this.dialog.open) {
        await invoke("planetary_close", {sessionId:info.sessionId});
        return;
      }
      this.clear();
      this.session = info;
      this.status.textContent = "";
      this.content.innerHTML = workspace(info);
      if(info.resumed) {
        this.corrections=info.resumed.corrections.filter((c):c is CaptureCorrection=>c.field!=="byteOrder");
        const swap=this.content.querySelector<HTMLInputElement>("[data-swap]");
        if(swap)swap.checked=info.resumed.swap;
      }
      this.metadata(info);
      const recover = this.content.querySelector<HTMLButtonElement>("[data-recover]");
      if (recover) {
        recover.onclick = () => {
          recover.remove();
          this.content.querySelector<HTMLElement>("[data-controls]")!.hidden = false;
          this.navigate(info, true, chooseDirectory,{...files,video:file});
        };
        recover.focus();
      } else this.navigate(info, false, chooseDirectory,{...files,video:file});
    } catch (error) {
      if (generation === this.generation) {
        if (!this.dialog.open) this.dialog.showModal();
        this.status.textContent = message(error);
      }
    } finally { this.opening = false; }
  }

  private renderTime() {
    const raw = this.content.querySelector<HTMLImageElement>("[data-photo]")?.dataset.ticks;
    const label = this.content.querySelector<HTMLElement>("[data-utc]");
    if (!label || raw === undefined) return;
    const ticks = BigInt(raw) || null;
    const original = this.content.querySelector<HTMLElement>("[data-raw-time]")!;
    original.textContent = ticks ? `${t("ui.planetary.rawTime")} · ${utc(ticks)} · ${raw} ticks` : t("ui.planetary.noTime");
    try {
      const time = correctedTicks(ticks, this.corrections);
      label.textContent = time === null ? t("ui.planetary.noTime") : utc(time);
    } catch { label.textContent = t("ui.planetary.invalidOffset"); }
  }

  private metadata(info: Inspection) {
    const get = (selector: string) => this.content.querySelector<HTMLElement>(selector)!;
    const form = get("[data-metadata]") as HTMLFormElement;
    const d = info.description;
    const source = d.timeTable === "ordered" ? t("ui.planetary.frameTimes") : t("ui.planetary.noTime");
    get("[data-time-source]").textContent = source;
    const refresh = () => {
      get("[data-camera]").textContent = this.corrections.find(c => c.field === "camera")?.value ?? (d.camera || t("ui.planetary.unknown"));
      get("[data-filter]").textContent = this.corrections.find(c => c.field === "filter")?.value ?? t("ui.planetary.unknown");
      get("[data-provenance]").textContent = this.corrections.map(c => {
        const key = c.field === "utcOffsetTicks" ? "offset" : c.field;
        const value = c.field === "utcOffsetTicks" ? offsetSeconds(BigInt(c.value)) : c.value;
        return `${t(`ui.planetary.${key}`)} · ${c.original ?? "—"} → ${value} · ${c.reason}`;
      }).join("\n");
      get("[data-metadata-error]").textContent = "";
      this.renderTime();
    };
    if (info.resumed) {
      for (const c of this.corrections) {
        const offset=c.field==="utcOffsetTicks";
        (form.elements.namedItem(offset?"offset":c.field) as HTMLInputElement).value=offset?offsetSeconds(BigInt(c.value)):c.value;
        (form.elements.namedItem("reason") as HTMLInputElement).value=c.reason;
      }
      refresh();
    }
    form.onsubmit = event => {
      event.preventDefault();
      const data = new FormData(form);
      try {
        const corrections = captureCorrections(d.camera, {
          camera: String(data.get("camera")), filter: String(data.get("filter")),
          offset: d.frameUtcBounds ? String(data.get("offset")) : "0", reason: String(data.get("reason")),
        });
        // Le lecteur garantit l'ordre strict. Les deux bornes suffisent, même avant le premier aperçu.
        for (const bound of d.frameUtcBounds ?? []) correctedTicks(BigInt(bound), corrections);
        this.corrections = corrections;
        refresh();
      } catch (error) {
        get("[data-metadata-error]").textContent = error instanceof Error && error.message === "missingReason" ? t("ui.planetary.missingReason") : t("ui.planetary.invalidOffset");
      }
    };
    form.onreset = () => { this.corrections = []; refresh(); };
  }

  private navigate(info: Inspection, recover: boolean, chooseDirectory?:()=>Promise<string|null>, files?:FinishFiles) {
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
              photo.dataset.ticks = ticks.toString();
              this.renderTime();
              for (const button of samples) button.setAttribute("aria-pressed", String(Number(button.dataset.index)===index));
            }
          } catch (error) {
            if (!stale()) this.status.textContent = error==="sourceChanged" ? t("ui.planetary.changed") : message(error);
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
    this.disposeWorkflow = planetaryWorkflow(this.content,info,recover,()=>this.corrections,chooseDirectory,files);
    seek(0);
    slider.focus();
    if(info.resumed)this.content.querySelector<HTMLButtonElement>("[data-analyze]")!.click();
  }
}
