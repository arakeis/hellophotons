import { bindSaved, mountSpectrumEditor } from "./spectrum-editor.ts";
import { candidateDiagram, characteristics, handleCharacteristics } from "./filter-characteristics.ts";
import { escapeHtml as e, t } from "../i18n/session.ts";
import {
  changeFilter,
  entries,
  filterCatalogue,
  isPersonal,
  library,
  matchFilters,
  normalizeFilter,
  physicalKinds,
  resolveFilter,
  selectFilter,
  title,
  type Change,
  type Entry,
  type FilterChoice,
  type PersonalFields,
  type Physical,
} from "./filter-model.ts";

const categoryKeys = {
  unknown: "unknown",
  broadband: "broadband",
  "uv-ir": "uvIr",
  "light-pollution": "lightPollution",
  single: "single",
  dual: "dual",
  tri: "tri",
  quad: "quad",
  multi: "multi",
} as const;
export function physical(r: Entry) {
  return t(`steps.library.${categoryKeys[r.physicalKind as Physical]}`);
}
const origin = (r: Entry) => t(isPersonal(r) ? "steps.library.personal" : "steps.library.builtIn");
type Tab = "suggested" | "all" | "mine";
type Page = "list" | "detail" | "edit" | "remove";
const button = (action: string, text: string, style = "filter-link") =>
  `<button type="button" class="${style}" data-picker="${action}">${e(text)}</button>`;

export function validateEntry(fields: PersonalFields, id?: string) {
  const full = title(fields),
    names = [full, ...fields.aliases];
  const invalid = (s: string) => !normalizeFilter(s) || s.length > 66 || /[\x00-\x1f\x7f]/.test(s);
  const reserved = (s: string) => ["composition", "generic"].includes(resolveFilter(s).status);
  const nameError =
    invalid(fields.model) || invalid(full) || (fields.manufacturer && invalid(fields.manufacturer))
      ? t("steps.library.nameError")
      : reserved(full)
        ? t("steps.library.reserved")
        : "";
  const aliasError =
    fields.aliases.length > 32 ||
    fields.aliases.some(invalid) ||
    new Set(names.map(normalizeFilter)).size !== names.length
      ? t("steps.library.aliasError")
      : fields.aliases.some(reserved)
        ? t("steps.library.reserved")
        : "";
  const conflicts = names.flatMap((name) => {
    const matches = matchFilters(name).filter((r) => r.id !== id);
    return matches.length
      ? [
          t("steps.library.collision", {
            name,
            models: matches.map((r) => title(r) + " (" + origin(r) + ")").join(" · "),
          }),
        ]
      : [];
  });
  return { nameError, aliasError, conflicts };
}

interface Options {
  raw: string;
  rawLabel: string;
  scope: string;
  saved: boolean;
  details: (r: Entry) => string;
  manual: () => void;
  use: (c: FilterChoice) => void;
  refresh: () => void;
}

/** Volet indépendant du rendu des tuiles d’empilement. Le dialogue natif retient le focus. */
export function openFilterPicker(opts: Options) {
  const dialog = document.createElement("dialog");
  dialog.className = "filter-picker";
  dialog.setAttribute("aria-labelledby", "filter-title");
  const find = <T extends HTMLElement = HTMLElement>(s: string) => dialog.querySelector<T>(s)!;
  let editor: ReturnType<typeof mountSpectrumEditor> | undefined;
  let page: Page = "list",
    active: Entry | undefined,
    query = "",
    pending = false,
    changed = false;
  let tab: Tab = matchFilters(opts.raw).length ? "suggested" : "all";
  const header = (name: string) => `<div class="fp-row"><h2 id="filter-title" tabindex="-1">${e(name)}</h2>
    ${button("close", t("common.close"))}</div>`;
  const source = `<div class="fp-source"><small>${e(t("steps.filter.raw"))}</small><strong>${e(opts.rawLabel)}</strong></div>`;
  const backButton = button("back", "‹ " + t("steps.library.back"));
  const status = () =>
    library.readOnly || library.recovered
      ? `<p class="fp-warning" role="status">${e(t(library.readOnly ? "steps.library.readOnly" : "steps.library.recovered"))}</p>`
      : "";
  function show(content: string, focus = "#filter-title") {
    editor = undefined;
    dialog.innerHTML = content;
    dialog.scrollTop = 0;
    if (dialog.open) (find(focus) ?? find("#filter-title")).focus();
  }
  function finish(action?: () => void) {
    if (pending) return;
    dialog.close();
    dialog.remove();
    if (action) action();
    else if (changed) opts.refresh();
  }
  function renderRows() {
    const list = tab === "suggested" ? matchFilters(opts.raw) : tab === "mine" ? library.records : entries();
    const needle = normalizeFilter(query);
    const rows = list.filter((r) => [title(r), ...r.aliases].some((s) => normalizeFilter(s).includes(needle)));
    dialog
      .querySelectorAll<HTMLButtonElement>("[data-tab]")
      .forEach((b) => b.setAttribute("aria-pressed", String(tab === b.dataset.tab)));
    find(".fp-list").innerHTML =
      rows
        .map(
          (r) => `<button type="button" class="fp-item" data-id="${e(r.id)}">
      <b>${e(title(r))}</b><small>${e(origin(r))} · ${e(physical(r))}</small><span aria-hidden="true">›</span>
      ${tab === "suggested" && rows.length > 1 && !isPersonal(r) ? candidateDiagram(r) : ""}</button>`,
        )
        .join("") ||
      `<p role="status">${e(t(tab === "mine" && !library.records.length ? "steps.library.empty" : "steps.library.searchEmpty"))}</p>`;
    find(".fp-list").scrollTop = 0;
  }
  function list(restore?: string) {
    page = "list";
    const count = matchFilters(opts.raw).length;
    if (!count && tab === "suggested") tab = "all";
    const tabButton = (key: Tab, n: number) =>
      `<button type="button" data-tab="${key}">${e(t(`steps.library.${key}`))} <small>${n}</small></button>`;
    show(
      `${header(t("steps.library.choose"))}${source}
      ${count > 1 ? `<p class="fp-warning">${e(t("steps.library.pickOne"))}</p>` : ""}${status()}
      <input type="search" data-search autocomplete="off" aria-label="${e(t("steps.library.search"))}"
        placeholder="${e(t("steps.library.search"))}" value="${e(query)}">
      <div class="fp-tabs">${count ? tabButton("suggested", count) : ""}${tabButton("all", entries().length)}${tabButton("mine", library.records.length)}</div>
      <div class="fp-list"></div>
      ${library.readOnly ? "" : button("new", "＋ " + t("steps.library.add"))}
      ${button("manual", t("steps.library.manual"))}
      <footer><small>${e(opts.scope)}</small>${button("close", t(opts.saved ? "steps.filter.cancel" : "steps.library.leave"), "btn ghost")}</footer>`,
      "[data-search]",
    );
    renderRows();
    if (restore) (find(`[data-id="${CSS.escape(restore)}"]`) ?? find("[data-search]")).focus();
    find<HTMLInputElement>("[data-search]").oninput = (event) => {
      query = (event.target as HTMLInputElement).value;
      if (query && tab === "suggested") tab = "all";
      renderRows();
    };
  }
  function detail(r: Entry, saved = false) {
    page = "detail";
    active = r;
    if (!isPersonal(r)) {
      show(`<div class="fp-row">${backButton}${button("close", t("common.close"))}</div>
        <div class="fc-raw">${e(t("steps.filter.raw"))} · <strong>${e(opts.rawLabel)}</strong></div>
        <header><span>${e(r.manufacturer)} · ${e(physical(r))}</span><h2 id="filter-title" tabindex="-1">${e(r.model)}</h2></header>
        ${characteristics(r, true)}
        ${r.aliases.length ? `<details class="fc-aliases"><summary>${e(t("steps.catalogue.aliases"))}</summary>${e(r.aliases.join(" · "))}</details>` : ""}
        ${library.readOnly ? "" : button("copy", t("steps.library.copy"))}
        <footer><small>${e(opts.scope)}</small>${button("use", t("steps.filter.use"), "btn reco")}</footer>`);
      return;
    }
    show(`${header(title(r))}<div class="fp-row">${backButton}<small>${e(origin(r))} · ${e(physical(r))}</small></div>
      ${saved ? `<p role="status">${e(t("steps.library.saved"))}</p>` : ""}${source}
      ${opts.details(r)}
      ${r.aliases.length ? `<p><small>${e(t("steps.library.aliases"))}</small><br>${e(r.aliases.join(" · "))}</p>` : ""}
      ${
        library.readOnly
          ? ""
          : `<div class="fp-row">${button("edit", t("steps.library.edit"))}
        ${button("remove", t("steps.library.remove"), "filter-link fp-danger")}</div>`
      }
      <footer><small>${e(opts.scope)}</small>${button("use", t("steps.filter.use"), "btn reco")}</footer>`);
    bindSaved(dialog, r.spectrum);
  }
  function back() {
    if (editor?.cancelImport()) return;
    if (pending) return;
    if (page === "list") finish();
    else if (page === "detail") list(active?.id);
    else if (active) detail(active);
    else list();
  }
  async function commit(change: Change) {
    if (pending) return;
    pending = true;
    const fieldset = find<HTMLFieldSetElement>("fieldset");
    fieldset.disabled = true;
    try {
      await changeFilter(change);
      changed = true;
      query = "";
      tab = "mine";
      if (change.action === "delete") {
        active = undefined;
        list();
      } else detail(library.records[library.records.length - 1], true);
    } catch (error) {
      fieldset.disabled = false;
      const code = String(error);
      const key =
        code === "stale" || code === "missing"
          ? "stale"
          : code === "limit"
            ? "limit"
            : code === "conflict"
              ? "conflict"
              : code === "invalid"
                ? "invalid"
                : code === "reserved"
                  ? "reserved"
                  : code === "name"
                    ? "nameError"
                    : code === "aliases"
                      ? "aliasError"
                      : "io";
      find("[data-error]").textContent = t(`steps.library.${key}`);
      find("[data-error]").focus();
    } finally {
      pending = false;
    }
  }
  function edit(r?: Entry) {
    page = "edit";
    const personal = r && isPersonal(r) ? r : undefined;
    const copy = r && !personal;
    const model = r ? r.model + (copy ? " · " + t("steps.library.personal") : "") : query;
    const field = (key: string, label: string, value: string, max: number) => `<label>${e(label)}
      <input name="${key}" maxlength="${max}" autocomplete="off" value="${e(value)}"></label>`;
    show(
      `${header(t(personal ? "steps.library.edit" : copy ? "steps.library.copyTitle" : "steps.library.add"))}
      ${backButton}${copy ? `<p>${e(t("steps.library.copyHint"))}</p>` : ""}
      <form novalidate><fieldset>
      ${field("manufacturer", t("steps.library.manufacturer"), r?.manufacturer ?? "", 66)}
      ${field("model", t("steps.library.model"), model, 66)}
      <p role="alert" data-name-error></p>
      <label>${e(t("steps.library.physical"))}<select name="physicalKind">
      ${physicalKinds.map((k) => `<option value="${k}" ${k === r?.physicalKind ? "selected" : ""}>${e(t(`steps.library.${categoryKeys[k]}`))}</option>`).join("")}</select></label>
      ${field("aliases", t("steps.library.aliases"), personal?.aliases.join(", ") ?? "", 2176)}
      <p role="alert" data-alias-error></p><small>${e(t("steps.library.aliasHint"))}</small>
      ${opts.raw ? button("alias", t("steps.library.addRaw", { name: opts.raw })) : ""}
      <section data-spectrum></section>
      <div data-conflicts aria-live="polite"></div>
      <p role="alert" tabindex="-1" data-error></p>
      <footer><small>${e(t("steps.library.saveHint"))}</small>
        <button class="btn reco" type="submit">${e(t(personal ? "steps.library.update" : "steps.library.save"))}</button>
        ${button("back", t("steps.filter.cancel"))}</footer></fieldset></form>`,
      "[name=model]",
    );
    editor = mountSpectrumEditor(find("[data-spectrum]"), personal?.spectrum);
    const input = (key: string) => find<HTMLInputElement>(`[name=${key}]`);
    const fields = (): PersonalFields => ({
      manufacturer: input("manufacturer").value.trim(),
      model: input("model").value.trim(),
      physicalKind: input("physicalKind").value as Physical,
      aliases: input("aliases")
        .value.replace(/(\d),(?=\d)/g, "$1.")
        .split(",")
        .map((a) => a.trim())
        .filter(Boolean),
    });
    function validate() {
      const values = fields();
      const { nameError, aliasError, conflicts } = validateEntry(values, personal?.id);
      find("[data-name-error]").textContent = nameError;
      find("[data-alias-error]").textContent = aliasError;
      find("[data-error]").textContent = "";
      if (opts.raw)
        find("[data-picker=alias]").hidden = [title(values), ...values.aliases].some(
          (a) => normalizeFilter(a) === normalizeFilter(opts.raw),
        );
      find("[data-conflicts]").innerHTML = conflicts.length
        ? `<p class="fp-warning">${e(conflicts.join(" "))}</p>
        <label class="fp-check"><input type="checkbox" name="shared">${e(t("steps.library.share"))}</label>`
        : "";
      return nameError ? "model" : aliasError ? "aliases" : "";
    }
    const form = find<HTMLFormElement>("form");
    form.oninput = (ev) => {
      if ((ev.target as HTMLInputElement).name !== "shared") validate();
    };
    if (opts.raw)
      find("[data-picker=alias]").onclick = () => {
        input("aliases").value = [...fields().aliases, opts.raw].join(", ");
        validate();
        input("aliases").focus();
      };
    form.onsubmit = (ev) => {
      ev.preventDefault();
      const spectrum = editor!.read();
      if (spectrum === false) return;
      const shared = input("shared")?.checked ?? false;
      const invalid = validate();
      if (invalid) {
        input(invalid).focus();
        return;
      }
      if (input("shared") && !shared) {
        find("[data-error]").textContent = t("steps.library.conflict");
        input("shared").focus();
        return;
      }
      void commit({ action: "save", ...fields(), id: personal?.id, shared, spectrum });
    };
    if (model) validate();
  }
  dialog.onclick = (ev) => {
    const b = (ev.target as Element).closest<HTMLButtonElement>("button");
    if (!b || pending) return;
    if (b.dataset.variant) {
      const variant = filterCatalogue.find(r => r.id === b.dataset.variant);
      if (variant && variant !== active) {
        detail(variant);
        find(`[data-variant="${variant.id}"]`).focus({ preventScroll: true });
      }
      return;
    }
    if (b.dataset.filterSource || b.dataset.mode) {
      handleCharacteristics(b);
      return;
    }
    if (b.dataset.tab) {
      tab = b.dataset.tab as Tab;
      query = "";
      find<HTMLInputElement>("[data-search]").value = "";
      renderRows();
      return;
    }
    if (b.dataset.id) {
      detail(entries().find((r) => r.id === b.dataset.id)!);
      return;
    }
    switch (b.dataset.picker) {
      case "back":
        back();
        break;
      case "close":
        finish();
        break;
      case "manual":
        finish(opts.manual);
        break;
      case "new":
        active = undefined;
        edit();
        break;
      case "copy":
      case "edit":
        edit(active);
        break;
      case "use":
        finish(() => opts.use(selectFilter(opts.raw, active!)));
        break;
      case "remove":
        page = "remove";
        show(
          `${header(t("steps.library.deleteTitle"))}<b>${e(title(active!))}</b>
          <p>${e(t("steps.library.deleteHint"))}</p><fieldset><p role="alert" data-error tabindex="-1"></p>
          ${button("back", t("steps.filter.cancel"), "btn ghost")}${button("delete", t("steps.library.deleteButton"), "filter-link fp-danger")}</fieldset>`,
          "[data-picker=back]",
        );
        break;
      case "delete":
        void commit({ action: "delete", id: active!.id });
        break;
    }
  };
  dialog.oncancel = (ev) => {
    ev.preventDefault();
    back();
  };
  dialog.onkeydown = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Escape") {
      ev.preventDefault();
      if (!ev.repeat) back();
    }
  };
  document.body.append(dialog);
  list();
  dialog.showModal();
  find("[data-search]").focus();
}
