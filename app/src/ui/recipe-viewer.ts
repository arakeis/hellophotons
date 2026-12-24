import { invoke } from "../i18n/ipc.ts";
import { translator } from "../i18n/index.ts";
import type { Language } from "../i18n/language.ts";
import { nativeTranslator } from "../i18n/native.ts";
import { stepNumber } from "./step-navigation.ts";

interface Frame {
  step: number;
  label: string;
  action?: string;
  process?: string;
  params?: unknown;
  previewSd: { dataUrl: string; screenStretch: boolean };
}

/** Lecture seule. Aucun chemin, réglage ou programme de la recette n'est utilisé. */
export function installRecipeViewer(hasProject: () => boolean, language: Language = "fr") {
  const { t } = translator(language);
  const native = nativeTranslator(language);
  const dialog = document.querySelector<HTMLDialogElement>("#sd-viewer")!;
  const file = dialog.querySelector<HTMLInputElement>("#sd-file")!;
  const image = dialog.querySelector<HTMLImageElement>("#sd-image")!;
  const list = dialog.querySelector<HTMLSelectElement>("#sd-list")!;
  const source = dialog.querySelector<HTMLElement>("#sd-source")!;
  const caption = dialog.querySelector<HTMLElement>("#sd-caption")!;
  const empty = dialog.querySelector<HTMLElement>("#sd-empty")!;
  const prev = dialog.querySelector<HTMLButtonElement>("#sd-prev")!;
  const next = dialog.querySelector<HTMLButtonElement>("#sd-next")!;
  dialog.lang = language;
  dialog.querySelector("#sd-title")!.textContent = t("recipe.title");
  dialog.querySelector("#sd-open")!.textContent = t("recipe.open");
  dialog.querySelector("#sd-close")!.textContent = t("common.close");
  prev.setAttribute("aria-label", t("recipe.previous"));
  list.setAttribute("aria-label", t("recipe.stepResult"));
  next.setAttribute("aria-label", t("recipe.next"));
  let frames: Frame[] = [];
  let generation = 0;

  function frameLabel(frame: Frame): string {
    return frame.action === "applied" || frame.action === "skipped"
      ? native.history({ ...frame, action: frame.action }).text : frame.label;
  }

  function show(index: number, message = "") {
    list.selectedIndex = index;
    prev.disabled = index <= 0;
    next.disabled = index < 0 || index >= frames.length - 1;
    list.disabled = !frames.length;
    const frame = frames[index];
    image.hidden = !frame;
    empty.hidden = !!frame;
    empty.textContent = message;
    caption.textContent = "";
    if (!frame) {
      image.removeAttribute("src");
      image.removeAttribute("title");
      return;
    }
    image.alt = frameLabel(frame);
    if (frame.label === image.alt) image.removeAttribute("title");
    else image.setAttribute("title", frame.label);
    image.src = frame.previewSd.dataUrl;
    caption.textContent = t(frame.previewSd.screenStretch ? "recipe.displayCaption" : "recipe.resultCaption",
      { index: index + 1, total: frames.length });
  }

  async function load(text: Promise<string>, name: string) {
    const request = ++generation;
    frames = [];
    list.replaceChildren();
    source.textContent = name;
    show(-1, t("recipe.loading"));
    try {
      const json = JSON.parse(await text);
      if (request !== generation) return;
      const recipe = json?.recipe ?? json;
      if (!Array.isArray(recipe?.entries)) throw new Error();
      if (typeof recipe.source === "string") source.textContent = recipe.source;
      frames = recipe.entries.filter((entry: Partial<Frame> | null) =>
        typeof entry?.step === "number" && typeof entry.label === "string" &&
        typeof entry.previewSd?.dataUrl === "string" && entry.previewSd.dataUrl.startsWith("data:image/jpeg;base64,")
      );
      for (const frame of frames) list.add(new Option(t("recipe.option", { step: stepNumber(frame.step), label: frameLabel(frame) })));
      show(frames.length ? 0 : -1, t("recipe.empty"));
    } catch {
      if (request === generation) show(-1, t("recipe.readError"));
    }
  }

  document.querySelector("#recipe-sd")!.addEventListener("click", () => {
    dialog.showModal();
    if (hasProject()) void load(invoke<string>("recipe_json"), t("recipe.currentProject"));
    else show(-1, t("recipe.prompt"));
  });
  dialog.querySelector("#sd-open")!.addEventListener("click", () => file.click());
  file.addEventListener("change", () => {
    const selected = file.files?.[0];
    if (selected) void load(selected.text(), selected.name);
    file.value = "";
  });
  image.addEventListener("error", () => {
    if (!image.hasAttribute("src")) return;
    image.hidden = true;
    empty.hidden = false;
    empty.textContent = t("recipe.previewError");
  });
  list.addEventListener("change", () => show(list.selectedIndex));
  prev.addEventListener("click", () => show(list.selectedIndex - 1));
  next.addEventListener("click", () => show(list.selectedIndex + 1));
  dialog.addEventListener("keydown", (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    (e.key === "ArrowLeft" ? prev : next).click();
  });
  dialog.addEventListener("close", () => {
    generation++;
    frames = [];
    list.replaceChildren();
    source.textContent = "";
    show(-1);
  });
}
