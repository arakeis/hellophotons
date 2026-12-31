export interface Inspection {
  sessionId: string;
  name: string;
  description: {
    width: number;
    height: number;
    declared: number;
    readable: number;
    format: "mono8" | "mono16" | "rggb8" | "grbg8" | "bgr8";
    endianFlag: number;
    camera: string;
    headerUtcTicks: string | null;
    timeTable: "ordered" | "absent" | "partial" | "invalid";
  };
}

/** Les dates de la caméra sont en dixièmes de microseconde depuis le 1er janvier 1. */
export function utc(ticks: bigint): string {
  const ms = Number(ticks / 10000n - 62135596800000n);
  return new Date(ms).toISOString().slice(0, 23).replace("T", " ") + " UTC";
}

export function sampleIndices(count: number): number[] {
  return [...new Set([0, ...[1, 2, 3].map(n => Math.max(0, Math.floor(n * count / 4) - 1)), count - 1])];
}
