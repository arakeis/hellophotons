import { st, sh, nightDate, stackCount, filterLabel } from "../i18n/stack-messages.ts";
import { sessionLanguage } from "../i18n/session.ts";
import { locales } from "../i18n/language.ts";
import { fileName, seconds, temperatures, type Frame } from "./stack-model.ts";
import { shots, hours } from "./stack-summary.ts";
import { forecast, nightsOf, visible, type Pick, type DarkLot } from "./stack-route.ts";

const e = (v: unknown) => String(v ?? "").replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const num = (n: number) => Number.isFinite(n) ? n.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: 3 }) : "—";
const names = (fs: Frame[]) => [...new Set(fs.map((f) => filterLabel(f.filter) || st("stack.calibration.unknownFilter")))].join(", ");
const title = (s: string, sub: string) => `<div><h1>${e(s)}</h1><p>${e(sub)}</p></div>`;
const tag = (f: Frame) => f.object || st("stack.home.unknownTarget");
const date = (f: Frame) => nightDate(f.night);
export const photo = (f: Frame, sky = 0) =>
  `<span class="sk-photo" data-photo="${e(f.hash)}" data-sky="${sky}" role="img" aria-label="${e(fileName(f.path))}"></span>`;
export const example = (g: Frame[]) =>
  g.filter((f) => !f.missing).sort((a, b) => (b.metrics?.stars ?? 0) - (a.metrics?.stars ?? 0))[0] ?? g[0];

export function objectHtml(groups: Frame[][]) {
  return (
    title(
      st("stack.import.whichTargetWouldYouLikeToStack"),
      st("stack.import.exposuresBeforeSortingChooseATargetTo", { count: groups.flat().length }),
    ) +
    `<div class="sk-objects">${groups
      .map((g, i) => {
        const nights = new Set(g.map((f) => f.night)).size;
        return `<button data-do="object:${i}">${photo(example(g))}<span><b>${e(tag(g[0]))}</b><i aria-hidden="true">→</i>
        <strong>${shots(g)} · ${hours(seconds(g))}</strong><small>${stackCount("stack.count.night", nights)} · ${e(names(g))}</small></span></button>`;
      })
      .join("")}</div><small>${sh("stack.import.oneLightPerTargetBrightenedForDisplay")}</small>`
  );
}

export function nightsHtml(pick: Pick) {
  const nights = nightsOf(pick),
    all = nights.flat();
  const choices = [
    [
      "together",
      st("stack.import.combineNights"),
      st("stack.import.exposuresTakenWithTheSameFilterWill"),
      "M3 9h15v9H3z M3 25h15v9H3z M21 13l18 8-18 8 M39 21h5 M44 14h18v14H44z",
    ],
    [
      "one",
      st("stack.import.chooseOneNight"),
      st("stack.import.onlyThisNightWillBeProcessed"),
      "M3 9h15v9H3z M3 25h15v9H3z M21 13h20 M44 6h18v14H44z M3 34l15-9",
    ],
    [
      "separate",
      st("stack.import.processEachNightSeparately"),
      st("stack.import.oneRunPerNightWithOneImage"),
      "M3 9h15v9H3z M3 25h15v9H3z M21 13h20 M21 29h20 M44 9h18v9H44z M44 25h18v9H44z",
    ],
  ];
  return (
    title(st("stack.import.whichNightsWouldYouLikeToProcess"), `${tag(all[0])} · ${shots(all)} · ${hours(seconds(all))}`) +
    `<div class="sk-modes">${choices
      .map(
        ([value, name, help, path]) =>
          `<label class="sk-mode"><input type="radio" name="sk-night" data-field="mode:${value}" value="${value}" ${value === pick.mode ? "checked" : ""}>
       <svg viewBox="0 0 64 42" aria-hidden="true"><path d="${path}"/></svg>
       <span><b>${name}</b><small>${help}</small></span></label>`,
      )
      .join("")}</div>
    <div>${nights
      .map(
        (g, i) => `<label class="sk-night ${pick.mode === "one" && pick.night !== g[0].night ? "off" : ""}">
      ${pick.mode === "one" ? `<input type="radio" data-field="night:${i}" name="sk-only" ${pick.night === g[0].night ? "checked" : ""}>` : ""}
      ${photo(example(g))}<b>${date(g[0])}</b><small>${e(names(g))}</small><span>${shots(g)} · ${hours(seconds(g))}</span></label>`,
      )
      .join("")}</div>`
  );
}

export function filtersHtml(pick: Pick) {
  const { sets, mixed, frames } = forecast(pick);
  const values = [
    ...new Set([
      ...pick.rows.flatMap((r) => [r.filter, r.original]),
      "L",
      "L Pro",
      "L Extreme",
      "Ha",
      "OIII",
      "SII",
      "R",
      "V",
      "B",
      "Sans filtre",
    ]),
  ];
  const cameras = new Set(pick.rows.map((r) => r.frames[0].camera)).size > 1;
  return (
    title(
      st("stack.import.whichFiltersDidYouUse"),
      st("stack.import.giveTheSameNameOnlyToSeries"),
    ) +
    `<table class="sk-filters"><thead><tr><th>${sh("stack.import.night")}</th><th>${sh("stack.import.series")}</th><th>${sh("stack.import.fitsHeader")}</th><th>${sh("stack.import.inThisProject")}</th></tr></thead>
    <tbody>${visible(pick)
      .map((r) => {
        const i = pick.rows.indexOf(r),
          f = r.frames[0];
        return `<tr><td><label class="sk-check"><input type="checkbox" data-field="include:${i}" ${r.include ? "checked" : ""}>${date(f)}</label></td>
        <td><div class="sk-line">${photo(example(r.frames))}<span>${shots(r.frames)}${cameras ? `<small>${e(f.camera)}</small>` : ""}</span></div></td>
        <td>${e(filterLabel(r.original) || st("stack.import.unspecified"))}</td><td><select data-field="filter:${i}" aria-label="${sh("stack.import.filterForExposuresSeries", { night: date(f), count: r.frames.length, series: i + 1 })}" ${r.include ? "" : "disabled"}>
        ${values.map((v) => `<option value="${e(v)}" ${r.filter === v ? "selected" : ""}>${e(filterLabel(v) || st("stack.import.unspecified"))}</option>`).join("")}</select></td></tr>`;
      })
      .join("")}</tbody></table>
    ${
      mixed
        ? `<article><label class="sk-check"><input type="checkbox" data-field="same" ${pick.confirmed ? "checked" : ""}>
      ${sh("stack.import.iUsedTheSameFilterForSeries")}</label>
      ${pick.mode === "together" && sets.some((s) => new Set(s.map((r) => r.frames[0].night)).size > 1) ? `<div><button data-do="split">${sh("stack.import.splitNightsIfUnsure")}</button></div>` : ""}</article>`
        : ""
    }
    <div><h2>${frames.length ? st("stack.import.beforeSortingToProduce", { exposures: shots(frames), images: stackCount("stack.count.image", sets.length) }) : st("stack.import.selectAtLeastOneSeries")}</h2>
    <p>${sh("stack.import.theCorrectionsStayInYourProjectYou")}</p></div>`
  );
}

export function darkHtml({ frames, reference }: DarkLot, picked: Set<string>) {
  const f = frames[0],
    sky = reference.metrics!.background;
  const levels = frames.map((x) => x.metrics!.background);
  const caution = [
    f.date.slice(0, 4) !== reference.date.slice(0, 4)
      ? st("stack.import.imagesFromLightsFrom", { imageYear: f.date.slice(0, 4) || st("stack.pile.unknownDate"), lightYear: reference.date.slice(0, 4) || st("stack.pile.unknownDate") })
      : "",
    frames.some((x) => x.offset == null) || reference.offset == null ? st("stack.import.unknownOffset") : "",
    frames.some((x) => x.gain == null) || reference.gain == null ? st("stack.import.unknownGain") : "",
    frames.some((x) => x.temp == null || reference.temp == null || Math.abs(x.temp - reference.temp) > 3)
      ? st("stack.import.checkTheTemperature")
      : "",
  ].filter(Boolean);
  return (
    title(
      frames.length === 1 ? st("stack.import.isThisADark") : st("stack.import.areTheseImagesDarks", { count: frames.length }),
      st("stack.import.theTypeIsMissingFromTheHeader"),
    ) +
    `<div class="sk-grid">${[f, reference]
      .map(
        (x, i) => `<figure>${photo(x, sky)}<figcaption>
      <b>${sh("stack.import.exposureCaption", { label: i ? st("stack.import.lightFrom", { target: tag(reference) }) : st("stack.import.probableDark"), seconds: num(x.exposure) })}</b>
      <small>${sh("stack.import.medianBackgroundAdu", { level: num(x.metrics!.background) })}</small></figcaption></figure>`,
      )
      .join("")}</div>
    <p>${sh("stack.import.sameStretchBackgroundAcrossTheSetRanges", { minimum: num(Math.min(...levels)), maximum: num(Math.max(...levels)) })}</p>
    <div class="sk-caution"><b class="warn">${e(caution.join(" "))}</b><p>${sh("stack.import.onlyClassifyImagesTakenWithTheSensor")}</p></div>
    <details class="sk-dark-files"><summary>${sh("stack.import.compareSettingsAndSelectFiles")}</summary>
      <table><thead><tr><th>${sh("stack.import.images")}</th><th>${sh("stack.import.camera")}</th><th>${sh("stack.import.gain")}</th><th>${sh("stack.import.offset")}</th><th>${sh("stack.import.temperature")}</th></tr></thead>
      ${[frames, [reference]]
        .map((g, i) => {
          const a = g[0];
          return `<tr><td>${i ? st("stack.import.light") : st("stack.import.possibleDarks")}</td><td>${e(a.camera || st("stack.report.unknown"))}</td><td>${e(a.gain ?? "?")}</td><td>${e(a.offset ?? "?")}</td><td>${temperatures(g)}</td></tr>`;
        })
        .join("")}</table>
      <label class="sk-check"><input data-field="darkAll" type="checkbox" ${frames.every((x) => picked.has(x.hash)) ? "checked" : ""}>${sh("stack.import.selectAll")}</label>
      ${frames.map((x, i) => `<label class="sk-check"><input type="checkbox" data-field="darkFile:${i}" ${picked.has(x.hash) ? "checked" : ""}>${e(fileName(x.path))} · ${num(x.metrics!.background)} ADU</label>`).join("")}</details>`
  );
}
