import commonFr from "./fr/common.json" with { type: "json" };
import commonEn from "./en/common.json" with { type: "json" };
import recipeFr from "./fr/recipe.json" with { type: "json" };
import recipeEn from "./en/recipe.json" with { type: "json" };
import settingsFr from "./fr/settings.json" with { type: "json" };
import settingsEn from "./en/settings.json" with { type: "json" };
import nativeFr from "./fr/native.json" with { type: "json" };
import nativeEn from "./en/native.json" with { type: "json" };
import uiFr from "./fr/ui.json" with { type: "json" };
import uiEn from "./en/ui.json" with { type: "json" };
import stepsFr from "./fr/steps.json" with { type: "json" };
import stepsEn from "./en/steps.json" with { type: "json" };
import stackFr from "./fr/stack.json" with { type: "json" };
import stackEn from "./en/stack.json" with { type: "json" };
import wikiFr from "./fr/wiki.json" with { type: "json" };
import wikiEn from "./en/wiki.json" with { type: "json" };
import dustFr from "./fr/dust.json" with { type: "json" };
import dustEn from "./en/dust.json" with { type: "json" };
import { dustSchema } from "./dust-schema.ts";
import { uiSchema } from "./ui-schema.ts";
import { stepsSchema } from "./steps-schema.ts";
import { stackSchema } from "./stack-schema.ts";
import { wikiSchema } from "./wiki-schema.ts";
import { nativeSchema } from "./native-schema.ts";
import { createTranslator } from "./messages.ts";
import type { Language } from "./language.ts";

const position = { index: "index", total: "index" } as const;
export const schema = {
  ...nativeSchema,
  ...uiSchema,
  ...stepsSchema,
  ...stackSchema,
  ...wikiSchema,
  ...dustSchema,
  "common.close": {},
  "common.unavailable": {},
  "common.percent": { value: "text" },
  "settings.multizone.enable": {},
  "settings.multizone.help": {},
  "settings.multizone.saveError": {},
  "settings.multizone.compare": {},
  "settings.multizone.working": {},
  "settings.multizone.local": {},
  "settings.multizone.note": { rate: "text" },
  "settings.multizone.zone": { index: "text", size: "text" },
  "settings.multizone.qualification": {},
  "settings.language.label": {},
  "settings.language.system": {},
  "settings.language.systemHint": {},
  "settings.language.nextLaunch": { app: "text" },
  "settings.language.saveError": {},
  "recipe.title": {},
  "recipe.open": {},
  "recipe.previous": {},
  "recipe.stepResult": {},
  "recipe.next": {},
  "recipe.currentProject": {},
  "recipe.prompt": {},
  "recipe.loading": {},
  "recipe.empty": {},
  "recipe.readError": {},
  "recipe.previewError": {},
  "recipe.option": { step: "text", label: "text" },
  "recipe.displayCaption": position,
  "recipe.resultCaption": position,
} as const;

export const catalogs = {
  fr: { ...commonFr, ...recipeFr, ...settingsFr, ...nativeFr, ...uiFr, ...stepsFr, ...stackFr, ...wikiFr, ...dustFr },
  en: { ...commonEn, ...recipeEn, ...settingsEn, ...nativeEn, ...uiEn, ...stepsEn, ...stackEn, ...wikiEn, ...dustEn },
} satisfies Record<Language, Record<keyof typeof schema, unknown>>;

export const translator = (language: Language) => createTranslator(language, schema, catalogs);
