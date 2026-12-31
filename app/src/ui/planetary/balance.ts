export const rates = [5, 10, 25, 50, 75, 100];
export interface Trial {
  rate: number;
  frames: number;
  detail: number;
  grain: number;
  stackId: string;
}

export function balance(trials: Trial[]) {
  const peak = Math.max(...trials.map(s => s.detail));
  const floor = Math.min(...trials.map(s => s.detail));
  const rough = Math.max(...trials.map(s => s.grain));
  const clean = Math.min(...trials.map(s => s.grain));
  const base = trials[0]?.grain;
  if (trials.length !== rates.length || !peak || !base || trials.some((s, i) =>
      s.rate !== rates[i] || !Number.isFinite(s.detail + s.grain) || s.detail < 0 || s.grain < 0)) return null;

  // Un critère constant ne départage pas les essais. Aucun taux interpolé.
  const position = (v: number, worst: number, best: number) =>
    Math.abs(best - worst) <= 1e-6 * Math.abs(best) ? 1 : (v - worst) / (best - worst);
  const samples = trials.map(s => {
    const sharp = position(s.detail, floor, peak);
    const smooth = position(s.grain, rough, clean);
    return {...s, sharp, smooth, sharpness: s.detail / peak * 100, reduction: (1 - s.grain / base) * 100,
      score: [Math.min(sharp, smooth), sharp + smooth, -s.grain, s.detail, s.rate]};
  });
  const pick = samples.reduce((best, s) => {
    const first = s.score.findIndex((v, i) => v !== best.score[i]);
    return first >= 0 && s.score[first] > best.score[first] ? s : best;
  });
  return {samples, pick};
}
export type Balance = NonNullable<ReturnType<typeof balance>>;
