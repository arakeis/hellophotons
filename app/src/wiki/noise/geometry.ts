export interface Point { x: number; y: number }
export interface Size { width: number; height: number }
export const sky = { x: 93, y: 80 };
// Chaque détail de l'exemple inclut du ciel. Le cœur de la grosse étoile est saturé.
export const zones = { sky, filament: { x: 366, y: 244 }, star: { x: 186, y: 180 } } as const;

export const sampleSize = { width: 48, height: 32 };

export function region(size: Size, center: Point, crop: Size = { width: 80, height: 52 }) {
  const width = Math.min(size.width, crop.width);
  const height = Math.min(size.height, crop.height);
  const x = Math.max(0, Math.min(size.width - width, Math.round(center.x - width / 2)));
  const y = Math.max(0, Math.min(size.height - height, Math.round(center.y - height / 2)));
  return { x, y, width, height };
}

const luma = (v: Uint8ClampedArray, i: number) => .2126 * v[i] + .7152 * v[i+1] + .0722 * v[i+2];

/** Les deux extraits sont des copies d'affichage. Leur centre de contraste commun
 * vient de la vue avant, y compris si l'utilisateur déplace le cadre sur sa photo. */
export function boostDetails(before: Uint8ClampedArray, after: Uint8ClampedArray, reference = before, gain = 3) {
  let total = 0;
  for (let i = 0; i < reference.length; i += 4) total += luma(reference, i);
  const pivot = total / (reference.length / 4);
  for (const data of [before, after]) {
    for (let i = 0; i < data.length; i += 4) {
      data[i] = data[i+1] = data[i+2] = 105 + (luma(data, i) - pivot) * gain;
    }
  }
}

export const exampleGain = 10;

/** Une courbe commune aux deux loupes de NGC 6960. Sa pente autour du fond
 * est de ×10. Les hautes lumières sont comprimées progressivement pour garder
 * les contours des étoiles, même quand elles sont bien plus claires que le ciel. */
export function boostExample(before: Uint8ClampedArray, after: Uint8ClampedArray, original: Uint8ClampedArray) {
  const levels = new Float32Array(original.length / 4);
  for (let i = 0; i < levels.length; i++) levels[i] = luma(original, 4 * i);
  levels.sort();
  const middle = Math.floor(levels.length / 2);
  const pivot = (levels[middle] + levels[levels.length - 1 - middle]) / 2;
  for (const data of [before, after]) {
    for (let i = 0; i < data.length; i += 4) {
      const value = 105 + 39 * Math.asinh((luma(data, i) - pivot) * exampleGain / 39);
      data[i] = data[i + 1] = data[i + 2] = value;
    }
  }
}

export const duration = 14.4;
export const chapterAt = (seconds: number) => seconds < 5.6 ? 0 : seconds < 11.8 ? 1 : 2;
export const stills = [2.18, 10.6, duration] as const;

/** Recherche sur l’original seul. On évite les bords, les plages écrêtées
 * et les étoiles. Le résultat du traitement n'intervient jamais dans le choix. */
export function quietPatch({ width, height, data }: Size & { data: Uint8ClampedArray }) {
  const w = sampleSize.width, h = sampleSize.height;
  if (width < w || height < h) return null;
  const pixels = new Uint8ClampedArray(width * height);
  for (let i = 0; i < pixels.length; i++) pixels[i] = luma(data, i * 4);
  const bins = new Uint16Array(256);
  const margin = Math.min(8, Math.floor((width - w) / 2), Math.floor((height - h) / 2));
  let best: { center: Point; gain: number } | null = null;
  let bestScore = Infinity;
  for (let y = margin; y + h <= height - margin; y += 8) {
    for (let x = margin; x + w <= width - margin; x += 8) {
      bins.fill(0);
      let peak = 0;
      for (let j = y; j < y + h; j++) {
        const row = j * width + x;
        for (let i = row; i < row + w; i++) {
          const value = pixels[i];
          bins[value]++;
          if (value > peak) peak = value;
        }
      }
      // L'intervalle central ignore quelques pixels isolés. Le pic pénalise les étoiles.
      let low = 0, high = peak, tail = Math.floor(w * h * .01);
      while (tail >= bins[low]) tail -= bins[low++];
      tail = Math.floor(w * h * .01);
      while (tail >= bins[high]) tail -= bins[high--];
      const spread = high - low;
      if (low < 2 || high > 250 || spread < 3 || spread > 48 || peak > high + 45) continue;
      const score = spread + .22 * (peak - high) + .08 * low;
      if (score >= bestScore) continue;
      bestScore = score;
      best = { center: { x: x + w / 2, y: y + h / 2 }, gain: Math.min(20, Math.floor(190 / spread)) };
    }
  }
  return best;
}

/** Indice local sur la vue affichée, avant amplification. Jamais sur l'export. */
export function adjacentDifference({ width, height, data }: Size & { data: Uint8ClampedArray }) {
  const values: number[] = [];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      const v = luma(data, i);
      if (x) values.push(Math.abs(v - luma(data, i - 4)));
      if (y) values.push(Math.abs(v - luma(data, i - width * 4)));
    }
  }
  values.sort((a,b) => a - b);
  const mid = Math.floor(values.length / 2);
  return values.length ? (values[mid] + values[values.length - 1 - mid]) / 2 : 0;
}
