import type { Planetary } from "./controller.ts";
import { sessionLanguage, t } from "../../i18n/session.ts";
import { sampleIndices, utc } from "./model.ts";

async function until(ready: () => boolean) {
  const started = performance.now();
  while (!ready()) {
    if (performance.now() - started > 8000) throw new Error("SER timeout");
    await new Promise(resolve => setTimeout(resolve, 10));
  }
}

/** HP_UI_CONTRACT=planetary · lecture réelle dans la fenêtre Tauri. */
export async function inspectCapture(inspector: Planetary, file: string) {
  const started = performance.now();
  await inspector.show(file);
  const dialog = document.querySelector<HTMLDialogElement>(".pv-dialog[open]")!;
  const recover = dialog.querySelector<HTMLButtonElement>("[data-recover]");
  if (recover) {
    if (dialog.querySelector("[data-photo][src]")) throw new Error("premature preview");
    recover.click();
  }
  const slider = dialog.querySelector<HTMLInputElement>("input[type=range]");
  if (!slider) throw new Error(dialog.textContent ?? "SER");
  const rows = [...dialog.querySelectorAll("dl > div")].map(row => row.getBoundingClientRect());
  if (rows.length !== 3 || rows.some((row, i) => i > 0 && row.top < rows[i-1].bottom)) {
    throw new Error("metadata layout");
  }
  const img = dialog.querySelector<HTMLImageElement>("[data-photo]")!;
  const seek = (i: number) => {
    slider.value = String(i);
    slider.dispatchEvent(new Event("input"));
  };
  const last = Number(slider.max);
  const read = async (index: number) => {
    await until(() => img.dataset.frame === String(index));
    await img.decode();
    if (!img.naturalWidth || !img.naturalHeight || dialog.scrollWidth > dialog.clientWidth + 1) throw new Error("preview");
  };
  const frames = [];
  for (const index of [0, Math.ceil(last / 2), last, 0]) {
    const start = performance.now();
    if (index === last) {
      // Plusieurs requêtes rapprochées ne doivent jamais faire réapparaître une position obsolète.
      for (let i = 1; i < Math.min(20, last); i++) seek(i);
    }
    if (frames.length) seek(index);
    await read(index);
    frames.push({index, width: img.naturalWidth, height: img.naturalHeight, ticks: img.dataset.ticks,
      utc: dialog.querySelector("[data-utc]")!.textContent, ms: Math.round(performance.now() - (frames.length ? start : started))});
  }
  const thumbs = [...dialog.querySelectorAll<HTMLImageElement>("[data-index] img")];
  if (thumbs.length !== sampleIndices(last + 1).length) throw new Error("thumbnails");
  await until(() => thumbs.every(thumb => !thumb.hidden && thumb.naturalWidth > 0));
  if (img.dataset.frame !== "0") throw new Error("late response");

  const times = [];
  if (last >= 1199) {
    for (let n = 1; n <= 40; n++) {
      const index = (n * 337) % (last + 1);
      const start = performance.now();
      seek(index);
      await read(index);
      times.push(Math.round(performance.now() - start));
    }
  }
  const details = dialog.querySelector("details")!;
  details.open = true;
  const form = details.querySelector<HTMLFormElement>("[data-metadata]")!;
  const field = (name: string) => form.elements.namedItem(name) as HTMLInputElement;
  const text = (key: string) => dialog.querySelector(`[data-${key}]`)!.textContent;
  const camera = text("camera");
  const filter = text("filter");
  const timed = img.dataset.ticks !== "0";
  if (field("offset").disabled === timed || dialog.scrollWidth > dialog.clientWidth + 1 ||
      [...form.querySelectorAll("input,button")].some(el => !el.getClientRects().length)) {
    throw new Error("metadata controls");
  }
  field("camera").value = "Cam <1>";
  field("filter").value = "R";
  if (timed) field("offset").value = "-1,125";
  form.requestSubmit();
  if (text("metadata-error") !== t("ui.planetary.missingReason") || text("camera") !== camera) {
    throw new Error("missing reason");
  }
  field("reason").value = "P1";
  form.requestSubmit();
  if (text("metadata-error") || text("camera") !== "Cam <1>" || text("filter") !== "R" ||
      !text("provenance")?.includes("P1")) throw new Error("capture corrections");
  for (const index of [last, 0]) {
    if (Number(img.dataset.frame) !== index) { seek(index); await read(index); }
    const raw = frames.find(f => f.index === index)!.ticks!;
    if (img.dataset.ticks !== raw || text("utc") !== (timed ? utc(BigInt(raw) - 11250000n) : t("ui.planetary.noTime")) ||
        (timed && !text("raw-time")?.includes(raw))) throw new Error("corrected time");
  }
  form.reset();
  if (text("camera") !== camera || text("filter") !== filter || text("provenance") ||
      text("utc") !== frames[0].utc || field("offset").value !== "0") throw new Error("metadata reset");
  dialog.close();
  return {passed: true, language: sessionLanguage, recovery: !!recover, frames, thumbnails: thumbs.length,
    metadata: {timed, reset: true}, times};
}
