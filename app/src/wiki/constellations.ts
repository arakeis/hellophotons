import data from "../../wiki/constellations.json" with { type: "json" };
import type { Article } from "./content";

const months = ["mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "janvier", "février"];
const sign = (value: number) => value > 0 ? "+" + value.toFixed(1) : value.toFixed(1);
const magnitude = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2 });
const catalogList = (items: { name: string; mag: number }[]) =>
  items.map(({ name, mag }) => `- ${name} · magnitude ${magnitude.format(mag)}`).join("\n");

export const constellations: Article[] = data.map(item => ({
  id: `constellation-${item.key.toLowerCase()}`,
  category: "Objets",
  title: item.name,
  summary: `Constellation ${item.name} (${item.key}). Déclinaison de ${sign(item.min)}° à ${sign(item.max)}°.`,
  abbreviation: item.key,
  related: ["constellation", ...item.objects, ...item.stars.map(star => star.name), ...item.deepSky.map(object => object.name)],
  sections: { idea: "" },
}));

export function constellationSection(id: string, rawLatitude: string | null): string | undefined {
  const item = data.find(item => id === `constellation-${item.key.toLowerCase()}`);
  if (!item) return;
  const latitude = rawLatitude?.trim() ? Number(rawLatitude) : NaN;
  const horizon = Number.isFinite(latitude) && Math.abs(latitude) <= 90
    ? `À ${sign(latitude)}° de latitude, la partie la plus haute de la constellation culmine vers **${(90 - Math.abs(latitude - Math.max(item.min, Math.min(item.max, latitude)))).toFixed(0)}°** au-dessus de l’horizon géométrique. Une valeur négative indique que le champ reste sous l’horizon.`
    : "Renseigne ta latitude dans **Aide et crédits** pour estimer la hauteur depuis ton lieu d’observation.";
  const month = months[Math.round(((item.ra + 12) % 24) / 2) % 12];
  return [
    `Le passage au méridien vers le milieu de la nuit se situe approximativement en **${month}**.`,
    horizon,
    "### Étoiles principales",
    catalogList(item.stars),
    "### Objets remarquables",
    ...(item.objects.length ? [`Catalogue de Messier · ${item.objects.join(", ")}.`] : []),
    "Sélection OpenNGC par magnitude visuelle.",
    catalogList(item.deepSky),
  ].join("\n\n");
}
