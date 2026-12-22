// <hp-action-button> : le bouton principal d'une étape, avec le modèle d'états unique.
// Une couleur = un sens fixe, toujours avec sa forme d'icône :
//   reco (bleu, étoile) · avail (clair, cercle) · run (ambre, anneau qui tourne) · ok (vert, coche) · off (gris, cadenas).

import { SPINNER, icon } from "./icons";

export type ButtonState = "reco" | "avail" | "run" | "ok" | "off";

const ICON = { reco: "reco", avail: "todo", ok: "ok", off: "off" } as const;

export class ActionButton extends HTMLElement {
  #state: ButtonState = "avail";
  #label = "";
  #progress = 0;
  #button = document.createElement("button");

  constructor() {
    super();
    this.#button.type = "button";
    this.#button.addEventListener("click", () => {
      if (this.#state === "reco" || this.#state === "avail") this.dispatchEvent(new Event("run", { bubbles: true }));
    });
  }

  connectedCallback(): void {
    if (!this.#button.isConnected) this.append(this.#button);
    this.render();
  }

  set state(s: ButtonState) {
    this.#state = s;
    this.render();
  }

  get state(): ButtonState {
    return this.#state;
  }

  set label(t: string) {
    this.#label = t;
    this.render();
  }

  /** Progression du calcul, de 0 à 1 (état « run » seulement). */
  set progress(p: number) {
    this.#progress = p;
    const bar = this.#button.querySelector<HTMLElement>(".bar");
    const txt = this.#button.querySelector<HTMLElement>(".txt");
    if (bar && txt) {
      bar.style.width = `${Math.round(p * 100)}%`;
      txt.textContent = this.runText();
    } else this.render();
  }

  private runText(): string {
    return `En cours… ${Math.round(this.#progress * 100)} %`;
  }

  private render(): void {
    const s = this.#state;
    const b = this.#button;
    b.className = `btn ${s}`;
    b.disabled = s === "run" || s === "ok" || s === "off";
    b.setAttribute("aria-busy", String(s === "run"));
    b.innerHTML =
      s === "run"
        ? `<span class="bar" style="width:${Math.round(this.#progress * 100)}%"></span>${SPINNER}<span class="txt">${this.runText()}</span>`
        : `${icon(ICON[s])}<span class="txt">${this.#label}</span>`;
  }
}

customElements.define("hp-action-button", ActionButton);
