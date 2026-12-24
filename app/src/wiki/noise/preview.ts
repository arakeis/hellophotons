/** Seule la paire déjà rendue par la loupe de l'étape 6 est consultable.
 * Les références restent dans le processus d'affichage, sans appel au moteur. */
export type Comparison = Readonly<{before: HTMLCanvasElement; after: HTMLCanvasElement}>;

let current: Comparison | null = null;
const changes = new EventTarget();

export function publishNoisePreview(pair: Comparison | null) {
  if (pair === current) return;
  current = pair;
  changes.dispatchEvent(new Event("change"));
}

export function observeNoisePreview(signal: AbortSignal, show: (pair: Comparison | null) => void) {
  if (signal.aborted) return;
  changes.addEventListener("change", () => show(current), { signal });
  show(current);
}
