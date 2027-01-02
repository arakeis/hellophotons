import { openUrl } from "@tauri-apps/plugin-opener";
import { display, escapeHtml as e, sessionLanguage, t } from "../i18n/session.ts";
import { filterCatalogue, title } from "./filter-model.ts";
import { nm } from "./spectrum-chart.ts";

type BuiltIn = (typeof filterCatalogue)[number];
type Band = BuiltIn["passbands"][number];
const line = (b: Band) => b.lines.split(" / ")[sessionLanguage === "fr" ? 0 : 1] ?? b.lines;
// Les notes du catalogue de filtres existent en français et en anglais seulement.
const local = (s?: { fr: string; en: string }) => s?.[sessionLanguage === "fr" ? "fr" : "en"] ?? "";
const antlia = ["antlia-triband-rgb-ultra", "antlia-triband-rgb-ultra-ii"];
const sv240 = ["svbony-sv240-w9191a", "svbony-sv240-w9191b"];

function colour(l: string) {
  if (l === "rouge" || l === "red" || l.startsWith("Hα")) return "#ff8f85";
  if (l.startsWith("SII")) return "#ffa989";
  if (l.startsWith("OIII") || l === "bleu-vert" || l === "blue-green") return "#5ee4d2";
  if (l.startsWith("Hβ") || l === "bleu" || l === "blue") return "#80c2ff";
  return "#b8cdea";
}

// Position sur un axe unique. Aucune ordonnée, aucune interpolation de transmission.
function ruler(bands: Band[], ranges: boolean) {
  const x = (n: number) => (n - 400) / 3;
  const ticks = Array.from(
    { length: 31 },
    (_, i) =>
      `<span class="fc-tick" aria-hidden="true" style="left:${(i * 100) / 30}%">${i % 5 === 0 ? `<span>${400 + 10 * i}</span>` : ""}</span>`,
  );
  const markers = bands.map((b) => {
    const range = ranges ? b.rangeNm : null;
    const ink = colour(line(b));
    const anchor = range ? (range[0] + range[1]) / 2 : b.centerNm!;
    const interval = range
      ? `<span class="fc-interval" style="left:${x(range[0])}%;width:${(range[1] - range[0]) / 3}%;--fc-ink:${ink}"></span>`
      : "";
    return `${interval}<span class="fc-pin" style="left:${x(anchor)}%;--fc-ink:${ink}"><strong>${e(line(b))}${range ? `<span>${range.map(nm).join(" – ")}</span>` : ""}</strong></span>`;
  });
  return `<div class="fc-ruler ${ranges ? "fc-ranges" : ""}" ${ranges ? "" : 'aria-hidden="true"'}><span class="fc-axis"></span>${ticks.join("")}${markers.join("")}</div>`;
}

function widths(bands: Band[]) {
  const max = Math.max(...bands.map((b) => b.fwhmNm!));
  return `<div class="fc-widths" aria-hidden="true">${bands.map((b) => `<div style="--fc-ink:${colour(line(b))}"><strong>${e(line(b))}</strong><span style="width:${(b.fwhmNm! * 100) / max}%"></span><strong>${nm(b.fwhmNm!)} nm</strong></div>`).join("")}</div>`;
}

function groups(bands: Band[]) {
  return `<span class="fc-groups">${bands
    .map(
      (b) =>
        `<span>${line(b)
          .split(" + ")
          .map((l) => `<strong style="color:${colour(l)}">${e(l)}</strong>`)
          .join(" ")}</span>`,
    )
    .join("")}</span>`;
}

const diameter = (large: boolean) =>
  `<span class="fc-rim" style="--diameter:${large ? 84 : 52.5}px" aria-hidden="true"></span><strong>${large ? "2" : nm(1.25)}″</strong><small>${large ? "W9191A" : "W9191B"}</small>`;

// Les variantes sont des choix du volet, jamais des modifications de la fiche du projet.
export function candidateDiagram(r: BuiltIn) {
  if (sv240.includes(r.id)) return `<span class="fc-size">${diameter(r.id === sv240[0])}</span>`;
  if (antlia.includes(r.id)) return groups(r.passbands);
  return "";
}
function variants(r: BuiltIn) {
  const sizes = sv240.includes(r.id);
  if (!sizes && !antlia.includes(r.id)) return "";
  const controls = (sizes ? sv240 : antlia)
    .map(
      (id, i) =>
        `<button type="button" aria-pressed="${r.id === id}" data-variant="${id}">${sizes ? diameter(i === 0) : e(t(i === 0 ? "steps.catalogue.original" : "steps.catalogue.second"))}</button>`,
    )
    .join("");
  return `<div role="group" aria-label="${e(t("steps.catalogue.variants"))}" class="fc-options ${sizes ? "fc-sizes" : ""}">${controls}</div>`;
}

function measurements(r: BuiltIn, bands: Band[]) {
  const ref = r.referenceLines,
    width = r.bandwidthOnly ? t("steps.catalogue.width") : "FWHM";
  return `<table><thead><tr><th>${e(t("steps.catalogue.window"))}</th><th>${e(t(ref ? "steps.catalogue.line" : "steps.spectrum.center"))} (nm)</th><th>${e(width)} (nm)</th></tr></thead>
 <tbody>${bands
   .map((b) => {
     const fwhm = b.fwhmNm === null ? null : nm(b.fwhmNm) + (b.toleranceNm === null ? "" : " ± " + nm(b.toleranceNm));
     return `<tr><th scope="row" style="color:${colour(line(b))}">${e(line(b))}</th>
 <td>${b.centerNm === null ? `<span class="fc-missing">${e(t("steps.catalogue.unknownCentre"))}</span>` : nm(b.centerNm)}</td>
 <td>${fwhm === null ? `<span class="fc-missing">${e(t("steps.catalogue.unknownWidth"))}</span>` : fwhm}</td></tr>`;
   })
   .join("")}</tbody></table>`;
}

function plot(r: BuiltIn) {
  const bands = r.passbands.slice().sort((a, b) => (a.centerNm ?? 0) - (b.centerNm ?? 0));
  if (!bands.length) return "";
  const visible = (n: number | null) => n !== null && n >= 400 && n <= 700;
  const bounds = bands.every((b) => b.rangeNm && b.rangeNm.every(visible) && b.rangeNm[0] < b.rangeNm[1]);
  const centres = bands.every((b) => visible(b.centerNm));
  const width = bands.every((b) => b.fwhmNm !== null && b.fwhmNm > 0);
  const unknown = bands.every((b) => b.centerNm === null && b.fwhmNm === null && !b.rangeNm);
  const position = e(t(r.referenceLines ? "steps.catalogue.lines" : "steps.catalogue.centres"));
  if (bounds)
    return `<section class="fc-plot"><div class="fc-head"><strong>${e(t("steps.catalogue.bounds"))}</strong><small>${e(t("steps.catalogue.units"))}</small></div>${ruler(bands, true)}<div class="fc-hint">${e(t("steps.catalogue.rangeHint"))}</div></section>`;
  const switcher =
    centres && width
      ? `<div class="fc-options"><button type="button" data-mode="position" aria-pressed="true">${e(t("steps.catalogue.position"))}</button><button type="button" data-mode="width" aria-pressed="false">${e(t("steps.catalogue.width"))}</button></div>`
      : `<small>${e(t(centres ? "steps.catalogue.units" : width ? "steps.catalogue.sameScale" : "steps.catalogue.diagram"))}</small>`;
  return `<section class="fc-plot"><div class="fc-head">
 ${centres ? `<strong data-face="position">${position}</strong>` : ""}
 ${width ? `<strong data-face="width" ${centres ? "hidden" : ""}>${e(t("steps.catalogue.widths"))}</strong>` : ""}
 ${!centres && !width ? `<strong>${e(t("steps.catalogue.windows"))}</strong>` : ""}${switcher}</div>
 ${centres ? `<div data-face="position">${ruler(bands, false)}</div>` : ""}
 ${width ? `<div data-face="width" ${centres ? "hidden" : ""}>${widths(bands)}</div>` : ""}
 ${!centres && !width ? groups(bands) : ""}
 ${unknown ? `<div class="fc-hint">${e(t("steps.catalogue.missing"))}</div>` : measurements(r, bands)}
 </section>`;
}

function sources(r: BuiltIn, archived: boolean) {
  const independent = r.dataStatus === "independent-test";
  const date = display.civilDate(r.reviewedAt);
  const links = r.sourceUrls
    .map((url, i) => {
      let host;
      try {
        const u = new URL(url);
        if (!["http:", "https:"].includes(u.protocol)) return "";
        host = u.hostname.replace(/^www\./, "");
      } catch {
        return "";
      }
      const label =
        local(r.sourceLabels?.[i]) ||
        t(
          archived
            ? "steps.spectrum.source"
            : independent
              ? "steps.filter.testSource"
              : "steps.filter.manufacturerSource",
        );
      return `<button type="button" class="filter-link" data-filter-source="${e(url)}">${e(label)} · ${e(host)} ↗</button>`;
    })
    .join("");
  const gap =
    r.id === "askar-super-d1" && r.revision === 2
      ? `<div class="fc-difference"><strong>Hα · ${e(t("steps.catalogue.discrepancy"))}</strong>
 <div><span>${nm(656.3)} nm<small>${e(t("steps.catalogue.english"))}</small></span><i></i><span>${nm(656.6)} nm<small>${e(t("steps.catalogue.tables"))}</small></span></div></div>`
      : "";
  const explanation =
    local(r.sourceDetails) ||
    (archived ? local(r.notes) : t(independent ? "steps.filter.testLimits" : "steps.catalogue.uncertain"));
  return `<div class="fc-evidence"><details><summary>${e(t("steps.catalogue.origin"))}<small aria-label="${e(t("steps.catalogue.reviewed", { date }))}">${e(date)}</small></summary>
 ${gap}<p>${e(explanation)}</p>${links || e(t("steps.catalogue.noSource"))}</details>
 <details><summary>${e(t("steps.catalogue.reading"))}<small>${e(t("steps.catalogue.noCurve"))}</small></summary>
 <p>${e(t("steps.catalogue.explain"))}</p><p>${e(t(r.passbands.length ? "steps.catalogue.markers" : "steps.catalogue.noBounds"))}</p><p>${e(t("steps.catalogue.curve"))}</p></details></div>`;
}

function card(r: BuiltIn, picker: boolean) {
  const archived = r.id === "optolong-l-enhance" && r.revision === 1;
  const independent = r.dataStatus === "independent-test";
  const verified = r.dataStatus === "manufacturer-specification" && !archived;
  const provenance = t(
    independent ? "steps.filter.testSource" : verified ? "steps.spectrum.nominal" : "steps.catalogue.unverified",
  );
  const warning =
    archived ||
    (!independent && !verified) ||
    sv240.includes(r.id) ||
    ["askar-super-d1", "optolong-l-enhance", "zwo-duo-band"].includes(r.id);
  const controls = picker ? variants(r) : "";
  return `<div class="fc-card">
 <div class="fc-meta">${e(provenance)} · ${e(t("steps.catalogue.revision", { revision: r.revision }))}</div>
 ${controls && sv240.includes(r.id) ? `<section class="fc-plot"><div class="fc-head"><strong>${e(t("steps.catalogue.diameter"))}</strong><small>${e(t("steps.catalogue.formats"))}</small></div>${controls}</section>` : controls}
 ${plot(r)}
 <div class="fc-note ${warning ? "fc-warning" : ""}"><span aria-hidden="true">${warning ? "⚠" : "ⓘ"}</span><div>${e(archived ? t("steps.catalogue.archive") : local(r.notes))}</div></div>
 ${sources(r, archived)}</div>`;
}

export function characteristics(r: BuiltIn, picker = false) {
  if (picker) return card(r, true);
  const current = filterCatalogue.find((f) => f.id === r.id && f.revision > r.revision);
  const compare = current
    ? `<div class="fc-options"><button type="button" data-revision="saved" aria-pressed="true">${e(t("steps.catalogue.saved", { revision: r.revision }))}</button>
 <button type="button" data-revision="latest" data-catalogue="${e(current.id)}" aria-pressed="false">${e(t("steps.catalogue.latest", { revision: current.revision }))}</button></div>`
    : "";
  return `<details class="filter-details"><summary>${e(t("steps.filter.characteristics"))}</summary>
 <b>${e(title(r))}</b>${compare}<div data-version="saved">${card(r, false)}</div></details>`;
}

export function handleCharacteristics(button: HTMLButtonElement) {
  const { mode, revision, filterSource } = button.dataset;
  if (filterSource) {
    void openUrl(filterSource).catch(() => {
      button.textContent = filterSource;
    });
    return;
  }
  if (!mode && !revision) return;
  const root = button.closest<HTMLElement>(mode ? ".fc-plot" : ".filter-details")!;
  if (revision === "latest" && !root.querySelector('[data-version="latest"]')) {
    const current = filterCatalogue.find((r) => r.id === button.dataset.catalogue);
    if (!current) return;
    root.insertAdjacentHTML(
      "beforeend",
      `<div data-version="latest"><p>${e(t("steps.catalogue.readOnly"))}</p>${card(current, false)}</div>`,
    );
  }
  root.querySelectorAll<HTMLElement>(mode ? "[data-face]" : "[data-version]").forEach((el) => {
    el.hidden = mode ? el.dataset.face !== mode : el.dataset.version !== revision;
  });
  button
    .parentElement!.querySelectorAll("button")
    .forEach((el) => el.setAttribute("aria-pressed", String(el === button)));
}
