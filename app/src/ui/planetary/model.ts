export interface Resume {
  analysisId: string;
  usable: number;
  rejected: number;
  selection: {percent:number; exclude:number[]};
  corrections: (CaptureCorrection | {field:"byteOrder"; reason:string; value:string; original:string})[];
  swap: boolean;
  local: boolean;
  weighted: boolean;
}

export interface Inspection {
  resumed?: Resume;
  sessionId: string;
  name: string;
  description: {
    width: number;
    height: number;
    declared: number;
    readable: number;
    format: "mono8" | "mono16" | "rggb8" | "rggb16" | "grbg8" | "bgr8" | "rgb16" | "bgr16";
    endianFlag: number;
    camera: string;
    observer: string;
    telescope: string;
    headerUtcTicks: string | null;
    headerLocalTicks: string | null;
    timeTable: "ordered" | "absent" | "partial" | "invalid";
    frameUtcBounds: [string, string] | null;
  };
}

/** Compatible avec les corrections du contrat de séance P0. Les sources restent intactes. */
export interface CaptureCorrection {
  field: "camera" | "filter" | "utcOffsetTicks";
  original: string | null;
  value: string;
  reason: string;
}

const lastTick = 3155378975999999999n;

/** Secondes décimales signées, à la résolution SER (100 ns), sans flottants. */
export function offsetTicks(seconds: string): bigint {
  const match = /^([+-]?)(\d{1,12})(?:[.,](\d{1,7}))?$/.exec(seconds.trim());
  if (!match) throw new Error("invalidOffset");
  const value = BigInt(match[2]) * 10000000n + BigInt((match[3] ?? "").padEnd(7, "0"));
  if (value > lastTick) throw new Error("invalidOffset");
  return match[1] === "-" ? -value : value;
}

export function offsetSeconds(ticks: bigint): string {
  const magnitude = ticks < 0n ? -ticks : ticks;
  const fraction = String(magnitude % 10000000n).padStart(7, "0").replace(/0+$/, "");
  return (ticks < 0n ? "-" : "") + String(magnitude / 10000000n) + (fraction ? "." + fraction : "");
}

export function captureCorrections(camera: string, values: {camera: string; filter: string; offset: string; reason: string}): CaptureCorrection[] {
  const corrections: CaptureCorrection[] = [];
  const reason = values.reason.trim();
  const add = (field: CaptureCorrection["field"], original: string | null, value: string) => {
    corrections.push({field, original, value, reason});
  };
  const chosenCamera = values.camera.trim();
  if (chosenCamera !== camera && chosenCamera) add("camera", camera || null, chosenCamera);
  if (values.filter.trim()) add("filter", null, values.filter.trim());
  const offset = offsetTicks(values.offset);
  if (offset) add("utcOffsetTicks", "0", offset.toString());
  if (corrections.length && !reason) throw new Error("missingReason");
  return corrections;
}

/** Pas de repli sur la date d'en-tête ni sur une cadence si le temps de l'image manque. */
export function correctedTicks(raw: bigint | null, corrections: readonly CaptureCorrection[]): bigint | null {
  if (raw === null) return null;
  const offset = corrections.find(c => c.field === "utcOffsetTicks");
  const value = raw + BigInt(offset?.value ?? "0");
  if (value < 1n || value > lastTick) throw new Error("invalidOffset");
  return value;
}

/** Les dates de la caméra sont en dixièmes de microseconde depuis le 1er janvier 1. */
export function utc(ticks: bigint): string {
  const ms = Number(ticks / 10000n - 62135596800000n);
  return new Date(ms).toISOString().slice(0, 23).replace("T", " ") + " UTC";
}

export function sampleIndices(count: number): number[] {
  return [...new Set([0, ...[1, 2, 3].map(n => Math.max(0, Math.floor(n * count / 4) - 1)), count - 1])];
}
