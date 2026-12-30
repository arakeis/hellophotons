import type { ColorParams } from "./color-form.ts";
import type { ProjectView } from "../types";
import { t } from "../i18n/session.ts";
import type { stepsSchema } from "../i18n/steps-schema.ts";

type SetupKey<K> = K extends `steps.setup.${infer S}` ? S : never;
type Text = SetupKey<keyof typeof stepsSchema>;
export const setupText = (key: Text) => t(`steps.setup.${key}`);

export interface ResponseProfile {
  name: string;
  transmissionSource?: "rgb" | "csvColumn";
  filterInRgb?: boolean;
  rows: number[][];
}

export type SetupAction = "use" | "useSolar" | "balance" | "filter" | "change";
type Diagnosis = {
  tone: "good" | "warn" | "stop" | "info";
  title: Text;
  reason: Text;
  scope: Text;
  primary: SetupAction;
  alt?: SetupAction;
};

export function setupDecision(
  project: Pick<ProjectView, "identity" | "sky" | "channels" | "stretched">,
  filter: ColorParams["filter"],
  profile?: ResponseProfile | null,
): Diagnosis {
  const choice = project.identity?.filterChoice;
  const kind = choice?.kind === "none" ? "broadband" : choice?.kind;
  const blocked = (reason: Text): Diagnosis => ({
    tone: "stop",
    title: "blocked",
    reason,
    scope: "unused",
    primary: "balance",
  });
  if (["dual-band", "hoo", "sho"].includes(filter) || project.identity?.imageType === "biband") {
    return blocked("narrow");
  }
  if (filter === "unknown" || filter === "multiband" || (kind && kind !== filter)) {
    const antlia = !choice?.confirmed && /antlia[\s_-]*tri[\s_-]*band/i.test(choice?.raw ?? "");
    return {
      tone: "warn",
      title: "filter",
      reason: antlia ? "antlia" : "unresolved",
      scope: "filter",
      primary: "filter",
    };
  }
  if (project.channels !== 3 || project.stretched || project.identity?.imageType !== "osc")
    return blocked("linear");
  if (!project.sky) return { ...blocked("wcs"), tone: "info" };
  if (filter === "light-pollution") {
    return {
      tone: "warn",
      title: "estimate",
      reason: "windows",
      scope: "unused",
      primary: "useSolar",
      alt: "balance",
    };
  }
  if (!profile) {
    const record = choice?.snapshot?.definition;
    return {
      tone: "info",
      title: "solar",
      reason: record && "spectrum" in record && record.spectrum?.curve ? "curve" : "solarReason",
      scope: "absent",
      primary: "useSolar",
      alt: "balance",
    };
  }
  const column = profile.transmissionSource === "csvColumn";
  const review = { tone: "warn", title: "verify", scope: "verify", primary: "change", alt: "useSolar" } as const;
  if (!column && profile.transmissionSource !== "rgb") return { ...review, reason: "legacy" };
  if (profile.filterInRgb == null)
    return { ...review, reason: "unknownReason", primary: "useSolar", alt: "change" };
  if (column && profile.filterInRgb) {
    return {
      tone: "stop",
      title: "double",
      reason: "doubleReason",
      scope: "twice",
      primary: "change",
      alt: "balance",
    };
  }
  if (!column && !profile.filterInRgb)
    return { ...review, title: "missing", reason: "missingReason", scope: "camera" };
  return {
    tone: "good",
    title: "xp",
    reason: column ? "once" : "included",
    scope: column ? "separate" : "scope",
    primary: "use",
    alt: "useSolar",
  };
}
