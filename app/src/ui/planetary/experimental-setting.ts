import { t } from "../../i18n/session.ts";

// Product gate, 2027-01-01. See tools/planetary-local-quality/ACTIVATION.md.
// A missing, old, malformed or unreadable preference MUST leave trials disabled.
// This preference enables explicit comparison, never an automatic pipeline switch.
export const multizoneKey = "hp.planetary.experimentalMultizone";
export function multizoneEnabled(): boolean {
  try { return localStorage.getItem(multizoneKey) === "on"; }
  catch { return false; }
}
export function multizoneSetting(root: HTMLElement): void {
  const input = root.querySelector<HTMLInputElement>("#planetary-multizone")!;
  const status = root.querySelector<HTMLElement>("#planetary-multizone-status")!;
  input.checked = multizoneEnabled();
  input.onchange = () => {
    try {
      localStorage.setItem(multizoneKey, input.checked ? "on" : "off");
      status.textContent = "";
    } catch {
      input.checked = multizoneEnabled();
      status.textContent = t("settings.multizone.saveError");
    }
  };
}
