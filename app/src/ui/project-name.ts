import { t } from "../i18n/session.ts";
import type { ProjectView } from "../types";
import { outputName, type Origin } from "./stack-model.ts";

export const defaultPattern = "{objet}_{date}_{filtre}_{duree}";
const storageKey = "hp.projectName";
const fields = ["objet", "date", "filtre", "duree", "telescope", "camera", "poses", "nom", "source"] as const;
type Values = Record<typeof fields[number], string | null | undefined>;

// Même convention de nuit que l’inventaire d’empilement. Une date seule reste inchangée.
function night(value?: string | null) {
  const match = /^(\d{4}-\d\d-\d\d)(?:[T ](\d\d):|$)/.exec(value ?? "");
  if (!match) return "";
  const d = new Date(match[1] + "T00:00:00Z");
  if (!Number.isFinite(d.getTime()) || d.toISOString().slice(0, 10) !== match[1]) return "";
  if (Number(match[2]) < 12) d.setUTCDate(d.getUTCDate() - 1);
  return d.toISOString().slice(0, 10);
}

function duration(seconds?: number | null) {
  if (!seconds || seconds < 0 || !Number.isFinite(seconds)) return "";
  if (seconds < 60) return Number(seconds.toFixed(2)) + "s";
  const minutes = Math.round(seconds / 60);
  return Math.floor(minutes / 60) + "h" + String(minutes % 60).padStart(2, "0");
}

function imageType(p: ProjectView) {
  const type = (p.identity ?? p.proposed)?.imageType ?? p.analysis?.imageType?.kind;
  if (type === "mono" || p.channels === 1) return "Mono";
  const history = [...p.history].reverse();
  const params = (step: number) => history.find(e => e.step === step && e.action === "applied")?.params;
  const boost = params(9);
  for (const value of [boost?.palette, boost?.bands, params(4)?.filter, p.analysis?.header.filter]) {
    const band = String(value ?? "").toUpperCase().replace(/\s/g, "");
    if (["SHO", "HOO", "LRGB"].includes(band)) return band;
    if (band === "LRVB") return "LRGB";
  }
  return type === "biband" ? "HOO" : type === "osc" ? "RGB" : "";
}

function values(p: ProjectView): Values {
  const h = p.analysis?.header;
  const target = (p.identity ?? p.proposed)?.object ?? h?.object;
  const catalog = p.analysis?.object;
  const compact = (s?: string | null) => s?.replace(/\s+/g, "");
  return {
    objet: compact(target),
    date: night(h?.dateObs),
    filtre: imageType(p),
    duree: duration(h?.totalS ?? (h?.frames === 1 ? h.exposureS : null)),
    telescope: h?.telescope, camera: h?.camera, poses: h?.frames?.toString(),
    nom: catalog && compact(catalog.designation)?.toUpperCase() === compact(target)?.toUpperCase() ? catalog.name : null,
    source: p.name.split(/[\\/]/).at(-1)?.replace(/\.[^.]+$/, ""),
  };
}

function portable(text: string) {
  const safe = text.normalize("NFC").replace(/[<>:"/\\|?*\x00-\x1f\x7f]/g, "_")
    .replace(/[\s_]+/g, "_").replace(/^[._-]+|[._-]+$/g, "");
  // Garder de la place pour les suffixes et extensions, y compris avec des caractères UTF-8.
  let stem = "";
  const encoder = new TextEncoder();
  for (const ch of safe) {
    if (encoder.encode(stem + ch).length > 180) break;
    stem += ch;
  }
  stem = stem.replace(/[._-]+$/g, "");
  return /^(con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\.|$)/i.test(stem) ? "_" + stem : stem;
}

export function validPattern(pattern: string) {
  const literal = pattern.replace(/\{([^{}]+)\}/g, (token, key) => fields.includes(key) ? "" : token);
  return pattern.trim().length > 0 && !/[{}<>:"/\\|?*]/.test(literal);
}

function render(pattern: string, data: Values) {
  // Retirer le séparateur d’un champ absent, sans toucher aux traits de la date.
  const text = pattern.replace(/([ _.-]*)\{([^{}]+)\}/g, (_, sep, key: keyof Values) => {
    const value = data[key]?.trim();
    return value ? sep + value : "";
  });
  return portable(text.replace(/\.hellophotons$/i, "")) || portable(data.source ?? "") || "Projet";
}

export function projectName(p: ProjectView, pattern: string, origin: Origin | null) {
  return outputName(render(validPattern(pattern) ? pattern : defaultPattern, values(p)), origin);
}

export function suggestedStem(p: ProjectView, path: string | null, origin: Origin | null) {
  return path?.split(/[\\/]/).at(-1)?.replace(/\.hellophotons$/i, "") ||
    projectName(p, localStorage.getItem(storageKey) ?? defaultPattern, origin);
}

export function installNaming(getProject: () => ProjectView | null, getOrigin: () => Origin | null) {
  const input = document.querySelector<HTMLInputElement>("#name-pattern")!;
  const preview = document.querySelector<HTMLOutputElement>("#name-preview")!;
  const sample: Values = {objet:"NGC6960", date:"2026-12-18", filtre:"HOO", duree:"3h45",
    telescope:"Newton 200", camera:"ASI533MC", poses:"75", nom:t("ui.projectName.sampleObject"), source:t("ui.projectName.sampleSource")};
  const update = () => {
    const valid = validPattern(input.value);
    input.setAttribute("aria-invalid", String(!valid));
    if (!valid) {
      preview.textContent = t("ui.projectName.invalidPatternTheLastValidPattern");
      return;
    }
    const p = getProject();
    preview.textContent = (p ? projectName(p, input.value, getOrigin()) : render(input.value, sample)) + ".hellophotons";
  };
  input.value = localStorage.getItem(storageKey) ?? defaultPattern;
  input.addEventListener("input", () => {
    if (validPattern(input.value)) localStorage.setItem(storageKey, input.value);
    update();
  });
  document.querySelector("#name-reset")!.addEventListener("click", () => {
    input.value = defaultPattern;
    localStorage.removeItem(storageKey);
    update();
  });
  for (const key of fields) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "tb";
    button.textContent = "{" + key + "}";
    button.onclick = () => {
      const sep = input.selectionStart && /[}\w]$/.test(input.value.slice(0, input.selectionStart)) ? "_" : "";
      input.setRangeText(sep + button.textContent, input.selectionStart!, input.selectionEnd!, "end");
      input.dispatchEvent(new Event("input"));
      input.focus();
    };
    document.querySelector("#name-fields")!.append(button);
  }
  update();
  return update;
}
