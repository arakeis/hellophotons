import { t, display, displayPercent as percent } from "../../i18n/session";
import { scienceCopy } from "./copy";
import type { layout } from "./player";
import type { ExampleTopic, Step, Relief } from "./examples";
import data from "./assets/calibration.json";
import fr from "./fr/figures.json";
import en from "./en/figures.json";
import linear from "../visual/linear.json";
import soft from "../visual/soft.json";
import ghs from "../visual/ghs.json";
const copy = scienceCopy("figures", fr, en);
const hists = [linear, soft, ghs];
const sky = [0.008437688, 0.014375825, 0.0150872795];
const num = (v: number, d = 1) => display.number(v, { minimumFractionDigits: d, maximumFractionDigits: d });
type Pen = CanvasRenderingContext2D;
type Texture = HTMLImageElement | HTMLCanvasElement;
const bytes = (s: string) => Uint8Array.from(atob(s), (x) => x.charCodeAt(0));
const blue = "#8fcfff",
  gold = "#ffd084",
  white = "#eff6ff",
  muted = "#b2c2d7",
  ink = "#080f1c",
  green = "#74dfbc";
const clamp = (x: number, a: number, b: number) => Math.max(a, Math.min(x, b));
function canvas(w: number, h: number) {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c;
}
function pixels(im: Texture, w = im.width, h = im.height) {
  const g = canvas(w, h).getContext("2d")!;
  g.drawImage(im, 0, 0, w, h);
  return g.getImageData(0, 0, w, h);
}
function surface(im: ImageData) {
  const c = canvas(im.width, im.height);
  c.getContext("2d")!.putImageData(im, 0, 0);
  return c;
}
function label(
  g: Pen,
  s: string | number,
  x: number,
  y: number,
  color = white,
  size = 12,
  align: CanvasTextAlign = "center",
) {
  g.font = "550 " + size + "px Inter, sans-serif";
  g.textAlign = align;
  g.textBaseline = "middle";
  g.fillStyle = color;
  g.fillText(String(s), x, y);
}
function path(g: Pen, points: number[][], col: string, w = 1, fill = "") {
  g.beginPath();
  for (const [x, y] of points) g.lineTo(x, y);
  if (fill) {
    g.fillStyle = fill;
    g.fill();
  }
  if (col) {
    g.strokeStyle = col;
    g.lineWidth = w;
    g.stroke();
  }
}
function ring(g: Pen, x: number, y: number, r: number, col = gold, fill = false) {
  g.beginPath();
  g.arc(x, y, r, 0, 2 * Math.PI);
  if (fill) {
    g.fillStyle = col;
    g.fill();
  } else {
    g.strokeStyle = "#07101c";
    g.lineWidth = 4;
    g.stroke();
    g.strokeStyle = col;
    g.lineWidth = 2;
    g.stroke();
  }
}
export function figures(
  root: HTMLElement,
  ui: ReturnType<typeof layout>,
  topic: ExampleTopic,
  images: Record<string, Texture>,
  relief: Relief[],
) {
  const { el } = ui;
  const maps: Record<string, Uint8Array> = {},
    hills = relief.map((o) => bytes(o.heights));
  let poses: ImageData[], original: ImageData, object: ImageData, blend: ImageData;
  function prepare() {
    if (topic === "calibration")
      for (const n of ["dark", "flat"] as const) {
        const a = bytes(data[n].val),
          im = new ImageData(100, 68);
        maps[n] = a;
        a.forEach((v, i) => {
          const k = Math.pow(v / 255, n === "dark" ? 0.46 : 1);
          im.data.set([9 + 234 * k, 17 + 223 * k, 33 + 213 * k, 255], 4 * i);
        });
        images[n] = surface(im);
      }
    if (topic === "empilement") poses = [19, 32, 53].map((i) => pixels(images["pose" + i]));
    if (topic === "etoiles") {
      original = pixels(images.full, 526, 376);
      object = pixels(images.object, 526, 376);
      blend = new ImageData(526, 376);
      const diff = new ImageData(526, 376);
      for (let i = 0; i < diff.data.length; i++)
        diff.data[i] = i % 4 === 3 ? 255 : 1.75 * (original.data[i] - object.data[i]);
      images.stars = surface(diff);
    }
    if (topic === "couleurs")
      for (const [j, n] of ["R", "G", "B"].entries()) {
        const im = pixels(images[n]);
        for (let i = 0; i < im.data.length; i += 4) for (let k = 0; k < 3; k++) im.data[i + k] *= k === j ? 1.8 : 0.62;
        images["tint" + j] = surface(im);
      }
  }
  function combined(amount: number) {
    for (let i = 0; i < blend.data.length; i++)
      blend.data[i] = object.data[i] + amount * (original.data[i] - object.data[i]);
    return surface(blend);
  }
  let yaw = -0.32,
    tilt = 0.49;
  const spatial = ["align", "dark", "flat", "bands", "noise", "rgb", "layers", "mask"];
  // Orthographic projection. Fit the full set of corners at every viewing angle.
  function project(w: number, h: number, ratio: number, zMax: number, margin = 0) {
    const a = Math.cos(yaw),
      b = Math.sin(yaw),
      s = Math.sin(tilt),
      c = Math.cos(tilt);
    const dx = Math.abs(a) + ratio * Math.abs(b) + margin,
      dy = (Math.abs(b) + ratio * Math.abs(a)) * s + c * zMax + margin;
    const scale = Math.min((w - 32) / dx, (h - 81) / dy);
    return (x: number, y: number, z: number) => [
      w / 2 + scale * (a * x - b * y),
      h / 2 + 4 + scale * ((b * x + a * y) * s - c * z),
    ];
  }
  function plates(g: Pen, w: number, h: number, arr: Texture[], active = -1, offsets: number[][] | null = null) {
    const n = arr.length,
      r = arr[0].height / arr[0].width,
      span = n === 5 ? 0.73 : n === 3 ? 0.6 : 0.41;
    const pt = project(w, h, r, span, offsets ? 0.17 : 0.03),
      centres = [];
    for (let i = n - 1; i >= 0; i--) {
      const im = arr[i],
        z = span * (0.5 - i / (n - 1)),
        dx = offsets ? offsets[i][0] / 320 : 0,
        dy = offsets ? offsets[i][1] / 320 : 0;
      const P = (u: number, v: number) => pt(u - 0.5 + dx, r * (v - 0.5) + dy, z),
        o = P(0, 0),
        x = P(1, 0),
        y = P(0, 1);
      const corners = [o, x, P(1, 1), y, o];
      g.save();
      g.globalAlpha = active === -1 || i === active ? 1 : 0.54;
      g.transform(x[0] - o[0], x[1] - o[1], y[0] - o[0], y[1] - o[1], o[0], o[1]);
      g.drawImage(im, 0, 0, 1, 1);
      g.restore();
      path(g, corners, i === active ? gold : blue + "ab", i === active ? 1.9 : 1);
      if (offsets) centres.push(P(207.5 / 320, 89.5 / 148));
    }
    if (offsets) {
      g.setLineDash([4, 4]);
      path(g, centres, gold, 1.3);
      g.setLineDash([]);
      for (const p of centres) ring(g, p[0], p[1], 7);
    }
  }
  function terrain(g: Pen, w: number, h: number, n: string, v: number) {
    const sky = n === "noise",
      a = sky ? hills[v] : maps[n],
      nx = sky ? 80 : 100,
      ny = sky ? 52 : 68;
    const amplitude = n === "dark" ? (0.34 * v) / 100 : sky ? 0.37 : 0.265;
    const P = project(w, h, ny / nx, amplitude, 0.02);
    function point(i: number, j: number) {
      let z = a[i + j * nx] / 255;
      if (n === "dark") z = Math.pow(z, 0.46);
      return P(i / (nx - 1) - 0.5, ((j / (ny - 1) - 0.5) * ny) / nx, (z - 0.5) * amplitude);
    }
    const stride = 1;
    for (let j = 0; j < ny - stride; j += stride) {
      for (let k = 0; k < nx - stride; k += stride) {
        let i = yaw < 0 ? nx - stride - 1 - k : k;
        const o = point(i, j),
          x = point(i + stride, j),
          y = point(i, j + stride);
        let level = a[i + j * nx] / 255;
        if (n === "dark") level = level ** 0.46;
        const f = clamp(2.4 * (level - 0.58), 0, 1);
        const color =
          "rgb(" +
          [16 + 68 * level + 139 * f, 48 + 114 * level + 32 * f, 85 + 134 * level - 104 * f].map(Math.round).join(",") +
          ")";
        path(
          g,
          [o, x, point(i + stride, j + stride), y, o],
          !sky && k % 6 === 0 && j % 6 === 0 ? "#abdbff88" : color,
          0.75,
          color,
        );
      }
      if (j % 4 === 0)
        path(
          g,
          Array.from({ length: nx }, (_, i) => point(i, j)),
          "#9bdbff80",
          0.62,
        );
    }
    if (n === "flat")
      path(
        g,
        Array.from({ length: ny }, (_, j) => point(v - 1, j)),
        gold,
        2.1,
      );
  }
  function bars(
    g: Pen,
    w: number,
    h: number,
    names: string[],
    vals: number[],
    colors: string[],
    top: number,
    format: (v: number) => string,
  ) {
    const floor = h - 62,
      hi = h - 137;
    for (let k = 0; k <= 4; k++) {
      const y = floor - (k / 4) * hi;
      path(
        g,
        [
          [25, y],
          [w - 25, y],
        ],
        "#40587688",
      );
    }
    vals.forEach((a, i) => {
      const x = ((i + 0.5) * (w - 42)) / vals.length + 21,
        y = floor - (hi * a) / top,
        bw = Math.min(56, w / 8);
      const grad = g.createLinearGradient(0, y, 0, floor);
      grad.addColorStop(0, colors[i]);
      grad.addColorStop(1, colors[i] + "40");
      g.fillStyle = grad;
      g.fillRect(x - bw / 2, y, bw, floor - y);
      g.fillStyle = colors[i];
      g.fillRect(x - bw / 2, y, bw, 2);
      label(g, names[i], x, floor + 17, muted);
      label(g, format(a), x, y - 13, colors[i], 14);
    });
  }
  const coverageEnds = [226, 267, 319];
  function average(g: Pen, n: number, offsets: number[][]) {
    const a = new ImageData(320, 148);
    for (let y = 0; y < 148; y++)
      for (let x = 0; x < 320; x++) {
        let num = 0,
          sum = 0;
        for (let j = 3 - n; j < 3; j++) {
          const u = x - offsets[j][0],
            v = y - offsets[j][1];
          if (u < 0 || u >= coverageEnds[j] || v < 0 || v >= 148) continue;
          sum += poses[j].data[4 * (u + 320 * v)];
          num++;
        }
        const m = num ? sum / num : 0;
        a.data.set([m, m, m, 255], 4 * (y * 320 + x));
      }
    g.drawImage(surface(a), 0, 0, 640, 296);
  }
  function overlapChart(g: Pen, w: number, h: number, n: number) {
    const floor = h - 57,
      x = (k: number) => 24 + ((w - 48) * k) / 320,
      y = (v: number) => floor - (v * (h - 111)) / 3;
    for (let i = 1; i <= 3; i++) {
      path(
        g,
        [
          [x(0), y(i)],
          [x(320), y(i)],
        ],
        "#38526c",
      );
      label(g, String(i), 13, y(i), muted);
    }
    const ends = coverageEnds.slice(-n);
    let last = 0;
    ends.forEach((a, i) => {
      const k = n - i;
      g.fillStyle = k === n ? blue + "55" : "#485d78";
      g.fillRect(x(last), y(k), x(a) - x(last), floor - y(k));
      path(
        g,
        [
          [x(last), y(k)],
          [x(a), y(k)],
        ],
        k === n ? blue : muted,
        2,
      );
      last = a;
    });
  }
  function hist(g: Pen, w: number, h: number, idx: number) {
    const a = hists[idx],
      max = 351683,
      x = 21,
      y = h - 61,
      bw = (w - 2 * x) / 128;
    const gradient = g.createLinearGradient(x, 0, w - x, 0);
    gradient.addColorStop(0, blue);
    gradient.addColorStop(1, "#e6f4ff");
    g.fillStyle = gradient;
    a.forEach((v, i) => {
      const hh = ((h - 119) * Math.log1p(v)) / Math.log1p(max);
      g.fillRect(x + i * bw, y - hh, Math.max(1, bw - 0.4), hh);
    });
    const strip = g.createLinearGradient(x, 0, w - x, 0);
    strip.addColorStop(0, "#000");
    strip.addColorStop(1, "#fff");
    g.fillStyle = strip;
    g.fillRect(x, y + 5, w - 2 * x, 8);
    label(g, copy.black, x, y + 27, muted, 11, "left");
    label(g, copy.white, w - x, y + 27, white, 11, "right");
  }
  function curve(g: Pen, w: number, h: number, p: Pen, v: number) {
    const d = Math.expm1(v / 10),
      fn = (x: number) => (x * (1 + d)) / (1 + x * d);
    const X = (x: number) => 25 + x * (w - 50),
      Y = (y: number) => h - 49 - y * (h - 104);
    for (let i = 0; i <= 4; i++) {
      path(
        g,
        [
          [X(i / 4), Y(0)],
          [X(i / 4), Y(1)],
        ],
        "#2d405b",
      );
      path(
        g,
        [
          [X(0), Y(i / 4)],
          [X(1), Y(i / 4)],
        ],
        "#2d405b",
      );
    }
    g.setLineDash([4, 5]);
    path(
      g,
      [
        [X(0), Y(0)],
        [X(1), Y(1)],
      ],
      muted,
    );
    g.setLineDash([]);
    path(
      g,
      Array.from({ length: 301 }, (_, i) => [X(i / 300), Y(fn(i / 300))]),
      blue,
      2,
    );
    [0.015, 0.048].forEach((a, i) => {
      const lum = Math.round(fn(a) * 255),
        c = i ? gold : blue;
      p.fillStyle = "rgb(" + [lum, lum, lum].join(",") + ")";
      p.fillRect(0, (1 - i) * 192, 640, 192);
      p.fillStyle = ink + "de";
      p.fillRect(16, (1 - i) * 192 + 16, 265, 50);
      label(p, (i ? copy.strand : copy.background) + " · " + lum + " / 255", 35, (1 - i) * 192 + 41, c, 24, "left");
      ring(g, X(a), Y(fn(a)), 4.6, c, true);
    });
  }

  // Integrate a Gaussian star on each detector pixel and intersect projected squares.
  function drizzle(p: Pen, g: Pen, w: number, h: number, mode: string, v: number) {
    const n = mode === "width" ? 4 : v,
      one = mode === "sample",
      small = mode === "drops";
    const width = one ? 1 : small ? 0.4 : v / 100;
    const shifts = [
      [0.25, 0.25],
      [0.75, 0.25],
      [0.25, 0.75],
      [0.75, 0.75],
    ];
    const light = (x: number, y: number) => Math.exp(-((x - 2.95) ** 2 + (y - 1.94) ** 2) / 0.44);
    function flux(x: number, y: number) {
      let sum = 0;
      for (let i = 0; i < 12; i++)
        for (let j = 0; j < 12; j++) sum += light(x + (i + 0.5) / 12 - 0.5, y + (j + 0.5) / 12 - 0.5);
      return sum / 144;
    }
    function block(g: Pen, x: number, y: number, w: number, h: number, z: number, outline = false) {
      const k = Math.pow(Math.min(1, z * 1.6), 0.54);
      g.fillStyle = "rgb(" + [12 + 243 * k, 25 + 231 * k, 45 + 231 * Math.sqrt(k)].map(Math.round).join(",") + ")";
      g.fillRect(x, y, w, h);
      if (outline) {
        g.strokeStyle = "#7fa6ce80";
        g.lineWidth = 1.5;
        g.strokeRect(x, y, w, h);
      }
    }
    const step = 100,
      ax = 20,
      ay = 12,
      cell = Math.min((w - 44) / 12, (h - 93) / 8),
      l = w / 2 - 6 * cell,
      top = h / 2 - 4 * cell + 3;
    const cover = Array(96).fill(0),
      val = cover.slice(),
      over = (x: number, u: number) => Math.max(0, Math.min(x + width / 2, u + 0.5) - Math.max(x - width / 2, u));
    p.save();
    p.beginPath();
    p.rect(ax, ay, 600, 400);
    p.clip();
    for (let j = 0; j < 4; j++) for (let i = 0; i < 6; i++) block(p, ax + i * step, ay + j * step, step, step, 0, true);
    for (let k = one ? n - 1 : 0; k < n; k++) {
      const [dx, dy] = shifts[k],
        weights = Array(96).fill(0),
        sum = weights.slice();
      if (one) {
        const b = p.createRadialGradient(
          ax + (3.45 - dx) * step,
          ay + (2.44 - dy) * step,
          0,
          ax + (3.45 - dx) * step,
          ay + (2.44 - dy) * step,
          166,
        );
        for (let j = 0; j <= 28; j++) {
          const a = light(2.95 + (1.66 * j) / 28, 1.94);
          b.addColorStop(j / 28, "rgba(200,231,255," + Math.pow(a, 0.65) + ")");
        }
        p.fillStyle = b;
        p.fillRect(ax, ay, 600, 400);
        for (let j = 0; j < 4; j++)
          for (let i = 0; i < 6; i++) {
            p.strokeStyle = "#98bdeabb";
            p.lineWidth = 2;
            p.strokeRect(ax + step * i, ay + step * j, step, step);
            block(g, l + i * 2 * cell, top + j * 2 * cell, 2 * cell, 2 * cell, flux(i + dx, j + dy), true);
          }
        continue;
      }
      for (let j = -1; j <= 4; j++)
        for (let i = -1; i <= 6; i++) {
          const x = i + dx,
            y = j + dy,
            s = flux(x, y);
          if (small) {
            p.fillStyle = "#73c7ffbf";
            p.fillRect(ax + (x - width / 2) * step, ay + (y - width / 2) * step, width * step, width * step);
          } else if (i === 2 && j === 1 && k === 0) {
            p.fillStyle = "#ffd084aa";
            p.strokeStyle = gold;
            p.lineWidth = 3;
            p.fillRect(ax + (x - width / 2) * step, ay + (y - width / 2) * step, width * step, width * step);
            p.strokeRect(ax + (x - width / 2) * step, ay + (y - width / 2) * step, width * step, width * step);
          }
          for (let u = 0; u < 12; u++)
            for (let r = 0; r < 8; r++) {
              const z = over(x, u / 2) * over(y, r / 2);
              sum[r * 12 + u] += z * s;
              weights[r * 12 + u] += z;
            }
        }
      weights.forEach((wt, i) => {
        if (wt > 1e-8) {
          cover[i]++;
          val[i] += sum[i] / wt;
        }
      });
    }
    if (!one) {
      for (let u = 0; u < 12; u++)
        for (let r = 0; r < 8; r++) {
          p.strokeStyle = "#98bdea77";
          p.lineWidth = 1.4;
          p.strokeRect(ax + u * 50, ay + r * 50, 50, 50);
          const i = u + 12 * r,
            x = l + cell * u,
            y = top + cell * r;
          if (small) {
            g.fillStyle = cover[i] ? "#7cc5f1" : "#422e21";
            g.fillRect(x + 1, y + 1, cell - 2, cell - 2);
            if (!cover[i])
              path(
                g,
                [
                  [x + 3, y + cell - 3],
                  [x + cell - 3, y + 3],
                ],
                gold + "93",
                1,
              );
          } else block(g, x, y, cell, cell, val[i] / (cover[i] || 1), true);
        }
    }
    p.restore();
    return cover.filter(Boolean).length;
  }

  function draw(step: Step, value: number) {
    if (root.hidden || !("param" in step)) return;
    const mode = step.mode,
      v = value;
    const c = el("mesh"),
      box = el("graph"),
      w = box.clientWidth,
      h = box.clientHeight;
    const d = Math.min(window.devicePixelRatio || 1, 2.4);
    c.width = Math.round(w * d);
    c.height = Math.round(h * d);
    const g = c.getContext("2d")!;
    g.scale(d, d);
    const p = el("photo").getContext("2d")!;
    const height =
      (
        {
          align: 296,
          mean: 296,
          cal: 352,
          dark: 435,
          flat: 435,
          sample: 424,
          drops: 424,
          width: 424,
          bands: 427,
          noise: 427,
          layers: 458,
          mix: 458,
          curve: 384,
        } as Record<string, number>
      )[mode] || 320;
    if (p.canvas.height !== height) p.canvas.height = height;
    p.clearRect(0, 0, 640, height);
    const photo = (im: string | Texture) => p.drawImage(typeof im === "string" ? images[im] : im, 0, 0, 640, height);

    const choice = Array.isArray(step.param) ? step.param[v] : "";
    let objectName = "NGC 6960",
      origin = choice,
      key = "",
      caption = "",
      out = percent(v),
      note = "";
    switch (mode) {
      case "dark":
      case "flat": {
        photo(mode);
        terrain(g, w, h, mode, v);
        if (mode === "dark") {
          origin = copy.dark;
          key = copy.brighter;
          caption = copy.added;
        } else {
          const x = (v - 0.5) * 6.4;
          path(
            p,
            [
              [x, 0],
              [x, height],
            ],
            gold,
            4,
          );
          const a = data.flat;
          let sum = 0;
          for (let i = 0; i < 68; i++) sum += a.lo + ((a.hi - a.lo) * maps.flat[i * 100 + v - 1]) / 255;
          origin = copy.normalized;
          out = v + " / 100";
          key = copy.response + percent((100 * sum) / 68, 1);
          caption = copy.loss;
        }
        break;
      }
      case "cal": {
        objectName = copy.example;
        origin = "";
        const vals = [
            [105, 85],
            [100, 80],
            [100, 100],
          ][v],
          names = [copy.centre, copy.edge];
        for (let i = 0; i < 2; i++) {
          const k = vals[i] * 2.05;
          p.fillStyle = "rgb(" + [k, k, k].join(",") + ")";
          p.fillRect(320 * i + 12, 12, 296, 328);
          label(p, names[i], 160 + 320 * i, 125, ink, 27);
          label(p, vals[i], 160 + 320 * i, 195, ink, 61);
        }
        bars(g, w, h, names, vals, [blue, gold], 120, String);
        key = copy.expected;
        note = copy.sameScale;
        caption = [copy.raw, copy.subtract, copy.divide][v];
        break;
      }
      case "align":
      case "mean": {
        const a = mode === "align",
          d = a ? 1 - v / 100 : 0,
          n = a ? 3 : v;
        const offsets = [
          [-27, -13],
          [0, 0],
          [27, 14],
        ].map((pair) => pair.map((x) => Math.round(x * d)));
        average(p, n, offsets);
        if (a) {
          for (const [x, y] of offsets) ring(p, 2 * (207.5 + x), 2 * (89.5 + y), 20);
          plates(g, w, h, [images.pose19, images.pose32, images.pose53], -1, offsets);
          origin = copy.overlay;
          key = copy.shifted;
          caption = v < 99 ? copy.align : copy.aligned;
        } else {
          const end = 2 * coverageEnds[3 - n];
          p.fillStyle = blue;
          p.fillRect(0, 285, end, 9);
          out = n + " / 3";
          overlapChart(g, w, h, n);
          note = copy.columns;
          origin = n + (n === 1 ? copy.exposure : copy.exposures);
          key = copy.overlap;
          caption = [copy.single, copy.second, copy.third][n - 1];
        }
        break;
      }
      case "sample":
      case "drops":
      case "width": {
        const count = drizzle(p, g, w, h, mode, v);
        objectName = copy.diagram;
        origin = mode === "sample" ? copy.star : copy.grid;
        if (mode === "sample") {
          out = v + " / 4";
          key = copy.detector;
          note = copy.cells;
          caption = copy.half;
        } else if (mode === "drops") {
          out = v + " / 4";
          key = copy.drops;
          note = count + copy.covered;
          caption = count === 96 ? copy.filled : copy.holes;
        } else {
          key = copy.footprint;
          note = copy.four;
          caption = copy.spread;
        }
        break;
      }
      case "rgb": {
        photo(["R", "G", "B", "bands"][v]);
        plates(g, w, h, [images.tint0, images.tint1, images.tint2], v === 3 ? -1 : v);
        key = copy.nebula;
        caption = [copy.red, copy.green, copy.blue, copy.combined][v];
        break;
      }
      case "sky": {
        photo(v ? "neutral" : "raw");
        key = copy.field;
        origin = "";
        const vals = sky.map((k) => (v ? sky[1] : k));
        bars(
          g,
          w,
          h,
          [copy.channelR, copy.channelG, copy.channelB],
          vals,
          ["#ff9290", green, blue],
          0.018,
          (k) => num(100 * k, 2) + " %",
        );
        note = copy.percentage;
        caption = v ? copy.neutral : copy.cast;
        break;
      }
      case "bands": {
        const bands = [0, 1, 2, 3, 4].map((i) => images["band" + i]);
        photo(bands[v - 1]);
        plates(g, w, h, bands, v - 1);
        out = v + " / 5";
        origin = copy.details;
        key = copy.fine;
        caption = v === 1 ? copy.grain : copy.protect;
        break;
      }
      case "noise": {
        photo(["avant", "v35", "v75"][v]);
        terrain(g, w, h, mode, v);
        key = copy.crop;
        caption = v ? copy.decrease + percent(relief[v].drop) + copy.decreaseEnd : copy.hills;
        break;
      }
      case "hist": {
        photo(["linear", "soft", "ghs"][v]);
        hist(g, w, h, v);
        origin = "";
        key = choice;
        caption = [copy.linear, copy.soft, copy.ghs][v];
        break;
      }
      case "curve": {
        curve(g, w, h, p, v);
        objectName = copy.simulated;
        origin = "";
        key = copy.range;
        out = num(v / 10);
        note = copy.dots;
        caption = copy.diagonal;
        break;
      }
      case "layers": {
        photo(["full", "object", "stars"][v]);
        plates(g, w, h, [images.stars, images.object], v - 1);
        key = copy.top;
        caption = [copy.photo, copy.object, copy.stars][v];
        break;
      }
      case "mix": {
        const im = combined(v / 100);
        photo(im);
        const hh = Math.min(h - 89, (w - 16) / 1.55),
          ww = hh * 1.55;
        p.lineWidth = 2.8;
        p.strokeStyle = gold;
        p.strokeRect((154 * 640) / 526, (189 * height) / 376, (167 * 640) / 526, (108 * height) / 376);
        g.drawImage(im, 154, 189, 167, 108, (w - ww) / 2, (h - hh) / 2, ww, hh);
        key = copy.box;
        note = copy.amount;
        caption = v === 0 ? copy.only : v === 100 ? copy.restored : copy.blend;
        break;
      }
      case "mask": {
        photo("detail");
        p.globalAlpha = v / 100;
        photo("mask");
        p.globalAlpha = 1;
        plates(g, w, h, [images.mask, images.detail], 0);
        key = copy.recognised;
        caption = copy.confidence;
        break;
      }
      case "zoom": {
        photo("detail");
        const x = v * 6.4;
        p.lineWidth = 4;
        p.strokeStyle = gold;
        p.strokeRect(x - 48, 112, 96, 96);
        const b = Math.min((w - 34) / 2, h - 104);
        ["detail", "boost"].forEach((n, i) => {
          const im = images[n],
            u = w / 2 + (i ? 5 : -5 - b),
            a = (h - b) / 2;
          g.drawImage(im, im.width * (v / 100 - 0.075), im.height * 0.35, im.width * 0.15, im.height * 0.3, u, a, b, b);
          label(
            g,
            t(i ? "steps.comparison.after" : "steps.comparison.before"),
            u + b / 2,
            a + b + 16,
            i ? blue : white,
          );
        });
        key = copy.square;
        caption = copy.detail;
        break;
      }
    }
    if (spatial.includes(mode)) note = copy.rotate;
    el("object").textContent = objectName;
    el("origin").textContent = origin;
    el("key").textContent = key;
    el("gesture span").textContent = note;
    el("gesture").hidden = !note;
    el("photo").setAttribute("aria-label", [objectName, origin, key].join(" · "));
    el("mesh").setAttribute("aria-label", step.graph + ". " + note);
    el("value").textContent = out;
    el("slider").setAttribute("aria-valuetext", out);
    if (el("caption").innerHTML !== caption) el("caption").innerHTML = caption;
  }

  prepare();
  return {
    draw,
    spatial,
    reset() {
      yaw = -0.32;
      tilt = 0.49;
    },
    turn(dx: number, dy: number) {
      yaw = clamp(yaw + dx * 0.009, -1.45, 1.45);
      tilt = clamp(tilt + dy * 0.008, 0.14, 1.36);
    },
  };
}
