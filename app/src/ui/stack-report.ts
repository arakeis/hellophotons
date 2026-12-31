import { st, sh, civilNight, nightDate, stackCount, stackList, reasonText, filterLabel } from "../i18n/stack-messages.ts";
import { sessionLanguage } from "../i18n/session.ts";
import { locales } from "../i18n/language.ts";
// Bilan, maquette 31. Afficher exclusivement les aperçus du résultat enregistrés
// dans le bilan. Les brutes et le disque de travail peuvent être hors ligne.
import {
  batches,
  fileName,
  gainNotice,
  laterIntegration,
  originIndex,
  rejection,
  reportLights,
  reportNights,
  sameSeries,
  seconds,
  type Frame,
  type Origin,
  type Report,
} from "./stack-model.ts";
import { hours, shots } from "./stack-summary.ts";
import { picture, sampled } from "./stack-pile.ts";

export interface ReportView {
  reports: Report[];
  index: number;
  origin: Origin | null;
  batch: number[];
  failures: string[];
}

const e = (value: string) => value.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const fmt = (n: number, precision = 0) =>
  Number.isFinite(n) ? n.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: precision }) : "—";
const poses = (n: number) => stackCount("stack.count.pose", n);
const duration = (s: number) => (s < 60 ? fmt(s, 3) + " s" : hours(s));
const field = ({ preparation: { bounds: b } }: Report) => `${fmt(b.width)} × ${fmt(b.height)} px`;
const target = (f: Frame) => f.object || st("stack.home.unknownTarget");
const image = (src?: string | null, alt = "") =>
  picture(src)
    ? `<img src="${src}" alt="${e(alt)}" decoding="async">`
    : `<span class="no-photo">${sh("stack.report.previewUnavailable")}</span>`;
const paths = {
  next: "M5 12h14m-6-6 6 6-6 6",
  back: "M19 12H5m6-6-6 6 6 6",
  chevron: "m9 6 6 6-6 6",
  down: "m6 9 6 6 6-6",
  expand: "M4 10V4h6m4 0h6v6M4 14v6h6m4 0h6v-6",
  cross: "M6 6l12 12M6 18 18 6",
  info: "M12 11v5m0-9v.1M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0",
  list: "M9 6h12M9 12h12M9 18h12M3 6h.5M3 12h.5M3 18h.5",
  save: "M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4",
  check: "m5 12 4 4 10-10",
};
function icon(k: keyof typeof paths | "ok") {
  return `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">${k === "ok" ? '<circle cx="12" cy="12" r="11" fill="currentColor" stroke="none"/><path stroke="#082a20" stroke-width="2.4" d="m7 12 3.2 3.2L17 8"/>' : '<path d="' + paths[k] + '"/>'}</svg>`;
}
const button = (action: string, label: string, cls = "", attrs = "") =>
  `<button type="button" class="${cls}" data-do="${action}" ${attrs}>${label}</button>`;

const date = (night: string) => nightDate(night);
function dates(r: Report) {
  const nights = reportNights(r).sort();
  if (nights.length > 2) return stackCount("stack.count.night", nights.length);
  if (nights.length === 2 && nights.every(civilNight) && nights[0].slice(0, 7) === nights[1].slice(0, 7))
    return st("stack.date.sharedMonth", { day: +nights[0].slice(8) === 1 ? st("stack.date.firstDay") : String(+nights[0].slice(8)), date: date(nights[1]) });
  return stackList.format(nights.map(date));
}

function pile(lights: Frame[]) {
  const rows = sampled(lights.length, 14);
  let gap = 0;
  const levels = rows.map((n, i) => {
    if (i && lights[n].night !== lights[rows[i - 1]].night) gap += 3;
    return i + gap;
  });
  const step = Math.min(2.4, 33 / Math.max(1, levels.at(-1)!));
  return `<span aria-hidden="true" class="stack">${levels
    .reverse()
    .map((y) => `<i style="top:${7 + y * step}%"></i>`)
    .join("")}</span>`;
}

function nightRows(lights: Frame[]) {
  const groups = batches(lights, (f) => f.night).sort(([a], [b]) => a.night.localeCompare(b.night));
  const total = seconds(lights);
  const sameYear = new Set(groups.map(([f]) => f.night.slice(0, 4))).size === 1 && groups.length <= 2;
  const rows = groups
    .map((group) => {
      const night = nightDate(group[0].night, !sameYear),
        t = seconds(group);
      return `<div><div class="night"><b>${e(night)}</b><span>${poses(group.length)} · ${duration(t)}</span></div>
      <div class="rule" aria-hidden="true"><b style="width:${total > 0 ? (t / total) * 100 : 0}%"></b></div></div>`;
    })
    .join("");
  const list = `<div class="nights">${rows}</div>`;
  return groups.length > 3
    ? `<details><summary>${sh("stack.report.exposureTimePerNightNights", { count: groups.length })}</summary>${list}</details>`
    : list;
}

function notices({ reports, index, origin, batch, failures }: ReportView) {
  const r = reports[index],
    newer = laterIntegration(reports, index);
  const linked = origin ? originIndex(reports, origin) : -1;
  const old = reports[linked];
  const notes: string[] = [];
  for (const { lights, calibration } of r.plan.groups) {
    if (calibration?.darkGainOverride)
      notes.push(`<p class="warn">${e(nightDate(lights[0].night))} · ${e(gainNotice(calibration.darkGainOverride))}</p>`);
  }
  if (batch.includes(index) && failures.length)
    notes.push(`<p class="warn">${sh("stack.report.nightFailed", { failures: failures.join(" — ") })}</p>`);
  if (newer >= 0)
    notes.push(button("newer:" + newer, st("stack.report.viewTheNewerStack") + shots(reportLights(reports[newer]))));
  if (old && linked < index && sameSeries(old, r)) {
    const previous = new Set(reportLights(old).map((f) => f.hash));
    const extra = reportLights(r).filter((f) => !previous.has(f.hash));
    if (extra.length) notes.push(`<p>${sh("stack.report.addedContinuingCreatesASeparateProcessingProject", { exposures: shots(extra) })}</p>`);
  }
  return notes.join("");
}

export function reportHtml(view: ReportView, calibrationDiagram = "") {
  const { reports, index, batch } = view;
  const r = reports[index],
    { comparison: c, preparation: a } = r,
    lights = reportLights(r),
    f = lights[0];
  const others = batch.includes(index) && batch.length > 1 ? batch : reports.map((_, i) => i);
  const other = others.find((i) => i !== index);
  const switcher =
    other == null
      ? ""
      : button(
          "bilan:versions",
          image(reports[other].comparison.after) +
            "<span>" +
            (batch.includes(index) && batch.length > 1 ? st("stack.report.imagesCreated", { count: batch.length }) : st("stack.report.otherReports")) +
            "</span>" +
            icon("down"),
          "switch",
          `aria-label="${sh("stack.report.chooseAReport")}"`,
        );
  const count = a.asides?.length ?? 0;
  const star = c.stars?.find((pair) => picture(pair?.after));
  const thumbs = [
    star ? button("bilan:stars", image(star.after) + st("stack.report.stars")) : "",
    picture(c.background?.after) ? button("bilan:sky", image(c.background.after) + st("stack.report.skyBackground")) : "",
    picture(c.trail?.after) ? button("bilan:trail", image(c.trail?.after) + st("stack.report.trail")) : "",
  ].join("");
  return `<section class="sk-report">
    <div class="bar heading"><div>
      <div class="done">${icon("ok")} ${sh("stack.report.finished")}</div>
      <h1>${e(target(f))}</h1>
      <p><span data-designation hidden>${e(f.object)} · </span>${f.filter ? sh("stack.report.filterName", { filter: filterLabel(f.filter) }) : st("stack.calibration.unknownFilter")} · ${e(dates(r))}</p>
    </div>${switcher}</div>
    ${notices(view)}
    <div class="layout">
      ${picture(c.after) ? button("bilan:full", image(c.after, st("stack.report.stackAlt", { exposures: poses(lights.length), target: target(f) })) + "<span>" + icon("expand") + "</span>", "photo", `aria-label="${sh("stack.report.enlargeTheFullField")}"`) : image(null)}
      <aside>
        <section>
          <div class="stat">${pile(lights)}<div><div class="time">${duration(a.seconds)}</div><p>${shots(lights)}</p></div></div>
          ${nightRows(lights)}
          ${count ? button("bilan:aside", icon("info") + st("stack.pile.exposuresSetAside", { count }) + icon("chevron"), "apart") : ""}
        </section>
        <div class="inspection">
          ${thumbs ? `<section class="inspect"><h2>${sh("stack.report.examineTheImage")}</h2><div class="thumbs">${thumbs}</div></section>` : ""}
          ${button("bilan:more", icon("list") + st("stack.report.processingDetails") + icon("chevron"), "details")}
        </div>
      </aside>
    </div>
    <section class="sc-entry"><h2>${sh("stack.resume.entry")}</h2><p>${sh("stack.resume.entryHint")}</p>${button("completeCalibration", st("stack.resume.entry"))}
      ${calibrationDiagram ? `<details><summary>${sh("stack.resume.title")}</summary>${calibrationDiagram}</details>` : ""}
    </section>
  </section>`;
}
export const reportBack = () => button("reviewReport", icon("back") + st("stack.report.reviewStack"));
export const reportActions = () =>
  button("export", icon("save") + st("stack.report.saveFits")) +
  button("process", st("stack.report.continueProcessing") + icon("next"), "primary");

const figure = (src: string | undefined, alt: string) => `<figure>${image(src, alt)}</figure>`;
const list = (items: Record<string, string>) =>
  `<dl>${Object.entries(items)
    .map(([k, v]) => `<dt>${e(k)}</dt><dd>${e(v)}</dd>`)
    .join("")}</dl>`;
function versions({ reports, index, origin, batch }: ReportView) {
  const linked = origin ? originIndex(reports, origin) : -1;
  return reports
    .map((r, i) => {
      const lights = reportLights(r),
        f = lights[0];
      const label = [target(f), filterLabel(f.filter) || st("stack.calibration.unknownFilter"), dates(r)].join(" · ");
      const sub = [
        poses(lights.length),
        duration(r.preparation.seconds),
        f.camera,
        batch.includes(i) && batch.length > 1 ? st("stack.report.latestCalculation") : "",
        i === linked ? st("stack.report.currentProcessingProject") : "",
      ]
        .filter(Boolean)
        .join(" · ");
      return button(
        "newer:" + i,
        image(r.comparison.after) +
          `<span><b>${i + 1} · ${e(label)}</b><small>${e(sub)}</small></span>` +
          (i === index ? icon("check") : ""),
        "option",
        `aria-pressed="${i === index}"`,
      );
    })
    .reverse()
    .join("");
}
function details(r: Report) {
  const a = r.preparation,
    lights = reportLights(r),
    s = r.plan.settings,
    elapsed = Math.round(r.elapsedMs / 1000);
  const fields = {
    [st("stack.import.camera")]: lights[0].camera || st("stack.report.unknown"),
    [st("stack.report.maximumField")]: field(r),
    [st("stack.report.processingTime")]: (elapsed >= 60 ? Math.floor(elapsed / 60) + " min " : "") + (elapsed % 60) + " s",
    [st("stack.progress.trackStacking")]: { weighted: st("stack.report.weightedMean"), mean: st("stack.report.simpleMean"), median: st("stack.workflow.median") }[s.method] ?? st("stack.report.unknown2"),
    [st("stack.report.rejection")]: rejection(s.reject, lights.length) ?? st("stack.report.unknown2"),
    [st("stack.workflow.normalisation")]: { global: st("stack.report.global"), local: st("stack.report.local"), none: st("stack.report.none") }[s.normalize] ?? st("stack.report.unknown"),
    [st("stack.progress.trackCalibration")]: a.masters.length ? stackCount("stack.count.master", a.masters.length) : st("stack.report.withoutAMaster"),
  };
  const time = (f: Frame) => f.date?.slice(11, 19) || "—";
  const sessions = batches(lights, (f) => f.night)
    .map((g) => {
      g.sort((x, y) => x.date.localeCompare(y.date));
      return `<p>${e(date(g[0].night))} · ${shots(g)} · ${e(time(g[0]))} – ${e(time(g.at(-1)!))} UTC</p>`;
    })
    .join("");
  return (
    list(fields) +
    `<details><summary>${sh("stack.report.measurementsAndFiles")}</summary>
    ${sessions}
    ${list({
      [st("stack.report.rejectedContributions")]: st("stack.report.rejectedCount", { rejected: r.rejected, total: r.available }),
      [st("stack.report.valuesWithNoCoverage")]: fmt(r.empty),
      ...(r.defects?.length ? { [st("stack.report.pixelsCorrectedPerExposure")]: r.defects.map((n) => fmt(n)).join(" + ") } : {}),
      [st("stack.report.spaceReleased")]: r.released >= 1e9 ? fmt(r.released / 1e9, 2) + st("stack.report.gigabytes") : fmt(r.released / 1e6, 2) + st("stack.report.megabytes"),
    })}
    ${r.defects === null && s.cosmetic ? `<p>${sh("stack.report.theExposuresAreTooCloselyAlignedTo")}</p>` : ""}
    ${a.masters.map((m) => `<p>${e(m.frame.path)}</p>`).join("")}
    <small>SHA-256</small><code>${e(r.hash)}</code>
  </details>
  <p>${e(r.fits)}</p>
  <div class="sk-line">${button("reveal", st("stack.report.showFolder"))}${button("locate", st("stack.report.locateFits"))}${button("revisit", st("stack.report.reuseThisReportSSettings"))}</div>`
  );
}

export function reportPanel(view: ReportView, id: string, zones: string[]) {
  const r = view.reports[view.index],
    c = r.comparison,
    a = r.preparation,
    lights = reportLights(r);
  let title = "",
    body = "";
  switch (id) {
    case "versions":
      title = st("stack.report.chooseAReport");
      body = versions(view);
      break;
    case "full":
      title = target(lights[0]) + st("stack.report.fullField");
      body =
        figure(c.after, title) +
        `<p>${sh("stack.report.previewBrightenedForDisplaySomeEdgesMay", { dimensions: field(r) })}</p>`;
      break;
    case "aside": {
      const aside = a.asides ?? [];
      title = st("stack.pile.exposuresSetAside", { count: aside.length });
      const reasons = new Map<string, { files: string[]; reason: ReturnType<typeof reasonText> }>();
      for (const f of aside) {
        const key = f.reasonMessage ? JSON.stringify([f.reasonMessage.code, f.reasonMessage.args]) : f.reason;
        const group = reasons.get(key) ?? { files: [], reason: reasonText(f) };
        group.files.push(f.name);
        reasons.set(key, group);
      }
      body =
        `<p>${sh("stack.report.retainedExposureTime", { exposures: poses(lights.length), duration: duration(a.seconds) })}</p>` +
        [...reasons.values()]
          .map(
            ({ reason, files }) =>
              `<details open><summary>${e(reason.text)} · ${poses(files.length)}</summary>${files.map((file) => `<div><code>${e(file)}</code></div>`).join("")}${reason.detail ? `<p><small>${sh("stack.calibration.originalReason")} · ${e(reason.detail)}</small></p>` : ""}</details>`,
          )
          .join("");
      break;
    }
    case "stars": {
      title = st("stack.report.stars2") + target(lights[0]);
      const available = zones.map((label, i) => ({ label, i })).filter(({ i }) => picture(c.stars[i]?.after));
      body =
        `<label class="sector">${sh("stack.report.imageArea")}<select data-field="reportZone">${available.map(({ label, i }) => `<option value="${i}">${e(label)}</option>`).join("")}</select></label>` +
        figure(c.stars[available[0]?.i]?.after, st("stack.report.starsInTheField")) +
        `<p>${sh("stack.report.checkWhetherStarsStayRoundIntoThe")}</p>`;
      break;
    }
    case "sky":
      title = st("stack.report.skyBackground2") + target(lights[0]);
      body =
        figure(c.background?.after, st("stack.report.skyBackgroundOfTheStackedImage")) +
        `<p>${sh("stack.report.a160120PixelAreaEnlargedTo")}</p>` +
        list({ [st("stack.report.backgroundDispersion")]: fmt(c.dispersion[1], 6) + st("stack.report.sensorUnits") }) +
        `<details><summary>${sh("stack.report.howDoIReadThisMeasurement")}</summary><p>${sh("stack.report.backgroundDispersionHelp", { area: a.bounds.channels === 3 ? st("stack.report.ofTheGreenChannel") : st("stack.report.ofTheImage") })}</p></details>`;
      break;
    case "trail":
      title = st("stack.report.trail2") + target(lights[0]);
      body =
        figure(c.trail?.after, st("stack.report.trailAreaInTheStack")) +
        `<p>${sh("stack.report.inspectDetectedTrail", { file: fileName(lights[c.watch]?.path ?? "") })}</p>` +
        (picture(c.mask)
          ? `<details><summary>${sh("stack.report.viewRejectedPixelsFromThisExposure")}</summary>${image(c.mask, st("stack.report.rejectedPixelsInThisArea"))}</details>`
          : "");
      break;
    case "more":
      title = st("stack.report.processingDetails");
      body = details(r);
      break;
    default:
      throw Error(st("stack.report.unknownPanel"));
  }
  return `<div class="bar"><h2 id="sk-report-title">${e(title)}</h2>${button("closePanel", icon("cross"), "close", `aria-label="${sh("stack.home.close")}"`)}</div>${body}`;
}
