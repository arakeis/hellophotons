import commonFr from "./fr/common.json" with { type: "json" };
import commonEn from "./en/common.json" with { type: "json" };
import nativeFr from "./fr/native.json" with { type: "json" };
import nativeEn from "./en/native.json" with { type: "json" };
import { nativeSchema } from "./native-schema.ts";
import { languageCodes, locales, type Language } from "./language.ts";
import { createTranslator, type Catalogs, type CompleteCatalog } from "./messages.ts";
import { translationFile } from "./translations.ts";
import { catalogueObjectLabel } from "../wiki/sky-names.ts";

export const nativeInvokeOptions = { headers: { "x-hp-native-messages": "1" } };
const complete = {
  fr: { ...commonFr, ...nativeFr }, en: { ...commonEn, ...nativeEn },
} satisfies Record<"fr" | "en", CompleteCatalog<typeof nativeSchema>>;
const nativeCatalogs: Catalogs = {
  ...Object.fromEntries(languageCodes.map(code => [code, { ...translationFile(code, "common"), ...translationFile(code, "native") }])),
  ...complete,
};

type NativeKey = keyof typeof nativeSchema;
type Arguments = Record<string, string | number>;
export interface NativeMessage {
  code: string;
  args: Record<string, unknown>;
  detail?: string;
}

interface OriginalText {
  text: string;
  detail?: string;
  detailLabel?: string;
}

interface HistoryEntry {
  step: number;
  action: string;
  process?: string;
  label: string;
  params?: unknown;
}

const historyKeys = {
  load: "history.load",
  identify: "history.identify",
  crop: "history.crop",
  "gradient.integre": "history.gradient",
  "gradient.graxpert.v2": "history.gradientGraxpert",
  "gradient.graxpert.v3": "history.gradientGraxpert",
  "color.balance": "history.colour",
  "color.gaia": "history.colourGaia",
  "sharp.deconvolution": "history.sharp",
  "sharp.deconvolution.v2": "history.sharp",
  "sharp.rc-astro.bxt": "history.sharpBxt",
  "noise.integre": "history.noise",
  "noise.integre.v2": "history.noise",
  "noise.rc-astro.nxt": "history.noiseNxt",
  "denoise.graxpert": "history.noiseGraxpert",
  "denoise.graxpert.v2": "history.noiseGraxpert",
  "stretch.ghs": "history.stretch",
  "stretch.green": "history.green",
  "stars.rc-astro.sxt": "history.starsSxt",
  "stars.starnet": "history.starsStarnet",
  "boost.objet": "history.finish",
  export: "history.export",
  "optics.integrated.v6": "history.optics",
  "optics.integrated.v7": "history.optics",
  "optics.rc-astro.bxt": "history.opticsBxt",
  "dust.v1": "history.dust",
} as const satisfies Record<string, NativeKey>;

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function message(value: unknown): value is NativeMessage {
  return record(value) && typeof value.code === "string" && record(value.args) &&
    (value.detail === undefined || typeof value.detail === "string");
}

export function nativeCancelled(value: unknown): boolean {
  return value === "annulé" || (message(value) && value.code === "operation.cancelled" &&
    Object.keys(value.args).length === 0);
}

export function nativeTranslator(language: Language) {
  const renderer = createTranslator(language, nativeSchema, nativeCatalogs);
  const list = new Intl.ListFormat(locales[language]);
  const t = renderer.t as (key: NativeKey, args?: Arguments) => string;

  function render(value: unknown, depth = 0): string | undefined {
    if (depth > 4 || !message(value) || !Object.hasOwn(nativeSchema, value.code)) return;
    const code = value.code as NativeKey;
    const fields = Object.entries(nativeSchema[code]);
    if (Object.keys(value.args).length !== fields.length) return;
    const args: Arguments = {};
    for (const [name, type] of fields) {
      if (!Object.hasOwn(value.args, name)) return;
      const input = value.args[name];
      if (type === "text") {
        if (typeof input === "string") args[name] = input;
        else if (Array.isArray(input) && input.length <= 8) {
          const values = input.map(item => render(item, depth + 1));
          if (values.some(item => item === undefined)) return;
          args[name] = list.format(values as string[]);
        } else {
          const text = render(input, depth + 1);
          if (text === undefined) return;
          args[name] = text;
        }
      } else {
        if (typeof input !== "number" || !Number.isFinite(input)) return;
        if ((type === "index" || type === "count") && (!Number.isSafeInteger(input) || input < 0)) return;
        args[name] = input;
      }
    }
    return t(code, args);
  }

  function original(value: unknown): string | undefined {
    if (typeof value === "string") return value;
    if (value instanceof Error) return value.message;
    if (record(value) && typeof value.detail === "string") return value.detail;
  }

  function withDetail(text: string, detail: string | undefined, label: NativeKey): OriginalText {
    return detail && detail !== text ? { text, detail, detailLabel: t(label) } : { text };
  }

  function step(number: number, field: "name" | "action" | "lead", fallback = "") {
    const key = `step.${number}.${field}`;
    return Object.hasOwn(nativeSchema, key) ? t(key as NativeKey) : fallback;
  }

  function stepLead(number: number, term: (id: string, label: string) => Node | null, fallback = "") {
    const key = `step.${number}.lead` as `step.${number}.lead` & NativeKey;
    if (Object.hasOwn(nativeSchema, key)) return renderer.rich(term, key);
    const fragment = document.createDocumentFragment();
    fragment.append(fallback);
    return fragment;
  }

  function historySettings(process: string, params: Record<string, unknown>): string | undefined {
    if (process === "identify" && params.filterOnly === true && record(params.filterChoice) && typeof params.filterChoice.name === "string") {
      return params.filterChoice.name ? t("history.filterChanged", {name: params.filterChoice.name}) : t("history.filterSpecified");
    }
    if (process === "color.balance" && params.method === "sky") return t("history.colourSky");
    const frame = params.frame;
    if (process === "crop" && record(frame) && typeof frame.width === "number" && typeof frame.height === "number") {
      const vertical = params.rotate === 90 || params.rotate === 270;
      return render({
        code: "history.cropSize",
        args: { width: vertical ? frame.height : frame.width, height: vertical ? frame.width : frame.height },
      });
    }
    if (process === "identify" && typeof params.objectKind === "string" && typeof params.imageType === "string") {
      const object = typeof params.object === "string" && params.object.trim() ? catalogueObjectLabel(params.object, language) : t("history.unnamedObject");
      return render({
        code: "history.identifyObject",
        args: {
          object,
          kind: { code: `history.objectKind.${params.objectKind}`, args: {} },
          imageType: { code: `history.imageType.${params.imageType}`, args: {} },
        },
      });
    }
    if (process === "dust.v1" && Array.isArray(params.zones)) {
      return t("dust.history.corrected", { count: params.zones.length });
    }
    if (process === "stretch.green" && typeof params.intensity === "number" && Number.isFinite(params.intensity)) {
      return t("history.greenIntensity", { percent: params.intensity });
    }
    if (process === "sharp.deconvolution" || process === "sharp.deconvolution.v2") {
      return render({ code: "history.deconvolutionStrength", args: { percent: params.strength } });
    }
    if (process === "noise.integre" || process === "noise.integre.v2") {
      return render({
        code: "history.noiseStrength",
        args: { strength: params.intensity, detail: params.protection },
      });
    }
    if (process === "export" && Array.isArray(params.formats) && params.formats.every(format => typeof format === "string")) {
      return render({
        code: "history.exportFormats",
        args: { formats: params.formats.map(format => ({ code: `history.format.${format}`, args: {} })) },
      });
    }
  }

  function history(entry: HistoryEntry): OriginalText {
    if (language === "fr") return { text: entry.label };
    const name = step(entry.step, "name");
    let text = name ? t("history.applied", { step: name }) : t("history.unknown");
    const params = record(entry.params) ? entry.params : {};
    if (entry.action === "skipped" && name) text = t("history.skipped", { step: name });
    else if (entry.action === "applied") {
      const process = entry.process ?? "";
      if (Object.hasOwn(historyKeys, process)) text = t(historyKeys[process as keyof typeof historyKeys]);
      text = historySettings(process, params) ?? text;
    }
    return withDetail(text, entry.label, "history.original");
  }

  return {
    /** Le résultat reste du texte, y compris les détails provenant d'un fichier ou d'un moteur. */
    message: (value: unknown, fallback?: string) => {
      const translated = render(value);
      return withDetail(
        (language === "fr" && fallback ? fallback : translated) ?? t("operation.unavailable"),
        original(value) ?? (translated === undefined ? fallback : undefined),
        "operation.originalDetail",
      );
    },
    error: (value: unknown, context = t("operation.failed")): OriginalText =>
      nativeCancelled(value)
        ? { text: t("operation.cancelled") }
        : withDetail(
          (message(value) && value.code === "operation.failed" ? context : render(value)) ?? context,
          original(value),
          "operation.originalDetail",
        ),
    step,
    stepLead,
    history,
    stage: (code: string, fallback: string) => render({ code: `stack.stage.${code}`, args: {} }) ?? fallback,
    channel: (code: string, percent: number, fallback: string) =>
      render({ code: "stack.progress.channel", args: { channel: { code: `stack.channel.${code}`, args: {} }, percent } }) ?? fallback,
    inventoryDone: () => t("stack.progress.inventoryDone"),
  };
}
