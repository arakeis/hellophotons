import { wt } from "../wiki/labels";
// Les crédits et les licences des images d’accueil sont dans public/welcome/CREDITS.md.
import { articles } from "../wiki/catalogue";
import type { ObjectImage } from "../wiki/content";

export type Shot = ObjectImage & { id: string; name: string; summary: string };

const gallery: Shot[] = articles.flatMap(({ id, title, summary, image }) =>
  image ? [{ ...image, id, name: title, summary }] : []);

export function pickShot(storage: Pick<Storage, "getItem" | "setItem"> = localStorage): Shot {
  const candidates = gallery.filter(shot => shot.id !== storage.getItem("hp.welcome"));
  const shots = candidates.length ? candidates : gallery;
  const shot = shots[Math.floor(Math.random() * shots.length)];
  storage.setItem("hp.welcome", shot.id);
  return shot;
}

export function skyLabel(sky: ObjectImage["sky"]): string {
  return wt(sky === "les deux" ? "wiki.both" : sky === "nord" ? "wiki.north" : "wiki.south");
}
