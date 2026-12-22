// Bilan, maquette 31. Afficher exclusivement les aperçus du résultat enregistrés
// dans le bilan. Les brutes et le disque de travail peuvent être hors ligne.
import {
  batches,
  fileName,
  laterIntegration,
  originIndex,
  rejection,
  reportLights,
  reportNights,
  sameSeries,
  seconds,
  type Frame,
  type Origin,
  type Report,
} from "./stack-model.ts";
import { hours, nightOf, shots } from "./stack-summary.ts";
import { picture, sampled } from "./stack-pile.ts";

export interface ReportView {
  reports: Report[];
  index: number;
  origin: Origin | null;
  batch: number[];
  failures: string[];
}

const e = (value: string) => value.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const fmt = (n: number, precision = 0) =>
  Number.isFinite(n) ? n.toLocaleString("fr-FR", { maximumFractionDigits: precision }) : "—";
const poses = (n: number) => fmt(n) + (n === 1 ? " pose" : " poses");
const duration = (s: number) => (s < 60 ? fmt(s, 3) + " s" : hours(s));
const field = ({ preparation: { bounds: b } }: Report) => `${fmt(b.width)} × ${fmt(b.height)} px`;
const target = (f: Frame) => f.object || "Cible inconnue";
const image = (src?: string | null, alt = "") =>
  picture(src)
    ? `<img src="${src}" alt="${e(alt)}" decoding="async">`
    : '<span class="no-photo">Aperçu indisponible</span>';
const paths = {
  next: "M5 12h14m-6-6 6 6-6 6",
  back: "M19 12H5m6-6-6 6 6 6",
  chevron: "m9 6 6 6-6 6",
  down: "m6 9 6 6 6-6",
  expand: "M4 10V4h6m4 0h6v6M4 14v6h6m4 0h6v-6",
  cross: "M6 6l12 12M6 18 18 6",
  info: "M12 11v5m0-9v.1M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0",
  list: "M9 6h12M9 12h12M9 18h12M3 6h.5M3 12h.5M3 18h.5",
  save: "M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4",
  check: "m5 12 4 4 10-10",
};
function icon(k: keyof typeof paths | "ok") {
  return `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">${k === "ok" ? '<circle cx="12" cy="12" r="11" fill="currentColor" stroke="none"/><path stroke="#082a20" stroke-width="2.4" d="m7 12 3.2 3.2L17 8"/>' : '<path d="' + paths[k] + '"/>'}</svg>`;
}
const button = (action: string, label: string, cls = "", attrs = "") =>
  `<button type="button" class="${cls}" data-do="${action}" ${attrs}>${label}</button>`;

const date = (night: string) => nightOf(night).replace("la nuit du ", "").replace("la nuit sans date", "Date inconnue");
function dates(r: Report) {
  const nights = reportNights(r).sort();
  if (nights.length > 2) return nights.length + " nuits";
  if (nights.length === 2 && nights[0] && nights[0].slice(0, 7) === nights[1].slice(0, 7))
    return date(nights[0]).split(" ")[0] + " et " + date(nights[1]);
  return nights.map(date).join(" et ");
}

function pile(lights: Frame[]) {
  const rows = sampled(lights.length, 14);
  let gap = 0;
  const levels = rows.map((n, i) => {
    if (i && lights[n].night !== lights[rows[i - 1]].night) gap += 3;
    return i + gap;
  });
  const step = Math.min(2.4, 33 / Math.max(1, levels.at(-1)!));
  return `<span aria-hidden="true" class="stack">${levels
    .reverse()
    .map((y) => `<i style="top:${7 + y * step}%"></i>`)
    .join("")}</span>`;
}

function nightRows(lights: Frame[]) {
  const groups = batches(lights, (f) => f.night).sort(([a], [b]) => a.night.localeCompare(b.night));
  const total = seconds(lights);
  const sameYear = new Set(groups.map(([f]) => f.night.slice(0, 4))).size === 1 && groups.length <= 2;
  const rows = groups
    .map((group) => {
      const night = date(group[0].night),
        t = seconds(group);
      return `<div><div class="night"><b>${e(sameYear ? night.replace(/ \d{4}$/, "") : night)}</b><span>${poses(group.length)} · ${duration(t)}</span></div>
      <div class="rule" aria-hidden="true"><b style="width:${total > 0 ? (t / total) * 100 : 0}%"></b></div></div>`;
    })
    .join("");
  const list = `<div class="nights">${rows}</div>`;
  return groups.length > 3
    ? `<details><summary>Temps de pose par nuit · ${groups.length} nuits</summary>${list}</details>`
    : list;
}

function notices({ reports, index, origin, batch, failures }: ReportView) {
  const r = reports[index],
    newer = laterIntegration(reports, index);
  const linked = origin ? originIndex(reports, origin) : -1;
  const old = reports[linked];
  const notes: string[] = [];
  if (batch.includes(index) && failures.length)
    notes.push(`<p class="warn">Non empilé · ${e(failures.join(" — "))}</p>`);
  if (newer >= 0)
    notes.push(button("newer:" + newer, "Voir l’empilement plus récent · " + shots(reportLights(reports[newer]))));
  if (old && linked < index && sameSeries(old, r)) {
    const previous = new Set(reportLights(old).map((f) => f.hash));
    const extra = reportLights(r).filter((f) => !previous.has(f.hash));
    if (extra.length) notes.push(`<p>Ajout de ${shots(extra)}. Poursuivre crée un traitement indépendant.</p>`);
  }
  return notes.join("");
}

export function reportHtml(view: ReportView) {
  const { reports, index, batch } = view;
  const r = reports[index],
    { comparison: c, preparation: a } = r,
    lights = reportLights(r),
    f = lights[0];
  const others = batch.includes(index) && batch.length > 1 ? batch : reports.map((_, i) => i);
  const other = others.find((i) => i !== index);
  const switcher =
    other == null
      ? ""
      : button(
          "bilan:versions",
          image(reports[other].comparison.after) +
            "<span>" +
            (batch.includes(index) && batch.length > 1 ? batch.length + " images créées" : "Autres bilans") +
            "</span>" +
            icon("down"),
          "switch",
          'aria-label="Choisir un bilan"',
        );
  const count = a.asides?.length ?? 0;
  const star = c.stars?.find((pair) => picture(pair?.after));
  const thumbs = [
    star ? button("bilan:stars", image(star.after) + "Étoiles") : "",
    picture(c.background?.after) ? button("bilan:sky", image(c.background.after) + "Fond du ciel") : "",
    picture(c.trail?.after) ? button("bilan:trail", image(c.trail?.after) + "Traînée") : "",
  ].join("");
  return `<section class="sk-report">
    <div class="bar heading"><div>
      <div class="done">${icon("ok")} Empilement terminé</div>
      <h1>${e(target(f))}</h1>
      <p><span data-designation hidden>${e(f.object)} · </span>${f.filter ? "Filtre " + e(f.filter) : "Filtre inconnu"} · ${e(dates(r))}</p>
    </div>${switcher}</div>
    ${notices(view)}
    <div class="layout">
      ${picture(c.after) ? button("bilan:full", image(c.after, "Empilement de " + poses(lights.length) + " de " + target(f)) + "<span>" + icon("expand") + "</span>", "photo", 'aria-label="Agrandir le champ entier"') : image(null)}
      <aside>
        <section>
          <div class="stat">${pile(lights)}<div><div class="time">${duration(a.seconds)}</div><p>${shots(lights)}</p></div></div>
          ${nightRows(lights)}
          ${count ? button("bilan:aside", icon("info") + poses(count) + " à l’écart" + icon("chevron"), "apart") : ""}
        </section>
        <div class="inspection">
          ${thumbs ? `<section class="inspect"><h2>Examiner l’image</h2><div class="thumbs">${thumbs}</div></section>` : ""}
          ${button("bilan:more", icon("list") + "Détails du calcul" + icon("chevron"), "details")}
        </div>
      </aside>
    </div>
  </section>`;
}
export const reportBack = () => button("reviewReport", icon("back") + "Revoir l’empilement");
export const reportActions = () =>
  button("export", icon("save") + "Enregistrer le FITS…") +
  button("process", "Poursuivre le traitement " + icon("next"), "primary");

const figure = (src: string | undefined, alt: string) => `<figure>${image(src, alt)}</figure>`;
const list = (items: Record<string, string>) =>
  `<dl>${Object.entries(items)
    .map(([k, v]) => `<dt>${e(k)}</dt><dd>${e(v)}</dd>`)
    .join("")}</dl>`;
function versions({ reports, index, origin, batch }: ReportView) {
  const linked = origin ? originIndex(reports, origin) : -1;
  return reports
    .map((r, i) => {
      const lights = reportLights(r),
        f = lights[0];
      const label = [target(f), f.filter || "Filtre inconnu", dates(r)].join(" · ");
      const sub = [
        poses(lights.length),
        duration(r.preparation.seconds),
        f.camera,
        batch.includes(i) && batch.length > 1 ? "Dernier calcul" : "",
        i === linked ? "Traitement actuel" : "",
      ]
        .filter(Boolean)
        .join(" · ");
      return button(
        "newer:" + i,
        image(r.comparison.after) +
          `<span><b>${i + 1} · ${e(label)}</b><small>${e(sub)}</small></span>` +
          (i === index ? icon("check") : ""),
        "option",
        `aria-pressed="${i === index}"`,
      );
    })
    .reverse()
    .join("");
}
function details(r: Report) {
  const a = r.preparation,
    lights = reportLights(r),
    s = r.plan.settings,
    elapsed = Math.round(r.elapsedMs / 1000);
  const fields = {
    Caméra: lights[0].camera || "Inconnue",
    "Champ maximal": field(r),
    "Durée du calcul": (elapsed >= 60 ? Math.floor(elapsed / 60) + " min " : "") + (elapsed % 60) + " s",
    Empilement: { weighted: "Moyenne pondérée", mean: "Moyenne simple", median: "Médiane" }[s.method] ?? "Inconnu",
    Rejet: rejection(s.reject, lights.length) ?? "Inconnu",
    Normalisation: { global: "Globale", local: "Locale", none: "Aucune" }[s.normalize] ?? "Inconnue",
    Calibration: a.masters.length ? a.masters.length + " master" + (a.masters.length > 1 ? "s" : "") : "Sans master",
  };
  const time = (f: Frame) => f.date?.slice(11, 19) || "—";
  const sessions = batches(lights, (f) => f.night)
    .map((g) => {
      g.sort((x, y) => x.date.localeCompare(y.date));
      return `<p>${e(date(g[0].night))} · ${shots(g)} · ${e(time(g[0]))} – ${e(time(g.at(-1)!))} UTC</p>`;
    })
    .join("");
  return (
    list(fields) +
    `<details><summary>Mesures et fichiers</summary>
    ${sessions}
    ${list({
      "Contributions rejetées": fmt(r.rejected) + " sur " + fmt(r.available),
      "Valeurs sans couverture": fmt(r.empty),
      ...(r.defects?.length ? { "Pixels corrigés par pose": r.defects.map((n) => fmt(n)).join(" + ") } : {}),
      "Espace libéré": r.released >= 1e9 ? fmt(r.released / 1e9, 2) + " Go" : fmt(r.released / 1e6, 2) + " Mo",
    })}
    ${r.defects === null && s.cosmetic ? "<p>Les poses sont trop alignées pour distinguer un pixel défectueux d’une étoile.</p>" : ""}
    ${a.masters.map((m) => `<p>${e(m.frame.path)}</p>`).join("")}
    <small>SHA-256</small><code>${e(r.hash)}</code>
  </details>
  <p>${e(r.fits)}</p>
  <div class="sk-line">${button("reveal", "Afficher le dossier")}${button("locate", "Retrouver le FITS…")}${button("revisit", "Reprendre les réglages de ce bilan")}</div>`
  );
}

export function reportPanel(view: ReportView, id: string, zones: string[]) {
  const r = view.reports[view.index],
    c = r.comparison,
    a = r.preparation,
    lights = reportLights(r);
  let title = "",
    body = "";
  switch (id) {
    case "versions":
      title = "Choisir un bilan";
      body = versions(view);
      break;
    case "full":
      title = target(lights[0]) + " · Champ entier";
      body =
        figure(c.after, title) +
        `<p>${field(r)} · Aperçu éclairci pour l’affichage. Les bords peuvent provenir d’une seule pose.</p>`;
      break;
    case "aside": {
      const aside = a.asides ?? [];
      title = poses(aside.length) + " à l’écart";
      const reasons = new Map<string, string[]>();
      for (const f of aside) {
        const files = reasons.get(f.reason) ?? [];
        files.push(f.name);
        reasons.set(f.reason, files);
      }
      body =
        `<p>Seules les ${poses(lights.length)} empilées comptent dans les ${duration(a.seconds)} de pose. Les fichiers d’origine sont intacts.</p>` +
        [...reasons]
          .map(
            ([reason, files]) =>
              `<details open><summary>${e(reason)} · ${poses(files.length)}</summary>${files.map((file) => `<div><code>${e(file)}</code></div>`).join("")}</details>`,
          )
          .join("");
      break;
    }
    case "stars": {
      title = "Étoiles · " + target(lights[0]);
      const available = zones.map((label, i) => ({ label, i })).filter(({ i }) => picture(c.stars[i]?.after));
      body =
        `<label class="sector">Zone de l’image<select data-field="reportZone">${available.map(({ label, i }) => `<option value="${i}">${e(label)}</option>`).join("")}</select></label>` +
        figure(c.stars[available[0]?.i]?.after, "Étoiles du champ") +
        "<p>Observe si les étoiles restent rondes jusque dans les coins.</p>";
      break;
    }
    case "sky":
      title = "Fond du ciel · " + target(lights[0]);
      body =
        figure(c.background?.after, "Fond du ciel de l’image empilée") +
        "<p>Une zone de 160 × 120 pixels, agrandie pour examiner le grain.</p>" +
        list({ "Dispersion du fond": fmt(c.dispersion[1], 6) + " unités du capteur" }) +
        `<details><summary>Comment lire cette mesure ?</summary><p>Le calcul mesure de combien les pixels s’écartent du niveau médian dans une zone calme ${a.bounds.channels === 3 ? "du canal vert" : "de l’image"}. Les étoiles présentes dans cette zone sont incluses.</p></details>`;
      break;
    case "trail":
      title = "Traînée · " + target(lights[0]);
      body =
        figure(c.trail?.after, "Zone de la traînée dans l’empilement") +
        `<p>Une trace a été détectée sur la pose <code>${e(fileName(lights[c.watch]?.path ?? ""))}</code>. Vérifie s’il en reste une marque dans l’image empilée.</p>` +
        (picture(c.mask)
          ? `<details><summary>Voir les rejets de cette pose</summary>${image(c.mask, "Rejets dans cette zone")}</details>`
          : "");
      break;
    case "more":
      title = "Détails du calcul";
      body = details(r);
      break;
    default:
      throw Error("Détail de bilan inconnu.");
  }
  return `<div class="bar"><h2 id="sk-report-title">${e(title)}</h2>${button("closePanel", icon("cross"), "close", 'aria-label="Fermer"')}</div>${body}`;
}
