import { display, escapeHtml as e, t } from "../i18n/session.ts";
import { gapLimit, nearest, transmission, type Band, type Curve } from "./filter-spectrum.ts";

const palette: [number, string][] = [
  [300, "#8293bb"],
  [380, "#9357f9"],
  [413, "#7457ff"],
  [452, "#3c87ff"],
  [486, "#28dcfe"],
  [510, "#44eaa2"],
  [542, "#a8ed71"],
  [576, "#ffde58"],
  [602, "#ff994a"],
  [638, "#ff685a"],
  [675, "#f35272"],
  [735, "#a34262"],
  [820, "#8690ab"],
];
function colour(x: number) {
  const i = palette.findIndex(([v]) => v >= x);
  if (i <= 0) return palette[i === 0 ? 0 : palette.length - 1][1];
  const [a, c] = palette[i - 1],
    [b, d] = palette[i];
  return (
    "rgb(" +
    [1, 3, 5]
      .map((j) => {
        const u = parseInt(c.slice(j, j + 2), 16),
          v = parseInt(d.slice(j, j + 2), 16);
        return Math.round(u + ((v - u) * (x - a)) / (b - a));
      })
      .join(",") +
    ")"
  );
}

export const nm = (n: number) => display.number(n, { maximumSignificantDigits: 10 });
const mark = (a: number, b: number, x: number, y: number, stroke: string, extra = "") =>
  `<line x1="${a}" y1="${b}" x2="${x}" y2="${y}" stroke="${stroke}" ${extra}/>`;
const label = (x: number, y: number, text: string, cls = "", align = "middle") =>
  `<text x="${x}" y="${y}" text-anchor="${align}" class="${cls}">${e(text)}</text>`;
let serial = 0;
export function chartMarkup() {
  const control = (name: string, caption: string, path: string) =>
    `<button type="button" class="filter-link" data-zoom="${name}" title="${e(caption)}" aria-label="${e(caption)}"><svg viewBox="0 0 24 24" aria-hidden="true">${name === "all" ? "" : '<circle cx="10" cy="10" r="7"/>'}<path d="${path}"/></svg></button>`;
  return `<section class="sp-chart">
 <div class="fp-row"><strong data-heading></strong><div class="sp-tools">
 ${control("out", t("steps.spectrum.zoomOut"), "M15 15l6 6M7 10h6")}
 ${control("in", t("steps.spectrum.zoomIn"), "M15 15l6 6M7 10h6M10 7v6")}
 ${control("all", t("steps.spectrum.all"), "M3 9V4h5m8 0h5v5M3 15v5h5m8 0h5v-5")}</div></div>
 <div class="sp-plot"><div class="fp-row"><b data-meter></b><small data-domain></small></div>
 <svg class="sp-graph" xmlns="http://www.w3.org/2000/svg"></svg>
 <small data-caption></small></div>
 <details data-reading><summary>${e(t("steps.spectrum.reading"))}</summary><p>${e(t("steps.spectrum.directions"))}</p></details>
 </section>`;
}

/** Le curseur visite les points d’origine, y compris au zoom maximal. */
export function bindChart(root: HTMLElement, curve: Curve | undefined, bands: Band[], preview = false) {
  const find = <T extends Element = HTMLElement>(s: string) => root.querySelector<T>(s)!;
  const svg = find<SVGSVGElement>(".sp-graph"),
    meter = find("[data-meter]"),
    domain = find("[data-domain]");
  const id = "sp" + ++serial;
  const points = curve?.points ?? [];
  const gap = curve ? gapLimit(points) : 0;
  let first = 0,
    last = points.length - 1,
    cursor = Math.floor(points.length / 2);
  const left = 34,
    right = 362,
    top = 13;
  const control = (key: string) => find<HTMLButtonElement>(`[data-zoom="${key}"]`);
  find("[data-heading]").textContent = t(
    preview ? "steps.spectrum.preview" : curve ? "steps.spectrum.transmission" : "steps.spectrum.markers",
  );
  find(".sp-tools").hidden = find("[data-reading]").hidden = !curve;
  svg.setAttribute("role", curve ? "slider" : "img");
  svg.setAttribute("aria-label", t(curve ? "steps.spectrum.transmission" : "steps.spectrum.markers"));
  svg.tabIndex = curve ? 0 : -1;
  if (curve) {
    svg.setAttribute("aria-valuemin", "1");
    svg.setAttribute("aria-valuemax", String(points.length));
  } else {
    for (const a of ["valuemin", "valuemax", "valuenow", "valuetext"]) svg.removeAttribute("aria-" + a);
    meter.textContent = domain.textContent = "";
  }
  let lo = 380,
    hi = 780;
  const X = (x: number) => left + (right - left) * ((x - lo) / (hi - lo));
  const Y = (n: number) => 160 - (147 * n) / 100;
  function inspect(i: number) {
    if (!curve) return;
    cursor = Math.min(last, Math.max(first, i));
    const x = points[cursor][0],
      y = transmission(curve, cursor);
    const percent = display.percent(y / 100, y > 0 && y < 0.01 ? 7 : 2);
    meter.textContent = t("steps.spectrum.readout", { percent, nm: nm(x) });
    meter.style.setProperty("--point", colour(x));
    svg.setAttribute("aria-valuenow", String(cursor + 1));
    svg.setAttribute("aria-valuetext", meter.textContent);
    find("[data-guide]").setAttribute("transform", `translate(${X(x)} 0)`);
    find("[data-pin]").setAttribute("cy", String(Y(y)));
  }
  function draw() {
    const limits = bands.flatMap((b) => [...(b.rangeNm ?? []), ...(b.centerNm === null ? [] : [b.centerNm])]);
    lo = curve ? points[first][0] : Math.max(0, Math.min(380, ...limits.map((x) => x - 20)));
    hi = curve ? points[last][0] : Math.max(780, ...limits.map((x) => x + 20));
    const base = curve ? 160 : limits.length ? 94 : 9;
    svg.setAttribute("viewBox", `0 0 384 ${base + 35}`);
    const colours: [number, string][] = [
      [lo, colour(lo)],
      ...palette.filter(([x]) => x > lo && x < hi),
      [hi, colour(hi)],
    ];
    const stops = colours.map(([x, v]) => `<stop offset="${(x - lo) / (hi - lo)}" stop-color="${v}"/>`).join("");
    let body = `<defs><linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${left}" x2="${right}">${stops}</linearGradient>
  <linearGradient id="${id}fade" x2="0" y2="1"><stop stop-color="white" stop-opacity=".48"/><stop offset="1" stop-color="white" stop-opacity=".05"/></linearGradient>
  <mask id="${id}mask"><rect x="${left}" y="${top}" width="${right - left}" height="147" fill="url(#${id}fade)"/></mask></defs>`;
    if (curve)
      for (const y of [0, 25, 50, 75, 100])
        body += label(left - 7, Y(y), String(y), "", "end") + mark(left, Y(y), right, Y(y), "#293449");
    const raw = (hi - lo) / 5,
      power = 10 ** Math.floor(Math.log10(raw)),
      step = ([1, 2, 2.5, 5, 10].find((v) => v * power >= raw) ?? 10) * power;
    let previous = -Infinity;
    for (let i = 0; i < 9; i++) {
      const tick = (Math.ceil(lo / step) + i) * step,
        x = X(tick);
      const caption = nm(tick),
        half = caption.length * 3.7;
      if (!Number.isFinite(x) || x + half > right - 4 || x - half < 0 || x - previous < Math.max(65, half * 2 + 8))
        continue;
      if (curve) body += mark(x, top, x, base, "#263143", 'stroke-dasharray="3 4"');
      body += label(x, base + 23, caption);
      previous = x;
    }
    body +=
      `<rect x="${left}" y="${base + 5}" width="${right - left}" height="4" rx="2" fill="url(#${id})"/>` +
      label(382, base + 23, "nm", "", "end");
    const caption = find("[data-caption]");
    if (curve) {
      const full = first === 0 && last === points.length - 1;
      control("out").disabled = control("all").disabled = full;
      control("in").disabled = last - first <= 1;
      domain.textContent = nm(lo) + " – " + nm(hi) + " nm";
      caption.textContent = t("steps.spectrum.samples", {
        n: points.length,
        low: nm(points[0][0]),
        high: nm(points.at(-1)![0]),
      });
      // Les intervalles irréguliers restent ouverts. Aucune valeur n’est créée aux bords.
      for (let i = first; i <= last; ) {
        const start = i,
          coords: string[] = [];
        do {
          coords.push(X(points[i][0]).toFixed(3) + "," + Y(transmission(curve, i)).toFixed(3));
          i++;
        } while (i <= last && points[i][0] - points[i - 1][0] <= gap);
        const path = "M" + coords.join("L");
        if (coords.length >= 2)
          body += `<path d="${path}L${X(points[i - 1][0])},160H${X(points[start][0])}Z" fill="url(#${id})" mask="url(#${id}mask)"/><path d="${path}" stroke="url(#${id})" stroke-width="2.4" fill="none" stroke-linejoin="round"/>`;
        if (last - first < 50 || coords.length === 1)
          body += coords
            .map((pt) => `<circle cx="${pt.split(",")[0]}" cy="${pt.split(",")[1]}" r="2.7" fill="#e1eaff"/>`)
            .join("");
      }
    } else caption.textContent = t(limits.length ? "steps.spectrum.noCurve" : "steps.spectrum.unknown");
    const visible = bands.filter(
      (b) =>
        (b.centerNm !== null && b.centerNm >= lo && b.centerNm <= hi) ||
        (b.rangeNm && b.rangeNm[1] >= lo && b.rangeNm[0] <= hi),
    );
    visible.forEach(({ centerNm: x, fwhmNm: w, label: name, rangeNm: range }, i) => {
      const y = curve ? Y(50) + (i % 3) * 20 : base - 12 - (i % 3) * 26;
      if (range) {
        const a = X(Math.max(lo, range[0])),
          b = X(Math.min(hi, range[1]));
        body += mark(a, base, b, base, "#ffd084", 'stroke-width="2" stroke-dasharray="4 2"');
      }
      if (x === null || x < lo || x > hi) return;
      const middle = X(x),
        col = curve ? "#ffd084" : colour(x);
      if (!curve) body += mark(middle, y, middle, base + 3, col, 'stroke-dasharray="3 3"');
      const a = X(Math.max(lo, x - (w ?? 0) / 2)),
        b = X(Math.min(hi, x + (w ?? 0) / 2));
      body +=
        mark(a, y, b, y, col, 'stroke-width="1.5"') + mark(a, y - 5, a, y + 5, col) + mark(b, y - 5, b, y + 5, col);
      if (!curve)
        body += label(Math.min(right - 38, Math.max(left + 38, middle)), y - 12, name.slice(0, 10) || nm(x), "band");
      else if (w && b - a > 95 && visible.length === 1 && x - w / 2 >= lo && x + w / 2 <= hi)
        body += label(middle, y - 11, nm(w) + " nm", "band");
    });
    if (curve)
      body +=
        '<g data-guide><line y1="6" y2="160" stroke="#fff" opacity=".8" stroke-dasharray="4 3"/><circle data-pin r="4" stroke="white" stroke-width="2" fill="#0b101a"/></g>';
    svg.innerHTML = body;
    inspect(cursor);
  }
  function zoom(factor: number) {
    const n = Math.max(1, Math.min(points.length - 1, Math.ceil((last - first) * factor)));
    first = Math.max(0, Math.min(points.length - 1 - n, cursor - Math.floor(n / 2)));
    last = first + n;
    draw();
  }
  control("in").onclick = () => zoom(0.5);
  control("out").onclick = () => zoom(2);
  control("all").onclick = () => zoom(Infinity);
  svg.onkeydown = (ev) => {
    if (!curve) return;
    if (["+", "=", "-"].includes(ev.key)) {
      ev.preventDefault();
      zoom(ev.key === "-" ? 2 : 0.5);
      return;
    }
    const index: Record<string, number> = {
      ArrowRight: cursor + 1,
      ArrowLeft: cursor - 1,
      ArrowUp: cursor + 10,
      ArrowDown: cursor - 10,
      Home: 0,
      End: points.length - 1,
    };
    if (!Object.hasOwn(index, ev.key)) return;
    ev.preventDefault();
    cursor = Math.min(points.length - 1, Math.max(0, index[ev.key]));
    if (cursor < first || cursor > last) zoom(1);
    else inspect(cursor);
  };
  svg.onpointerdown = svg.onpointermove = (ev: PointerEvent) => {
    if (!curve) return;
    const box = svg.getBoundingClientRect(),
      x = ((ev.clientX - box.left) * 384) / box.width;
    inspect(nearest(points, lo + ((hi - lo) * (x - left)) / (right - left)));
  };
  draw();
  return (next: Band[]) => {
    bands = next;
    draw();
  };
}
