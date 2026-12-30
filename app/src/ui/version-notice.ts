/** Consultation seule. Les versions et URL sont validées par le backend. */
export type VersionReply =
  | { kind: "available"; version: string; channel: "alpha" | "stable"; pageUrl: string; remind: boolean }
  | { kind: "current" | "unsupported" | "unavailable" };
export type VersionState = {
  result: VersionReply | null;
  checking: boolean;
  failed: boolean;
  openingFailed: boolean;
};
type Memory = { lastAutomatic?: number; dismissedVersion?: string };
type Dependencies = {
  check: (dismissedVersion?: string) => Promise<VersionReply>;
  open: (url: string) => Promise<unknown>;
  storage: Pick<Storage, "getItem" | "setItem">;
  now: () => number;
  render: (state: VersionState) => void;
};
const KEY = "hp.versionNotice.v1";
const DAY = 24 * 60 * 60 * 1000;

export function versionNotice(deps: Dependencies) {
  let memory: Memory = {};
  try {
    const saved: unknown = JSON.parse(deps.storage.getItem(KEY) ?? "{}");
    if (saved && typeof saved === "object" && !Array.isArray(saved)) {
      const { lastAutomatic, dismissedVersion } = saved as Memory;
      if (typeof lastAutomatic === "number" && Number.isFinite(lastAutomatic) && lastAutomatic >= 0 && lastAutomatic <= deps.now()) memory.lastAutomatic = lastAutomatic;
      if (typeof dismissedVersion === "string" && dismissedVersion.length <= 128) memory.dismissedVersion = dismissedVersion;
    }
  } catch { /* Une préférence endommagée ne bloque pas la consultation. */ }
  function save() { try { deps.storage.setItem(KEY, JSON.stringify(memory)); } catch { /* Stockage facultatif. */ } }
  const state: VersionState = { result: null, checking: false, failed: false, openingFailed: false };
  let pending: Promise<void> | null = null;
  function check(automatic = false): Promise<void> {
    if (pending) return pending;
    if (automatic && memory.lastAutomatic !== undefined && deps.now() - memory.lastAutomatic < DAY) return Promise.resolve();
    if (automatic) { memory.lastAutomatic = deps.now(); save(); }
    state.checking = true; state.failed = false; state.openingFailed = false;
    deps.render(state);
    pending = Promise.resolve().then(() => deps.check(memory.dismissedVersion)).then(result => {
      if (result.kind === "unavailable") {
        state.failed = true;
        if (!state.result || state.result.kind !== "available") state.result = result;
      } else {
        // Une fermeture pendant une requête reste effective à sa résolution.
        if (result.kind === "available" && result.version === memory.dismissedVersion) result = { ...result, remind: false };
        state.result = result;
      }
    }).catch(() => {
      state.failed = true;
      if (!state.result || state.result.kind !== "available") state.result = { kind: "unavailable" };
    }).finally(() => { pending = null; state.checking = false; deps.render(state); });
    return pending;
  }
  function dismiss() {
    if (state.result?.kind !== "available") return;
    memory.dismissedVersion = state.result.version; save();
    state.result = { ...state.result, remind: false };
    deps.render(state);
  }
  async function open() {
    if (state.result?.kind !== "available") return;
    state.openingFailed = false;
    try { await deps.open(state.result.pageUrl); } catch { state.openingFailed = true; }
    deps.render(state);
  }
  deps.render(state);
  return { check, dismiss, open, state };
}
