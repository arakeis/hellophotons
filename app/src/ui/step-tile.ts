// <hp-step-tile> : une étape dans la colonne de gauche.
// L'état se lit sur la tuile (validé au mockup 1) : en cours = ambre et plus grande,
// à faire = estompée, faite = verte avec une coche, passée = pointillés.
// Le texte de l'état n'est pas affiché : il est donné au survol et au lecteur d'écran.

import { stepNumber } from "./step-panel";
import type { StepView } from "../types";
import { SPINNER, icon, picto } from "./icons";

const STATE_TEXT = { done: "faite", skipped: "passée", todo: "à faire" } as const;

export class StepTile extends HTMLElement {
  #step: StepView | null = null;
  #current = false;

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
    const now = this.#current && s.state === "todo";
    const cls = now ? "now" : s.state === "done" ? "done" : s.state === "skipped" ? "skip" : "todo";
    this.className = `st ${cls}${this.#current ? " sel" : ""}`;
    const stateText = now ? "en cours" : STATE_TEXT[s.state];
    const label = `${stepNumber(s.number)}. ${s.name}${s.optional ? " (option)" : ""} : ${stateText}`;
    this.title = label;
    this.setAttribute("aria-label", label);
    this.setAttribute("aria-current", this.#current ? "step" : "false");
    const badge = now
      ? `<span class="bd" style="color:var(--run)">${SPINNER}</span>`
      : s.state === "done"
        ? `<span class="bd" style="color:var(--ok)">${icon("ok")}</span>`
        : "";
    this.innerHTML = `<span class="tile" aria-hidden="true">${picto(s.key)}${badge}</span>
      <span class="nm"><b>${stepNumber(s.number)}. ${s.name}</b>${s.optional ? '<span class="opt">(option)</span>' : ""}</span>`;
  }
}

customElements.define("hp-step-tile", StepTile);
