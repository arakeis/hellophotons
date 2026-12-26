import { display, escapeHtml, t } from "../i18n/session.ts";
import { SPINNER } from "./icons.ts";

type Decision = "validated" | "created" | "invalidated";

/** Le lot préparé par Rust. C’est lui, et rien d’autre, qui part à l’accord. */
interface Parcel {
  points: { id: number; decision: Decision; area: [number, number, number, number] }[];
  model: string;
  version: string;
  host: string;
  bytes: number;
}

type Refusal =
  | { reason: "config" | "unconfirmed" | "connection" }
  | { reason: "recipe"; bytes: number }
  | { reason: "status"; status: number };

/** Réponses de `dust_share` (miroir de `Reply` côté Rust). */
export type ShareReply =
  | { kind: "off" | "offer" }
  | ({ kind: "ready" } & Parcel)
  | { kind: "received"; already: boolean }
  | ({ kind: "unavailable" } & Refusal)
  | ({ kind: "unshareable" } & ({ reason: "count"; maximum: number } | { reason: "area" | "combinedArea" | "tooLarge" }));

export type ShareAction = "offer" | "prepare" | "send";

export type DustShare =
  | { state: "offer"; asked?: boolean }
  | { state: "open"; parcel: Parcel; sending?: boolean; problem?: string }
  | { state: "closed"; message: string; thanks: boolean };

function problemText(reply: Extract<ShareReply, { kind: "unavailable" | "unshareable" }>): string {
  switch (reply.reason) {
    case "config": return t("dust.error.shareConfig");
    case "unconfirmed": return t("dust.error.shareUnconfirmed");
    case "connection": return t("dust.error.shareRetry");
    case "recipe": return t("dust.error.shareRecipeRefused");
    case "status": return t("dust.error.shareHttpStatus", { status: String(reply.status) });
    case "count": return t("dust.error.shareCount", { maximum: String(reply.maximum) });
    case "area": return t("dust.error.shareArea");
    case "combinedArea": return t("dust.error.shareCombinedArea");
    case "tooLarge": return t("dust.error.shareTooLarge");
  }
}

/** Ce que devient la demande. `null` : ne rien proposer. */
export function answered(share: DustShare | null, reply: ShareReply): DustShare | null {
  switch (reply.kind) {
    case "off": return null;
    case "offer": return { state: "offer" };
    case "ready": return { state: "open", parcel: reply };
    case "received": return { state: "closed", thanks: true, message: t(reply.already ? "dust.share.alreadyReceived" : "dust.share.received") };
  }
  if (share?.state !== "open" || reply.kind === "unshareable") {
    return { state: "closed", thanks: false, message: t("dust.share.unavailable", { reason: problemText(reply) }) };
  }
  // L’essai suivant enverra un autre lot : son poids est annoncé avant.
  const bytes = reply.reason === "recipe" ? reply.bytes : share.parcel.bytes;
  return { state: "open", parcel: { ...share.parcel, bytes }, problem: t("dust.share.failed", { reason: problemText(reply) }) };
}

export function decisionText(share: DustShare | null, id: number): string {
  const decision = share?.state === "open" && share.parcel.points.find(point => point.id === id)?.decision;
  return decision ? t(`dust.share.${decision}`) : "";
}

/** La demande, sous « Étape suivante ». `rows` : les lignes des points, avec leur statut. */
export function shareHtml(share: DustShare | null, count: number, rows: string, running: boolean): string {
  if (!share) return "";
  // Le titre reçoit le focus quand le bouton utilisé disparaît.
  const title = (text: string) => `<b tabindex="-1" data-dust-key="share">${escapeHtml(text)}</b>`;
  const button = (key: string, text: string, off = false) =>
    `<button type="button" class="btn ghost" data-dust-share="${key}" data-dust-key="share-${key}" ${running || off ? "disabled" : ""}>${text}</button>`;
  if (share.state === "closed") {
    return `<section class="dust-share">${share.thanks ? title(share.message) : `<p class="why" role="status">${escapeHtml(share.message)}</p>`}</section>`;
  }
  const question = title(t("dust.step.shareQuestion"));
  if (share.state === "offer") {
    return `<section class="dust-share">${question}<p class="why">${t("dust.step.shareSummary", { count })}</p>
      <div class="duo">${button("open", t("dust.step.shareOpen"), share.asked)}${button("decline", t("dust.share.decline"))}</div></section>`;
  }
  const { parcel, sending, problem } = share;
  const size = display.number(Math.max(0.1, parcel.bytes / 1e6), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  return `<section class="dust-share">${question}
    <p class="why">${escapeHtml(t("dust.share.model", { version: parcel.model.toUpperCase(), creator: `ByeByeDonut ${parcel.version}` }))}</p>
    <div class="dust-points"><ul aria-label="${escapeHtml(t("dust.share.pointsAccessible"))}">${rows}</ul></div>
    <p class="why">${t("dust.step.shareFrames")}</p>
    <p class="why">${t("dust.share.scope")}</p>
    <p class="why">${escapeHtml(t("dust.share.transfer", { size, host: parcel.host }))}</p>
    ${problem ? `<p class="why err" role="alert">${escapeHtml(problem)}</p>` : ""}
    ${sending
      ? `<div class="step-progress" role="status"><div class="step-progress-caption"><span class="step-progress-spinner">${SPINNER}</span><span>${t("dust.share.sending")}</span></div></div>`
      : `<div class="duo">${button("send", problem ? t("dust.share.retry") : t("dust.share.button", { count }))}${button("decline", t("dust.share.decline"))}</div>`}
  </section>`;
}
