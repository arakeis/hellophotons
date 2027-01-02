import { t, sessionLanguage } from "../../i18n/session";
import { ViewTabs } from "../../ui/view-tabs";
import { renderMarkdown } from "../markdown";
import { scienceTitle, type ScienceTopic } from "./topics";
import type { Experiment } from "./player";
import "./dialog.css";

const sections = ["visual", "principle", "maths", "engine", "papers"] as const;
type Section = (typeof sections)[number];
const pages = import.meta.glob<string>("./*/*.md", { query: "?raw", import: "default" });

/** La fiche reste au-dessus du projet, du lecteur et des fenêtres modales d’empilement. */
export async function openScience(topic: ScienceTopic, trigger: HTMLButtonElement) {
  if (document.querySelector("dialog.science[open]")) return;
  const dialog = document.createElement("dialog");
  dialog.className = "science";
  dialog.dataset.topic = topic;
  dialog.setAttribute("aria-labelledby", "science-title");
  dialog.innerHTML = `
    <header>
      <span class="science-mark" aria-hidden="true">Σ</span>
      <div><small class="frub">${t("wiki.science.rubric")}</small>
        <h2 tabindex="-1" id="science-title">${scienceTitle(topic)}</h2></div>
      <button type="button" class="fclose" aria-label="${t("common.close")}">×</button>
    </header>
    <div id="science-panel">
      <section class="science-visual" aria-live="polite">${t("wiki.noise.loading")}</section>
      <article class="wiki-markdown" hidden></article>
    </div>`;
  const panel = dialog.querySelector<HTMLElement>("#science-panel")!;
  const visual = panel.querySelector<HTMLElement>("section")!;
  const reading = panel.querySelector<HTMLElement>("article")!;
  const tabs = new ViewTabs<Section>(
    [
      ["visual", t("wiki.visual")],
      ["principle", t("wiki.science.principle")],
      ["maths", t("wiki.maths")],
      ["engine", t("wiki.science.engine")],
      ["papers", t("wiki.science.papers")],
    ],
    panel,
    t("wiki.sections"),
  );
  panel.before(tabs.element);
  const lifecycle = new AbortController();
  const { signal } = lifecycle;
  let experiment: Experiment | undefined;
  let selected: Section = "visual";
  let copy: string[] | undefined;
  function show(section: Section, focus = false) {
    selected = section;
    tabs.show(true, section);
    visual.hidden = section !== "visual";
    reading.hidden = !visual.hidden;
    if (visual.hidden) {
      experiment?.pause();
      const page = copy?.[sections.indexOf(section) - 1];
      if (page) reading.innerHTML = renderMarkdown(page);
      else reading.textContent = copy ? t("wiki.science.textUnavailable") : t("wiki.noise.loading");
      const back = document.createElement("button");
      back.className = "btn ghost";
      back.textContent = t("wiki.science.back");
      back.onclick = () => show("visual", true);
      reading.append(back);
    } else {
      experiment?.draw();
    }
    dialog.scrollTop = 0;
    if (focus) tabs.element.querySelector<HTMLButtonElement>('[aria-selected="true"]')?.focus({ preventScroll: true });
  }
  tabs.onSelect = (section) => show(section);
  dialog.querySelector("button")!.onclick = () => dialog.close();
  // Le lecteur sous-jacent conserve son propre historique et ses raccourcis.
  dialog.onkeydown = (event) => {
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      if (!event.repeat) dialog.close();
    }
  };
  dialog.onclose = () => {
    lifecycle.abort();
    dialog.remove();
    const origin = trigger.isConnected
      ? trigger
      : document.querySelector<HTMLElement>(`button.science-open[data-science="${topic}"]`);
    origin?.focus({ preventScroll: true });
  };
  show("visual");
  document.body.append(dialog);
  dialog.showModal();
  dialog.querySelector("h2")!.focus({ preventScroll: true });
  // Le texte et la scène sont indépendants. Chacun reste utilisable si l’autre échoue.
  async function loadText() {
    try {
      const source = await (pages[`./${sessionLanguage}/${topic}.md`] ?? pages[`./en/${topic}.md`])();
      copy = source.split(/^---\r?$/m);
    } catch (error) {
      if (signal.aborted) return;
      console.error(error);
      copy = [];
    }
    if (signal.aborted) return;
    if (selected !== "visual") show(selected);
  }
  void loadText();
  try {
    const module =
      topic === "gradient"
        ? await import("./gradient")
        : topic === "deconvolution"
          ? await import("./deconvolution")
          : await import("./examples");
    if (signal.aborted) return;
    visual.removeAttribute("aria-live");
    experiment = await module.mount(visual, signal, () => show("principle", true), topic);
  } catch (error) {
    if (signal.aborted) return;
    console.error(error);
    visual.textContent = t("wiki.science.unavailable");
  }
}
