import { invoke } from "@tauri-apps/api/core";
import { stepNumber } from "./step-navigation";

interface Frame {
  step: number;
  label: string;
  previewSd: { dataUrl: string; screenStretch: boolean };
}

/** Lecture seule. Aucun chemin, réglage ou programme de la recette n'est utilisé. */
export function installRecipeViewer(hasProject: () => boolean) {
  const dialog = document.querySelector<HTMLDialogElement>("#sd-viewer")!;
  const file = dialog.querySelector<HTMLInputElement>("#sd-file")!;
  const image = dialog.querySelector<HTMLImageElement>("#sd-image")!;
  const list = dialog.querySelector<HTMLSelectElement>("#sd-list")!;
  const source = dialog.querySelector<HTMLElement>("#sd-source")!;
  const caption = dialog.querySelector<HTMLElement>("#sd-caption")!;
  const empty = dialog.querySelector<HTMLElement>("#sd-empty")!;
  const prev = dialog.querySelector<HTMLButtonElement>("#sd-prev")!;
  const next = dialog.querySelector<HTMLButtonElement>("#sd-next")!;
  let frames: Frame[] = [];
  let generation = 0;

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
      return;
    }
    image.alt = frame.label;
    image.src = frame.previewSd.dataUrl;
    caption.textContent = [
      (index + 1) + " / " + frames.length,
      frame.previewSd.screenStretch ? "Affichage éclairci" : "Rendu du traitement",
      "Touches ← et →",
    ].join(" · ");
  }

  async function load(text: Promise<string>, name: string) {
    const request = ++generation;
    frames = [];
    list.replaceChildren();
    source.textContent = name;
    show(-1, "Lecture des aperçus…");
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
      for (const frame of frames) list.add(new Option(stepNumber(frame.step) + " · " + frame.label));
      show(frames.length ? 0 : -1, "Cette recette ne contient aucun aperçu SD.");
    } catch {
      if (request === generation) show(-1, "Impossible de lire la recette. Choisis un fichier .recette.json.");
    }
  }

  document.querySelector("#recipe-sd")!.addEventListener("click", () => {
    dialog.showModal();
    if (hasProject()) void load(invoke<string>("recipe_json"), "Projet en cours");
    else show(-1, "Ouvre une recette pour voir les résultats de ses étapes.");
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
    empty.textContent = "Cet aperçu est illisible.";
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
