// Les mesures sont conservées dans l'unité d'entrée. Seul le graphique affiche des pourcentages.
import { t } from "../i18n/session.ts";

export const qualities = ["unverified", "nominal", "measured", "estimated"] as const;
export type Quality = (typeof qualities)[number];
export type Provenance = { quality: Quality; source: string; conditions: string };
export const unknownSource = (): Provenance => ({ quality: "unverified", source: "", conditions: "" });
export interface Band {
  label: string;
  centerNm: number | null;
  fwhmNm: number | null;
  rangeNm: [number, number] | null;
}
export type Unit = "fraction" | "percent";
export type Sample = [number, number];
export type Curve = { file: string; unit: Unit; points: Sample[]; provenance: Provenance };
export type Spectrum = { bands: Band[]; provenance: Provenance; curve?: Curve };
export const maxBytes = 2_000_000,
  maxPoints = 20_000,
  maxBands = 32;
const validText = (s: unknown, n: number) =>
  typeof s === "string" && s.length <= n && !/[\u0000-\u001f\u007f-\u009f]/.test(s);
const validSource = (p: Provenance) =>
  !!p && qualities.includes(p.quality) && validText(p.source, 256) && validText(p.conditions, 256);
export const validNm = (n: number) => Number.isFinite(n) && n > 0 && n <= 1e6;
const validRange = (v: number[], center: number | null) =>
  Array.isArray(v) &&
  v.length === 2 &&
  v.every(validNm) &&
  v[0] < v[1] &&
  (center === null || (center >= v[0] && center <= v[1]));
const validBand = (b: Band) =>
  !!b &&
  validText(b.label, 80) &&
  !!(b.label.trim() || b.centerNm || b.fwhmNm || b.rangeNm) &&
  (b.centerNm === null || validNm(b.centerNm)) &&
  (b.fwhmNm === null || validNm(b.fwhmNm)) &&
  (b.centerNm === null || b.fwhmNm === null || b.fwhmNm < 2 * b.centerNm) &&
  (b.rangeNm === null || validRange(b.rangeNm, b.centerNm));

const validY = (y: number, unit: Unit) => Number.isFinite(y) && y >= 0 && y <= (unit === "fraction" ? 1 : 100);
export function validSpectrum(s: Spectrum) {
  if (
    !s ||
    !Array.isArray(s.bands) ||
    s.bands.length > maxBands ||
    !s.bands.every(validBand) ||
    !validSource(s.provenance)
  )
    return false;
  const c = s.curve;
  return (
    c === undefined ||
    (!!c &&
      validText(c.file, 256) &&
      validSource(c.provenance) &&
      (c.unit === "fraction" || c.unit === "percent") &&
      Array.isArray(c.points) &&
      c.points.length >= 2 &&
      c.points.length <= maxPoints &&
      c.points.every(
        (p, i, a) =>
          Array.isArray(p) && p.length === 2 && validNm(p[0]) && validY(p[1], c.unit) && (!i || a[i - 1][0] < p[0]),
      ))
  );
}
export const decimal = (s: string) =>
  /^[+-]?(?:\d+(?:[.,]\d*)?|[.,]\d+)(?:[eE][+-]?\d+)?$/.test(s.trim()) ? Number(s.trim().replace(",", ".")) : NaN;
export type BandInput = { label: string; center: string; width: string; low: string; high: string };
export type BandError = { field: keyof BandInput; message: string };
export function readBand(input: BandInput): Band | BandError {
  const { center, width, low, high } = input;
  const label = input.label.trim();
  if (!validText(label, 80) || ![label, center, width, low, high].some((s) => s.trim()))
    return { field: "label", message: t("steps.spectrum.emptyBand") };
  for (const field of ["center", "width", "low", "high"] as const) {
    const value = input[field].trim();
    if (value && !validNm(decimal(value))) return { field, message: t("steps.spectrum.invalidNm") };
  }
  const centerNm = center.trim() ? decimal(center) : null,
    fwhmNm = width.trim() ? decimal(width) : null;
  if (centerNm !== null && fwhmNm !== null && fwhmNm >= 2 * centerNm)
    return { field: "width", message: t("steps.spectrum.invalidWidth") };
  const rangeNm: [number, number] | null = low.trim() || high.trim() ? [decimal(low), decimal(high)] : null;
  if (rangeNm && !validRange(rangeNm, centerNm))
    return { field: !low.trim() ? "low" : "high", message: t("steps.spectrum.invalidRange") };
  return { label, centerNm, fwhmNm, rangeNm };
}

export function parseCurve(csv: string, unit: Unit): Sample[] {
  if (csv.length > maxBytes || new TextEncoder().encode(csv).length > maxBytes)
    throw Error(t("steps.spectrum.tooLarge"));
  if (unit !== "fraction" && unit !== "percent") throw Error(t("steps.spectrum.chooseUnit"));
  const points: Sample[] = [];
  let separator: string | undefined;
  const split = (s: string, sep: string) =>
    s.split(sep).map((v) =>
      v
        .trim()
        .replace(/^"([^"]*)"$/, "$1")
        .trim(),
    );
  for (const [index, raw] of csv
    .replace(/^\uFEFF/, "")
    .split(/\r\n?|\n/)
    .entries()) {
    if (!raw.trim()) continue;
    const bad = (reason: string) => Error(t("steps.spectrum.line", { line: index + 1, reason }));
    if (!separator) {
      separator = [",", ";", "\t"].find((sep) => {
        const cells = split(raw.toLowerCase(), sep);
        return cells.length === 2 && cells[0] === "nm" && cells[1] === "transmission";
      });
      if (!separator) throw bad(t("steps.spectrum.header"));
      continue;
    }
    const cells = split(raw, separator);
    if (cells.length !== 2) throw bad(t("steps.spectrum.columns"));
    const [x, y] = cells.map(decimal);
    if (!validNm(x)) throw bad(t("steps.spectrum.invalidNm"));
    const last = points.at(-1)?.[0];
    if (last !== undefined && x <= last) throw bad(t(x === last ? "steps.spectrum.duplicate" : "steps.spectrum.order"));
    if (!validY(y, unit))
      throw bad(t(unit === "fraction" ? "steps.spectrum.invalidFraction" : "steps.spectrum.invalidPercent"));
    if (points.length >= maxPoints) throw bad(t("steps.spectrum.tooMany"));
    points.push([x, y]);
  }
  if (points.length < 2) throw Error(t("steps.spectrum.tooFew"));
  return points;
}

export function nearest(points: Sample[], x: number) {
  let a = 0,
    b = points.length - 1;
  while (b - a > 1) {
    const m = (a + b) >> 1;
    if (points[m][0] < x) a = m;
    else b = m;
  }
  return x - points[a][0] < points[b][0] - x ? a : b;
}
export function gapLimit(points: Sample[]) {
  const gaps = points
    .slice(1)
    .map(([v], i) => v - points[i][0])
    .sort((a, b) => a - b);
  return gaps[Math.floor((gaps.length - 1) / 2)] * 5;
}
export const transmission = (curve: Curve, i: number) => curve.points[i][1] * (curve.unit === "fraction" ? 100 : 1);
