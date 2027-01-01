import { sh, st, stackNumber } from "../i18n/stack-messages.ts";
import { filePile, picture } from "./stack-pile.ts";
import { progressEvent, type Message } from "./stack-live.ts";

const e = (value: string) => value.replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);

export interface ScanPreview { image: string; fileName: string }
export interface ScanOptions { caption: string; libraryOnly: boolean; hasLibrary: boolean }

/** Le compteur reste celui du moteur ; l'horloge ne fait avancer aucun fichier. */
export class ScanProgress {
  stage = "folders";
  n = 0;
  total = 0;
  file = "";
  folder = "";
  since: number;
  last: number;
  preview?: ScanPreview;
  readonly start: number;
  private reading?: { source: number; n: number; ms: number };
  private rates: number[] = [];

  constructor(start: number) { this.start = this.since = this.last = start; }

  receive(event: Message, now: number) {
    const { code, text } = progressEvent(event);
    if (code !== "folders" && code !== "inventory") return;
    if (this.stage !== code) this.since = now;
    this.stage = code;
    this.last = now;
    if (code === "folders") this.folder = text;
    else {
      this.total = Math.max(0, event.total);
      this.n = Math.max(0, Math.min(event.n, this.total));
      this.file = this.n < this.total ? text : "";
      // Le moteur change de source en passant d’un dossier à l’autre.
      // Les messages peuvent arriver groupés dans la WebView, utiliser le
      // chronomètre du moteur pour éviter de chronométrer le dessin des piles.
      if (event.stageCode && event.messageKind === "inventory" && event.source !== undefined && event.elapsedMs !== undefined) {
        const { source, elapsedMs: ms } = event;
        const prev = this.reading;
        if (!prev || source !== prev.source || ms < prev.ms || this.n < prev.n) {
          this.rates = [];
        } else if (this.n > prev.n) {
          const count = this.n - prev.n;
          const rate = (ms - prev.ms) / count;
          for (let i = 0; i < Math.min(12, count); i++) this.rates.push(rate);
          this.rates = this.rates.slice(-12);
        }
        this.reading = { source, n: this.n, ms };
      }
    }
  }

  show(preview: ScanPreview) {
    if (picture(preview.image)) this.preview = preview;
  }

  get remaining() { return this.total - this.n; }
  get percent() { return this.total ? Math.round(100 * this.n / this.total) : undefined; }
  left(now: number) {
    if (this.stage !== "inventory" || !this.n || !this.total) return undefined;
    if (!this.remaining) return 0;
    if (this.reading) {
      if (this.rates.length < 2) return undefined;
      // Une pause isolée du NAS ne doit pas être multipliée par tout le lot.
      const sorted = [...this.rates].sort((a, b) => a - b);
      if (sorted.length === 2 && sorted[1] > 4 * sorted[0]) return undefined;
      const typical = sorted.length >= 3 ? sorted.slice(1, -1) : sorted;
      const perFile = typical.reduce((sum, ms) => sum + ms, 0) / typical.length;
      if (perFile <= 0) return undefined;
      const waiting = now - this.last;
      // Une lecture anormalement longue invalide la projection précédente.
      if (waiting > Math.max(2000, 3 * perFile)) return undefined;
      return Math.max(perFile * this.remaining - waiting, 0);
    }
    // Ancien protocole sans chronomètre ni indication du dossier.
    return Math.max(0, (now - this.since) * this.remaining / this.n);
  }
  quiet(now: number) { return now - this.last >= 20_000 ? now - this.last : undefined; }
}

export function scanHtml({ caption, libraryOnly, hasLibrary }: ScanOptions) {
  return `<div class="sk-scan">
    <header class="scan-top"><strong>${sh("stack.progress.trackStacking")}</strong><span>${sh("stack.scan.prepare")}</span></header>
    <div class="scan-scroll"><div class="scan-main">
      <p class="scan-caption"${caption === st("stack.progress.trackStacking") ? " hidden" : ""}>${e(caption)}</p>
      <h1 class="title" tabindex="-1" role="status">${sh("stack.scan.searching")}</h1>
      <p class="scan-explain">${sh("stack.scan.explain")}</p>
      <div class="scan-visual">
        <section class="scan-done"><div class="stage scan-stage"></div><h2><span class="scan-tick" aria-hidden="true" hidden>✓</span><span class="scan-checked">—</span></h2><p class="scan-preview-name"></p></section>
        <section class="scan-current"><div class="stage"><div class="scan-file" aria-hidden="true"><svg viewBox="0 0 32 40" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M5 2h14l8 8v27H5zM19 2v9h8M10 19h12M10 25h12M10 31h8"/></svg><b class="scan-format"></b></div></div><h2 class="scan-current-title">${sh("stack.scan.searching")}</h2><p class="scan-filename"></p></section>
        <section class="scan-remaining"><div class="stage scan-stage"></div><h2 class="scan-left">—</h2><p class="scan-including" hidden>${sh("stack.scan.includingCurrent")}</p></section>
      </div>
      <div class="scan-progress-head"><strong class="scan-count" aria-live="off">${sh("stack.scan.searching")}</strong><span class="scan-percent"></span></div>
      <progress hidden aria-label="${sh("stack.scan.filesChecked")}"></progress>
      <div class="scan-timing"><span class="scan-elapsed"></span><span class="scan-estimate"></span></div>
      <p class="scan-quiet" role="status" hidden></p>
      <div class="scan-next"><strong>${sh(libraryOnly ? "stack.scan.nextLibrary" : "stack.scan.next")}</strong><p>${sh(libraryOnly ? "stack.scan.sourceLibrary" : hasLibrary ? "stack.scan.sourceBoth" : "stack.scan.sourceProject")}</p></div>
      <details class="scan-details"><summary>${sh("stack.scan.details")}</summary><p>${sh("stack.scan.detailText")}</p><pre aria-label="${sh("stack.progress.processingLog")}"></pre></details>
    </div></div>
    <footer class="scan-footer"><span>${sh("stack.scan.originals")}</span><button type="button" data-do="stop">${sh("stack.home.stop")}</button></footer>
  </div>`;
}

/** Mise à jour en place : le journal, le défilement et le focus restent intacts. */
export class ScanScreen {
  readonly progress: ScanProgress;
  private clock: ReturnType<typeof setInterval>;
  private pileN = -1;
  private pileTotal = -1;
  private image = "";
  private root: HTMLElement;
  private duration: (seconds: number) => string;

  constructor(root: HTMLElement, options: ScanOptions, start: number, duration: (seconds: number) => string) {
    this.root = root;
    this.duration = duration;
    this.progress = new ScanProgress(start);
    root.innerHTML = scanHtml(options);
    this.update(start);
    this.clock = setInterval(() => this.update(performance.now()), 1000);
  }

  receive(event: Message, now: number) {
    this.progress.receive(event, now);
    const { name, text, detail } = progressEvent(event);
    const log = this.root.querySelector("pre")!;
    // Le journal reste borné, même sur une grande bibliothèque.
    if (log.childNodes.length >= 100) log.firstChild?.remove();
    log.append(document.createTextNode(`${name} · ${event.n}/${event.total} · ${text}${detail ? " · " + detail : ""}\n`));
    log.scrollTop = log.scrollHeight;
    this.update(now);
  }

  show(preview: ScanPreview) { this.progress.show(preview); this.update(performance.now()); }

  private text(selector: string, value: string) {
    const node = this.root.querySelector(selector)!;
    if (node.textContent !== value) node.textContent = value;
  }

  update(now: number) {
    const p = this.progress, inventory = p.stage === "inventory", done = inventory && p.n === p.total;
    this.text(".title", st(inventory ? "stack.scan.title" : "stack.scan.searching"));
    this.text(".scan-checked", inventory ? st("stack.scan.checked", { count: p.n }) : "—");
    this.root.querySelector<HTMLElement>(".scan-tick")!.hidden = !p.n;
    this.text(".scan-current-title", st(!inventory ? "stack.scan.searching" : done ? "stack.scan.done" : "stack.scan.current"));
    this.text(".scan-filename", inventory ? p.file : p.folder);
    const extension = p.file.match(/\.([a-z0-9]{1,6})$/i)?.[1]?.toUpperCase() ?? "";
    this.text(".scan-format", /^(FIT|FTS)$/.test(extension) ? "FITS" : extension);
    this.text(".scan-left", inventory ? st("stack.scan.remaining", { count: p.remaining }) : "—");
    this.root.querySelector<HTMLElement>(".scan-including")!.hidden = !inventory || done;
    const image = p.preview?.image ?? "";
    if (p.n !== this.pileN || image !== this.image) {
      this.root.querySelector(".scan-done .scan-stage")!.innerHTML = filePile(p.n, image);
      this.text(".scan-preview-name", p.n && p.preview ? st("stack.scan.preview", { file: p.preview.fileName }) : "");
      this.pileN = p.n;
      this.image = image;
    }
    if (p.total !== this.pileTotal || p.n !== Number(this.root.dataset.scanCount)) {
      this.root.querySelector(".scan-remaining .scan-stage")!.innerHTML = filePile(p.remaining);
      this.pileTotal = p.total;
      this.root.dataset.scanCount = String(p.n);
    }
    this.text(".scan-count", inventory ? st("stack.scan.count", { count: p.n, total: p.total }) : st("stack.scan.searching"));
    this.text(".scan-percent", p.percent === undefined ? "" : `${stackNumber(p.percent)} %`);
    const bar = this.root.querySelector("progress")!;
    bar.hidden = !p.total;
    bar.max = p.total || 1;
    bar.value = p.n;
    this.text(".scan-elapsed", st("stack.scan.elapsed", { duration: this.duration(Math.round((now - p.start) / 1000)) }));
    const left = p.left(now);
    this.text(".scan-estimate", done ? st("stack.scan.done") : left === undefined ? st("stack.scan.estimating") : st("stack.scan.estimate", { duration: this.duration(Math.max(1, Math.round(left / 1000))) }));
    const quiet = p.quiet(now), note = this.root.querySelector<HTMLElement>(".scan-quiet")!;
    note.hidden = quiet === undefined || done;
    if (quiet !== undefined) this.text(".scan-quiet", st("stack.scan.quiet", { duration: this.duration(Math.round(quiet / 1000)) }));
  }

  close() { clearInterval(this.clock); }
}
