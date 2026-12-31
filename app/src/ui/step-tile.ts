import { escapeHtml, t } from "../i18n/session.ts";
// <hp-step-tile> : une étape dans la colonne de gauche.
// L'état se lit sur la tuile (validé au mockup 1) : en cours = ambre et plus grande,
// à faire = estompée, faite = verte avec une coche, passée = pointillés.
// Le texte de l'état n'est pas affiché : il est donné au survol et au lecteur d'écran.

import { stepNumber } from "./step-panel";
import type { StepView } from "../types";
import { SPINNER, icon, picto } from "./icons";
import { stepName } from "./step-text.ts";

const STATE_TEXT = { done: t("steps.stepTile.done"), skipped: t("steps.stepTile.skipped"), todo: t("steps.stepTile.toDo") } as const;

export class StepTile extends HTMLElement {
  #step: StepView | null = null;
  #current = false;
  #active = false;

  set active(value: boolean) { this.#active = value; this.render(); }

  set step(s: StepView) {
    this.#step = s;
    this.render();
  }

  set current(v: boolean) {
    this.#current = v;
    this.render();
  }

  #wired = false;

  connectedCallback(): void {
    if (this.#wired) return;
    this.#wired = true;
    this.setAttribute("role", "button");
    this.tabIndex = 0;
    this.addEventListener("click", () => this.select());
    this.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        this.select();
      }
    });
  }

  private select(): void {
    if (this.#step) this.dispatchEvent(new CustomEvent("select-step", { detail: this.#step.number, bubbles: true }));
  }

  private render(): void {
    const s = this.#step;
    if (!s) return;
    // L'étape choisie et encore à faire est « en cours » ; une étape faite garde sa coche verte.
    const now = this.#active && s.state === "todo";
    const cls = now ? "now" : s.state === "done" ? "done" : s.state === "skipped" ? "skip" : "todo";
    this.className = `st ${cls}${this.#current || this.#active ? " sel" : ""}`;
    const stateText = now ? t("steps.stepTile.inProgress") : STATE_TEXT[s.state];
    const name = stepName(s);
    const number = stepNumber(s.number);
    const optional = t("steps.stepTile.optional");
    const label = t("steps.stepTile.description", { number, step: name, optional: s.optional ? " " + optional : "", state: stateText });
    this.title = label;
    this.setAttribute("aria-label", label);
    this.setAttribute("aria-current", this.#current ? "step" : "false");
    const badge = now
      ? `<span class="bd" style="color:var(--run)">${SPINNER}</span>`
      : s.state === "done"
        ? `<span class="bd" style="color:var(--ok)">${icon("ok")}</span>`
        : "";
    const preview = !this.#active && s.state === "done" ? s.previewSd : null;
    const jpeg = preview?.dataUrl.startsWith("data:image/jpeg;base64,") ? preview.dataUrl : null;
    this.classList.toggle("has-preview", !!jpeg);
    this.innerHTML = `<span class="tile" aria-hidden="true">${jpeg ? `<span class="step-photo"><img src="${escapeHtml(jpeg)}" alt="" decoding="async"></span>` : picto(s.key)}${badge}</span>
      <span class="nm"><b>${number}. ${escapeHtml(name)}</b>${s.optional ? `<span class="opt">${optional}</span>` : ""}</span>`;
  }
}

customElements.define("hp-step-tile", StepTile);
