import { batches, calibration, candidates, choice, emptyProject, groupKey, labels, lots, mismatch, plans, refusal, retained, roles, sameLength, targetKey,
  type Frame, type Issue, type Plan, type Report, type Role, type StackProject } from "./stack-model.ts";

export const calibrationGroups = (p: StackProject) => batches(retained(p), groupKey);
/** Vue autonome du bilan : ne lire ni modifier les associations du projet courant. */
export function reportCalibrationProject(source: Report): StackProject {
  const p = emptyProject();
  const frames = new Map<string, Frame>();
  for (const g of source.plan.groups) for (const f of [...g.lights, ...roles.flatMap(role => g.calibration[role])])
    if (!frames.has(f.hash)) frames.set(f.hash, structuredClone(f));
  p.frames = [...frames.values()];
  const lights = source.plan.groups.flatMap(g => g.lights);
  p.scope = { mode: source.plan.confirmedFilter ? "together" : "separate", hashes: lights.map(f => f.hash) };
  p.target = targetKey(lights[0]);
  p.folder = source.plan.folder;
  p.recipes[p.target] = { nights: source.plan.confirmedFilter ? "together" : "separate", settings: structuredClone(source.plan.settings), references: {} };
  if (source.plan.reference) p.recipes[p.target].references[lights[0].night] = source.plan.reference;
  for (const g of source.plan.groups) {
    const c = choice(p, g.lights[0]);
    for (const role of roles) c.links[role] = g.calibration[role].map(f => f.hash);
    c.confirmed = true;
    c.auto = false;
    c.darkGainOverride = structuredClone(g.calibration.darkGainOverride);
  }
  return p;
}
export const scopedGroups = (p: StackProject, scope: number) => {
  const groups = calibrationGroups(p);
  return scope < 0 ? groups : groups[scope] ? [groups[scope]] : [];
};
const ids = (frames: Frame[]) => frames.map(f => f.hash).sort();
const identity = (c: ReturnType<typeof calibration>) => JSON.stringify([
  ...roles.map(role => ids(c[role])), c.darkGainOverride ?? null,
]);

/** L'ajout d'un fichier n'est pas un changement de la calibration effective. */
export function recalibrationReview(p: StackProject, source: Report, economic = true) {
  const original = new Map(source.plan.groups.flatMap(g => g.lights.map(f => [f.hash, identity(g.calibration)] as const)));
  const changed: Frame[][] = [], errors: string[] = [];
  for (const group of calibrationGroups(p)) {
    try {
      const cal = calibration(p, group[0], group);
      if (group.some(f => original.get(f.hash) !== identity(cal))) changed.push(group);
      for (const f of group) {
        const problem = refusal(f, cal);
        if (problem && !errors.includes(problem.text)) errors.push(problem.text);
      }
    } catch (error) { errors.push(error instanceof Error ? error.message : String(error)); }
  }
  let outputs: Plan[] = [];
  if (changed.length && !errors.length) {
    try {
      const affected = new Set(changed.flat().map(f => f.hash));
      outputs = plans(p, economic).filter(plan => plan.groups.some(g => g.lights.some(f => affected.has(f.hash))));
    } catch (error) { errors.push(error instanceof Error ? error.message : String(error)); }
  }
  return { changed, errors, plans: outputs, affected: changed.flat().length,
    total: retained(p).length, bayer: changed.flat().some(f => !!f.bayer) };
}

/** Inventaire incrémental : ne relire ni reclasser les lights déjà choisies. */
export function addCalibrationFrames(p: StackProject, frames: Frame[], issues: Issue[], role: Role, master: boolean) {
  const accepted = frames.filter(f => (f.kind === role || (role === "darkFlat" && f.kind === "dark")) && f.master === master);
  const known = new Set(p.frames.map(f => f.hash));
  const added = accepted.filter(f => !known.has(f.hash));
  p.frames.push(...added);
  p.paths = [...new Set([...p.paths, ...added.map(f => f.path)])];
  p.issues.push(...issues.filter(issue => !p.issues.some(old => old.path === issue.path && old.reason === issue.reason)));
  return { accepted, added, ignored: frames.filter(f => !accepted.includes(f)) };
}

/** Les lots incompatibles restent consultables ; ils ne sont jamais associés implicitement. */
export function recalibrationOptions(p: StackProject, role: Role, scope: number) {
  const groups = scopedGroups(p, scope);
  if (!groups.length) return [];
  // Union : un lot valable pour la deuxième nuit ne doit pas disparaître de la liste « toutes ».
  const unique = new Map<string, ReturnType<typeof candidates>[number]>();
  for (const group of groups) for (const lot of candidates(p, group[0], role)) unique.set(ids(lot.frames).join("/"), lot);
  for (const frames of lots(p.frames.filter(f => !f.missing && (f.kind === role || (role === "darkFlat" && f.kind === "dark"))))) {
    const key = ids(frames).join("/");
    if (!unique.has(key)) unique.set(key, { frames, errors: [], warnings: [] });
  }
  return [...unique.values()].map(lot => {
    const errors: string[] = [];
    for (const group of groups) {
      const match = candidates(p, group[0], role).find(c => ids(c.frames).join("/") === ids(lot.frames).join("/"));
      if (!match) {
        const reference = role === "darkFlat" ? p.frames.find(f=>choice(p,group[0]).links.flat?.includes(f.hash)) : group[0];
        if (!reference || (role === "darkFlat" && reference.master)) errors.push("kind");
        else {
          errors.push(...lot.frames.flatMap(f=>mismatch(role,f,reference,group[0].filter)));
          if ((role === "dark" || role === "darkFlat") && lot.frames.some(f=>!sameLength(f.exposure,reference.exposure))) errors.push("duration");
          // Un lot fractionné par les contrôles de flats ne peut pas être regroupé ici.
          if (!errors.length) errors.push("invalidFlat");
        }
      }
      else errors.push(...match.errors);
    }
    return { ...lot, errors: [...new Set(errors)] };
  });
}

export const unlabelledFlats = (p: StackProject) => lots(p.frames.filter(f=>f.kind === "flat" && !f.filter && !f.missing));
/** Déclaration explicite limitée au projet. Ne jamais réécrire les en-têtes FITS. */
export function declareFlatFilter(p: StackProject, scope: number, index: number) {
  const groups = scopedGroups(p,scope), first = groups[0]?.[0], frames = unlabelledFlats(p)[index];
  if (!first?.filter || !frames || groups.some(g=>g[0].filter !== first.filter)) return false;
  for (const f of frames) {
    p.originals[f.hash] ??= labels(f);
    f.filter = first.filter;
    // L'interprétation choisie est celle des lights ; l'en-tête initial reste dans originals.
    if (first.filterChoice) (p.filterChoices ??= {})[f.hash] = f.filterChoice = structuredClone(first.filterChoice);
  }
  return true;
}

/** Un choix explicite ne modifie que les groupes visés, sans toucher au tri. */
export function selectRecalibration(p: StackProject, role: Role, scope: number, index: number) {
  const lot = recalibrationOptions(p, role, scope)[index];
  if (index >= 0 && (!lot || lot.errors.length)) return false;
  const selected = lot?.frames.map(f => f.hash) ?? [];
  for (const group of scopedGroups(p, scope)) {
    const c = choice(p, group[0]);
    if (JSON.stringify([...(c.links[role] ?? [])].sort()) === JSON.stringify([...selected].sort())) continue;
    c.links[role] = [...selected];
    c.auto = false;
    if (role === "dark") delete c.darkGainOverride;
    // Une nouvelle association de flat exige l'accord sur le montage et le filtre.
    if (role === "flat") c.confirmed = !selected.length;
  }
  return true;
}

export function calibrationImages(p: StackProject, source: Report) {
  return [...p.frames, ...source.preparation.masters.map(m => m.frame)];
}
