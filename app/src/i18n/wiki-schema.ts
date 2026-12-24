import type { Schema } from "./messages.ts";

export const wikiSchema = {
  "wiki.definition": {},
  "wiki.back": {},
  "wiki.close": {},
  "wiki.search": {},
  "wiki.placeholder": {},
  "wiki.categories": {},
  "wiki.all": {},
  "wiki.dictionary": {},
  "wiki.processing": {},
  "wiki.objects": {},
  "wiki.guides": {},
  "wiki.sections": {},
  "wiki.idea": {},
  "wiki.maths": {},
  "wiki.exercise": {},
  "wiki.article": {},
  "wiki.fullArticle": {},
  "wiki.where": {},
  "wiki.declination": {},
  "wiki.telescope": {},
  "wiki.type": {},
  "wiki.constellation": {},
  "wiki.distance": {},
  "wiki.galaxy": {},
  "wiki.nebula": {},
  "wiki.cluster": {},
  "wiki.north": {},
  "wiki.south": {},
  "wiki.both": {},
  "wiki.photo": {
    "telescope": "text",
    "agency": "text"
  },
  "wiki.alt": {
    "name": "text",
    "catalogue": "text",
    "telescope": "text"
  },
  "wiki.start": {},
  "wiki.credit": {},
  "wiki.source": {
    "agency": "text"
  },
  "wiki.count": {
    "count": "count"
  }
} as const satisfies Schema;
