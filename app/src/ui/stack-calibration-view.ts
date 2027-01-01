import { sh, st, nightDate, filterLabel } from "../i18n/stack-messages.ts";
import { calibration, cautions, choice, compatibilityLabel, fileName, kinds, type Frame, type Report, type Role, type StackProject } from "./stack-model.ts";
import { shots } from "./stack-summary.ts";
import { framePile, picture, sampled, tile, type Tiles } from "./stack-pile.ts";
import { calibrationGroups, recalibrationOptions, recalibrationReview, scopedGroups, unlabelledFlats } from "./stack-recalibration.ts";
const e = (s: string) => s.replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const button = (action: string, text: string) => `<button type="button" data-do="${e(action)}">${e(text)}</button>`;
const rawTitle = { dark: "stack.resume.rawDark", flat: "stack.resume.rawFlat", bias: "stack.resume.rawBias", darkFlat: "stack.resume.rawDarkFlat" } as const;
const hashes = (fs: Frame[]) => fs.map(f => f.hash).sort().join("/");
// Quelques vues réelles réparties sur le lot suffisent au schéma ; le compteur reste complet.
const sourcePile = (tiles: Tiles, fs: Frame[]) => framePile(tiles, sampled(fs.length,4).map(i=>fs[i]));

/** Réemploie les vraies vignettes ; un master non calculé reste un emplacement vide. */
export function calibrationPath(p: StackProject, source: Report, tiles: Tiles, scope = -1, editable = true) {
  const groups = scopedGroups(p, scope);
  const lights = groups.flat();
  const linked = (role: Role) => {
    const ids = new Set(groups.flatMap(g => choice(p, g[0]).links[role] ?? []));
    return p.frames.filter(f => ids.has(f.hash));
  };
  const roleHtml = (role: Role) => {
    const fs = linked(role);
    const raw = fs.filter(f => !f.master), ready = fs.filter(f => f.master);
    const generated = source.preparation.masters.filter(m => m.frame.kind === role && groups.some(g => {
      const current = fs.filter(f=>!f.master && choice(p,g[0]).links[role]?.includes(f.hash));
      if (!current.length || m.sources.length !== current.length || !m.sources.every(h=>current.some(f=>f.hash===h))) return false;
      // Un master du bilan ne reste valable que pour les mêmes sources et corrections.
      if (role !== "flat") return true;
      const previous = source.plan.groups.find(old=>old.lights.some(f=>f.hash===g[0].hash));
      if (!previous) return false;
      const c = calibration(p,g[0],g);
      return hashes(c.bias)===hashes(previous.calibration.bias) && hashes(c.darkFlat)===hashes(previous.calibration.darkFlat);
    }));
    const masters = [...ready, ...generated.map(m=>m.frame)];
    const covered = new Set(generated.flatMap(m=>m.sources));
    const pending = raw.some(f=>!covered.has(f.hash));
    const available = !!masters.length;
    const opts = editable ? recalibrationOptions(p, role, scope) : [];
    const links = groups.map(g => (choice(p, g[0]).links[role] ?? []).slice().sort().join("/"));
    const mixed = new Set(links).size > 1;
    const current = opts.findIndex(o => hashes(o.frames) === links[0]);
    const selected = mixed ? "mixed" : String(current);
    const options = opts.map((o, i) => {
      const label = st("stack.resume.lot", { file: fileName(o.frames[0].path), shots: shots(o.frames), exposure: o.frames[0].exposure });
      const error = o.errors.length ? st("stack.resume.incompatible", { reason: o.errors.map(code => compatibilityLabel(code as Parameters<typeof compatibilityLabel>[0])).join(", ") }) : o.warnings.join(" · ");
      return `<option value="${i}" ${o.errors.length ? "disabled" : ""} ${selected === String(i) ? "selected" : ""}>${e(label + (error ? " · " + error : ""))}</option>`;
    }).join("");
    const warnings = new Set(groups.flatMap(g => {
      try { return cautions(calibration(p,g[0],g),g).filter(w=>w.on===role).map(w=>w.text); }
      catch { return []; } // Le bilan des erreurs garde le détail d'une association invalide.
    }));
    return `<article class="sc-source"><h2>${fs.length && !raw.length ? e(kinds[role]) : sh(rawTitle[role])}</h2>
      <div class="sc-pile">${sourcePile(tiles, fs)}</div><p>${fs.length ? e(shots(fs)) : sh("stack.resume.none")}</p>
      ${raw.length ? `<div class="sc-merge" aria-hidden="true">↘ ↓ ↙</div><small>${sh(role === "flat" ? "stack.resume.prepareFlat" : "stack.resume.combine")}</small>` : ""}
      <div class="sc-master">${masters[0] ? `<i ${tile(tiles, masters[0].hash)}></i>` : `<i class="sc-empty" aria-hidden="true"></i>`}</div>
      <strong>${available ? sh("stack.resume.masterReady") : raw.length ? sh("stack.resume.pendingMaster") : e(kinds[role])}</strong>
      ${available && pending ? `<small>${sh("stack.resume.otherMastersPending")}</small>` : ""}
      ${[...warnings].map(w=>`<p class="warn">⚠ ${e(w)}</p>`).join("")}
      ${editable ? `<label class="sc-select"><span>${e(kinds[role])}</span><select data-field="calLink:${role}">${mixed ? `<option value="mixed" selected disabled>${sh("stack.resume.mixed")}</option>` : ""}<option value="-1" ${selected === "-1" ? "selected" : ""}>${sh("stack.resume.without")}</option>${options}</select></label>
      <div class="sc-import">${button(`calFiles:${role}/raw`, st("stack.resume.addRaw"))}${button(`calFiles:${role}/master`, st("stack.resume.addMaster"))}${button(`calFolder:${role}/raw`, st("stack.resume.addFolder"))}</div>
      ${role === "flat" && groups[0]?.[0].filter && groups.every(g=>g[0].filter===groups[0][0].filter) ? unlabelledFlats(p).map((lot,i)=>`<p>${e(fileName(lot[0].path))}</p>${button(`calFlatFilter:${i}`,st("stack.resume.declareFlatFilter",{filter:filterLabel(groups[0][0].filter)}))}`).join("") : ""}
      ${opts.filter(o => o.errors.length).map(o => `<p class="warn">${e(fileName(o.frames[0].path))} · ${e(st("stack.resume.incompatible", {reason:o.errors.map(code => compatibilityLabel(code as Parameters<typeof compatibilityLabel>[0])).join(", ")}))}</p>`).join("")}` : ""}</article>`;
  };
  return `<div class="sc-inputs"><article class="sc-source sc-lights"><h2>${sh("stack.resume.lights")}</h2><div class="sc-pile">${sourcePile(tiles, lights)}</div><p>${e(shots(lights))}</p><small>${sh("stack.resume.calibrateHint")}</small><div class="sc-down" aria-hidden="true">↓</div></article>${(["dark", "flat", "bias"] as Role[]).map(roleHtml).join("")}</div>
    ${editable ? `<details><summary>${e(kinds.darkFlat)}</summary><p>${sh("stack.resume.flatBlack")}</p><div class="sc-darkflat">${roleHtml("darkFlat")}</div></details>` : ""}`;
}

export function calibrationEditor(p: StackProject, source: Report, version: number, tiles: Tiles, scope: number) {
  const groups = calibrationGroups(p), selected = scopedGroups(p, scope);
  const review = recalibrationReview(p, source);
  const unconfirmed = selected.some(g => choice(p,g[0]).links.flat?.length && !choice(p,g[0]).confirmed);
  return `<section class="sc-editor"><div class="sc-heading"><small>${sh("stack.resume.version", {index:version+1})}</small><h1>${sh("stack.resume.title")}</h1><p>${sh("stack.resume.preserved")}</p></div>
    ${groups.length > 1 ? `<label class="sc-scope">${sh("stack.resume.scope")}<select data-field="calScope"><option value="-1">${sh("stack.resume.allGroups")}</option>${groups.map((g,i) => `<option value="${i}" ${i===scope?"selected":""}>${sh("stack.resume.group",{night:nightDate(g[0].night),filter:filterLabel(g[0].filter),shots:shots(g)})}</option>`).join("")}</select></label>` : ""}
    ${calibrationPath(p, source, tiles, scope)}
    <p class="sc-hint">${sh("stack.resume.rawHint")}</p>
    ${selected.some(g=>choice(p,g[0]).links.flat?.length) ? `<label class="sc-confirm"><input type="checkbox" data-field="calConfirm" ${unconfirmed?"":"checked"}>${sh("stack.resume.confirmFlat")}</label>` : ""}
    <div class="sc-flow"><article><h2>1 · ${sh("stack.resume.calibrate")}</h2><div class="sc-pile">${sourcePile(tiles, selected.flat())}</div><p>${sh("stack.resume.calibrateHint")}</p><small>${sh("stack.resume.debayer")}</small></article><span aria-hidden="true">→</span><article><h2>2 · ${sh("stack.resume.align")}</h2><div class="sc-pile sc-aligned">${sourcePile(tiles, selected.flat())}</div><p>${sh("stack.resume.alignHint")}</p></article><span aria-hidden="true">→</span><article><h2>3 · ${sh("stack.resume.stack")}</h2>${picture(source.comparison.after)?`<img src="${source.comparison.after}" alt="${sh("stack.resume.currentImage")}">`:`<p>${sh("stack.resume.noPreview")}</p>`}<p>${sh("stack.resume.currentImage")}</p><small>${sh("stack.resume.stackHint")}</small></article></div>
    <p class="sc-hint">${sh("stack.resume.schematic")}</p>
    <section class="sc-impact" role="status">${review.changed.length ? `<h2>${sh("stack.resume.affected",{shots:shots(review.changed.flat())})}</h2><p class="warn">↻ ${sh("stack.resume.calibrate")} ${review.bayer?`· ${sh("stack.resume.debayer")}`:""} → ${sh("stack.resume.align")} → ${sh("stack.resume.stack")}</p><p>${sh("stack.resume.unchanged",{shots:shots(calibrationGroups(p).flat())})}</p>` : `<p>${sh("stack.resume.noChange")}</p>`}
    <h3>✓ ${sh("stack.resume.reuse")}</h3><p>${sh("stack.resume.kept")}</p>${review.errors.map(error=>`<p class="warn">${e(error)}</p>`).join("")}
    <details><summary>${sh("stack.resume.why")}</summary><p>${sh("stack.resume.whyText")}</p><p>${sh("stack.resume.geometry")}</p></details></section></section>`;
}
