import { sessionLanguage } from "../i18n/session.ts";
import { st } from "../i18n/stack-messages.ts";
import { invoke } from "../i18n/ipc.ts";

/** Contrôle dans la vraie WebView pendant une lecture native, sans événements simulés. */
export async function observeScan<T>(dialog: HTMLDialogElement, run: () => Promise<T>, requirePreview: boolean, libraryOnly = false) {
  const start = performance.now();
  const errors = new Set<string>(), samples: { n: number; total: number; file: string; elapsedMs: number; estimate: string }[] = [];
  let preview = false, details: HTMLDetailsElement | undefined, summary: HTMLElement | undefined, keptFocus = false;
  const read = () => {
    const root = dialog.querySelector<HTMLElement>(".sk-scan");
    if (!root) return;
    if (root.querySelector(".ring, .spin, .beat")) errors.add("Signe d’activité ajouté.");
    if (root.querySelector(".scan-next strong")?.textContent !== st(libraryOnly ? "stack.scan.nextLibrary" : "stack.scan.next")) errors.add("Suite annoncée incorrecte.");
    const bar = root.querySelector("progress")!;
    const stop = root.querySelector<HTMLButtonElement>('[data-do="stop"]')!;
    const bounds = stop.getBoundingClientRect();
    if (!bounds.width || bounds.bottom > innerHeight + 1 || bounds.right > innerWidth + 1) errors.add("Interruption hors de la fenêtre.");
    const scroll = root.querySelector<HTMLElement>(".scan-scroll")!;
    if (scroll.scrollWidth > scroll.clientWidth + 1) errors.add("Débordement horizontal.");
    if (bar.hidden && root.querySelector("h1")?.textContent !== st("stack.scan.title")) return;
    if (!samples.length && !bar.hidden && bar.getBoundingClientRect().bottom > scroll.getBoundingClientRect().bottom + 1) errors.add("Progression invisible au démarrage.");
    if (root.querySelector("h1")?.textContent !== st("stack.scan.title")) errors.add("Titre de l’analyse incohérent.");
    if (!samples.length || samples.at(-1)!.n !== bar.value) {
      if (samples.length && samples.at(-1)!.n > bar.value) errors.add("Progression revenue en arrière.");
      samples.push({
        n: bar.value, total: bar.hidden ? 0 : bar.max, file: root.querySelector(".scan-filename")!.textContent ?? "",
        elapsedMs: performance.now() - start, estimate: root.querySelector(".scan-estimate")!.textContent ?? "",
      });
    }
    if (bar.value > 0) {
      const visiblePreview = !!root.querySelector('.scan-done i[style*="background-image"]');
      if (visiblePreview && !preview) void invoke("autotest_trace", { message: "SCAN_SCREEN_READY" });
      preview ||= visiblePreview;
      if (!details) {
        details = root.querySelector<HTMLDetailsElement>("details")!;
        summary = details.querySelector("summary")!;
        summary.click();
        summary.focus({ preventScroll: true });
      } else if (bar.value > 1) {
        if (!details.open || root.querySelector("details") !== details) errors.add("Détail reconstruit ou refermé.");
        if (document.activeElement !== summary) errors.add("Focus perdu pendant les mises à jour.");
        keptFocus = true;
      }
    }
  };
  const observer = new MutationObserver(read);
  observer.observe(dialog, { childList: true, subtree: true, attributes: true, characterData: true });
  let result: T;
  try { result = await run(); }
  finally { observer.disconnect(); }
  if (!samples.length) errors.add("Aucun événement de progression affiché.");
  if (requirePreview && !preview) errors.add("Aperçu réel absent.");
  if (dialog.querySelector(".sk-scan") || dialog.querySelector<HTMLElement>(".sk-layout")!.inert) errors.add("Écran non libéré après analyse.");
  if (errors.size) throw Error([...errors].join(" "));
  return { result, checks: { language: sessionLanguage, samples, preview, keptFocus, details: !!details, stopVisible: true, noOverflow: true } };
}
