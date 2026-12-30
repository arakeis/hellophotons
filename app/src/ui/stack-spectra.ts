// Une seule série de points par révision dans l’inventaire et dans chaque
// groupe du bilan. Le moteur peut écarter des poses, voire un groupe entier.
import { isPersonal, type FilterChoice } from "./filter-model.ts";
import { type Spectrum, validSpectrum } from "./filter-spectrum.ts";
import { roles, type Frame, type Plan, type StackProject } from "./stack-model.ts";

export type SpectralData = { filterSpectra?: Record<string, Spectrum> };

function compact(target: SpectralData, choices: (FilterChoice | undefined)[]) {
  // Deux bibliothèques copiées peuvent diverger en gardant la même révision.
  // Une fiche sans spectre ne doit jamais hériter de celui d’une autre.
  const blank = new Set<string>();
  for (const c of choices) {
    const d = c?.snapshot?.definition;
    if (d && isPersonal(d) && !d.spectrum) blank.add(d.id + ":" + d.revision);
  }
  return (c: FilterChoice) => {
    const def = c.snapshot?.definition;
    if (!def || !isPersonal(def) || !def.spectrum) return c;
    const { spectrum, ...definition } = def;
    const key = def.id + ":" + def.revision;
    if (blank.has(key)) return c;
    const table = (target.filterSpectra ??= {});
    if (table[key] && table[key] !== spectrum && JSON.stringify(table[key]) !== JSON.stringify(spectrum)) return c;
    table[key] = spectrum;
    return { ...c, snapshot: { ...c.snapshot!, definition } };
  };
}
export function compactPlan(plan: Plan): Plan {
  return {
    ...plan,
    groups: plan.groups.map((group) => {
      const calibration = { ...group.calibration };
      const pack = compact(
        calibration,
        [...group.lights, ...roles.flatMap((k) => calibration[k])].map((f) => f.filterChoice),
      );
      const frame = (f: Frame) => (f.filterChoice ? { ...f, filterChoice: pack(f.filterChoice) } : f);
      for (const role of roles) calibration[role] = calibration[role].map(frame);
      return { calibration, lights: group.lights.map(frame) };
    }),
  };
}
export function compactProject(p: StackProject): StackProject {
  const result = { ...p, reports: p.reports.map((r) => ({ ...r, plan: compactPlan(r.plan) })) };
  const pack = compact(result, Object.values(p.filterChoices ?? {}));
  if (p.filterChoices)
    result.filterChoices = Object.fromEntries(Object.entries(p.filterChoices).map(([hash, c]) => [hash, pack(c)]));
  return result;
}

// Les documents sont lus en mémoire avant de rejoindre le projet actif.
// On rétablit les fiches autonomes, sans consulter la bibliothèque locale.
export function restoreSpectra(source: SpectralData, choices: (FilterChoice | undefined)[]) {
  const table = source.filterSpectra;
  if (table === undefined) return true;
  if (!table || typeof table !== "object" || Array.isArray(table) || !Object.values(table).every(validSpectrum))
    return false;
  for (const c of choices) {
    const def = c?.snapshot?.definition;
    if (!def || !isPersonal(def) || def.spectrum !== undefined) continue;
    const key = def.id + ":" + def.revision;
    if (Object.hasOwn(table, key)) def.spectrum = table[key];
  }
  delete source.filterSpectra;
  return true;
}
export function restorePlan(plan: Plan) {
  return plan.groups.every((g) =>
    restoreSpectra(
      g.calibration,
      [...g.lights, ...roles.flatMap((k) => g.calibration[k])].map((f) => f.filterChoice),
    ),
  );
}
