import { t } from "../i18n/session.ts";
import { versionNotice, type VersionReply, type VersionState } from "./version-notice.ts";

/** Présentation commune à l’annonce automatique et à la consultation dans À propos. */
export function installVersionNotice(root: Document, deps: {
  check: (dismissedVersion?: string) => Promise<VersionReply>;
  open: (url: string) => Promise<unknown>;
  storage: Pick<Storage, "getItem" | "setItem">;
  showAbout: () => void;
  closeAbout: () => void;
  restoreFocus: () => void;
}) {
  const $ = <T extends HTMLElement>(id: string) => root.getElementById(id) as T;
  function render(state: VersionState) {
    const result = state.result;
    const available = result?.kind === "available" ? result : null;
    $("version-notice").hidden = !available?.remind;
    $("version-notice-channel").hidden = !available;
    $("version-notice-channel").textContent = available?.channel === "stable" ? t("ui.versionNotice.stable") : t("ui.versionNotice.alpha");
    $("version-notice-actions").hidden = !available;
    $("version-notice-dismissed").hidden = !available || available.remind;
    $("version-notice-later").hidden = !available?.remind;
    $<HTMLButtonElement>("check-update").disabled = state.checking;
    $("check-update").hidden = false;
    $("check-update").textContent = state.checking ? t("ui.app.checkingForANewVersion") : t("ui.window.checkForUpdates");
    $("version-notice-state").setAttribute("aria-busy", String(state.checking));
    let title: string = t("ui.window.updates");
    let detail = "";
    if (available) {
      title = t("ui.versionNotice.available", { version: available.version });
      detail = t("ui.versionNotice.availableDetail");
      $("update-available").textContent = t("ui.app.versionAvailable", { version: available.version });
    } else if (state.checking) {
      title = t("ui.app.checkingForANewVersion");
      detail = t("ui.versionNotice.checkingDetail");
    } else if (result?.kind === "current") {
      title = t("ui.versionNotice.current"); detail = t("ui.versionNotice.currentDetail");
    } else if (result?.kind === "unsupported") {
      title = t("ui.versionNotice.unsupported"); detail = t("ui.versionNotice.unsupportedDetail");
    } else if (result?.kind === "unavailable") {
      title = t("ui.versionNotice.unavailable"); detail = t("ui.versionNotice.unavailableDetail");
    }
    $("version-notice-title").textContent = title;
    $("version-notice-detail").textContent = detail;
    $("version-notice-detail").hidden = !detail;
    $("version-notice-error").textContent = state.openingFailed ? t("ui.versionNotice.openFailed")
      : state.failed && available ? t("ui.versionNotice.unavailableDetail") : "";
    $("version-notice-error").hidden = !$("version-notice-error").textContent;
  }
  const controller = versionNotice({ ...deps, now: () => Date.now(), render });
  $("update-available").addEventListener("click", deps.showAbout);
  $("check-update").addEventListener("click", () => void controller.check());
  $("version-notice-view").addEventListener("click", () => void controller.open());
  $("version-notice-later").addEventListener("click", () => {
    controller.dismiss(); deps.closeAbout(); deps.restoreFocus();
  });
  $("version-notice-dismiss").addEventListener("click", () => {
    controller.dismiss(); deps.restoreFocus();
  });
  return controller;
}
