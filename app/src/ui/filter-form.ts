import { openUrl } from "@tauri-apps/plugin-opener";
import { escapeHtml as e, t, sessionLanguage, display } from "../i18n/session.ts";
import { normalizeFilter, classifyFilter, sameFilterChoice, filterChoice, filterKinds, filterResolved, matchFilters, filterCatalogue, type FilterChoice, type FilterKind } from "./filter-model.ts";

const kindKeys = {
  unknown: "steps.filter.kind.unknown", broadband: "steps.filter.kind.broadband",
  "uv-ir": "steps.filter.kind.uvIr", "light-pollution": "steps.filter.kind.lightPollution",
  "dual-band": "steps.filter.kind.dualBand", multiband: "steps.filter.kind.multiband", none: "steps.filter.kind.none",
} as const;

/** Formulaire commun, sans bibliothèque ni effet sur l'en-tête source. */
export class FilterForm {
  private raw = "";
  private saved: FilterChoice | null = null;
  private scope = "";
  private key = "";
  private mixed = false;
  private draft?: FilterChoice;
  reset() { this.draft = undefined; }
  private get editing() { return !!this.draft; }
  onChange = () => {};
  onSave: (choice: FilterChoice) => void = () => {};

  load(key: string, raw: string | null | undefined, choice: FilterChoice | null | undefined, scope: string, mixed = false) {
    const saved = choice?.confirmed ? choice : null;
    if (this.key !== key || this.mixed !== mixed || this.raw !== (raw ?? "") || !sameFilterChoice(this.saved ?? undefined, saved ?? undefined)) this.reset();
    this.key = key;
    this.raw = raw ?? "";
    this.saved = saved;
    this.scope = scope;
    this.mixed = mixed;
  }
  get pending() { return this.editing; }
  html(): string {
    const c = this.saved ?? filterChoice(this.raw);
    const draft = this.draft ?? c;
    const resolved = filterResolved(c.kind);
    const knownMulti = c.kind === "multiband" && matchFilters(c.name).length === 1;
    const composition = !this.saved && ["sho", "hoo"].includes(normalizeFilter(this.raw));
    const detected = composition ? "composition" : this.mixed ? "mixed" : !this.raw.trim() ? "absent" : knownMulti ? "unsupported"
      : c.kind === "multiband" ? "ambiguous" : resolved ? "known" : "unknown";
    const status = this.saved ? resolved || knownMulti ? "chosen" : "stillUnknown" : detected;
    const description = this.saved ? t("steps.filter.chosenName", { name: c.name || t(kindKeys[c.kind]) })
      : t(`steps.filter.description.${detected}`);
    const raw = this.mixed ? t("steps.filter.mixedValues") : this.raw || t("steps.filter.notSpecified");
    const list = this.key.startsWith("stack:") ? "stack-filter-models" : "image-filter-models";
    return `<section class="filter-choice" aria-label="${e(t("steps.colorForm.filter"))}">
      <div class="filter-heading"><span class="filter-symbol ${resolved ? "resolved" : ""}" aria-hidden="true">${resolved ? "i" : "?"}</span><b>${e(t(`steps.filter.status.${status}`))}</b>
      ${!this.editing && (resolved || composition || this.saved) ? `<button type="button" class="filter-link" data-filter-edit>${e(t("steps.filter.modify"))}</button>` : ""}</div>
      <p class="filter-raw"><small>${e(t("steps.filter.raw"))}</small><strong>${e(raw)}</strong></p>
      <p>${e(description)}</p>${this.saved ? `<p>${e(t("steps.filter.interpretation"))} ${e(t(kindKeys[c.kind]))}</p>` : ""}
      ${this.editing ? `<div class="filter-editor"><label>${e(t("steps.filter.name"))}<input data-filter-name maxlength="66" value="${e(draft.name.slice(0,66))}" autocomplete="off" list="${list}"><datalist id="${list}">${filterCatalogue.map(r => `<option value="${e(r.manufacturer + " " + r.model)}"></option>`).join("")}</datalist></label>
      <label>${e(t("steps.filter.knowledge"))}<select data-filter-kind>${filterKinds.map(k => `<option value="${k}" ${k === draft.kind ? "selected" : ""}>${e(t(kindKeys[k]))}</option>`).join("")}</select></label>
      <small>${e(t("steps.filter.chooseByFilter"))}</small><p class="filter-warning" data-filter-kind-note>${e(this.note(draft.kind))}</p>
      <div class="filter-buttons"><button type="button" class="btn reco" data-filter-save>${e(t("steps.filter.use"))}</button><button type="button" class="btn ghost" data-filter-cancel>${e(t("steps.filter.cancel"))}</button></div><p class="filter-error" role="alert"></p></div>`
        : !resolved && !composition && !this.saved ? `<button type="button" class="btn reco" data-filter-edit>${e(t("steps.filter.specify"))}</button>` : ""}
      <div data-filter-details>${this.details(draft.name)}</div>
      <small>${e(this.scope)}</small>${!resolved && !composition && (!knownMulti || this.saved) ? `<p class="filter-warning">${e(t(knownMulti ? "steps.filter.description.unsupported" : "steps.filter.canContinue"))}</p>` : ""}
    </section>`;
  }
  private details(name: string): string {
    const records = matchFilters(name);
    if (!records.length) return "";
    if (records.length > 1) return `<p class="filter-warning">${e(t("steps.filter.multipleModels"))} ${records.map(r => e(r.manufacturer + " " + r.model)).join(" · ")}</p>`;
    const r = records[0], number = (v: number) => display.number(v, { maximumFractionDigits: 2 });
    return `<details class="filter-details"><summary>${e(t("steps.filter.characteristics"))}</summary><b>${e(r.manufacturer + " " + r.model)}</b>
      ${r.passbands.length ? `<ul>${r.passbands.map(b => `<li>${e(b.lines)}${b.centerNm !== null ? " · " + number(b.centerNm) + " nm" : ""}${b.fwhmNm !== null ? " · FWHM " + number(b.fwhmNm) + (b.toleranceNm !== null ? " ± " + number(b.toleranceNm) : "") + " nm" : ""}${b.rangeNm ? " · " + b.rangeNm.map(number).join("–") + " nm" : ""}</li>`).join("")}</ul>` : ""}
      <p>${e(r.notes[sessionLanguage])}</p><small>${e(t("steps.filter.dataLimits"))}</small>
      ${r.sourceUrls.map(url => `<button type="button" class="filter-source filter-link" data-filter-source="${e(url)}">${e(t("steps.filter.manufacturerSource"))}</button>`).join("")}</details>`;
  }
  private note(kind: FilterKind) {
    return t(`steps.filter.note.${kind === "dual-band" ? "dual" : kind === "multiband" ? "multi" : kind === "unknown" ? "unknown" : "known"}`);
  }
  bind(root: HTMLElement) {
    const close = () => { this.reset(); this.onChange(); root.querySelector<HTMLButtonElement>("[data-filter-edit]")?.focus(); };
    root.querySelector<HTMLButtonElement>("[data-filter-edit]")?.addEventListener("click", () => {
      this.draft = { ...(this.saved ?? filterChoice(this.raw)) };
      this.onChange(); root.querySelector<HTMLInputElement>("[data-filter-name]")?.focus();
    });
    root.querySelector<HTMLButtonElement>("[data-filter-cancel]")?.addEventListener("click", close);
    const input = root.querySelector<HTMLInputElement>("[data-filter-name]");
    const kind = root.querySelector<HTMLSelectElement>("[data-filter-kind]");
    const updateKind = () => {
      if (!this.draft || !kind) return;
      this.draft.kind = kind.value as FilterKind;
      root.querySelector("[data-filter-kind-note]")!.textContent = this.note(this.draft.kind);
    };
    kind?.addEventListener("change", updateKind);
    input?.addEventListener("input", () => {
      if (!this.draft || !kind) return;
      this.draft.name = input.value;
      kind.value = classifyFilter(input.value);
      updateKind();
      root.querySelector("[data-filter-details]")!.innerHTML = this.details(input.value);
    });
    root.querySelector("[data-filter-details]")?.addEventListener("click", event => {
      const button = (event.target as Element).closest<HTMLButtonElement>("[data-filter-source]");
      if (button) void openUrl(button.dataset.filterSource!).catch(() => {
        button.textContent = button.dataset.filterSource!;
      });
    });
    const save = () => {
      if (!input || !kind) return;
      const name = input.value.trim(), value = kind.value as FilterKind;
      if (/[\x00-\x1f\x7f]/.test(name) || name.length > 66) {
        root.querySelector(".filter-error")!.textContent = t("steps.filter.invalidName"); return;
      }
      this.reset();
      this.onSave({ raw: this.raw, name: value === "none" ? "" : name, kind: value, confirmed: true });
      root.querySelector<HTMLButtonElement>("[data-filter-edit]")?.focus();
    };
    root.querySelector<HTMLButtonElement>("[data-filter-save]")?.addEventListener("click", save);
    root.querySelector<HTMLElement>(".filter-editor")?.addEventListener("keydown", event => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        close();
      } else if (event.key === "Enter" && event.target === input && !event.isComposing) {
        event.preventDefault();
        save();
      }
    });
  }
}
