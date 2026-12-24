import { t as translate } from "../../i18n/session";
// Poses recalées sur NGC 6960. Dernière colonne couverte et centre de la même étoile dans l'extrait.
export function drawPlanes(ctx: CanvasRenderingContext2D, photos: HTMLImageElement[], progress: number) {
  const ends = [225, 266, 318];
  function line(x1: number, y1: number, x2: number, y2: number, color: string, width = 1, dash: number[] = []) {
    ctx.save();
    ctx.beginPath();
    ctx.setLineDash(dash);
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
    ctx.restore();
  }
  function label(t: string, x: number, y: number, color = "#e8ecf4", bg = "#090e18ee") {
    ctx.save();
    ctx.font = "600 15px system-ui";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const w = ctx.measureText(t).width + 16;
    ctx.beginPath();
    ctx.roundRect(x - w / 2, y - 13, w, 26, 6);
    ctx.fillStyle = bg;
    ctx.fill();
    ctx.fillStyle = color;
    ctx.fillText(t, x, y);
    ctx.restore();
  }
  const smooth = (v: number) => {
    v = Math.max(0, Math.min(1, v));
    return v * v * (3 - 2 * v);
  };

  const t = smooth((progress - 0.06) / 0.6),
    f = smooth((progress - 0.64) / 0.2);
  ctx.setTransform(3, 0, 0, 3, 0, 0);
  ctx.clearRect(0, 0, 410, 254);
  const a = 0.976 + 0.214 * t,
    b = -0.17 * (1 - t),
    c = 0.47 * (1 - t),
    d = 0.385 + 0.805 * t,
    x = 12;
  const at = (i: number) => (56 + i * 69) * (1 - t) + 34 * t;
  const gold = "#ffd084",
    white = "#eaf3ff",
    blue = "#8fc9ff";
  const point = (i: number) => [x + a * 207.5 + c * 89.5, at(i) + b * 207.5 + d * 89.5];
  for (let i = 2; i >= 0; i--) {
    ctx.save();
    ctx.transform(a, b, c, d, x, at(i));
    if (photos[i].naturalWidth) {
      ctx.shadowColor = "#000d";
      ctx.shadowBlur = 23 * (1 - t);
      ctx.shadowOffsetY = 16 * (1 - t);
      ctx.drawImage(photos[i], 0, 0);
      ctx.shadowColor = "transparent";
    }
    ctx.strokeStyle = ["#b5deff", "#87b8df", "#7190b1"][i];
    ctx.lineWidth = 1.6;
    ctx.strokeRect(0, 0, ends[i], 148);
    ctx.fillStyle = gold;
    ctx.fillRect(ends[i] - 1.25, 0, 2.5, 148);
    ctx.restore();
  }
  if (f > 0) {
    ctx.save();
    ctx.globalAlpha = f;
    for (let i = 0; i < 3; i++) {
      const l = x + a * (ends[i - 1] || 0),
        r = x + a * ends[i],
        m = (l + r) / 2;
      ctx.fillStyle = ["#8fc9ff18", "#ffd08430", "#ffb1465c"][i];
      ctx.fillRect(l, 34, r - l, 176);
      line(l + 3, 23, r - 3, 23, i ? gold : blue, 1.6);
      line(l + 3, 19, l + 3, 27, i ? gold : blue);
      line(r - 3, 19, r - 3, 27, i ? gold : blue);
      label(i ? String(3 - i) : translate("wiki.crop.frames"), m, 22, i ? gold : blue, "#090e18");
    }
    label(translate("wiki.crop.overlap"), 205, 234, white);
    ctx.restore();
  }
  ctx.save();
  ctx.globalAlpha = 1 - t;
  for (let i = 0; i < 3; i++) {
    label(translate("wiki.crop.frame", { n: String([19, 32, 53][i]) }), 54, at(i) + 28, white);
  }
  const [px, py] = point(0);
  line(px, py + 14, px, point(2)[1] - 14, gold, 1.7, [4, 4]);
  ctx.restore();
  for (let i = 0; i < (t > 0.98 ? 1 : 3); i++) {
    const [px, py] = point(i);
    ctx.beginPath();
    ctx.arc(px, py, 14, 0, 2 * Math.PI);
    ctx.strokeStyle = "#0009";
    ctx.lineWidth = 4;
    ctx.stroke();
    ctx.strokeStyle = gold;
    ctx.lineWidth = 2;
    ctx.stroke();
  }
}
