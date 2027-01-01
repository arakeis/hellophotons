import type { FilterChoice } from "./ui/filter-model.ts";
// Types échangés avec le moteur (miroir des structures Rust de `project.rs`).

export type Level = "recommended" | "available" | "unavailable";
export type StepState = "done" | "skipped" | "todo";

export interface Advice {
  level: Level;
  title: string;
  sentence: string;
}

export interface StepView {
  bxtAvailable?: boolean;
  number: number;
  key: string;
  name: string;
  phase: 1 | 2;
  optional: boolean;
  skippable: boolean;
  action: string;
  lead: string;
  state: StepState;
  advice: Advice;
  /** Étape faite en dernier : ses réglages peuvent encore être ajustés. */
  adjustable: boolean;
  previewSd?: { width: number; height: number; screenStretch: boolean; dataUrl: string } | null;
  availableAfterPrevious?: boolean;
  frame?: { width: number; height: number; stretched: boolean; canCompare: boolean; stretchResultCustom?: boolean | null } | null;
}

export interface HistoryLine {
  step: number;
  action: "applied" | "skipped";
  label: string;
  at: number;
  durationMs: number;
  params?: Record<string, unknown> | null;
}

export type ObjectKind = "galaxy" | "nebula" | "cluster" | "unknown";
export type ImageType = "mono" | "osc" | "biband";

/** Un objet du catalogue intégré (miroir de `hp_analyze::ObjectMatch`). */
export interface ObjectMatch {
  designation: string;
  other: string | null;
  name: string;
  nature: string;
  kind: ObjectKind;
  constellation: string;
}

export interface HeaderInfo {
  object: string | null;
  camera: string | null;
  telescope: string | null;
  dateObs: string | null;
  filter: string | null;
  exposureS: number | null;
  frames: number | null;
  totalS: number | null;
  focalMm: number | null;
  pixelUm: number | null;
  bayer: string | null;
}

export interface TypeGuess {
  kind: ImageType;
  sure: boolean;
  reason: string;
  similarity: { rg: number; rb: number; gb: number } | null;
}

/** Résultat de la pré-analyse (miroir de `hp_analyze::Analysis`). */
export interface Analysis {
  width: number;
  height: number;
  channels: { background: number; noise: number; saturatedPct: number }[];
  imageType: TypeGuess;
  header: HeaderInfo;
  object: ObjectMatch | null;
  objectFromSky?: boolean;
  objectKind: ObjectKind;
  scaleArcsec: number | null;
  fieldDeg: [number, number] | null;
}

/** L'identification : proposée par l'appli, validée par l'utilisateur. */
export interface Identity {
  filterChoice?: FilterChoice | null;
  object: string;
  objectKind: ObjectKind;
  imageType: ImageType;
}

export interface ProjectView {
  name: string;
  width: number;
  height: number;
  channels: number;
  stretched: boolean;
  canRestartStretch: boolean;
  lastColor: boolean;
  colorFilterChanged?: boolean;
  lastBoost: boolean;
  noiseReplaysLater: boolean;
  hasStarLayers: boolean;
  sky: {center: [number, number]; scale: number; rotation: number} | null;
  canCompare: boolean;
  stretchResultCustom: boolean | null;
  greenIntensity: number | null;
  greenSuggested: boolean;
  analysis: Analysis | null;
  proposed: Identity | null;
  identity: Identity | null;
  steps: StepView[];
  history: HistoryLine[];
  restorable: number[];
  futureHistory: HistoryLine[];
  canRedo: boolean;
  canUndo: boolean;
  revision: number;
}

export interface Opened {
  project: ProjectView;
  readMs: number;
  prepareMs: number;
  analyzeMs: number;
  solveOnOpen: boolean;
}
