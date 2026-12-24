import { displayPercent, t as tr } from "../../i18n/session";
import { chapterAt } from "./geometry";
import data from "./scales.json";

// Les coefficients et le relief proviennent du même extrait de NGC 6960.
// Le déploiement des plans et les hauteurs sont des représentations pédagogiques.
const font = '-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
const blue = "#8ed7ff",
  ice = "#f5fbff",
  gold = "#ffd084",
  dull = "#b0c1d9";
const clamp = (a: number, b: number, c: number) => Math.max(b, Math.min(a, c)),
  mix = (a: number, b: number, t: number) => a + (b - a) * t,
  smooth = (t: number) => t * t * (3 - 2 * t);
const during = (a: number, b: number, t: number) => smooth(clamp((t - a) / (b - a), 0, 1));
const bytes = (s: string) => Uint8Array.from(atob(s), (x) => x.charCodeAt(0));

type XY = [number, number];
export function createScene(c: HTMLCanvasElement, src: HTMLImageElement[]) {
  const g = c.getContext("2d", { alpha: false })!;
  let W = 0,
    H = 0,
    D = 1,
    mob = false,
    unit = 1;
  const rawH = data.relief.map((a) => bytes(a.heights));
  const make = (w: number, h: number) => {
    const b = document.createElement("canvas");
    b.width = w;
    b.height = h;
    return b;
  };
  const plane = data.bands.map(tex);
  function tex(s: string, k: number) {
    const b = make(288, 192),
      p = b.getContext("2d")!,
      im = p.createImageData(288, 192),
      values = bytes(s),
      colors = [
        [255, 199, 112],
        [241, 228, 209],
        [165, 210, 215],
        [152, 175, 207],
        [167, 162, 183],
      ];
    values.forEach((v, i) => {
      let v1 = v / 255,
        r = Math.pow(v1, k === 0 ? 1.86 : 1.55),
        col = colors[k];
      for (let j = 0; j < 3; j++)
        im.data[4 * i + j] = [5, 15, 34][j] + r * col[j] * (k ? 1.08 : 1.05) + Math.max(v1 - 0.88, 0) * 520;
      im.data[i * 4 + 3] = 255;
    });
    p.putImageData(im, 0, 0);
    return b;
  }
  function line(points: number[][], color: string, width = 1, dash: number[] = []) {
    g.beginPath();
    points.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
    g.strokeStyle = color;
    g.lineWidth = width;
    g.setLineDash(dash);
    g.stroke();
    g.setLineDash([]);
  }
  function circle(x: number, y: number, r: number, fill: string | null, edge?: string, weight = 1) {
    g.beginPath();
    g.arc(x, y, r, 0, Math.PI * 2);
    if (fill) {
      g.fillStyle = fill;
      g.fill();
    }
    if (edge) {
      g.strokeStyle = edge;
      g.lineWidth = weight;
      g.stroke();
    }
  }
  function txt(
    str: string,
    x: number,
    y: number,
    size: number,
    color = ice,
    align: CanvasTextAlign = "center",
    weight = 600,
  ) {
    g.fillStyle = color;
    g.font = weight + " " + size + "px " + font;
    g.textAlign = align;
    g.textBaseline = "middle";
    g.fillText(str, x, y);
  }
  function haze(x: number, y: number, r: number, col: string) {
    let a = g.createRadialGradient(x, y, 0, x, y, r);
    a.addColorStop(0, col);
    a.addColorStop(1, "#0a142100");
    g.fillStyle = a;
    g.fillRect(0, 0, W, H);
  }
  let paper: HTMLCanvasElement | undefined;
  function night() {
    g.fillStyle = "#080e1a";
    g.fillRect(0, 0, W, H);
    haze(W * 0.3, H * 0.6, W * 0.44, "#1c2a43");
    haze(W * 0.75, H * 0.51, W * 0.35, "#302331");
    let s = H / 11;
    for (let j = -13; j < 14; j++) {
      const y = H * 0.65 + j * s * 0.59;
      line(
        [
          [0, y],
          [W, y - W * 0.193],
        ],
        "#88bbef0e",
        0.75,
      );
      line(
        [
          [0, y - H * 0.3],
          [W, y - H * 0.3 + W * 0.293],
        ],
        "#88bbef0e",
        0.75,
      );
    }
    g.save();
    g.globalAlpha = 0.12;
    g.globalCompositeOperation = "screen";
    g.drawImage(src[0], 0, (H - (W * 2) / 3) * 0.5, W, (W * 2) / 3);
    g.restore();
  }
  function bg() {
    if (!paper) {
      night();
      paper = make(c.width, c.height);
      paper.getContext("2d")!.drawImage(c, 0, 0);
    } else g.drawImage(paper, 0, 0, W, H);
  }
  function guide(points: number[][], color: string) {
    line(points, color + "b0", 1.25);
    const [x, y] = points[0];
    circle(x, y, 3.4, "#0c182b", color, 1.4);
    circle(x, y, 1.45, color);
  }
  function portrait(x: number, y: number, r: number, img: HTMLImageElement, focus: XY, scale = 1) {
    g.save();
    circle(x, y, r, "#0e2035");
    g.clip();
    let s = ((r * 2) / 576) * scale;
    const a = x - focus[0] * s,
      b = y - focus[1] * s;
    g.drawImage(img, a, b, 864 * s, 576 * s);
    g.restore();
    circle(x, y, r, null, "#abdcfdbb", 1.4);
    circle(x, y, r + 5, null, "#9ccfff42", 1);
    for (let i = 0; i < 60; i++) {
      const a = (i / 30) * Math.PI,
        r1 = r + 5.5,
        r2 = r + (i % 5 === 0 ? 10 : 7);
      line(
        [
          [x + Math.cos(a) * r1, y + Math.sin(a) * r1],
          [x + Math.cos(a) * r2, y + Math.sin(a) * r2],
        ],
        i % 5 === 0 ? "#abdbff88" : "#abdbff44",
        1,
      );
    }
  }
  function story(t: number) {
    bg();
    const cx = W * (mob ? 0.29 : 0.306),
      vw = mob ? W * 0.53 : W * 0.493;
    const mid = H * 0.502,
      top = H * (mob ? 0.205 : 0.228),
      gap = (mid - top) * 0.5;
    const xR = W * (mob ? 0.78 : 0.775),
      R = Math.min(W * (mob ? 0.182 : 0.146), H * 0.269);
    const start = during(0.12, 1.65, t),
      settle = during(4.35, 5.55, t);
    const a0 = start * (1 - settle);
    const alpha = during(0.97, 1.66, t) * (1 - during(4.48, 5.26, t));
    if (alpha > 0) {
      g.save();
      g.globalAlpha = alpha;
      portrait(xR, mid, R, src[0], [402, 288], 1);
      g.restore();
    }
    const first = H * 0.182;
    const A: number[][][] = [];
    for (let i = 4; i >= 0; i--) {
      const spread =
        during(0.08 + (4 - i) * 0.075, 1.5 + (4 - i) * 0.075, t) *
        (1 - during(4.35 + i * 0.08, 5.24 + i * 0.08, t));
      const ww = mix(Math.min(H * 1.14, W * 0.78), vw, spread);
      const x = mix(W * 0.5, cx, spread),
        y = mid + gap * (i - 2) * spread;
      const ang = spread;
      let ax = ww * (1 - 0.393 * ang),
        ay = -first * 0.9 * ang,
        bx = ww * 0.393 * ang,
        by = mix((ww * 2) / 3, first * 0.91, ang);
      const x0 = x - (ax + bx) / 2,
        y0 = y - (ay + by) / 2;
      const corners = [
        [x0, y0],
        [x0 + ax, y0 + ay],
        [x0 + ax + bx, y0 + ay + by],
        [x0 + bx, y0 + by],
      ];
      A[i] = corners;
      const edge = [gold, "#eadcca", "#a4dbdf", "#91b3da", "#a7abca"][i];
      const lit = 1 - during(0.25, 0.68, Math.abs((t - 1.95) * 1.75 - i));
      g.save();
      g.transform(ax / 288, ay / 288, bx / 192, by / 192, x0, y0);
      g.shadowColor = "#030610bd";
      g.shadowBlur = 15 * D;
      g.shadowOffsetY = 6 * D;
      g.fillStyle = "#06192f";
      g.fillRect(0, 0, 288, 192);
      g.shadowColor = "transparent";
      if (i === 0 && spread < 0.98) g.drawImage(src[0], 0, 0, 288, 192);
      g.globalAlpha = i === 0 ? during(0.19, 0.91, spread) : 1;
      g.imageSmoothingEnabled = true;
      g.drawImage(plane[i], 0, 0);
      g.globalAlpha *= 0.06 + 0.075 * lit;
      g.fillStyle = edge;
      g.fillRect(0, 0, 288, 192);
      g.restore();
      g.save();
      g.globalAlpha = spread;
      line(
        [corners[0], corners[3], corners[2]].map(([x, y]) => [x, y + 3]),
        "#040f1c",
        3,
      );
      g.shadowColor = edge;
      g.shadowBlur = (4 + lit * 9) * D;
      line([...corners, corners[0]], edge + "bb", 1.05);
      line([corners[0], corners[3], corners[2]], edge, 1.25 + lit * 0.85);
      g.restore();
    }
    if (a0 > 0.2) {
      g.save();
      g.globalAlpha = during(0.45, 0.99, a0);
      const lab = clamp(W * 0.023, 13, 20);
      for (const [i, caption, tone, side] of [
        [0, tr("wiki.noise.small"), gold, -1],
        [4, tr("wiki.noise.large"), "#a9c7ff", 1],
      ] as const) {
        const target = A[i][2],
          h = mid + side * (R + H * 0.106);
        g.font = `600 ${lab}px ${font}`;
        const yy = target[1],
          xx = xR - g.measureText(caption).width * 0.5;
        guide(
          [
            [target[0] + 1, yy],
            [target[0] + W * 0.015, yy],
            [xx - 7, h],
          ],
          tone,
        );
        txt(caption, xR, h, lab, tone);
      }
      g.restore();
    }
  }

  function surface(t: number) {
    const cx = W * (mob ? 0.307 : 0.326),
      cy = H * 0.503;
    const size = W * (mob ? 0.548 : 0.567),
      deep = Math.min(H * 0.411, size * 0.47),
      high = H * 0.186;
    const uv = (x: number, y: number): XY => [
      cx + size * ((x / 79 - 0.5) * 0.695 + (y / 51 - 0.5) * 0.305),
      cy + deep * ((y / 51 - 0.5) * 0.61 - (x / 79 - 0.5) * 0.57),
    ];
    const at = (x: number, y: number): XY => {
      const u = uv(x, y),
        idx = y * 80 + x;
      const shift = x * 0.009;
      const height = mix(
        mix(rawH[0][idx], rawH[1][idx], during(1.33 + shift, 1.77 + shift, t)),
        rawH[2][idx],
        during(3.35 + shift, 3.8 + shift, t),
      );
      return [u[0], u[1] - (high * (height - 128)) / 128];
    };
    const bot = [
      [0, 0],
      [79, 0],
      [79, 51],
      [0, 51],
      [0, 0],
    ].map(([x, y]) => {
      let [u, v] = uv(x, y);
      return [u, v + high * 0.69];
    });
    line(bot, "#7cc4ff59", 1.1, [3, 3]);
    for (const [x, y] of [
      [0, 0],
      [79, 0],
      [79, 51],
      [0, 51],
    ]) {
      let [u, v] = uv(x, y);
      line([[u, v + high * 0.69], at(x, y)], "#b6dafe6b", 0.8);
    }
    const grad = g.createLinearGradient(0, 0, 0, H);
    grad.addColorStop(0, "#ffd072");
    grad.addColorStop(0.52, "#9be5ff");
    grad.addColorStop(0.92, "#4198ff");
    for (let j = 0; j < 52; j++) {
      const row = Array.from({ length: 80 }, (_, i) => at(i, j));
      g.beginPath();
      row.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
      for (let i = 79; i >= 0; i--) {
        const [x, y] = uv(i, j);
        g.lineTo(x, y + high * 0.68);
      }
      g.closePath();
      g.fillStyle = "#071a32";
      g.fill();
      g.beginPath();
      row.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
      g.lineWidth = Math.max(0.68, unit * 0.85);
      g.strokeStyle = grad;
      g.stroke();
      if (j < 51) {
        g.beginPath();
        for (let i = 0; i < 80; i += 2) {
          g.moveTo(...row[i]);
          g.lineTo(...at(i, j + 1));
        }
        g.strokeStyle = "#84d7ff70";
        g.lineWidth = 0.6;
        g.stroke();
      }
    }
  }
  function grain(t: number) {
    bg();
    const k = t < 2.1 ? 0 : t < 4.03 ? 1 : 2;
    const x = W * (mob ? 0.806 : 0.799),
      y = H * 0.41,
      r = Math.min(W * 0.135, H * 0.205);
    const size = clamp(W * 0.023, 12.5, 20);
    g.save();
    g.globalAlpha = during(-0.32, 0.32, t) * (1 - during(5.9, 6.26, t));
    const z = during(-0.38, 0.54, t);
    g.translate(W * 0.3 * (1 - z) * 0.75, H * 0.5 * (1 - z) * 0.75);
    g.scale(0.25 + 0.75 * z, 0.25 + 0.75 * z);
    surface(t);
    g.restore();
    g.save();
    g.globalAlpha = during(-0.12, 0.6, t) * (1 - during(5.9, 6.26, t));
    txt(tr("wiki.noise.relief"), W * 0.31, H * 0.104, size, ice);
    txt(
      k
        ? tr("steps.stepPanel.noiseStrength", { strength: String(data.relief[k].level) })
        : tr("steps.comparison.before"),
      W * 0.312,
      H * 0.914,
      size,
      k ? blue : gold,
    );
    portrait(x, y, r, src[k], [93, 80], 8.4);
    txt(tr("wiki.noise.sky"), x, H * 0.105, size, ice);
    txt(
      k ? "−" + displayPercent(data.relief[k].drop) : tr("wiki.noise.start"),
      x,
      H * 0.754,
      clamp(W * 0.051, 23, 48),
      k ? blue : gold,
      "center",
      700,
    );
    txt(k ? tr("wiki.noise.grain") : "", x, H * 0.855, size, dull, "center", 500);
    g.restore();
  }

  function compare(seconds: number) {
    const scale = Math.max(W / 260, H / 182),
      x = W / 2 - 360 * scale,
      y = H / 2 - 310 * scale;
    const edge = W * (0.7 - 0.37 * during(12.1, 14.18, seconds));
    g.drawImage(src[2], x, y, 864 * scale, 576 * scale);
    g.save();
    g.beginPath();
    g.rect(0, 0, edge, H);
    g.clip();
    g.drawImage(src[0], x, y, 864 * scale, 576 * scale);
    g.restore();
    line(
      [
        [edge, 0],
        [edge, H],
      ],
      ice,
      2,
    );
    g.fillStyle = "#050912dd";
    g.fillRect(12, 12, 68, 31);
    g.fillRect(W - 80, 12, 68, 31);
    txt(tr("steps.comparison.before"), 46, 28, 14);
    txt(displayPercent(75), W - 46, 28, 14);
  }
  return (time: number) => {
    const w = c.clientWidth,
      h = c.clientHeight,
      d = Math.min(2, window.devicePixelRatio || 1);
    if (!w || !h) return;
    if (w !== W || h !== H || d !== D) {
      W = w;
      H = h;
      D = d;
      mob = W < 520;
      unit = clamp(W / 690, 0.85, 1.25);
      c.width = Math.round(W * D);
      c.height = Math.round(H * D);
      g.setTransform(D, 0, 0, D, 0, 0);
      paper = undefined;
    }
    const chapter = chapterAt(time);
    if (chapter === 0) story(time);
    else if (chapter === 1) grain(time - 5.6);
    else compare(time);
  };
}
