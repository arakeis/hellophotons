import { completion, translator } from "../i18n/index.ts";
import { languages, publishedLanguages, resolveLanguage, savePreference, type Language, type Preferences } from "../i18n/language.ts";

/** La session conserve sa langue, même après un changement enregistré. */
export function installLanguageSetting(
  group: HTMLElement,
  initial: { choice: Language | null; system?: string; language: Language },
  storage?: Preferences,
) {
  let { choice } = initial;
  const { language, system } = initial;
  const { t } = translator(language);
  const select = group.querySelector<HTMLSelectElement>("select")!;
  const hint = group.querySelector<HTMLElement>("#language-hint")!;
  const notice = group.querySelector<HTMLElement>("#language-notice")!;
  group.lang = language;
  group.querySelector("label")!.textContent = t("settings.language.label");

  // Une langue forcée par un essai n’est pas encore publiée. Elle doit tout de même se lire dans la liste.
  const codes = choice && !publishedLanguages.includes(choice) ? [...publishedLanguages, choice] : publishedLanguages;
  const percents = new Map(codes.map(code => [code, completion(code)]));
  function option(value: string, text: string, lang: string) {
    const item = document.createElement("option");
    item.value = value;
    item.textContent = text;
    item.lang = lang;
    return item;
  }
  select.replaceChildren(
    option("auto", t("settings.language.system"), language),
    ...codes.map(code => {
      const percent = percents.get(code)!;
      const { name } = languages[code];
      return option(code, percent < 100 ? `${name} · ${t("common.percent", { value: String(percent) })}` : name, code);
    }),
  );

  function render(failed = false) {
    select.value = choice ?? "auto";
    const next = resolveLanguage(choice, system);
    const partial = (percents.get(next) ?? 100) < 100;
    hint.textContent = [
      choice === null ? t("settings.language.systemHint") : "",
      partial ? t("settings.language.partial") : "",
    ].filter(Boolean).join(" ");
    notice.classList.toggle("error", failed);
    notice.textContent = failed ? t("settings.language.saveError")
      : next !== language ? t("settings.language.nextLaunch", { app: "HelloPhotons" }) : "";
  }

  select.addEventListener("change", () => {
    const next = select.value === "auto" ? null : codes.find(code => code === select.value);
    if (next === undefined) return;
    const saved = savePreference(next, storage);
    if (saved) choice = next;
    render(!saved);
  });
  render();
  group.hidden = false;
  return language;
}
