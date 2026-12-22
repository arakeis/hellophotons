// Étape 10 · le choix des formats d'export (mockup 10, version simple du lot 4).
//
// L'utilisateur coche les formats ; le bouton « Exporter » du panneau demande ensuite
// un dossier et un nom. Les choix restent en mémoire d'un export à l'autre.
// Parallèle PHP : un formulaire dont on lit les cases cochées avant d'appeler le contrôleur.

import { ADVANCED_SUMMARY } from "./icons";
import { plainText } from "../wiki/content";
import { rich } from "../wiki/terms";

/** Miroir de `hp_io::ExportFormat`. */
export type ExportFormat = "png" | "jpeg" | "tiff16" | "fits" | "xisf";

/** Ce que le panneau envoie à l'application pour exporter. */
export interface ExportOptions {
  formats: ExportFormat[];
  jpegQuality: number;
  recipe: boolean;
  starsAmount?: number;
  starsSize?: number;
  starsV2?: import("./star-controls").StarFinish | null;
  annotation?: AnnotationOptions;
}

export interface ExportWorkspace {
  formats: ExportFormat[];
  jpegQuality: number;
  recipe: boolean;
  annotation: AnnotationOptions;
  appendDate: boolean;
  appendEquipment: boolean;
}

interface AnnotationOptions {
  catalog: boolean;
  galaxies: boolean;
  clusters: boolean;
  nebulae: boolean;
  namedStars: boolean;
  magnitude: number | null;
  marker: "ellipse" | "circle" | "point";
  signature: string;
  corner: string;
  size: number;
  opacity: number;
  cleanCopy: boolean;
  cleanOnly: boolean;
}

const FORMATS: { id: ExportFormat; name: string; use: string }[] = [
  { id: "png", name: "PNG", use: "partager" },
  { id: "jpeg", name: "JPEG", use: "léger" },
  { id: "tiff16", name: "TIFF 16 bits", use: "imprimer, retravailler" },
  { id: "fits", name: "[[FITS]] 32 bits", use: "archive brute" },
  { id: "xisf", name: "[[XISF]] 32 bits", use: "pour PixInsight" },
];

function defaultAnnotation(): AnnotationOptions {
  return {
    catalog: false, galaxies: true, clusters: true, nebulae: true, namedStars: false,
    magnitude: null, marker: "ellipse", signature: localStorage.getItem("hp.signature") ?? "",
    corner: "bottom-right", size: 100, opacity: 80, cleanCopy: false, cleanOnly: false,
  };
}

export class ExportForm {
  #chosen = new Set<ExportFormat>(["png", "tiff16"]);
  #quality = 92;
  #recipe = false;
  #open = false;
  #hasSky = false;
  #decorationOpen = false;
  #equipment = "";
  #date = "";
  #appendEquipment = false;
  #appendDate = false;
  #annotation = defaultAnnotation();

  set hasSky(value: boolean) { this.#hasSky = value; }

  set capture(value: {date?: string | null; equipment?: string} | null) {
    this.#date = value?.date?.slice(0, 10) ?? "";
    this.#equipment = value?.equipment ?? "";
  }
  /** Appelé quand le choix change (le panneau active ou grise le bouton). */
  onChange: () => void = () => {};
  onDecorationChange: () => void = () => {};

  get workspace(): ExportWorkspace {
    return {
      formats: FORMATS.map(f => f.id).filter(id => this.#chosen.has(id)),
      jpegQuality: this.#quality,
      recipe: this.#recipe,
      annotation: {...this.#annotation},
      appendDate: this.#appendDate,
      appendEquipment: this.#appendEquipment,
    };
  }

  set workspace(saved: ExportWorkspace | null) {
    this.#chosen = new Set(saved?.formats ?? ["png", "tiff16"]);
    this.#quality = Math.min(100, Math.max(50, saved?.jpegQuality ?? 92));
    this.#recipe = saved?.recipe ?? false;
    this.#annotation = {
      ...defaultAnnotation(), ...saved?.annotation,
      size: Math.min(200, Math.max(25, saved?.annotation.size ?? 100)),
      opacity: Math.min(100, saved?.annotation.opacity ?? 80),
    };
    this.#appendDate = saved?.appendDate ?? false;
    this.#appendEquipment = saved?.appendEquipment ?? false;
  }

  get options(): ExportOptions {
    return {
      formats: FORMATS.map((f) => f.id).filter((id) => this.#chosen.has(id)),
      jpegQuality: this.#quality,
      recipe: this.#recipe,
      annotation: {...this.#annotation, catalog: this.#hasSky && this.#annotation.catalog,
        signature: [this.#annotation.signature, this.#appendDate && this.#date, this.#appendEquipment && this.#equipment].filter(Boolean).join(" · ")},
    };
  }

  /** Les cases à cocher, à placer avant le bouton. */
  formatsHtml(disabled: boolean): string {
    const boxes = FORMATS.map(f => {
      const termEnd = f.name.includes("]]") ? f.name.indexOf("]]") + 2 : 0;
      const label = `fmt-${f.id}`;
      return `<div class="fmt">
        <input id="${label}" type="checkbox" aria-label="${plainText(f.name)}" data-f="${f.id}"
          ${this.#chosen.has(f.id) ? "checked" : ""} ${disabled ? "disabled" : ""}>
        <b>${rich(f.name.slice(0, termEnd))}<label for="${label}">${f.name.slice(termEnd)}</label></b>
        <label for="${label}"><small>${f.use}</small></label>
      </div>`;
    }).join("");
    return `<div class="blk"><span class="lab">Formats</span><div class="fmts">${boxes}</div></div>`;
  }

  /** Les options avancées, repliées par défaut. */
  advancedHtml(disabled: boolean): string {
    const d = disabled ? "disabled" : "";
    return `
      <details class="adv-box" id="expAdv" ${this.#open ? "open" : ""}>${ADVANCED_SUMMARY}
        <div class="adv">
          <label for="jq">Qualité JPEG <output id="jqo">${this.#quality} %</output></label>
          <input id="jq" type="range" min="50" max="100" step="1" value="${this.#quality}" ${d}>
          <div class="chk"><input type="checkbox" id="rec" aria-label="Exporter une copie JSON de la recette avec les aperçus SD" ${this.#recipe ? "checked" : ""} ${d}>
            <span><label for="rec">Exporter une copie JSON de la</label> ${rich("[[recette]]", true)} <label for="rec">avec les aperçus SD</label></span></div>
        </div>
      </details>`;
  }

  decorationHtml(): string {
    const a = this.#annotation;
    const escape = (value: string) => value.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
    const check = (key: "catalog" | "galaxies" | "clusters" | "nebulae" | "namedStars", label: string) =>
      `<label class="chk"><input type="checkbox" data-decoration="${key}" ${a[key] ? "checked" : ""}>${label}</label>`;
    return `<details class="adv-box" id="export-decoration" ${this.#decorationOpen ? "open" : ""}>
      <summary>Annotations et signature</summary>
      <div class="adv">
      ${this.#hasSky ? `${check("catalog", "Annoter le champ")}
        <div>${check("galaxies", "Galaxies")}${check("clusters", "Amas")}${check("nebulae", "Nébuleuses")}${check("namedStars", "Étoiles du catalogue")}</div>
        <label for="annotation-mag">Magnitude limite</label><input id="annotation-mag" data-decoration="magnitude" type="number" step="0.5" min="0" max="22" value="${a.magnitude ?? ""}">
        <label for="annotation-marker">Repères</label>
        <select id="annotation-marker" data-decoration="marker">${[["ellipse", "Ellipses orientées"], ["circle", "Cercles"], ["point", "Repères simples"]].map(([value, label]) =>
          `<option value="${value}" ${a.marker === value ? "selected" : ""}>${label}</option>`).join("")}</select>` : ""}
      <label for="annotation-signature">Signature</label>
      <input id="annotation-signature" data-decoration="signature" type="text" maxlength="160" value="${escape(a.signature)}">
      ${this.#date ? `<label class="chk"><input type="checkbox" id="signature-date" ${this.#appendDate ? "checked" : ""}>Ajouter la date de prise de vue</label>` : ""}
      ${this.#equipment ? `<label class="chk"><input type="checkbox" id="signature-equipment" ${this.#appendEquipment ? "checked" : ""}>Ajouter le matériel détecté</label>` : ""}
      <label for="annotation-corner">Coin</label>
      <select id="annotation-corner" data-decoration="corner">${[["bottom-right", "Bas droite"], ["bottom-left", "Bas gauche"], ["top-right", "Haut droite"], ["top-left", "Haut gauche"]].map(([value,label]) =>
        `<option value="${value}" ${a.corner === value ? "selected" : ""}>${label}</option>`).join("")}</select>
      <label for="annotation-size">Taille</label><input id="annotation-size" data-decoration="size" type="range" min="25" max="200" value="${a.size}">
      <label for="annotation-opacity">Opacité</label><input id="annotation-opacity" data-decoration="opacity" type="range" min="0" max="100" value="${a.opacity}">
      <label for="annotation-output">Image à exporter</label>
      <select id="annotation-output">
        <option value="decorated" ${!a.cleanOnly && !a.cleanCopy ? "selected" : ""}>Avec annotations et signature</option>
        <option value="clean" ${a.cleanOnly ? "selected" : ""}>Image propre</option>
        <option value="both" ${a.cleanCopy ? "selected" : ""}>Les deux images</option>
      </select>
      <button type="button" class="tb" data-a="finish-preview">Prévisualiser la finition</button>
      </div>
    </details>`;
  }

  /** Branche les cases et le curseur, après que le panneau a inséré le HTML. */
  bind(root: HTMLElement): void {
    root.querySelector<HTMLSelectElement>("#annotation-output")?.addEventListener("change", event => {
      const output = (event.currentTarget as HTMLSelectElement).value;
      this.#annotation.cleanOnly = output === "clean";
      this.#annotation.cleanCopy = output === "both";
    });
    root.querySelector<HTMLDetailsElement>("#export-decoration")?.addEventListener("toggle", event => {
      this.#decorationOpen = (event.currentTarget as HTMLDetailsElement).open;
    });
    root.querySelector<HTMLInputElement>("#signature-date")?.addEventListener("change", event => {
      this.#appendDate = (event.currentTarget as HTMLInputElement).checked;
      this.onDecorationChange();
    });
    root.querySelector<HTMLInputElement>("#signature-equipment")?.addEventListener("change", event => {
      this.#appendEquipment = (event.currentTarget as HTMLInputElement).checked;
      this.onDecorationChange();
    });
    root.querySelectorAll<HTMLInputElement | HTMLSelectElement>("[data-decoration]").forEach(input => {
      input.addEventListener("input", () => {
        const key = input.dataset.decoration as keyof AnnotationOptions;
        const value = input instanceof HTMLInputElement && input.type === "checkbox" ? input.checked
          : input instanceof HTMLInputElement && (input.type === "range" || input.type === "number")
          ? Number.isFinite(input.valueAsNumber) ? input.valueAsNumber : null : input.value;
        Object.assign(this.#annotation, {[key]: value});
        if (key === "signature") localStorage.setItem("hp.signature", input.value);
        this.onDecorationChange();
      });
    });
    root.querySelectorAll<HTMLInputElement>("input[data-f]").forEach((box) =>
      box.addEventListener("change", () => {
        const id = box.dataset.f as ExportFormat;
        if (box.checked) this.#chosen.add(id);
        else this.#chosen.delete(id);
        this.onChange();
      }),
    );
    root.querySelectorAll<HTMLElement>(".fmt").forEach(card => {
      card.addEventListener("click", event => {
        if (event.target instanceof Element && !event.target.closest("button, label, input")) {
          card.querySelector("input")?.click();
        }
      });
    });
    const q = root.querySelector<HTMLInputElement>("#jq");
    q?.addEventListener("input", () => {
      this.#quality = Number(q.value);
      root.querySelector("#jqo")!.textContent = `${this.#quality} %`;
    });
    const rec = root.querySelector<HTMLInputElement>("#rec");
    rec?.addEventListener("change", () => (this.#recipe = rec.checked));
    root.querySelector<HTMLDetailsElement>("#expAdv")?.addEventListener("toggle", (e) => {
      this.#open = (e.target as HTMLDetailsElement).open;
    });
  }
}
