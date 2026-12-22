import { fileName, seconds, temperatures, type Frame } from "./stack-model.ts";
import { nightOf, shots, hours } from "./stack-summary.ts";
import { forecast, nightsOf, visible, type Pick, type DarkLot } from "./stack-route.ts";

const e = (v: string) => v.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const amount = (n: number, name: string) => `${n} ${name}${n > 1 ? "s" : ""}`;
const num = (n: number) => n.toLocaleString("fr-FR", { maximumFractionDigits: 3 });
const names = (fs: Frame[]) => [...new Set(fs.map((f) => f.filter || "Filtre inconnu"))].join(", ");
const title = (s: string, sub: string) => `<div><h1>${e(s)}</h1><p>${e(sub)}</p></div>`;
const tag = (f: Frame) => f.object || "Cible inconnue";
const date = (f: Frame) => nightOf(f.night).replace("la nuit du ", "").replace("la nuit sans date", "Date inconnue");
export const photo = (f: Frame, sky = 0) =>
  `<span class="sk-photo" data-photo="${e(f.hash)}" data-sky="${sky}" role="img" aria-label="${e(fileName(f.path))}"></span>`;
export const example = (g: Frame[]) =>
  g.filter((f) => !f.missing).sort((a, b) => (b.metrics?.stars ?? 0) - (a.metrics?.stars ?? 0))[0] ?? g[0];

export function objectHtml(groups: Frame[][]) {
  return (
    title(
      "Quelle cible veux-tu empiler ?",
      `${groups.flat().length} poses avant le tri. Choisis une cible pour commencer.`,
    ) +
    `<div class="sk-objects">${groups
      .map((g, i) => {
        const nights = new Set(g.map((f) => f.night)).size;
        return `<button data-do="object:${i}">${photo(example(g))}<span><b>${e(tag(g[0]))}</b><i aria-hidden="true">→</i>
        <strong>${shots(g)} · ${hours(seconds(g))}</strong><small>${amount(nights, "nuit")} · ${e(names(g))}</small></span></button>`;
      })
      .join("")}</div><small>Une brute par cible, éclaircie pour l’affichage. Les durées précèdent le tri.</small>`
  );
}

export function nightsHtml(pick: Pick) {
  const nights = nightsOf(pick),
    all = nights.flat();
  const choices = [
    [
      "together",
      "Réunir les nuits",
      "Les poses du même filtre donneront une seule image.",
      "M3 9h15v9H3z M3 25h15v9H3z M21 13l18 8-18 8 M39 21h5 M44 14h18v14H44z",
    ],
    [
      "one",
      "Choisir une seule nuit",
      "Seule cette nuit sera traitée.",
      "M3 9h15v9H3z M3 25h15v9H3z M21 13h20 M44 6h18v14H44z M3 34l15-9",
    ],
    [
      "separate",
      "Traiter chaque nuit séparément",
      "Un traitement par nuit, avec une image par filtre.",
      "M3 9h15v9H3z M3 25h15v9H3z M21 13h20 M21 29h20 M44 9h18v9H44z M44 25h18v9H44z",
    ],
  ];
  return (
    title("Quelles nuits veux-tu traiter ?", `${tag(all[0])} · ${shots(all)} · ${hours(seconds(all))}`) +
    `<div class="sk-modes">${choices
      .map(
        ([value, name, help, path]) =>
          `<label class="sk-mode"><input type="radio" name="sk-night" data-field="mode:${value}" value="${value}" ${value === pick.mode ? "checked" : ""}>
       <svg viewBox="0 0 64 42" aria-hidden="true"><path d="${path}"/></svg>
       <span><b>${name}</b><small>${help}</small></span></label>`,
      )
      .join("")}</div>
    <div>${nights
      .map(
        (g, i) => `<label class="sk-night ${pick.mode === "one" && pick.night !== g[0].night ? "off" : ""}">
      ${pick.mode === "one" ? `<input type="radio" data-field="night:${i}" name="sk-only" ${pick.night === g[0].night ? "checked" : ""}>` : ""}
      ${photo(example(g))}<b>${date(g[0])}</b><small>${e(names(g))}</small><span>${shots(g)} · ${hours(seconds(g))}</span></label>`,
      )
      .join("")}</div>`
  );
}

export function filtersHtml(pick: Pick) {
  const { sets, mixed, frames } = forecast(pick);
  const values = [
    ...new Set([
      ...pick.rows.flatMap((r) => [r.filter, r.original]),
      "L",
      "L Pro",
      "L Extreme",
      "Ha",
      "OIII",
      "SII",
      "R",
      "V",
      "B",
      "Sans filtre",
    ]),
  ];
  const cameras = new Set(pick.rows.map((r) => r.frames[0].camera)).size > 1;
  return (
    title(
      "Quels filtres as-tu utilisés ?",
      "Donne le même nom uniquement aux séries prises avec le même filtre physique.",
    ) +
    `<table class="sk-filters"><thead><tr><th>Nuit</th><th>Série</th><th>En-tête FITS</th><th>Dans le projet</th></tr></thead>
    <tbody>${visible(pick)
      .map((r) => {
        const i = pick.rows.indexOf(r),
          f = r.frames[0];
        return `<tr><td><label class="sk-check"><input type="checkbox" data-field="include:${i}" ${r.include ? "checked" : ""}>${date(f)}</label></td>
        <td><div class="sk-line">${photo(example(r.frames))}<span>${shots(r.frames)}${cameras ? `<small>${e(f.camera)}</small>` : ""}</span></div></td>
        <td>${e(r.original || "Non renseigné")}</td><td><select data-field="filter:${i}" aria-label="Filtre du ${date(f)}, ${r.frames.length} poses, série ${i + 1}" ${r.include ? "" : "disabled"}>
        ${values.map((v) => `<option value="${e(v)}" ${r.filter === v ? "selected" : ""}>${e(v || "Non renseigné")}</option>`).join("")}</select></td></tr>`;
      })
      .join("")}</tbody></table>
    ${
      mixed
        ? `<article><label class="sk-check"><input type="checkbox" data-field="same" ${pick.confirmed ? "checked" : ""}>
      J’ai utilisé le même filtre pour les séries qui portent le même nom.</label>
      ${pick.mode === "together" && sets.some((s) => new Set(s.map((r) => r.frames[0].night)).size > 1) ? '<div><button data-do="split">En cas de doute, séparer les nuits</button></div>' : ""}</article>`
        : ""
    }
    <div><h2>${frames.length ? `${shots(frames)} avant tri · ${amount(sets.length, "image")} à produire` : "Coche au moins une série."}</h2>
    <p>Les corrections restent dans ton projet. Tu pourras vérifier les en-têtes avant toute écriture dans les FITS.</p></div>`
  );
}

export function darkHtml({ frames, reference }: DarkLot, picked: Set<string>) {
  const f = frames[0],
    sky = reference.metrics!.background;
  const levels = frames.map((x) => x.metrics!.background);
  const caution = [
    f.date.slice(0, 4) !== reference.date.slice(0, 4)
      ? `Images de ${f.date.slice(0, 4) || "date inconnue"}, brutes de ${reference.date.slice(0, 4) || "date inconnue"}.`
      : "",
    frames.some((x) => x.offset == null) || reference.offset == null ? "Offset inconnu." : "",
    frames.some((x) => x.gain == null) || reference.gain == null ? "Gain inconnu." : "",
    frames.some((x) => x.temp == null || reference.temp == null || Math.abs(x.temp - reference.temp) > 3)
      ? "Température à vérifier."
      : "",
  ].filter(Boolean);
  return (
    title(
      frames.length === 1 ? "Est-ce un dark ?" : `Ces ${frames.length} images sont-elles des darks ?`,
      "Le type manque dans l’en-tête. Le fond est sombre et aucune zone lumineuse étendue n’a été détectée au centre.",
    ) +
    `<div class="sk-grid">${[f, reference]
      .map(
        (x, i) => `<figure>${photo(x, sky)}<figcaption>
      <b>${i ? `Brute de ${e(tag(reference))}` : "Dark probable"} · ${num(x.exposure)} s</b>
      <small>Fond médian · ${num(x.metrics!.background)} ADU</small></figcaption></figure>`,
      )
      .join("")}</div>
    <p>Même stretching. Fond du lot entre ${num(Math.min(...levels))} et ${num(Math.max(...levels))} ADU.</p>
    <div class="sk-caution"><b class="warn">${e(caution.join(" "))}</b><p>Classe uniquement les images prises capteur couvert. Tu décideras dans la synthèse si tu veux les utiliser.</p></div>
    <details class="sk-dark-files"><summary>Comparer les réglages et choisir les fichiers</summary>
      <table><thead><tr><th>Images</th><th>Caméra</th><th>Gain</th><th>Offset</th><th>Température</th></tr></thead>
      ${[frames, [reference]]
        .map((g, i) => {
          const a = g[0];
          return `<tr><td>${i ? "Brute" : "Darks possibles"}</td><td>${e(a.camera || "Inconnue")}</td><td>${a.gain ?? "?"}</td><td>${a.offset ?? "?"}</td><td>${temperatures(g)}</td></tr>`;
        })
        .join("")}</table>
      <label class="sk-check"><input data-field="darkAll" type="checkbox" ${frames.every((x) => picked.has(x.hash)) ? "checked" : ""}>Tout sélectionner</label>
      ${frames.map((x, i) => `<label class="sk-check"><input type="checkbox" data-field="darkFile:${i}" ${picked.has(x.hash) ? "checked" : ""}>${e(fileName(x.path))} · ${num(x.metrics!.background)} ADU</label>`).join("")}</details>`
  );
}
