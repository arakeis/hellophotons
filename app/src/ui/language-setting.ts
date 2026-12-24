import { translator } from "../i18n/index.ts";
import { resolveLanguage, savePreference, type Language, type Preferences } from "../i18n/language.ts";

/** La session conserve sa langue, même après un changement enregistré. */
export function installLanguageSetting(
  group: HTMLFieldSetElement,
  initial: { choice: Language | null; system?: string; language: Language },
  storage?: Preferences,
) {
  let { choice } = initial;
  const { language, system } = initial;
  const { t } = translator(language);
  const hint = group.querySelector<HTMLElement>("#language-hint")!;
  const notice = group.querySelector<HTMLElement>("#language-notice")!;
  const radios = group.querySelectorAll<HTMLInputElement>("input[type=radio]");
  group.lang = language;
  group.querySelector("legend")!.textContent = t("settings.language.label");
  group.querySelector("#language-system")!.textContent = t("settings.language.system");

  function render(failed = false) {
    for (const radio of radios) {
      radio.checked = radio.value === (choice ?? "auto");
      if (failed && radio.checked) radio.focus();
    }
    hint.textContent = choice === null ? t("settings.language.systemHint") : "";
    notice.classList.toggle("error", failed);
    notice.textContent = failed ? t("settings.language.saveError")
      : resolveLanguage(choice, system) !== language ? t("settings.language.nextLaunch", { app: "HelloPhotons" }) : "";
  }

  for (const radio of radios) {
    radio.addEventListener("change", () => {
      if (!radio.checked) return;
      const value = radio.value;
      if (value !== "auto" && value !== "fr" && value !== "en") return;
      const next = value === "auto" ? null : value;
      const saved = savePreference(next, storage);
      if (saved) choice = next;
      render(!saved);
    });
  }
  render();
  group.hidden = false;
  return language;
}
