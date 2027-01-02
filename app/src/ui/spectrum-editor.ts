import { escapeHtml as e, sessionLanguage, t } from "../i18n/session.ts";
import { decimalSeparator } from "../i18n/format.ts";
import { bindChart, chartMarkup, nm } from "./spectrum-chart.ts";
import {
  maxBands,
  maxBytes,
  parseCurve,
  qualities,
  readBand,
  unknownSource,
  validSpectrum,
  type Band,
  type Curve,
  type Provenance,
  type Quality,
  type Spectrum,
  type Unit,
} from "./filter-spectrum.ts";

const find = <T extends HTMLElement = HTMLElement>(root: HTMLElement, selector: string) =>
  root.querySelector<T>(selector)!;
const value = (root: HTMLElement, key: string) => find<HTMLInputElement>(root, `[data-field="${key}"]`).value;
const quality = (key: Quality) => t(`steps.spectrum.${key}`);
const unitName = (unit: Unit) => t(`steps.spectrum.${unit}`);
const button = (key: string, label: string, cls = "filter-link") =>
  `<button type="button" class="${cls}" data-${key}>${e(label)}</button>`;
function provenance(p: Provenance, curve = false) {
  return `<details class="sp-origin"><summary>${e(t(curve ? "steps.spectrum.curveOrigin" : "steps.spectrum.origin"))}</summary>
 <label>${e(t("steps.spectrum.quality"))}<select data-field="quality">${qualities.map((k) => `<option value="${k}" ${k === p.quality ? "selected" : ""}>${e(quality(k))}</option>`).join("")}</select></label>
 <label>${e(t("steps.spectrum.source"))}<input data-field="source" maxlength="256" value="${e(p.source)}"></label>
 <label>${e(t("steps.spectrum.conditions"))}<input data-field="conditions" maxlength="256" value="${e(p.conditions)}"></label></details>`;
}
function readSource(root: HTMLElement): Provenance {
  return {
    quality: value(root, "quality") as Quality,
    source: value(root, "source").trim(),
    conditions: value(root, "conditions").trim(),
  };
}
let bandId = 0;
function bandFields(b?: Band) {
  const errorId = "sp-error-" + ++bandId;
  const field = (key: string, title: string, x?: number | null) =>
    `<label>${e(title)}<input type="text" aria-describedby="${errorId}" inputmode="decimal" data-field="${key}" value="${x == null ? "" : String(x).replace(".", decimalSeparator(sessionLanguage))}"></label>`;
  return `<div data-band><div class="sp-fields">
 <label>${e(t("steps.spectrum.band"))}<input aria-describedby="${errorId}" data-field="label" maxlength="80" value="${e(b?.label ?? "")}"></label>
 ${field("center", t("steps.spectrum.center"), b?.centerNm)}${field("width", "FWHM", b?.fwhmNm)}
 ${button("drop", "×", "filter-link fp-danger")}</div>
 <details ${b?.rangeNm ? "open" : ""}><summary>${e(t("steps.spectrum.range"))}</summary>
 <div class="sp-pair">${field("low", t("steps.spectrum.low"), b?.rangeNm?.[0])}${field("high", t("steps.spectrum.high"), b?.rangeNm?.[1])}</div></details>
 <p id="${errorId}" role="alert"></p></div>`;
}

const sourceLine = (p: Provenance) =>
  `<p>${[quality(p.quality), p.source, p.conditions].filter(Boolean).map(e).join(" · ")}</p>`;
const fileLine = (c: Curve) => `<p>${e(c.file || t("steps.spectrum.pasted"))} · ${e(unitName(c.unit))}</p>`;
export function spectrumSummary(s: Spectrum) {
  return `<details class="sp-saved"><summary>${e(t("steps.spectrum.title"))}</summary>
 ${chartMarkup()}
 ${s.curve ? fileLine(s.curve) + sourceLine(s.curve.provenance) : ""}
 ${
   s.bands.length
     ? `<strong>${e(t("steps.spectrum.bands"))}</strong>
 ${s.bands.map((b) => `<p>${[b.label, b.centerNm !== null ? t("steps.spectrum.center") + " " + nm(b.centerNm) : "", b.fwhmNm !== null ? "FWHM " + nm(b.fwhmNm) : "", b.rangeNm ? b.rangeNm.map(nm).join(" – ") : ""].filter(Boolean).map(e).join(" · ")}</p>`).join("")}`
     : ""
 }
 ${s.bands.length || !s.curve || s.provenance.quality !== "unverified" || s.provenance.source || s.provenance.conditions ? sourceLine(s.provenance) : ""}
 <small>${e(t("steps.spectrum.only"))}</small></details>`;
}
export function bindSaved(root: HTMLElement, s?: Spectrum) {
  const details = find<HTMLDetailsElement>(root, ".sp-saved");
  if (!details || !s) return;
  // Ne tracer une longue série que si le détail est demandé.
  details.ontoggle = () => {
    if (!details.open) return;
    bindChart(details, s.curve, s.bands);
    details.ontoggle = null;
  };
}

function importer(root: HTMLElement, previous: Curve | undefined, bands: Band[], done: (curve?: Curve) => void) {
  root.innerHTML = `<strong>${e(t(previous ? "steps.spectrum.replace" : "steps.spectrum.import"))}</strong>
 <label>${e(t("steps.spectrum.choose"))}<input type="file" accept=".csv,.txt,text/csv" data-file></label>
 <details><summary>${e(t("steps.spectrum.format"))}</summary><p>${e(t("steps.spectrum.formatHelp"))}</p></details>
 <label>${e(t("steps.spectrum.paste"))}<textarea rows="3" data-csv spellcheck="false" placeholder="nm,transmission"></textarea></label>
 <label>${e(t("steps.spectrum.unit"))}<select data-unit><option value="">${e(t("steps.spectrum.chooseScale"))}</option>
 ${(["fraction", "percent"] as const).map((k) => `<option value="${k}">${e(unitName(k))}</option>`).join("")}</select></label>
 <p data-problem role="alert"></p><div data-preview hidden></div>
 ${provenance(unknownSource(), true)}
 <small>${e(t("steps.spectrum.draft"))}</small>
 <div class="sp-actions">${button("apply", t(previous ? "steps.spectrum.replace" : "steps.spectrum.apply"), "btn reco")}
 ${button("cancel-import", t("steps.filter.cancel"))}</div>`;
  const file = find<HTMLInputElement>(root, "[data-file]"),
    paste = find<HTMLTextAreaElement>(root, "[data-csv]"),
    unit = find<HTMLSelectElement>(root, "[data-unit]");
  const error = find(root, "[data-problem]"),
    plot = find(root, "[data-preview]"),
    apply = find<HTMLButtonElement>(root, "[data-apply]");
  let candidate: Curve | undefined;
  let csv = "",
    name = "",
    generation = 0;
  function preview(problem = "") {
    candidate = undefined;
    apply.disabled = true;
    plot.hidden = true;
    plot.replaceChildren();
    error.textContent = problem;
    if (problem || (!csv && !name)) return;
    const scale = unit.value as Unit;
    try {
      const points = parseCurve(csv, scale);
      candidate = { file: name, unit: scale, points, provenance: unknownSource() };
      plot.innerHTML =
        fileLine(candidate) +
        chartMarkup() +
        (bands.length ? `<small>${e(t("steps.spectrum.reviewBands"))}</small>` : "");
      bindChart(plot, candidate, bands, true);
      plot.hidden = false;
      apply.disabled = false;
    } catch (err) {
      error.textContent = (err as Error).message;
    }
  }
  file.onchange = async () => {
    const selected = file.files?.[0];
    if (!selected) return;
    const request = ++generation;
    csv = name = paste.value = "";
    preview();
    if (selected.size > maxBytes) {
      preview(t("steps.spectrum.tooLarge"));
      return;
    }
    try {
      const bytes = await selected.arrayBuffer();
      if (request !== generation) return;
      csv = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
      name = selected.name;
      preview();
    } catch {
      if (request === generation) preview(t("steps.spectrum.unreadable"));
    }
  };
  paste.oninput = () => {
    generation++;
    file.value = name = "";
    csv = paste.value;
    preview();
  };
  unit.onchange = () => {
    if (csv || name) preview();
  };
  apply.disabled = true;
  apply.onclick = () => {
    if (!candidate) return;
    candidate.provenance = readSource(root);
    if (!validSpectrum({ bands: [], provenance: unknownSource(), curve: candidate })) {
      error.textContent = t("steps.spectrum.metaError");
      return;
    }
    done(candidate);
  };
  find(root, "[data-cancel-import]").onclick = () => done();
  file.focus();
}

export function mountSpectrumEditor(root: HTMLElement, existing?: Spectrum) {
  let curve = existing?.curve;
  root.innerHTML = `<details class="sp-editor" ${existing ? "open" : ""}>
 <summary>${e(t(existing ? "steps.spectrum.editSpectrum" : "steps.spectrum.addSpectrum"))}</summary>
 <div data-content>
 ${chartMarkup()}
 <div data-current></div>
 <div class="fp-row"><strong>${e(t("steps.spectrum.bands"))}</strong>${button("add-band", "+ " + t("steps.spectrum.add"))}</div>
 <div data-bands>${existing?.bands.map(bandFields).join("") ?? ""}</div>
 <small data-limit hidden>${e(t("steps.spectrum.limit"))}</small>
 <small>${e(t("steps.spectrum.help"))}</small>
 <div data-origin>${provenance(existing?.provenance ?? unknownSource())}</div>
 <p data-meta-error role="alert"></p>
 </div><div data-importer hidden></div>
 <small>${e(t("steps.spectrum.only"))}</small></details>`;
  const get = (s: string) => find(root, s);
  const sheet = find<HTMLDetailsElement>(root, ".sp-editor"),
    content = get("[data-content]"),
    pane = get("[data-importer]"),
    current = get("[data-current]"),
    rows = get("[data-bands]"),
    add = find<HTMLButtonElement>(root, "[data-add-band]");
  const footer = find(root.closest("form")!, "footer");
  let invalid: HTMLElement | undefined;
  function bands() {
    invalid = undefined;
    const result: Band[] = [];
    const all = rows.querySelectorAll<HTMLElement>("[data-band]");
    get("[data-limit]").hidden = !(add.disabled = all.length >= maxBands);
    all.forEach((row, i) => {
      const v = (k: string) => value(row, k);
      const b = readBand({ label: v("label"), center: v("center"), width: v("width"), low: v("low"), high: v("high") });
      find(row, "[data-drop]").setAttribute("aria-label", t("steps.spectrum.removeBand", { index: i + 1 }));
      const error = find(row, "[role=alert]");
      row.querySelector("[aria-invalid]")?.removeAttribute("aria-invalid");
      if ("field" in b) {
        const target = find(row, `[data-field="${b.field}"]`);
        target.setAttribute("aria-invalid", "true");
        invalid ??= target;
        error.textContent = b.message;
      } else {
        error.textContent = "";
        result.push(b);
      }
    });
    return result;
  }
  function showCurve() {
    current.innerHTML = `${curve ? fileLine(curve) + provenance(curve.provenance, true) : ""}
    <div class="sp-actions">${button("import", t(curve ? "steps.spectrum.replace" : "steps.spectrum.import"))}
    ${curve ? button("remove-curve", t("steps.spectrum.remove"), "filter-link fp-danger") : ""}</div>`;
    const update = bindChart(content, curve, bands());
    rows.oninput = () => update(bands());
    rows.onclick = (ev) => {
      const row = (ev.target as HTMLElement).closest("[data-drop]")?.closest("[data-band]");
      if (row) {
        row.remove();
        update(bands());
        add.focus();
      }
    };
    add.onclick = () => {
      rows.insertAdjacentHTML("beforeend", bandFields());
      update(bands());
      find(rows.lastElementChild as HTMLElement, "input").focus();
    };
    find(current, "[data-import]").onclick = () => {
      pane.hidden = false;
      content.hidden = footer.hidden = true;
      importer(pane, curve, bands(), endImport);
    };
    if (curve)
      find(current, "[data-remove-curve]").onclick = () => {
        const buttons = find(current, ".sp-actions");
        buttons.innerHTML = `<p>${e(t("steps.spectrum.removeAsk"))}</p>${button("yes", t("steps.spectrum.remove"), "filter-link fp-danger")}${button("no", t("steps.filter.cancel"))}`;
        find(buttons, "[data-yes]").onclick = () => {
          curve = undefined;
          showCurve();
          find(current, "[data-import]").focus();
        };
        const cancel = find(buttons, "[data-no]");
        cancel.onclick = () => {
          if (curve) curve = { ...curve, provenance: readSource(current) };
          showCurve();
          find(current, "[data-remove-curve]").focus();
        };
        cancel.focus();
      };
  }
  function endImport(next?: Curve) {
    pane.hidden = true;
    content.hidden = footer.hidden = false;
    pane.replaceChildren();
    if (next) {
      curve = next;
      showCurve();
    }
    find(current, "[data-import]").focus();
  }
  sheet.ontoggle = () => {
    if (!sheet.open && !pane.hidden) endImport();
  };
  root.oninput = (ev) => {
    ev.stopPropagation();
    get("[data-meta-error]").textContent = "";
  };
  showCurve();
  return {
    cancelImport() {
      if (pane.hidden) return false;
      endImport();
      return true;
    },
    read(): Spectrum | false | undefined {
      if (!pane.hidden) return false;
      const list = bands();
      if (invalid) {
        sheet.open = true;
        const nested = invalid.closest("details");
        if (nested) nested.open = true;
        invalid.focus();
        return false;
      }
      const p = readSource(get("[data-origin]"));
      if (!list.length && !curve && !p.conditions && !p.source && p.quality === "unverified") return;
      const s: Spectrum = { bands: list, provenance: p };
      if (curve) s.curve = { ...curve, provenance: readSource(current) };
      if (!validSpectrum(s)) {
        sheet.open = true;
        get("[data-meta-error]").textContent = t("steps.spectrum.metaError");
        return false;
      }
      return s;
    },
  };
}
