import { kindLabel, wt } from "../wiki/labels";
import { pickShot, skyLabel, type Shot } from "../welcome/gallery";
import { escapeHtml as esc, rich, termButton } from "../wiki/terms";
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
      <img class="wimg" src="welcome/${esc(s.file)}" alt="${esc(wt("wiki.alt", { name: s.name, catalogue: s.catalog, telescope: s.telescope }))}" />
      <div class="wcap">
        <small>${esc(wt("wiki.photo", { telescope: s.telescope, agency: s.agency }))}</small>
        <h1>${esc(s.name)} <span>${esc(s.catalog)}</span></h1>
        <p>${rich(s.summary, true)}</p>
        <p class="wmeta">${esc(kindLabel(s.kind))} · ${esc(s.constellation)} · ${esc(s.distance)} · ${termButton(wt("wiki.declination"), "declinaison", true)} ${esc(s.dec)} · ${esc(skyLabel(s.sky))}</p>
        <div class="wact">
          <button type="button" class="btn ghost" data-a="fiche">${wt("wiki.article")}</button>
          <span class="whint">${wt("wiki.start")}</span>
        </div>
        <p class="wcredit">${wt("wiki.credit")} ${imageCredit(s)}</p>
      </div>`;
    this.querySelector('[data-a="fiche"]')!.addEventListener("click", () => openWiki(s.id));
  }
}

customElements.define("hp-welcome", Welcome);
