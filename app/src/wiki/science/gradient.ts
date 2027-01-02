import { displayPercent, display, t } from "../../i18n/session";
import { scienceCopy } from "./copy";
import { layout, player, rotation } from "./player";
import fr from "./fr/gradient.json";
import en from "./en/gradient.json";
import before from "./assets/gradient-before.jpg";
import after from "./assets/gradient-after.jpg";
import skyData from "./assets/sky.json";
import linear from "./assets/gradient.bin?url";
type Pen = CanvasRenderingContext2D;

const copy = scienceCopy("gradient", fr, en);
const min = Math.min,
  max = Math.max,
  PI = Math.PI;
const clamp = (v: number, a = 0, b = 1) => max(a, min(b, v));
const fmt = (v: number) => display.number(v, { minimumFractionDigits: 1, maximumFractionDigits: 1 });

export async function mount(root: HTMLElement, signal: AbortSignal, principle: () => void) {
  // Réduction linéaire de NGC 6960, trois canaux compactés par une courbe asinh.
  const response = await fetch(linear, { signal });
  if (!response.ok) throw new Error(response.statusText);
  const encoded = new Uint8Array(await response.arrayBuffer());
  if (signal.aborted) return;
  if (encoded.length !== 400 * 260 * 3) throw new RangeError("NGC 6960");
  const ui = layout(
    root,
    `<div id="sci-plate"><div class="science-photo-header"><b>NGC 6960</b><span id="sci-origin"></span></div>
  <div id="sci-field-box"><img id="sci-field" alt=""><canvas id="sci-process" width="400" height="260" hidden></canvas><canvas id="sci-marks" role="img"></canvas></div>
  <div id="sci-key"></div>
  <div id="sci-meter" hidden><span id="sci-meterTitle"></span><strong id="sci-difference"></strong><small id="sci-meterNote"></small></div></div>`,
    `<div class="science-switches" id="sci-manual" hidden>
    <button id="sci-sky"></button><button id="sci-nebula"></button>
    <label><input id="sci-showCorrected" type="checkbox"><span></span></label>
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
  el("field").src = before;
  el("selection").innerHTML = '<button id="sci-whole"></button><button id="sci-kept"></button>';
  const overlay = el("marks"),
    pen = overlay.getContext("2d")!;
  let az = -0.36,
    elevation = 0.44,
    cut = 49,
    power = 60,
    showAll = false,
    lift = 1,
    selected = [60, 8];
  const grid = new Map(skyData.grid.map((r) => [r[1] * 80 + r[0], r.slice(2)]));
  const fixed = [
      [14, 9],
      [17, 40],
      [70, 35],
    ],
    safe = [60, 8],
    filament = [42, 9];
  const sites = () => [...fixed, selected].map(([u, v]) => [u / 80, v / 52, ...grid.get(v * 80 + u)!]);
  const A = skyData.points.find((p) => p[0] === 0.14575 && p[1] > 0.46 && p[1] < 0.48)!;
  const B = skyData.points.find((p) => p[0] === 0.812375 && p[1] > 0.46 && p[1] < 0.48)!;
  const ref = skyData.ref;
  const level = ([a, b, c, u = 0, v = 0, w = 0]: number[], x: number, y: number) =>
    a + x * (b + u * x + w * y) + y * (c + v * y);
  // Le plan passe au plus près des quatre mesures. Le moteur prend la médiane supérieure comme référence.
  function fitted(positions: number[][]) {
    const xm = positions.reduce((s, p) => s + p[0], 0) / 4,
      ym = positions.reduce((s, p) => s + p[1], 0) / 4;
    return [0, 1, 2].map((c) => {
      let xx = 0,
        xy = 0,
        yy = 0,
        xz = 0,
        yz = 0,
        zm = 0;
      for (const p of positions) {
        const x = p[0] - xm,
          y = p[1] - ym,
          z = p[c + 2];
        xx += x * x;
        xy += x * y;
        yy += y * y;
        xz += x * z;
        yz += y * z;
        zm += z / 4;
      }
      const b = (yy * xz - xy * yz) / (xx * yy - xy * xy),
        d = (xx * yz - xy * xz) / (xx * yy - xy * xy);
      const a = zm - b * xm - d * ym;
      const offset = positions.map(([x, y]) => a + b * x + d * y).sort((a, b) => a - b)[2];
      return { model: [a, b, d], delta: [a - offset, b, d] };
    });
  }
  let manualFit = fitted(sites());
  function skyHeight(x: number, y: number) {
    if (chapter === 2) return level(manualFit[1].model, x, y);
    return level(skyData.coeff[1], x, y) * (chapter === 3 ? 1 - power / 100 : 1);
  }
  const pixels = Float32Array.from(encoded, (x) => 730 * Math.sinh((x * 7.6) / 255 - 1.62));
  const proc = el("process"),
    pc = proc.getContext("2d")!,
    preview = pc.createImageData(400, 260);
  function renderCorrection() {
    const native = chapter === 3,
      a = native ? power / 100 : 1;
    const models = native ? skyData.coeff : manualFit.map((f) => f.delta);
    const data = preview.data,
      rgb = new Float64Array(3);
    for (let y = 0, k = 0, i = 0; y < 260; y++)
      for (let x = 0; x < 400; x++) {
        const u = (x + 0.5) / 400,
          v = (y + 0.5) / 260;
        for (let c = 0; c < 3; c++) rgb[c] = pixels[k++] - a * level(models[c], u, v);
        const mid = (rgb[0] + rgb[1] + rgb[2]) / 3;
        for (let j = 0; j < 3; j++) {
          const h = max(0, (rgb[j] - mid) * 1.5 + mid + 630);
          data[i++] = (255 * h) / (h + 2350);
        }
        data[i++] = 255;
      }
    pc.putImageData(preview, 0, 0);
  }
  const ice = "#89d5ff",
    gold = "#ffd084",
    mint = "#67e7ae";
  function frame(canvas: HTMLCanvasElement, context: Pen) {
    const w = canvas.clientWidth,
      h = canvas.clientHeight;
    if (!w || !h) return null;
    const r = clamp(devicePixelRatio || 1, 1.8, 2.4);
    if (canvas.width !== Math.round(w * r) || canvas.height !== Math.round(h * r)) {
      canvas.width = Math.round(w * r);
      canvas.height = Math.round(h * r);
    }
    context.setTransform(r, 0, 0, r, 0, 0);
    context.clearRect(0, 0, w, h);
    context.lineJoin = "round";
    context.lineCap = "round";
    return [w, h];
  }
  function trace(g: Pen, pts: number[][], col: string, width = 1, dash: number[] = []) {
    g.beginPath();
    for (const [x, y] of pts) g.lineTo(x, y);
    g.lineWidth = width;
    g.strokeStyle = col;
    g.setLineDash(dash);
    g.stroke();
    g.setLineDash([]);
  }
  function polygon(pts: number[][], fill: string | CanvasGradient) {
    ctx.beginPath();
    for (const [x, y] of pts) ctx.lineTo(x, y);
    ctx.closePath();
    ctx.fillStyle = fill;
    ctx.fill();
  }
  function dot(g: Pen, x: number, y: number, r: number, bg: string, outline = "#061524dd", lw = 1) {
    g.beginPath();
    g.arc(x, y, r, 0, PI * 2);
    g.fillStyle = bg;
    g.fill();
    g.strokeStyle = outline;
    g.lineWidth = lw;
    g.stroke();
  }
  function label(
    g: Pen,
    x: number,
    y: number,
    name: string,
    color: string,
    align: CanvasTextAlign = "center",
    fs = 12,
  ) {
    g.font = "550 " + fs + "px Inter, sans-serif";
    g.textAlign = align;
    g.textBaseline = "middle";
    g.fillStyle = color;
    g.fillText(name, x, y);
  }
  function flag(g: Pen, x: number, y: number, name: string, col: string, top = false) {
    const h = top ? 14 : 16;
    dot(g, x, y, 4, col, "#061322", 1.4);
    trace(
      g,
      [
        [x, y - 3],
        [x, y - h],
      ],
      col,
      1.3,
    );
    dot(g, x, y - h - 7, 9.5, col, "#071625", 1.2);
    label(g, x, y - h - 6.5, name, "#071524", "center", 11);
  }
  function ring(g: Pen, x: number, y: number, last = false) {
    g.lineWidth = 3.5;
    g.strokeStyle = "#020916bb";
    if (!last) {
      g.strokeRect(x - 4, y - 4, 8, 8);
      g.lineWidth = 1.6;
      g.strokeStyle = ice;
      g.strokeRect(x - 4, y - 4, 8, 8);
      return;
    }
    dot(g, x, y, 10, "#00000018", "#0a121b", 4);
    dot(g, x, y, 10, "#0000", gold, 2.2);
    dot(g, x, y, 2.1, gold);
  }
  function markPhoto() {
    const box = frame(overlay, pen);
    if (!box) return;
    const [w, h] = box;
    if (chapter === 1) {
      if (showAll)
        for (let y = 0; y < 16; y++)
          for (let x = 0; x < 24; x++)
            dot(pen, ((x + 0.5) * w) / 24, ((y + 0.5) * h) / 16, 1.55, "#c7cddaa6", "#06080eaa", 0.7);
      for (const [x, y] of skyData.points) dot(pen, x * w, y * h, min(3, w / 122), mint, "#052521", 1);
    } else if (chapter === 2) {
      sites().forEach(([x, y], i) => {
        if (i === 3) {
          pen.strokeStyle = gold;
          pen.lineWidth = 1.2;
          pen.strokeRect((x - 1 / 160) * w, (y - 1 / 104) * h, w / 80, h / 52);
        }
        ring(pen, x * w, y * h, i === 3);
      });
    } else {
      flag(pen, A[0] * w, A[1] * h, "A", ice);
      flag(pen, B[0] * w, B[1] * h, "B", gold);
    }
  }
  const shades = [
    [23, 70, 152],
    [31, 129, 201],
    [71, 191, 218],
    [161, 227, 212],
    [251, 215, 137],
    [252, 154, 66],
  ];
  function heat(h: number, alpha = 1) {
    const n = clamp((h + 770) / 1820) * 4.999,
      i = Math.floor(n),
      f = n - i;
    const a = shades[i],
      b = shades[i + 1];
    return "rgba(" + a.map((v, k) => Math.round(v + (b[k] - v) * f)).join(",") + "," + alpha + ")";
  }
  function path<T>(fn: (x: number) => T, n = 32) {
    return Array.from({ length: n + 1 }, (_, i) => fn(i / n));
  }
  const corners = [
    [0, 0],
    [1, 0],
    [1, 1],
    [0, 1],
  ];
  function section(w: number, h: number) {
    const xs = chapter === 2 ? selected[1] / 52 : A[1];
    const limits = path((t) => skyHeight(t, xs));
    const lo = min(-850, ...limits),
      hi = max(1170, ...limits),
      span = hi - lo;
    const project = (t: number, z: number) => [32 + t * (w - 65), 55 + ((hi - z) * (h - 121)) / span];
    const y0 = project(0.5, 0)[1];
    const curve = path((t) => project(t, skyHeight(t, xs)));
    const floor = h - 66;
    const fill = ctx.createLinearGradient(0, 55, 0, floor);
    for (let i = 0; i <= 10; i++) fill.addColorStop(i / 10, heat(hi - (i / 10) * span, 0.42));
    polygon([[32, floor], ...curve, [w - 33, floor]], fill);
    trace(
      ctx,
      [
        [32, floor],
        [w - 33, floor],
      ],
      "#354458",
    );
    for (const m of [0.25, 0.5, 0.75]) trace(ctx, [project(m, lo), project(m, hi)], "#354458", 1, [2, 4]);
    trace(
      ctx,
      [
        [32, y0],
        [w - 33, y0],
      ],
      "#c5dafa90",
      1,
      [4, 4],
    );
    if (chapter === 2) {
      trace(
        ctx,
        path((x) => project(x, level(skyData.coeff[1], x, xs))),
        "#c3d6f7",
        1.4,
        [4, 4],
      );
      const [x, y] = project(selected[0] / 80, skyHeight(selected[0] / 80, xs));
      ring(ctx, x, y, true);
    }
    for (let i = 1; i < curve.length; i++) trace(ctx, [curve[i - 1], curve[i]], heat(skyHeight(i / 32, xs)), 3);
    if (chapter !== 2)
      for (const [p, txt, c] of [
        [A, "A", ice],
        [B, "B", gold],
      ] as const) {
        const [x, y] = project(p[0], skyHeight(p[0], xs));
        dot(ctx, x, y, 10, c);
        label(ctx, x, y + 0.5, txt, "#0b1725", "center", 11);
      }
    label(ctx, 32, floor + 15, copy.left, "#adbed4", "left", 11);
    label(ctx, w - 33, floor + 15, copy.right, "#adbed4", "right", 11);
  }
  function draw() {
    if (chapter === 4 || root.hidden) return;
    const box = frame(surface, ctx);
    if (!box) return;
    const [w, h] = box;
    if (flat) {
      section(w, h);
      return;
    }
    const a = Math.cos(az),
      b = Math.sin(az),
      s = Math.sin(elevation),
      c = Math.cos(elevation);
    const transform = (x: number, y: number, z: number) => [
      (x - 0.5) * a - (y - 0.5) * b * 0.65,
      ((x - 0.5) * b + (y - 0.5) * a * 0.65) * s - z * c,
    ];
    const zAt = (x: number, y: number) => 0.29 + skyHeight(x, y) * 0.000156;
    let low = 0,
      high = 0,
      wide = 0;
    for (let j = 0; j <= 8; j++)
      for (let i = 0; i <= 10; i++)
        for (const z of [0, 0.45, 0.17, zAt(i / 10, j / 8)]) {
          const [u, v] = transform(i / 10, j / 8, z);
          wide = max(wide, Math.abs(u));
          low = min(low, v);
          high = max(high, v);
        }
    const scaleX = (w - 54) / (wide * 2),
      scaleY = min(scaleX, (h - 103) / (high - low));
    const at = (x: number, y: number, z = 0): [number, number] => {
      const [u, v] = transform(x, y, z);
      return [w * 0.5 + 6 + u * scaleX, (h + 8) * 0.5 + (v - (low + high) * 0.5) * scaleY];
    };
    const top = (x: number, y: number) => at(x, y, zAt(x, y) * lift);
    const bottom = corners.map((v) => at(v[0], v[1]));
    const image = proc.hidden ? el("field") : proc;
    const [x0, y0] = bottom[0],
      [x1, y1] = bottom[1],
      [x2, y2] = bottom[3];
    if (!proc.hidden || el("field").naturalWidth) {
      ctx.save();
      ctx.transform(x1 - x0, y1 - y0, x2 - x0, y2 - y0, x0, y0);
      ctx.globalAlpha = 0.95;
      ctx.drawImage(image, 0, 0, 1, 1);
      ctx.restore();
    }
    trace(ctx, [...bottom, bottom[0]], "#99bedd9b", 1.2);
    for (const p of corners) trace(ctx, [at(p[0], p[1]), top(p[0], p[1])], "#adcbe596", 0.95, [3, 4]);
    if (chapter === 0 || chapter === 3) {
      for (const [p, col] of [
        [A, ice],
        [B, gold],
      ] as const) {
        const q = at(p[0], p[1]);
        dot(ctx, q[0], q[1], 3.8, col);
        trace(ctx, [q, top(p[0], p[1])], col, 1.15, [2, 4]);
      }
    }
    const cols = 40,
      rows = 24;
    for (let j = 0; j < rows; j++)
      for (let i = 0; i < cols; i++) {
        const u = i / cols,
          v = j / rows,
          m = (i + 1) / cols,
          n = (j + 1) / rows;
        const pts = [top(u, v), top(m, v), top(m, n), top(u, n)];
        const color = heat(skyHeight((i + 0.5) / cols, (j + 0.5) / rows), 0.84);
        polygon(pts, color);
        ctx.strokeStyle = color;
        ctx.lineWidth = 0.68;
        ctx.stroke();
      }
    for (let i = 0; i <= 20; i++)
      trace(
        ctx,
        path((v) => top(i / 20, v), 16),
        i % 20 === 0 ? "#d8f6ffda" : "#def9ff75",
        i % 20 === 0 ? 1.05 : 0.65,
      );
    for (let i = 0; i <= 12; i++)
      trace(
        ctx,
        path((u) => top(u, i / 12), 24),
        i % 12 === 0 ? "#d8f6ffda" : "#def9ff75",
        i % 12 === 0 ? 1.05 : 0.65,
      );
    if (chapter === 1) {
      for (const [x, y, , g] of skyData.points)
        dot(ctx, ...at(x, y, (0.29 + g * 0.000156) * lift), 1.85, mint, "#07302f", 0.75);
    } else if (chapter === 2) {
      sites().forEach(([x, y, , g], i) => {
        const p = top(x, y),
          q = at(x, y, 0.29 + g * 0.000156);
        trace(ctx, [p, q], i === 3 ? gold : ice, 1.5, [2, 2]);
        ring(ctx, ...p, i === 3);
      });
    } else {
      for (const [p, txt, col] of [
        [A, "A", ice],
        [B, "B", gold],
      ] as const)
        flag(ctx, ...top(p[0], p[1]), txt, col, true);
    }
    const x = 12,
      mid = h / 2;
    trace(
      ctx,
      [
        [x, mid + 43],
        [x, mid - 42],
        [x - 3, mid - 36],
      ],
      "#7895b6",
    );
    trace(
      ctx,
      [
        [x, mid - 42],
        [x + 3, mid - 36],
      ],
      "#7895b6",
    );
    ctx.save();
    ctx.translate(x + 9, mid);
    ctx.rotate(-PI / 2);
    label(ctx, 0, 0, copy.brightness, "#a4bdd9", "center", 11);
    ctx.restore();
  }
  function redraw() {
    markPhoto();
    draw();
  }
  function refresh() {
    manualFit = fitted(sites());
    proc.hidden = !(chapter === 3 || (chapter === 2 && el("showCorrected").checked));
    if (!proc.hidden) renderCorrection();
    redraw();
  }

  const same = (p: number[], q: number[]) => p[0] === q[0] && p[1] === q[1];
  function caption() {
    let s = "";
    switch (chapter) {
      case 0:
        s = copy.slope;
        break;
      case 1:
        s = showAll ? copy.all : copy.kept;
        break;
      case 2: {
        const [x, y, , m] = sites()[3],
          diff = m - level(skyData.coeff[1], x, y);
        const bad = same(selected, filament);
        const strong = diff > 410,
          manual = el("showCorrected").checked;
        s = bad
          ? manual
            ? copy.excess
            : copy.contaminated
          : same(selected, safe)
            ? copy.safe
            : strong
              ? copy.strong
              : diff < -150
                ? copy.low
                : copy.normal;
        break;
      }
      case 3:
        s = power === 100 ? copy.corrected : copy.correct;
        break;
      case 4:
        s = copy.compare;
        break;
    }
    el("caption").innerHTML = s;
  }
  function options() {
    text("side", flat ? copy.relief : copy.side);
    el("side").setAttribute("aria-pressed", String(flat));
    text("gesture span", flat ? (chapter === 2 ? copy.dotted : copy.profile) : copy.rotate);
    el("gesture svg").style.display = flat ? "none" : "";
    title("reset", copy.reset);
    title("mesh", copy.graphLabel);
  }
  function updateExperiment() {
    if (chapter === 4) {
      updateCut();
      caption();
      return;
    }
    const k = chapter;
    el("slider").value = String(power);
    text("value", displayPercent(power));
    el("slider").setAttribute("aria-valuetext", displayPercent(power));
    el("whole").setAttribute("aria-pressed", String(showAll));
    el("kept").setAttribute("aria-pressed", String(!showAll));
    el("sky").setAttribute("aria-pressed", String(same(selected, safe)));
    el("nebula").setAttribute("aria-pressed", String(same(selected, filament)));
    if (k === 2) {
      const [x, y, , m] = sites()[3],
        estimate = level(skyData.coeff[1], x, y);
      const delta = (100 * (m - estimate)) / (ref[1] + estimate);
      const diff = Math.abs(delta) < 0.05 ? "≈ 0" : (delta > 0 ? "+" : "−") + fmt(Math.abs(delta));
      text("meterTitle", copy.ring);
      text("difference", t("common.percent", { value: diff }).replace(" ", "\u00a0") + copy.light);
      text("meterNote", copy.estimate);
    }
    const key = (a: string, b: string, c: string, d: string) =>
      '<span><i class="' + a + '">' + b + "</i>" + c + "</span>" + d;
    const first = k === 3 ? copy.areaA : copy.darker,
      last = k === 3 ? copy.areaB : copy.brighter;
    el("key").innerHTML =
      k === 1
        ? key("dot", "", copy.accepted, showAll ? key("dot gray", "", copy.excluded, "") : "")
        : k === 2
          ? key("sq", "", copy.fixed, key("mover", "", copy.movable, ""))
          : key("", "A", first, key("bright", "B", last, ""));
    text(
      "origin",
      k === 2 ? (el("showCorrected").checked ? copy.preview : copy.manual) : k === 3 ? copy.processed : copy.shots,
    );
    if (k === 2) title("marks", copy.move + " " + selected.join(", "));
    refresh();
    caption();
  }
  function choose(ch: number) {
    chapter = ch;
    az = -0.36;
    elevation = 0.44;
    flat = false;
    lift = 1;
    text("question", copy.questions[ch]);
    el("lesson").hidden = ch !== 0 && ch !== 2;
    el("lesson").innerHTML = ch === 0 ? copy.glow : copy.lesson;
    el("meter").hidden = ch !== 2;
    el("key").hidden = ch === 2;
    el("scene").hidden = ch === 4;
    el("compare").hidden = ch !== 4;
    el("settings").hidden = ch !== 3;
    el("manual").hidden = ch !== 2;
    el("selection").hidden = ch !== 1;
    overlay.classList.toggle("manual", ch === 2);
    overlay.tabIndex = ch === 2 ? 0 : -1;
    overlay.removeAttribute("title");
    overlay.setAttribute("aria-label", copy.marks);
    text("graphTag", copy.graphs[ch] || "");
    options();
    updateExperiment();
  }
  el("field").alt = copy.field;
  text("param", copy.intensity);
  text("whole", copy.allPatches);
  text("kept", copy.keptSky);
  text("sky", copy.sky);
  text("nebula", copy.filament);
  text("manual label span", copy.correctedPreview);
  text("about p", copy.about);
  el("slider").oninput = () => {
    pause(true);
    power = +el("slider").value;
    updateExperiment();
  };
  el("whole").onclick = () => {
    pause(true);
    showAll = true;
    updateExperiment();
  };
  el("kept").onclick = () => {
    pause(true);
    showAll = false;
    updateExperiment();
  };
  el("showCorrected").onchange = () => {
    pause(true);
    updateExperiment();
  };
  el("nebula").onclick = () => {
    pause(true);
    selected = filament;
    updateExperiment();
  };
  el("sky").onclick = () => {
    pause(true);
    selected = safe;
    updateExperiment();
  };
  function usable(x: number, y: number) {
    return x >= 1 && y >= 1 && x <= 79 && y <= 51 && grid.has(80 * y + x) && !fixed.some((p) => same(p, [x, y]));
  }
  function locate(e: PointerEvent) {
    const r = overlay.getBoundingClientRect();
    const x = clamp(((e.clientX - r.left) * 80) / r.width, 1, 79),
      y = clamp(((e.clientY - r.top) * 52) / r.height, 1, 51);
    let q = [Math.round(x), Math.round(y)];
    if (!usable(q[0], q[1])) {
      let best = Infinity;
      for (const [u, v] of skyData.grid) {
        const d = (u - x) ** 2 + (v - y) ** 2;
        if (d < best && usable(u, v)) {
          q = [u, v];
          best = d;
        }
      }
    }
    if (!same(q, selected)) {
      selected = q;
      updateExperiment();
    }
  }
  overlay.onpointerdown = (e) => {
    if (chapter !== 2 || !e.isPrimary || e.button !== 0) return;
    pause(true);
    overlay.setPointerCapture(e.pointerId);
    locate(e);
  };
  overlay.onpointermove = (e) => {
    if (chapter === 2 && overlay.hasPointerCapture(e.pointerId)) locate(e);
  };
  overlay.onkeydown = (e) => {
    if (chapter !== 2) return;
    const m = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!m) return;
    pause(true);
    e.preventDefault();
    for (let jump = e.shiftKey ? 4 : 1; jump < 80; jump++) {
      const q = [selected[0] + jump * m[0], selected[1] + jump * m[1]];
      if (usable(q[0], q[1])) {
        selected = q;
        updateExperiment();
        break;
      }
    }
  };
  el("side").onclick = () => {
    pause(true);
    flat = !flat;
    options();
    draw();
  };
  el("reset").onclick = () => {
    pause(true);
    az = -0.36;
    elevation = 0.44;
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
        lift = 0.025 + 0.975 * curve(t * 2.7);
        az = -0.36 + 0.49 * Math.sin(2 * PI * t);
        elevation = 0.44 + 0.28 * (1 - curve(t * 2));
        draw();
        break;
      case 1: {
        const all = t < 0.42;
        if (showAll !== all) {
          showAll = all;
          updateExperiment();
        }
        elevation = 0.44 + 0.36 * Math.sin(PI * t);
        draw();
        break;
      }
      case 2: {
        const r = curve((t - 0.18) * 4.2) - curve((t - 0.72) * 5.5);
        const v = [Math.round(60 - 18 * r), Math.round(8 + r)];
        const corrected = t > 0.5;
        if (!same(selected, v) || el("showCorrected").checked !== corrected) {
          el("showCorrected").checked = corrected;
          selected = v;
          updateExperiment();
        }
        break;
      }
      case 3: {
        const v = Math.round(100 * curve((t - 0.08) * 1.45));
        if (power !== v) {
          power = v;
          updateExperiment();
        }
        break;
      }
      case 4:
        cut = Math.round(94 - 88 * curve(1.7 * t) + 43 * curve(2.6 * (t - 0.61)));
        updateCut();
        break;
    }
  }

  function updateCut() {
    setCut(cut);
  }
  ui.compareImages(copy.leftLabel, copy.rightLabel, (v) => {
    pause(true);
    cut = v;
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
    duration: [7000, 6300, 11100, 7600, 7600],
    select: choose,
    animate,
    draw: redraw,
    principle,
  });
  const { pause } = lesson;
  el("field").onload = lesson.draw;
  return lesson;
}
