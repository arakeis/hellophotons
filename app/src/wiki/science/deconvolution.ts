import { displayPercent, display } from "../../i18n/session";
import { scienceCopy } from "./copy";
import { layout, player, rotation } from "./player";
import fr from "./fr/deconvolution.json";
import en from "./en/deconvolution.json";
import before from "./assets/deconvolution-before.png";
import after from "./assets/deconvolution-after.png";
import star from "./assets/star.json";
import field from "./assets/deconvolution-field.jpg";

const copy = scienceCopy("deconvolution", fr, en);
const min = Math.min,
  max = Math.max,
  PI = Math.PI;
const clamp = (v: number, a = 0, b = 1) => max(a, min(b, v));
const fmt = (v: number) => display.number(v, { minimumFractionDigits: 1, maximumFractionDigits: 1 });

export function mount(root: HTMLElement, signal: AbortSignal, principle: () => void) {
  const ui = layout(
    root,
    `<div id="sci-field-box">
   <img id="sci-field" alt="">
   <div id="sci-finder"><svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path d="M51.6 39.9 66 62" stroke="#ffd084" stroke-width=".42" stroke-dasharray="1.2 1" fill="none"/></svg>
    <i class="reticle"></i><div class="inset"><canvas id="sci-sample"></canvas><small>17 × 17 px</small></div>
   </div>
   <canvas id="sci-spot" hidden></canvas>
   <b id="sci-photoTag"></b><span id="sci-origin"></span>
  </div>`,
  );
  const { el, text, title, setCut } = ui;
  el("before").src = before;
  el("after").src = after;
  el("side").hidden = false;
  let chapter = 0,
    flat = false;
  const surface = el("mesh"),
    ctx = surface.getContext("2d")!;
  el("field").src = field;
  let az = -0.57,
    elevation = 0.4;
  const amounts = [0, 1.3, 50, 0, 47];
  const grid = (n: number, fn: (x: number, y: number, k: number) => number) =>
    Float64Array.from({ length: n * n }, (_, k) => fn(k % n, Math.floor(k / n), k));
  const raw = new Float64Array(star.data);
  function kernel(n: number, weight: (t: number) => number) {
    const radius = (n - 1) / 2;
    const a = grid(n, (x, y) => weight((x - radius) ** 2 + (y - radius) ** 2));
    const z = a.reduce((s, v) => s + v, 0);
    return Array.from(a, (v, i) => [(i % n) - radius, Math.floor(i / n) - radius, v / z]).filter((p) => p[2] > 1e-8);
  }
  function scatter(data: Float64Array, n: number, K: number[][]) {
    const out = new Float64Array(n * n);
    for (const [x, y, w] of K) {
      for (let j = max(0, -y); j < min(n, n - y); j++) {
        let k = j * n + max(0, -x),
          stop = j * n + min(n, n - x);
        for (; k < stop; k++) out[k] += data[k + y * n + x] * w;
      }
    }
    return out;
  }
  const moffat = (r2: number) => Math.pow(1 + (4 * r2 * (2 ** (1 / star.b) - 1)) / star.w ** 2, -star.b);
  const model = grid(45, (x, y) => moffat((x - 22) ** 2 + (y - 22) ** 2));
  // Two synthetic point sources. Iterative demonstration, independent of the protected native rendering.
  function demonstration() {
    const n = 33,
      K = kernel(15, (t) => Math.exp(-t / (2 * 1.94 ** 2)));
    const pair = grid(n, (x, y) => (y === 16 && x === 14 ? 1 : y === 16 && x === 18 ? 0.97 : 0));
    let seed = 818,
      rand = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
    const convolved = scatter(pair, n, K);
    const seen = convolved.map((v) => max(0, v + 0.003 + (0.0019 + 0.022 * v) * (rand() + rand() + rand() - 1.5)));
    let curr = seen.slice();
    const steps = [curr];
    for (let i = 1; i <= 120; i++) {
      const pred = scatter(curr, n, K);
      const corr = scatter(
        seen.map((v, k) => v / max(pred[k], 1e-10)),
        n,
        K,
      );
      curr = curr.map((v, k) => v * corr[k]);
      steps.push(curr);
    }
    return steps.map((s) => {
      const h = max(...s);
      return s.map((v) => v / h);
    });
  }
  let pair: Float64Array[] | undefined,
    values: Float64Array = raw,
    size = 45;
  function compute() {
    size = 45;
    if (chapter === 1) {
      const spread = amounts[1];
      values =
        spread <= 0.001
          ? raw
          : scatter(
              raw,
              45,
              kernel(2 * Math.ceil(spread * 4) + 1, (t) => Math.exp(-t / (2 * spread ** 2))),
            );
    } else if (chapter === 2) values = model;
    else if (chapter === 3) {
      pair ??= demonstration();
      size = 33;
      values = pair[amounts[3]];
    } else values = raw;
  }
  function paintPhoto() {
    if (chapter === 4) return;
    const target = chapter === 0 ? el("sample") : el("spot"),
      con = target.getContext("2d")!;
    const n = 17,
      k = (size - n) / 2;
    target.height = target.width = n;
    const pix = con.createImageData(n, n);
    for (let y = 0; y < n; y++)
      for (let x = 0; x < n; x++) {
        const v = clamp(values[(y + k) * size + x + k]);
        const lum = Math.sqrt(v);
        pix.data.set(
          [6 + 249 * lum, 10 + 245 * Math.pow(lum, 0.89), 20 + 235 * Math.pow(lum, 0.74), 255],
          4 * (x + y * n),
        );
      }
    con.putImageData(pix, 0, 0);
  }
  function sample(x: number, y: number) {
    if (chapter === 2) return moffat(x * x + y * y);
    x += (size - 1) / 2;
    y += (size - 1) / 2;
    const i = Math.floor(x),
      j = Math.floor(y),
      t = x - i,
      u = y - j;
    const a = j * size + i;
    return max(
      0,
      (values[a] * (1 - t) + values[a + 1] * t) * (1 - u) + (values[a + size] * (1 - t) + values[a + size + 1] * t) * u,
    );
  }
  const stops = [
    [0, 14, 32, 55],
    [0.028, 20, 61, 103],
    [0.11, 21, 92, 155],
    [0.24, 29, 150, 199],
    [0.47, 87, 211, 235],
    [0.65, 186, 241, 245],
    [0.81, 255, 194, 109],
    [0.95, 255, 226, 166],
    [1, 255, 251, 226],
  ];
  function rgb(t: number) {
    t = clamp(t);
    const i = max(
        1,
        stops.findIndex((s) => s[0] >= t),
      ),
      a = stops[i - 1],
      b = stops[i],
      m = (t - a[0]) / (b[0] - a[0]);
    return [1, 2, 3].map((c) => a[c] + (b[c] - a[c]) * m);
  }
  const colors = Array.from({ length: 256 }, (_, i) => rgb(i / 255));
  function line(points: number[][], color: string, width = 1, dash: number[] = []) {
    ctx.beginPath();
    for (const [x, y] of points) ctx.lineTo(x, y);
    ctx.setLineDash(dash);
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.stroke();
    ctx.setLineDash([]);
  }
  function polygon(points: number[][], color: string | CanvasGradient) {
    ctx.beginPath();
    for (const [x, y] of points) ctx.lineTo(x, y);
    ctx.closePath();
    ctx.fillStyle = color;
    ctx.fill();
  }
  function legend(x: number, y: number, txt: string, color: string, align: CanvasTextAlign = "center", fs = 12) {
    ctx.font = "550 " + fs + "px Inter, sans-serif";
    ctx.textAlign = align;
    ctx.textBaseline = "middle";
    ctx.fillStyle = color;
    ctx.fillText(txt, x, y);
  }
  function glow(x: number, y: number, r: number, c: string) {
    const rad = ctx.createRadialGradient(x, y, 0, x, y, r);
    rad.addColorStop(0, c);
    rad.addColorStop(1, "transparent");
    ctx.fillStyle = rad;
    ctx.fillRect(x - r, y - r, 2 * r, 2 * r);
  }
  function draw() {
    if (chapter === 4 || root.hidden) return;
    const W = surface.clientWidth,
      H = surface.clientHeight;
    if (!W || !H) return;
    const dpr = clamp(devicePixelRatio || 1, 1.5, 2.4);
    if (surface.width !== Math.round(W * dpr) || surface.height !== Math.round(H * dpr)) {
      surface.width = Math.round(W * dpr);
      surface.height = Math.round(H * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, W, H);
    const sw = clamp(W / 440, 0.77, 1.14);
    const azim = flat ? 0 : az,
      tilt = flat ? 0 : elevation;
    const ca = Math.cos(azim),
      sa = Math.sin(azim),
      si = Math.sin(tilt),
      co = Math.cos(tilt);
    const side = 8,
      room = H - 100,
      scale = min((W - 80) / 22.63, (room * 0.48) / (max(0.05, si) * 11.314));
    const reach = scale * 11.314 * si,
      z = min(room * 0.755, (room - reach) / max(0.01, co));
    const cx = W * 0.5 + (flat ? 0 : 10),
      cy = H * 0.5 + max(0, z * co - reach) * 0.5 + 3;
    const project = (x: number, y: number, h: number) => [
      cx + scale * (ca * x - sa * y),
      cy + scale * si * (sa * x + ca * y) - z * h * co,
    ];
    const label = copy.brightness;
    const width = star.w * Math.sqrt(((amounts[2] / 100) ** (-1 / star.b) - 1) / (2 ** (1 / star.b) - 1));
    const fraction = amounts[2] / 100,
      plane = chapter === 2;
    const col = "#ffd084";
    if (flat) {
      const px = (W - 66) / 16,
        base = H - 49,
        h = H - 108;
      for (let i = 0; i < 5; i++) {
        const Y = base - (h * i) / 4;
        line(
          [
            [33, Y],
            [W - 33, Y],
          ],
          "#233950",
          1,
          [3, 4],
        );
      }
      const ref = [];
      for (let i = -8; i <= 8; i += 0.0625) ref.push([cx + i * px, base - h * sample(i, 0)]);
      const grad = ctx.createLinearGradient(0, base - h, 0, base);
      for (const [t, r, g, b] of stops) grad.addColorStop(1 - t, "rgba(" + r + "," + g + "," + b + ",.7)");
      polygon([[33, base], ...ref, [W - 33, base]], grad);
      line(ref, "#acf1ff", 2);
      if (chapter !== 2)
        for (let i = -8; i <= 8; i++) {
          const X = cx + i * px,
            Y = base - h * sample(i, 0);
          ctx.fillStyle = "#cef7ff";
          ctx.beginPath();
          ctx.arc(X, Y, 2, 0, 2 * PI);
          ctx.fill();
        }
      legend(22, base - h, "1", "#96a9be");
      legend(22, base, "0", "#96a9be");
      for (let i = -8; i <= 8; i += 4)
        legend(cx + i * px, base + 14, String(i) + (i === 8 ? " px" : ""), "#a6b8d2", "center", 11);
      if (plane) {
        const Y = base - h * fraction,
          r = (width * px) / 2;
        line(
          [
            [33, Y],
            [W - 33, Y],
          ],
          "#ffd084a8",
          1,
          [4, 3],
        );
        line(
          [
            [cx - r, Y],
            [cx + r, Y],
          ],
          col,
          2.6,
        );
        for (const a of [-1, 1])
          line(
            [
              [cx + a * r, Y - 6],
              [cx + a * r, Y + 6],
            ],
            col,
            2.5,
          );
        legend(cx, Y - 14, fmt(width) + " px", "#141c26", "center", 13);
        legend(37, Y - 10, Math.round(fraction * 100) + " %", col, "left", 11);
      }
      return;
    }

    glow(cx, cy, scale * 9, "#0e71bb35");
    const corners = [
      [-8, -8],
      [8, -8],
      [8, 8],
      [-8, 8],
    ];
    const square = (h: number) => corners.map(([x, y]) => project(x, y, h));
    const axisX = 16,
      baseY = cy + 8 * scale * si * 0.65,
      topY = max(51, baseY - max(z * co, 76));
    line(
      [
        [axisX, baseY],
        [axisX, topY],
        [axisX - 3, topY + 5],
      ],
      "#5a738f",
    );
    line(
      [
        [axisX, topY],
        [axisX + 3, topY + 5],
      ],
      "#5a738f",
    );
    ctx.save();
    ctx.translate(axisX + 10, (baseY + topY) / 2);
    ctx.rotate(-PI / 2);
    legend(0, 0, label, "#94aecb", "center", 11);
    ctx.restore();
    const sectionY = cy - fraction * z * co;
    const radius = width / 2;
    if (plane) {
      const coords = [
        [-5, -5],
        [5, -5],
        [5, 5],
        [-5, 5],
      ].map(([x, y]) => project(x, y, fraction));
      polygon(coords, "#f5ad3822");
      line([...coords, coords[0]], "#ffcf7e80", 1, [4, 4]);
    }
    // Draw the farthest strips first. Each quadrant is monotone in depth along both grid axes.
    const border = square(0);
    line([...border, border[0]], "#5297cbab", 1.8);
    const n = 64,
      step = 16 / n;
    const flip = Math.abs(sa) > Math.abs(ca);
    const rows = [];
    const uSign = Math.sign(flip ? ca : sa) || 1,
      vSign = Math.sign(flip ? sa : ca) || 1;
    for (let j = 0; j <= n; j++) {
      const row = [];
      for (let i = 0; i <= n; i++) {
        const u = (i * step - side) * uSign,
          v = (j * step - side) * vSign;
        const x = flip ? v : u,
          y = flip ? u : v,
          ht = sample(x, y),
          [a, b] = project(x, y, ht);
        row.push([a, b, ht]);
      }
      rows.push(row);
    }
    ctx.lineJoin = "round";
    for (let j = 0; j < n; j++) {
      let last = rows[j],
        next = rows[j + 1];
      for (let i = 0; i < n; i++) {
        const A = last[i],
          B = last[i + 1],
          C = next[i + 1],
          D = next[i],
          v = (A[2] + B[2] + C[2] + D[2]) / 4;
        const [r, g, b] = colors[clamp(Math.round(v * 255), 0, 255)];
        const light = clamp(1.03 + (A[2] + D[2] - C[2] - B[2]) * 0.63 + (C[2] + D[2] - A[2] - B[2]) * 0.92, 0.66, 1.17);
        const ink = "rgb(" + Math.round(r * light) + "," + Math.round(g * light) + "," + Math.round(b * light) + ")";
        polygon([A, B, C, D], ink);
        ctx.lineWidth = 0.72;
        ctx.strokeStyle = ink;
        ctx.stroke();
        if (i % 4 === 0 || (v > 0.018 && i % 2 === 0))
          line([A, D], v > 0.7 ? "#fff5cd99" : v > 0.018 ? "#99e4ff99" : "#5288bd94", v > 0.018 ? 0.7 : 0.65);
        if (j % 4 === 0 || (v > 0.018 && j % 2 === 0))
          line([A, B], v > 0.7 ? "#fff5cda6" : v > 0.018 ? "#a1edff9e" : "#5288bd94", v > 0.018 ? 0.72 : 0.67);
      }
    }

    const height = chapter === 1 ? max(...values) : 1;
    const top = project(0, 0, height);
    if (chapter !== 3) glow(top[0], top[1] + 4, 42 * sw, height > 0.65 ? "#ffd88e3d" : "#83dfff2a");
    if (plane) {
      const cut = (t: number) => [cx + radius * scale * Math.cos(t), sectionY + radius * scale * si * Math.sin(t)];
      const arc = (start: number) => Array.from({ length: 61 }, (_, i) => cut(start + (i * PI) / 60));
      const rim = [
        [-5, -5],
        [5, -5],
        [5, 5],
        [-5, 5],
      ].map(([x, y]) => project(x, y, fraction));
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, sectionY, W, H - sectionY);
      ctx.clip();
      polygon(rim, "#ffcb651e");
      line([...rim, rim[0]], "#ffcf7e9c", 0.85, [4, 4]);
      ctx.restore();
      line(arc(PI), "#fbd08ba0", 1.2, [3, 3]);
      line(arc(0), col, 2.1);
      const a = radius * scale;
      const dim = sectionY + radius * scale * si + 13;
      for (const sign of [-1, 1])
        line(
          [
            [cx + sign * a, sectionY],
            [cx + sign * a, dim + 4],
          ],
          col,
          1.25,
        );
      line(
        [
          [cx - a, dim],
          [cx + a, dim],
        ],
        col,
        1.8,
      );
      const tx = min(W - 37, max(cx + a + 39, W * 0.76));
      line(
        [
          [cx + a + 3, sectionY],
          [tx - 31, sectionY],
        ],
        "#ffc766da",
        1.1,
        [3, 3],
      );
      ctx.fillStyle = "#322a20";
      ctx.beginPath();
      ctx.roundRect(tx - 31, sectionY - 12, 62, 24, 5);
      ctx.fill();
      legend(tx, sectionY, fmt(width) + " px", col, "center", 13);
    }
  }
  function refresh() {
    compute();
    paintPhoto();
    draw();
  }
  function caption() {
    let s = "";
    switch (chapter) {
      case 0:
        s = copy.star;
        break;
      case 1:
        s = copy.blur;
        break;
      case 2:
        s = amounts[2] === 50 ? copy.halfway : copy.slice;
        break;
      case 3:
        s =
          amounts[3] === 0
            ? copy.doubleStar
            : amounts[3] < 28
              ? copy.iterate
              : amounts[3] < 80
                ? copy.peaks
                : copy.artefact;
        break;
      case 4:
        s = copy.compare;
        break;
    }
    el("caption").innerHTML = s;
  }
  function options() {
    const ch = chapter;
    el("settings").hidden = ![1, 2, 3].includes(ch);
    el("half").hidden = ch !== 2;
    if (ch === 1 || ch === 2 || ch === 3) {
      const [lo, hi, step, t] = (
        [null, [0, 3, 0.1, copy.addedBlur], [20, 80, 1, copy.sliceHeight], [0, 120, 1, copy.iterations]] as const
      )[ch]!;
      Object.assign(el("slider"), { min: lo, max: hi, step, value: amounts[ch] });
      text("param", t);
    }
    text("side", flat ? copy.relief : copy.side);
    el("side").setAttribute("aria-pressed", String(flat));
    text("gesture span", flat ? copy.section : copy.rotate);
    el("gesture svg").style.display = flat ? "none" : "";
    title("reset", copy.reset);
    title("mesh", copy.graphLabel);
    title("half", copy.returnHalf);
  }
  function updateExperiment() {
    const k = chapter,
      x = amounts[k];
    if (k > 0 && k < 4) {
      el("slider").value = String(x);
      const val = k === 2 ? displayPercent(x) : k === 3 ? String(x) : fmt(x) + " px";
      text("value", val);
      el("slider").setAttribute("aria-valuetext", k === 1 ? copy.sigma + val : val);
      el("half").disabled = k === 2 && x === 50;
      text("half", copy.half);
    }
    if (k === 4) updateCut();
    else refresh();
    caption();
  }
  function choose(ch: number) {
    chapter = ch;
    az = ch === 3 ? -0.2 : -0.57;
    elevation = ch === 3 ? 0.34 : 0.4;
    flat = false;
    text("question", copy.questions[ch]);
    el("scene").hidden = ch === 4;
    el("compare").hidden = ch !== 4;
    el("finder").hidden = el("field").hidden = ch !== 0;
    el("spot").hidden = ch === 0;
    for (const name of ["photoTag", "origin", "graphTag"] as const) text(name, copy[name][ch] || "");
    options();
    updateExperiment();
  }
  el("field").alt = copy.field;
  text("about p", copy.about);
  el("half").onclick = () => {
    pause(true);
    amounts[2] = 50;
    updateExperiment();
    el("slider").focus({ preventScroll: true });
  };
  el("slider").oninput = () => {
    pause(true);
    amounts[chapter] = +el("slider").value;
    updateExperiment();
  };
  el("side").onclick = () => {
    pause(true);
    flat = !flat;
    options();
    draw();
  };
  el("reset").onclick = () => {
    pause(true);
    az = chapter === 3 ? -0.2 : -0.57;
    elevation = chapter === 3 ? 0.34 : 0.4;
    flat = false;
    options();
    draw();
  };
  el("after").alt = copy.after;
  el("before").alt = copy.before;

  function animate(chapter: number, phase: number) {
    const t = phase,
      curve = (p: number) => 0.5 - 0.5 * Math.cos(clamp(p) * PI);
    switch (chapter) {
      case 0:
        elevation = 1.48 - 1.08 * curve(t * 1.7);
        az = -0.57 * curve(t * 1.5) + 0.52 * Math.sin(PI * t);
        draw();
        break;
      case 1:
        amounts[1] = Math.round(26 * (curve(1.9 * t) - curve(2.4 * (t - 0.58)))) / 10;
        updateExperiment();
        break;
      case 2:
        amounts[2] = Math.round(80 - 60 * curve(2.5 * t) + 30 * curve(3.2 * (t - 0.4)));
        updateExperiment();
        break;
      case 3:
        amounts[3] = Math.round(120 * curve((t - 0.1) * 1.25));
        updateExperiment();
        break;
      case 4:
        amounts[4] = Math.round(94 - 88 * curve(1.7 * t) + 41 * curve(2.6 * (t - 0.61)));
        updateCut();
        break;
    }
  }

  function updateCut() {
    setCut(amounts[4]);
  }
  ui.compareImages(copy.leftLabel, copy.rightLabel, (v) => {
    pause(true);
    amounts[4] = v;
    updateCut();
  });
  rotation(
    surface,
    (x, y) => {
      pause(true);
      flat = false;
      options();
      az += x * 0.012;
      elevation = clamp(elevation + y * 0.009, 0.12, 1.52);
      draw();
    },
    () => el("reset").click(),
  );
  const lesson = player(ui, signal, {
    chapters: copy.chapters,
    duration: [6500, 7000, 7700, 9700, 7500],
    select: choose,
    animate,
    draw,
    principle,
  });
  const { pause } = lesson;
  el("field").onload = lesson.draw;
  return lesson;
}
