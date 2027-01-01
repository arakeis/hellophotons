import { t } from "../../i18n/session.ts";

export function closeButton() {
  return `<button type="button" class="tb" data-close aria-label="${t("common.close")}">×</button>`;
}
