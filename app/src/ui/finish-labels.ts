import { sessionLanguage } from "../i18n/session.ts";
import { articlesByCatalog } from "../wiki/catalogue";
import { catalogKey } from "../wiki/content";
import { catalogueObjectLabel } from "../wiki/sky-names.ts";
import { termButton } from "../wiki/terms";
import { moveWikiAnchor } from "../wiki/ui";
import type { Viewer } from "../viewer";

export interface FinishLabel {
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export class FinishLabels {
  private readonly layer = document.createElement("div");
  private buttons: { area: FinishLabel; button: HTMLButtonElement }[] = [];
  private lastView: number[] = [];

  constructor(container: HTMLElement) {
    this.layer.className = "finish-labels";
    container.append(this.layer);
  }

  setLabels(labels: FinishLabel[]): void {
    this.layer.replaceChildren();
    this.buttons = labels.flatMap(area => {
      const article = articlesByCatalog.get(catalogKey(area.name));
      if (!article) return [];
      const template = document.createElement("template");
      const name = catalogueObjectLabel(area.name, sessionLanguage);
      template.innerHTML = termButton(name, article.id, true);
      const button = template.content.firstElementChild as HTMLButtonElement;
      button.setAttribute("aria-label", `${name} · ${article.title}`);
      button.hidden = true;
      this.layer.append(button);
      return [{ area, button }];
    });
    this.lastView = [];
  }

  place(view: Viewer["view"], width: number, height: number, dpr: number, split: number | null): void {
    if (!this.buttons.length) return;
    const next = [view.x, view.y, view.scale, width, height, dpr, split ?? -1];
    if (next.every((value, i) => value === this.lastView[i])) return;
    this.lastView = next;
    const scale = view.scale / dpr;
    const boundary = (split ?? 0) * width;
    for (const {area, button} of this.buttons) {
      const left = (area.x - view.x) * scale;
      const top = (area.y - view.y) * scale;
      const x = Math.max(boundary, left);
      const y = Math.max(0, top);
      const w = Math.min(width, left + area.width * scale) - x;
      const h = Math.min(height, top + area.height * scale) - y;
      button.hidden = w <= 0 || h <= 0;
      if (!button.hidden) {
        button.style.left = `${x}px`;
        button.style.top = `${y}px`;
        button.style.width = `${w}px`;
        button.style.height = `${h}px`;
      }
    }
    moveWikiAnchor(this.layer);
  }
}
