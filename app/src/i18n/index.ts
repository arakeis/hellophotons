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
import { createTranslator, type Catalogs, type CompleteCatalog } from "./messages.ts";
import { languageCodes, locales, type Language } from "./language.ts";
import { translation } from "./translations.ts";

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
  "common.greenInitial": {},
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
  "settings.language.partial": {},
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

const complete = {
  fr: { ...commonFr, ...recipeFr, ...settingsFr, ...nativeFr, ...uiFr, ...stepsFr, ...stackFr, ...wikiFr, ...dustFr },
  en: { ...commonEn, ...recipeEn, ...settingsEn, ...nativeEn, ...uiEn, ...stepsEn, ...stackEn, ...wikiEn, ...dustEn },
} satisfies Record<"fr" | "en", CompleteCatalog<typeof schema>>;

/** Les langues déclarées, incomplètes ou non. L’anglais comble les manques à l’affichage. */
export const catalogs: Catalogs = {
  ...Object.fromEntries(languageCodes.map(code => [code, translation(code)])),
  ...complete,
};

/** Part de l’interface traduite, de 0 à 100. N’atteint 100 que lorsque rien ne manque. */
export function completion(language: Language): number {
  const catalog = catalogs[language] ?? {};
  const plurals = new Intl.PluralRules(locales[language]);
  const needed = new Set(Array.from({ length: 201 }, (_, count) => plurals.select(count)));
  const filled = (entry: string) => !!catalog[entry]?.trim();
  const keys = Object.keys(schema);
  const done = keys.filter(key => filled(key) || filled(key + "_other") || [...needed].every(form => filled(`${key}_${form}`)));
  return Math.floor(100 * done.length / keys.length);
}

export const translator = (language: Language) => createTranslator(language, schema, catalogs);
