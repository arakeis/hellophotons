import { t } from "../i18n/session.ts";

type Update = {
  version: string;
  download: () => Promise<void>;
  install: () => Promise<void>;
  close: () => Promise<void>;
};

/** Parcours signé conservé, lancé uniquement par sa commande explicite. */
export function signedUpdate(deps: {
  button: HTMLButtonElement;
  status: HTMLElement;
  check: () => Promise<Update | null>;
  confirm: (version: string) => Promise<boolean>;
  busy: () => boolean;
  save: () => Promise<boolean>;
  installing: (busy: boolean) => void;
}) {
  return async () => {
    if (deps.button.disabled) return;
    deps.button.disabled = true;
    deps.status.textContent = t("ui.app.checkingForANewVersion");
    try {
      const update = await deps.check();
      if (!update) { deps.status.textContent = t("ui.app.hellophotonsIsUpToDate"); return; }
      try {
        deps.status.textContent = t("ui.app.versionAvailableStatus", { version: update.version });
        if (!await deps.confirm(update.version)) return;
        deps.status.textContent = t("ui.app.downloadingTheUpdate");
        await update.download();
        if (deps.busy()) { deps.status.textContent = t("ui.app.waitForProcessingToFinishBefore"); return; }
        if (!await deps.save()) { deps.status.textContent = t("ui.app.saveTheProjectToContinueInstallation"); return; }
        // Une sauvegarde peut rendre la main à l’interface : revérifier avant installation.
        if (deps.busy()) { deps.status.textContent = t("ui.app.waitForProcessingToFinishBefore"); return; }
        deps.installing(true);
        try {
          deps.status.textContent = t("ui.app.installingTheUpdate");
          await update.install();
          deps.status.textContent = t("ui.app.updateInstalledRestartHellophotons");
        } finally { deps.installing(false); }
      } finally { await update.close().catch(() => undefined); }
    } catch { deps.status.textContent = t("ui.app.updateFailedTryAgainLater"); }
    finally { deps.button.disabled = false; }
  };
}
