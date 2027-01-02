import { sessionLanguage } from "../i18n/session";
import { categoryLabel, kindLabel, sectionLabel, wt } from "./labels";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ViewTabs } from "../ui/view-tabs";
import { articles, articlesById } from "./catalogue";
import { constellationSection } from "./constellations";
import { categories, plainText, searchArticles, sectionNames, type Article, type Category, type ObjectImage, type Section } from "./content";
import { articleSources } from "./sources";
import { renderMarkdown } from "./markdown";
import { escapeHtml, rich, termButton } from "./terms";
import { isRelief } from "./relief/objects";
import { visualGuide } from "./visual/guides";
import { scienceArticles, scienceButton, scienceFor, scienceTitle, scienceTopics } from "./science/topics";
import { openScience } from "./science/dialog";

type ArticleSection = Section | "visual";
let visual: AbortController | undefined;
type IndexPage = { category?: Category | "science"; query: string };
type Page = { source: string } | { article: string; section?: ArticleSection } | IndexPage;
const focusable = 'button:not([disabled]), a[href], input, summary, [tabindex="0"]';
let history: Page[] = [];
let reader: HTMLElement | null = null;
let returnFocus: HTMLElement | null = null;
let onReaderClose: (() => void) | undefined;
let backdrop: HTMLElement[] = [];

const popover = document.createElement("aside");
popover.id = "wiki-popover";
popover.className = "wiki-popover";
popover.hidden = true;
popover.setAttribute("role", "dialog");
popover.setAttribute("aria-label", wt("wiki.definition"));
let term: HTMLButtonElement | null = null;
let pinned = false;
let hideTimer = 0;

export function openWiki(id?: string, origin?: HTMLElement, afterClose?: () => void): void {
  if (id && !articlesById.has(id)) return;
  if (!reader) {
    onReaderClose = afterClose;
    returnFocus = origin ?? (document.activeElement as HTMLElement | null);
    const viewer = document.querySelector<HTMLElement>(".img")!;
    backdrop = [...document.querySelectorAll<HTMLElement>(".top, .side, .card, .grip, .status-bar"),
      ...viewer.querySelectorAll<HTMLElement>(":scope > *")].filter(element => !element.inert);
    for (const element of backdrop) element.inert = true;
    reader = document.createElement("article");
    reader.className = "fiche";
    reader.setAttribute("role", "dialog");
    reader.setAttribute("aria-modal", "true");
    reader.setAttribute("aria-labelledby", "wiki-title");
    viewer.append(reader);
    document.body.classList.add("wiki");
    reader.addEventListener("scroll", () => { if (pinned) placePopover(); else hidePopover(); });
  }
  hidePopover();
  history.push(id ? { article: id } : { query: "" });
  renderPage(id ? ".wiki-title" : "#wiki-search");
}

export function closeFiche(): void {
  if (!reader) return;
  hidePopover();
  visual?.abort();
  visual = undefined;
  reader.remove();
  reader = null;
  history = [];
  for (const element of backdrop) element.inert = false;
  backdrop = [];
  document.body.classList.remove("wiki");
  const focus = returnFocus?.isConnected ? returnFocus : document.getElementById("wiki");
  focus?.focus({ preventScroll: true });
  hidePopover();
  returnFocus = null;
  const afterClose = onReaderClose;
  onReaderClose = undefined;
  afterClose?.();
}

function renderPage(focus: string): void {
  visual?.abort();
  visual = undefined;
  const box = reader!;
  const page = history.at(-1)!;
  box.innerHTML = `
    <div class="wiki-nav">
      ${history.length > 1 ? `<button type="button" class="btn ghost" data-wiki-back>${wt("wiki.back")}</button>` : ""}
      <button type="button" class="fclose" aria-label="${wt("wiki.close")}">✕</button>
    </div>
    <div class="wiki-page"></div>`;
  box.querySelector(".fclose")!.addEventListener("click", closeFiche);
  box.querySelector("[data-wiki-back]")?.addEventListener("click", () => {
    hidePopover();
    history.pop();
    const previous = history.at(-1)!;
    renderPage("query" in previous ? "#wiki-search" : ".wiki-title");
  });
  const content = box.querySelector<HTMLElement>(".wiki-page")!;
  if ("source" in page) {
    content.innerHTML = '<h2 class="wiki-title" id="wiki-title" tabindex="-1"></h2><pre tabindex="0"><code></code></pre>';
    content.querySelector("h2")!.textContent = page.source.split("/").at(-1)!;
    content.querySelector("code")!.textContent = articleSources.get(page.source)!;
  } else if ("article" in page) {
    const article = articlesById.get(page.article)!;
    const visibility = constellationSection(article.id, localStorage.getItem("hp.observerLatitude"), sessionLanguage);
    renderArticle(content, visibility ? {...article, sections: {idea: visibility}} : article, page);
  }
  else renderIndex(content, page);
  box.scrollTop = 0;
  box.querySelector<HTMLElement>(focus)?.focus({ preventScroll: true });
}

function renderIndex(container: HTMLElement, page: IndexPage): void {
  const filters = [undefined, ...categories, "science"] as const;
  container.innerHTML = `
    <h2 class="wiki-title" id="wiki-title">Mini-wiki</h2>
    <div class="wiki-search">
      <label for="wiki-search">${wt("wiki.search")}</label>
      <input id="wiki-search" type="search" placeholder="${wt("wiki.placeholder")}" autocomplete="off">
    </div>
    <div class="view-tabs wiki-tabs wiki-categories" role="group" aria-label="${wt("wiki.categories")}">
      ${filters.map((id, i) => `<button type="button" data-category="${i}">${id === "science" ? "Σ " + wt("wiki.science.category") : id ? categoryLabel(id) : wt("wiki.all")}</button>`).join("")}
    </div>
    <p class="wiki-count" role="status"></p>
    <ul class="wiki-results"></ul>`;
  const field = container.querySelector<HTMLInputElement>("input")!;
  const buttons = [...container.querySelectorAll<HTMLButtonElement>("[data-category]")];
  const list = container.querySelector(".wiki-results")!;
  const count = container.querySelector(".wiki-count")!;
  field.value = page.query;
  function refresh(): void {
    const category = page.category;
    const science = category === "science";
    const results = science
      ? searchArticles(scienceTopics.map(topic => {
          const article = articlesById.get(scienceArticles[topic])!;
          return { ...article, title: scienceTitle(topic), related: [...article.related, article.title] };
        }), page.query)
      : searchArticles(articles, page.query, category);
    count.textContent = wt("wiki.count", { count: results.length });
    list.innerHTML = results.map(article => `<li><button type="button" ${science ? `data-science="${scienceFor(article.id)}" aria-haspopup="dialog"` : `data-wiki-article="${article.id}"`}>
      <span class="frub">${science ? "Σ " + wt("wiki.science.category") : categoryLabel(article.category)}</span><strong>${escapeHtml(article.title)}</strong>
      <span>${escapeHtml(plainText(article.summary))}</span>
    </button></li>`).join("");
    buttons.forEach((button, index) => button.setAttribute("aria-pressed", String(filters[index] === page.category)));
  }
  field.addEventListener("input", () => {
    page.query = field.value;
    refresh();
  });
  buttons.forEach((button, index) => button.addEventListener("click", () => {
    page.category = filters[index];
    refresh();
  }));
  refresh();
}

function renderArticle(container: HTMLElement, article: Article, page: { section?: ArticleSection }): void {
  container.innerHTML = `
    <small class="frub">Mini-wiki · ${categoryLabel(article.category)}</small>
    <div class="science-pair"><h2 class="wiki-title" id="wiki-title" tabindex="-1">${escapeHtml(article.title)}
      ${article.image ? `<span>${escapeHtml(article.image.catalog)}</span>` : ""}</h2>${scienceButton(scienceFor(article.id))}</div>
    <p class="big">${rich(article.summary)}</p>
    <div id="wiki-article-content" class="wiki-markdown" tabindex="0"></div>`;
  // Un lecteur d’écran doit prononcer en anglais une fiche pas encore traduite.
  if (article.untranslated) for (const part of container.querySelectorAll<HTMLElement>("h2, .big, #wiki-article-content")) part.lang = "en";
  const content = container.querySelector<HTMLElement>("#wiki-article-content")!;
  const sections = (Object.keys(sectionNames) as Section[]).filter(section => section === "idea" || article.sections[section]?.trim());
  const items: [ArticleSection, string][] = sections.map(section => [section, sectionLabel(section)]);
  const guide = isRelief(article.id) ? "relief" : visualGuide(article.id);
  if (guide && guide !== "noise") container.querySelector(".big")?.remove();
  if (guide) items.unshift(["visual", wt("wiki.visual")]);
  const tabs = new ViewTabs(items, content, wt("wiki.sections"));
  tabs.element.classList.add("wiki-tabs");
  content.before(tabs.element);
  const show = (section: ArticleSection) => {
    if (section === page.section && content.hasChildNodes()) return;
    visual?.abort();
    visual = undefined;
    hidePopover();
    page.section = section;
    tabs.show(items.length > 1, section);
    if (section === "visual" && guide) {
      visual = new AbortController();
      const { signal } = visual;
      content.textContent = wt("wiki.noise.loading");
      const mount = async () => {
        if (guide === "relief") {
          const { mountRelief } = await import("./relief/view");
          if (!signal.aborted && isRelief(article.id)) mountRelief(content, signal, article.id);
        } else if (guide === "noise") {
          const { mountLesson } = await import("./noise/lesson");
          if (!signal.aborted) mountLesson(content, signal);
        } else if (guide === "crop") {
          const { mountCrop } = await import("./visual/crop");
          if (!signal.aborted) await mountCrop(content, signal);
        } else {
          const { mountComparison } = await import("./visual/comparison");
          if (!signal.aborted) await mountComparison(content, signal, guide);
        }
      };
      void mount().catch(() => {
        if (!signal.aborted) content.textContent = wt("wiki.noise.unavailable");
      });
      return;
    }
    if (section !== "visual") content.innerHTML = (section === "idea" ? imageHtml(article) : "") + renderMarkdown(article.sections[section] ?? "");
  };
  tabs.onSelect = show;
  show(page.section ?? items[0][0]);
}

function skyLabel(sky: ObjectImage["sky"]): string {
  return wt(sky === "les deux" ? "wiki.both" : sky === "nord" ? "wiki.north" : "wiki.south");
}

function imageCredit(image: ObjectImage): string {
  return `${escapeHtml(image.credit)} ·
    <a href="${escapeHtml(image.licenseUrl)}" data-wiki-external>${escapeHtml(image.license)}</a> ·
    <a href="${escapeHtml(image.source)}" data-wiki-external>${escapeHtml(wt("wiki.source", { agency: image.agency }))}</a>`;
}

function imageHtml({ title, image }: Article): string {
  if (!image) return "";
  return `<figure>
    <img src="welcome/${escapeHtml(image.file)}" alt="${escapeHtml(title)}">
    <figcaption class="wcredit">${imageCredit(image)}</figcaption>
  </figure>
  <dl>
    <dt>${wt("wiki.type")}</dt><dd>${escapeHtml(kindLabel(image.kind))}</dd>
    <dt>${wt("wiki.constellation")}</dt><dd>${escapeHtml(image.constellation)}</dd>
    <dt>${wt("wiki.distance")}</dt><dd>${escapeHtml(image.distance)}</dd>
    <dt>${wt("wiki.where")}</dt><dd>${termButton(wt("wiki.declination"), "declinaison")} ${escapeHtml(image.dec)} · ${escapeHtml(skyLabel(image.sky))}</dd>
    <dt>${wt("wiki.telescope")}</dt><dd>${escapeHtml(image.telescope)}</dd>
  </dl>`;
}

function hidePopover(): void {
  window.clearTimeout(hideTimer);
  term?.setAttribute("aria-expanded", "false");
  popover.hidden = true;
  term = null;
  pinned = false;
}

function placePopover(): void {
  if (!term?.isConnected || term.hidden) {
    hidePopover();
    return;
  }
  const rect = term.getBoundingClientRect();
  const bounds = reader?.getBoundingClientRect();
  if (bounds && (rect.bottom < bounds.top || rect.top > bounds.bottom)) {
    hidePopover();
    return;
  }
  const { offsetWidth: width, offsetHeight: height } = popover;
  const above = rect.top - height - 6;
  const below = rect.bottom + 6;
  const preferAbove = term.hasAttribute("data-up") || below + height > window.innerHeight - 8;
  const top = preferAbove && above >= 8 ? above : below;
  popover.style.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - width - 8))}px`;
  popover.style.top = `${Math.max(8, Math.min(top, window.innerHeight - height - 8))}px`;
}

export function moveWikiAnchor(container: HTMLElement): void {
  if (term && container.contains(term)) placePopover();
}

function showPopover(button: HTMLButtonElement): void {
  if (term === button) {
    window.clearTimeout(hideTimer);
    return;
  }
  hidePopover();
  const article = articlesById.get(button.dataset.wikiTerm!);
  if (!article) return;
  term = button;
  button.setAttribute("aria-expanded", "true");
  // Une fenêtre modale passe devant la page : la définition s’y affiche, sans
  // lien vers la fiche, qui s’ouvrirait derrière elle.
  const modal = button.closest<HTMLElement>("dialog");
  (modal ?? document.body).append(popover);
  popover.innerHTML = `<strong>${escapeHtml(article.title)}</strong>
    <p>${escapeHtml(plainText(article.summary))}</p>
    ${modal ? "" : `<button class="btn ghost" type="button" data-wiki-article="${article.id}">${wt("wiki.fullArticle")}</button>`}`;
  popover.hidden = false;
  placePopover();
}

function termFrom(target: EventTarget | null): HTMLButtonElement | null {
  return target instanceof Element ? target.closest<HTMLButtonElement>("[data-wiki-term]") : null;
}

function inPopover(target: EventTarget | null): boolean {
  return target instanceof Node && popover.contains(target);
}

function deferHide(target: EventTarget | null): void {
  if (pinned || inPopover(target) || (term && termFrom(target) === term)) return;
  window.clearTimeout(hideTimer);
  hideTimer = window.setTimeout(hidePopover, 200);
}

export function initWiki(button: HTMLButtonElement): void {
  document.body.append(popover);
  button.addEventListener("click", () => openWiki(undefined, button));
  document.addEventListener("pointerover", e => {
    if (inPopover(e.target)) window.clearTimeout(hideTimer);
    const target = termFrom(e.target);
    if (target && !pinned && e.pointerType !== "touch") showPopover(target);
  });
  document.addEventListener("pointerout", e => {
    if (inPopover(e.target) || (term && termFrom(e.target) === term)) deferHide(e.relatedTarget);
  });
  document.addEventListener("focusin", e => {
    if (inPopover(e.target)) window.clearTimeout(hideTimer);
    const target = termFrom(e.target);
    if (target && !pinned) showPopover(target);
  });
  document.addEventListener("focusout", e => {
    if (inPopover(e.target) || (term && termFrom(e.target) === term)) deferHide(e.relatedTarget);
  });
  document.addEventListener("click", e => {
    if (!(e.target instanceof Element)) return;
    const trigger = e.target.closest<HTMLButtonElement>("button[data-science]");
    if (trigger) {
      const topic = scienceTopics.find(id => id === trigger.dataset.science);
      hidePopover();
      if (topic) void openScience(topic, trigger);
      return;
    }
    const target = termFrom(e.target);
    if (target) {
      e.preventDefault();
      if (target === term && pinned) hidePopover();
      else {
        showPopover(target);
        pinned = true;
        if (e.detail === 0) popover.querySelector("button")?.focus();
      }
      return;
    }
    const link = e.target.closest<HTMLButtonElement>("[data-wiki-article]");
    if (link) {
      openWiki(link.dataset.wikiArticle!, inPopover(link) ? term ?? undefined : link);
      return;
    }
    const source = e.target.closest<HTMLAnchorElement>("a[data-wiki-source]")?.dataset.wikiSource;
    if (source && reader && articleSources.has(source)) {
      e.preventDefault();
      hidePopover();
      history.push({ source });
      renderPage(".wiki-title");
      return;
    }
    const external = e.target.closest<HTMLAnchorElement>("a[data-wiki-external]");
    if (external) {
      e.preventDefault();
      if (external.protocol === "https:") void openUrl(external.href).catch(error => console.error(error));
    }
    if (!inPopover(e.target)) hidePopover();
  });
  window.addEventListener("resize", () => { if (term) placePopover(); });
  document.addEventListener("scroll", e => {
    if (term && !inPopover(e.target)) placePopover();
  }, true);
  new MutationObserver(() => { if (term && !term.isConnected) hidePopover(); })
    .observe(document.body, { childList: true, subtree: true });
  document.addEventListener("keydown", e => {
    if (e.key === "Escape" && (!popover.hidden || reader)) {
      e.preventDefault();
      e.stopPropagation();
      if (popover.hidden) closeFiche();
      else {
        const previous = term;
        if (inPopover(document.activeElement)) previous?.focus();
        hidePopover();
      }
      return;
    }
    const focusedTerm = termFrom(e.target);
    if (e.key === "ArrowDown" && focusedTerm) {
      e.preventDefault();
      showPopover(focusedTerm);
      pinned = true;
      popover.querySelector("button")?.focus();
      return;
    }
    if (!reader) return;
    e.stopPropagation();
    if (e.key !== "Tab") return;
    const elements = [...reader.querySelectorAll<HTMLElement>(focusable)]
      .filter(el => el.tabIndex >= 0 && el.getClientRects().length);
    if (!popover.hidden && pinned && term) {
      const link = popover.querySelector("button")!;
      elements.splice(elements.indexOf(term) + 1, 0, link);
    }
    const index = elements.indexOf(document.activeElement as HTMLElement);
    const next = index < 0 ? (e.shiftKey ? elements.length - 1 : 0)
      : (index + (e.shiftKey ? -1 : 1) + elements.length) % elements.length;
    e.preventDefault();
    elements[next]?.focus();
  });
}
