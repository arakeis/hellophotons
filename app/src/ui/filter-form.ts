import { bindSaved, spectrumSummary } from "./spectrum-editor.ts";
import { openUrl } from "@tauri-apps/plugin-opener";
import { escapeHtml as e, t, sessionLanguage, display } from "../i18n/session.ts";
import {
  normalizeFilter,
  classifyFilter,
  sameFilterChoice,
  filterChoice,
  manualFilter,
  validFilterChoice,
  filterKinds,
  filterResolved,
  matchFilters,
  filterCatalogue,
  entries,
  isPersonal,
  title,
  type Entry,
  type FilterChoice,
  type FilterKind,
} from "./filter-model.ts";

import { openFilterPicker, physical } from "./filter-picker.ts";

const kindKeys = {
  unknown: "steps.filter.kind.unknown",
  broadband: "steps.filter.kind.broadband",
  "uv-ir": "steps.filter.kind.uvIr",
  "light-pollution": "steps.filter.kind.lightPollution",
  "dual-band": "steps.filter.kind.dualBand",
  multiband: "steps.filter.kind.multiband",
  none: "steps.filter.kind.none",
} as const;

/** Formulaire commun, sans effet sur l'en-tête source. */
export class FilterForm {
  private raw = "";
  private proposal?: FilterChoice;
  private saved: FilterChoice | null = null;
  private scope = "";
  private key = "";
  private mixed = false;
  private draft?: FilterChoice;
  reset() {
    this.draft = undefined;
  }
  private get editing() {
    return !!this.draft;
  }
  onChange = () => {};
  onSave: (choice: FilterChoice) => void = () => {};

  load(
    key: string,
    raw: string | null | undefined,
    choice: FilterChoice | null | undefined,
    scope: string,
    mixed = false,
  ) {
    const saved = choice?.confirmed ? choice : null;
    if (
      this.key !== key ||
      this.mixed !== mixed ||
      this.raw !== (raw ?? "") ||
      !sameFilterChoice(this.saved ?? undefined, saved ?? undefined)
    )
      this.reset();
    this.key = key;
    this.raw = raw ?? "";
    this.saved = saved;
    this.proposal = choice ?? undefined;
    this.scope = scope;
    this.mixed = mixed;
  }
  get pending() {
    return this.editing;
  }
  private displayed?: Entry;
  html(): string {
    this.displayed = undefined;
    const c = this.saved ?? this.proposal ?? filterChoice(this.raw);
    const draft = this.draft ?? c;
    const resolved = filterResolved(c.kind);
    const records = c.snapshot
      ? c.snapshot.definition && validFilterChoice(c)
        ? [c.snapshot.definition]
        : []
      : c.record
        ? entries().filter((r) => r.id === c.record!.id && r.revision === c.record!.revision)
        : filterCatalogue.filter((r) => title(r) === c.name && r.processingKind === c.kind);
    const displayed = this.editing ? matchFilters(draft.name) : records;
    if (displayed.length === 1) this.displayed = displayed[0];
    const candidates = c.snapshot?.candidates ?? [];
    const personal = records.length === 1 && isPersonal(records[0]);
    const knownMulti = c.kind === "multiband" && records.length === 1;
    const composition = !this.saved && ["sho", "hoo"].includes(normalizeFilter(this.raw));
    const detected = composition
      ? "composition"
      : this.mixed
        ? "mixed"
        : !this.raw.trim()
          ? "absent"
          : knownMulti
            ? "unsupported"
            : c.kind === "multiband" || candidates.length > 1
              ? "ambiguous"
              : resolved
                ? "known"
                : "unknown";
    const status = this.saved ? (resolved || knownMulti || c.record ? "chosen" : "stillUnknown") : detected;
    const description = this.saved
      ? t("steps.filter.chosenName", { name: c.name || t(kindKeys[c.kind]) })
      : personal
        ? title(records[0])
        : t(`steps.filter.description.${detected}`);
    const raw = this.mixed ? t("steps.filter.mixedValues") : this.raw || t("steps.filter.notSpecified");
    const list = this.key.startsWith("stack:") ? "stack-filter-models" : "image-filter-models";
    return `<section class="filter-choice" aria-label="${e(t("steps.colorForm.filter"))}">
      <div class="filter-heading"><span class="filter-symbol ${resolved ? "resolved" : ""}" aria-hidden="true">${resolved ? "i" : "?"}</span><b>${e(personal && !this.saved ? t("steps.library.personalMatch") : t(`steps.filter.status.${status}`))}</b>
      ${!this.editing && (resolved || composition || this.saved) ? `<button type="button" class="filter-link" data-filter-edit>${e(t("steps.filter.modify"))}</button>` : ""}</div>
      <p class="filter-raw"><small>${e(t("steps.filter.raw"))}</small><strong>${e(raw)}</strong></p>
      <p>${e(description)}</p>${this.saved ? `<p>${e(t("steps.filter.interpretation"))} ${e(t(kindKeys[c.kind]))}</p>` : ""}
      ${
        this.editing
          ? `<div class="filter-editor"><label>${e(t("steps.filter.name"))}<input data-filter-name maxlength="66" value="${e(draft.name.slice(0, 66))}" autocomplete="off" list="${list}"><datalist id="${list}">${filterCatalogue.map((r) => `<option value="${e(r.manufacturer + " " + r.model)}"></option>`).join("")}</datalist></label>
      <label>${e(t("steps.filter.knowledge"))}<select data-filter-kind>${filterKinds.map((k) => `<option value="${k}" ${k === draft.kind ? "selected" : ""}>${e(t(kindKeys[k]))}</option>`).join("")}</select></label>
      <small>${e(t("steps.filter.chooseByFilter"))}</small><p class="filter-warning" data-filter-kind-note>${e(this.note(draft.kind))}</p>
      <div class="filter-buttons"><button type="button" class="btn reco" data-filter-save>${e(t("steps.filter.use"))}</button><button type="button" class="btn ghost" data-filter-cancel>${e(t("steps.filter.cancel"))}</button></div><p class="filter-error" role="alert"></p></div>`
          : !resolved && !composition && !this.saved
            ? `<button type="button" class="btn reco" data-filter-edit>${e(t("steps.filter.specify"))}</button>`
            : ""
      }
      <div data-filter-details>${!this.editing && candidates.length ? this.candidates(candidates) : this.details(draft.name, displayed)}</div>
      <small>${e(this.scope)}</small>${!resolved && !composition && (!knownMulti || this.saved) ? `<p class="filter-warning">${e(t(knownMulti ? "steps.filter.description.unsupported" : "steps.filter.canContinue"))}</p>` : ""}
    </section>`;
  }
  private candidates(names: string[]) {
    return `<p class="filter-warning">${e(t("steps.filter.multipleModels"))} ${names.map((name) => e(name)).join(" · ")}</p>`;
  }
  private details(name: string, records: Entry[] = matchFilters(name)): string {
    if (!records.length) return "";
    if (records.length > 1) return this.candidates(records.map(title));
    const r = records[0],
      number = (v: number) => display.number(v, { maximumFractionDigits: 2 });
    if (isPersonal(r))
      return r.spectrum
        ? `<p>${e(physical(r))}</p>${spectrumSummary(r.spectrum)}`
        : `<p>${e(physical(r))} · ${e(t("steps.library.noSpectrum"))}</p>`;
    return `<details class="filter-details"><summary>${e(t("steps.filter.characteristics"))}</summary><b>${e(r.manufacturer + " " + r.model)}</b>
      ${r.passbands.length ? `<ul>${r.passbands.map((b) => `<li>${e(b.lines)}${b.centerNm !== null ? " · " + number(b.centerNm) + " nm" : ""}${b.fwhmNm !== null ? " · FWHM " + number(b.fwhmNm) + (b.toleranceNm !== null ? " ± " + number(b.toleranceNm) : "") + " nm" : ""}${b.rangeNm ? " · " + b.rangeNm.map(number).join("–") + " nm" : ""}</li>`).join("")}</ul>` : ""}
      <p>${e(r.notes[sessionLanguage])}</p><small>${e(t("steps.filter.dataLimits"))}</small>
      ${r.sourceUrls.map((url) => `<button type="button" class="filter-source filter-link" data-filter-source="${e(url)}">${e(t("steps.filter.manufacturerSource"))}</button>`).join("")}</details>`;
  }
  private note(kind: FilterKind) {
    return t(
      `steps.filter.note.${kind === "dual-band" ? "dual" : kind === "multiband" ? "multi" : kind === "unknown" ? "unknown" : "known"}`,
    );
  }
  bind(root: HTMLElement) {
    if (this.displayed && isPersonal(this.displayed)) bindSaved(root, this.displayed.spectrum);
    const close = () => {
      this.reset();
      this.onChange();
      root.querySelector<HTMLButtonElement>("[data-filter-edit]")?.focus();
    };
    const manual = () => {
      this.draft = { ...(this.saved ?? this.proposal ?? filterChoice(this.raw)) };
      this.onChange();
      root.querySelector<HTMLInputElement>("[data-filter-name]")?.focus();
    };
    root.querySelector<HTMLButtonElement>("[data-filter-edit]")?.addEventListener("click", () => {
      const key = this.key;
      openFilterPicker({
        raw: this.raw,
        rawLabel: this.mixed ? t("steps.filter.mixedValues") : this.raw || t("steps.filter.notSpecified"),
        scope: this.scope,
        saved: !!this.saved,
        manual,
        refresh: this.onChange,
        details: (r) => this.details(title(r), [r]),
        use: (choice) => {
          if (this.key !== key) return;
          this.onSave(choice);
          root.querySelector<HTMLButtonElement>("[data-filter-edit]")?.focus();
        },
      });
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
      const records = matchFilters(input.value);
      const details = root.querySelector<HTMLElement>("[data-filter-details]")!;
      details.innerHTML = this.details(input.value, records);
      if (records.length === 1 && isPersonal(records[0])) bindSaved(details, records[0].spectrum);
    });
    root.querySelector("[data-filter-details]")?.addEventListener("click", (event) => {
      const button = (event.target as Element).closest<HTMLButtonElement>("[data-filter-source]");
      if (button)
        void openUrl(button.dataset.filterSource!).catch(() => {
          button.textContent = button.dataset.filterSource!;
        });
    });
    const save = () => {
      if (!input || !kind) return;
      const name = input.value.trim(),
        value = kind.value as FilterKind;
      if (/[\x00-\x1f\x7f]/.test(name) || name.length > 66) {
        root.querySelector(".filter-error")!.textContent = t("steps.filter.invalidName");
        return;
      }
      this.reset();
      this.onSave(manualFilter(this.raw, value === "none" ? "" : name, value));
      root.querySelector<HTMLButtonElement>("[data-filter-edit]")?.focus();
    };
    root.querySelector<HTMLButtonElement>("[data-filter-save]")?.addEventListener("click", save);
    root.querySelector<HTMLElement>(".filter-editor")?.addEventListener("keydown", (event) => {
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
