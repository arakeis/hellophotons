// <hp-welcome> : l'écran d'accueil de la zone centrale, avant d'ouvrir une image.
// La zone centrale est réservée aux images : on y montre une belle image (NASA ou ESA),
// différente à chaque démarrage, avec sa description et son crédit.
// « Lire la fiche » ouvre la fiche de l'objet au centre, comme le mini-wiki (mockup du panneau élargi).

import { pickShot, skyLabel, type Shot } from "../welcome/gallery";
import { escapeHtml as esc, rich } from "../wiki/terms";
import { imageCredit, openWiki } from "../wiki/ui";

export class Welcome extends HTMLElement {
  #shot: Shot | null = null;

  connectedCallback(): void {
    if (this.#shot) return;
    this.#shot = pickShot();
    this.render();
  }

  get shot(): Shot | null {
    return this.#shot;
  }

  private render(): void {
    const s = this.#shot!;
    this.innerHTML = `
      <img class="wimg" src="welcome/${s.file}" alt="${esc(s.name)} (${esc(s.catalog)}), image ${esc(s.telescope)}" />
      <div class="wcap">
        <small>Image du jour · ${esc(s.telescope)} · ${s.agency}</small>
        <h1>${esc(s.name)} <span>${esc(s.catalog)}</span></h1>
        <p>${rich(s.summary, true)}</p>
        <p class="wmeta">${esc(cap(s.kind))} · ${esc(s.constellation)} · ${esc(s.distance)} · ${rich("[[Déclinaison|declinaison]] ", true)}${esc(s.dec)} · ${esc(skyLabel(s.sky))}</p>
        <div class="wact">
          <button type="button" class="btn ghost" data-a="fiche">Lire la fiche</button>
          <span class="whint">Pour commencer, ouvre ton image dans le panneau de droite.</span>
        </div>
        <p class="wcredit">Crédit : ${imageCredit(s)}</p>
      </div>`;
    this.querySelector('[data-a="fiche"]')!.addEventListener("click", () => openWiki(s.id));
  }
}

function cap(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

customElements.define("hp-welcome", Welcome);
