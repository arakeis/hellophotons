import type { ObjectId } from "./objects.ts";
const pi = Math.PI,
  { sin, cos, sqrt } = Math;
export function palette(id: ObjectId) {
  return [
    id === "m104-sombrero"
      ? "#ffe5ba"
      : id === "tete-de-cheval"
        ? "#ff7180"
        : "#81d6ff",
    ["m104-sombrero", "tete-de-cheval", "m24", "ngc6302"].includes(id)
      ? "#bb784f"
      : "#ffb753",
  ];
}
// Stable, illustrative geometry. Only the viewpoint or wind fronts change.
export function createModel(cv: HTMLCanvasElement, id: ObjectId) {
  const c = cv.getContext("2d")!;
  const dusty = palette(id)[1] === "#bb784f";
  let seed = 491;
  const points: number[][] = [];
  function rand() {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  }
  function gaussian() {
    return sqrt(-2 * Math.log(rand())) * cos(2 * pi * rand());
  }

  for (let j = 0; j < 12500; j++) {
    let a = rand() * 2 * pi,
      z = rand() * 2 - 1,
      r = sqrt(1 - z * z),
      x = r * cos(a),
      y = r * sin(a),
      g = gaussian(),
      u = rand(),
      v = rand(),
      q = rand(),
      b = rand();
    const put = (X: number, Y: number, Z: number, k = 0, size = 1) =>
      points.push([X, Y, Z, k, size, b]);
    if (id === "m104-sombrero") {
      if (u < 0.55)
        put(gaussian() * 0.29, g * 0.28, gaussian() * 0.29, 0, 1.75);
      else {
        let R = 0.55 + v * 0.83;
        put(R * cos(a), g * 0.036, R * sin(a), 1, 2.6);
      }
    }
    if (id === "tete-de-cheval") {
      let X = (u - 0.5) * 1.85,
        Y = (v - 0.5) * 1.55;
      put(X, Y, -0.48, 0, 1.9);
      if (
        Y > 0.42 + 0.07 * sin(8 * X) ||
        (X + 0.12) ** 2 / 0.052 + (Y - 0.3) ** 2 / 0.38 < 1 ||
        (X - 0.06) ** 2 / 0.14 + (Y + 0.19 - X * 0.37) ** 2 / 0.025 < 1
      )
        put(X, Y, 0.43, 1, 3.2);
    }
    if (id === "m24") {
      let X = (u - 0.5) * 1.7,
        Y = (v - 0.5) * 1.45;
      if (q < 0.38) put(X, Y, -0.25 - 0.8 * rand(), 0, b ** 5 * 1.6 + 0.45);
      else if (X * X + Y * Y * 1.55 > 0.18 + 0.05 * sin(10 * Y))
        put(X, Y, q > 0.7 ? 0.72 : 0.12, 1, 2.7);
    }
    if (id === "m46") {
      if (j < 1050)
        put(
          g * 0.36,
          gaussian() * 0.34,
          -0.44 + 0.035 * z,
          0,
          0.52 + q ** 6 * 2.7,
        );
      if (j < 3000)
        put(0.2 + x * 0.164, -0.2 + y * 0.164, 0.57 + z * 0.164, 1, 0.95);
    }
    if (["m57", "ngc6888", "ngc2359"].includes(id)) {
      let R = 0.73 + g * 0.024;
      if (id === "m57") R = 0.57 + u * 0.23;
      if (id === "ngc2359")
        R += 0.08 * sin(x * 6 + z * 2) * cos(5 * y) + 0.035 * sin(a * 7);
      put(x * R, y * R, z * R, id === "ngc6888" && u > 0.5 ? 1 : 0, 1.22);
    }
    if (id === "ngc6302") {
      let h = u ** 0.8,
        R = 0.06 + 0.44 * sin(h * 2.6) + g * 0.025;
      if (q < 0.82)
        put((z < 0 ? -1 : 1) * h * 1.12, R * sin(a), R * cos(a), 0, 1.35);
      else put(g * 0.06, 0.26 * sin(a), 0.26 * cos(a), 1, 2.6);
    }
  }
  return function draw(t: number) {
    const w = cv.clientWidth,
      h = cv.clientHeight,
      d = Math.min(devicePixelRatio, 2);
    if (cv.width != Math.round(w * d) || cv.height != Math.round(h * d)) {
      cv.width = w * d;
      cv.height = h * d;
    }
    c.setTransform(d, 0, 0, d, w / 2, h / 2 + 8);
    c.fillStyle = "#060911";
    c.fillRect(-w, -h, 2 * w, 2 * h);
    let scale = Math.min(w / 3.08, h / 2.26),
      angle =
        id === "m104-sombrero"
          ? 0.14 + t * 1.22
          : id === "ngc6888"
            ? 0
            : t * 1.38,
      C = cos(angle),
      S = sin(angle);
    function project(x: number, y: number, z: number) {
      if (id === "m104-sombrero") return [x, y * C - z * S, y * S + z * C];
      if (id === "ngc6302") {
        let X = x * C + z * S;
        return [X * 0.84 + y * 0.54, y * 0.84 - X * 0.54, z * C - x * S];
      }
      return [x * C + z * S, y, z * C - x * S];
    }
    let layers = Array.from({ length: 80 }, (): number[][] => []);
    for (let [x, y, z, k, size, b] of points) {
      if (id === "ngc6888") {
        let R = k ? 0.72 + 0.12 * t : Math.min(0.72 + 0.12 * t, 0.08 + 0.9 * t);
        x *= R;
        y *= R;
        z *= R;
      }
      if (id === "m57" && x < 0 && x < t - 1) continue;
      let [X, Y, Z] = project(x, y, z);
      if (id === "ngc2359" && Math.abs(Z) < 0.055) k = 1;
      layers[Math.max(0, Math.min(79, 40 + Math.floor(Z * 22)))].push([
        X * scale,
        Y * scale,
        k,
        size,
        b,
      ]);
    }
    for (let list of layers)
      for (let [x, y, k, s, b] of list) {
        let dust = k && dusty,
          star = !k && (id === "m24" || id === "m46");
        c.globalCompositeOperation = dust ? "source-over" : "lighter";
        c.fillStyle = dust
          ? b > 0.8
            ? "#bb784f"
            : "#392532"
          : k
            ? "#ffb753"
            : id === "m104-sombrero"
              ? "#ffe5ba"
              : id === "tete-de-cheval"
                ? "#ff7180"
                : star && b > 0.93
                  ? "#ffe5bc"
                  : "#69cef9";
        c.globalAlpha = star
          ? 0.45 + 0.52 * b
          : dust
            ? 0.76
            : id === "tete-de-cheval"
              ? 0.18
              : 0.09 + 0.19 * b;
        c.fillRect(x, y, s, s);
      }
    c.globalAlpha = 1;
    c.globalCompositeOperation = "source-over";
    if (id === "m104-sombrero") {
      for (let j = 0; j < 20; j++) {
        let R = scale * (0.55 + j * 0.042);
        c.beginPath();
        c.ellipse(0, 0, R, R * S, 0, Math.PI, 2 * pi);
        c.strokeStyle = j % 4 === 0 ? "#52333299" : "#251921b0";
        c.lineWidth = scale * 0.048 * S + 1.6;
        c.stroke();
      }
    }
    function line(
      x: number,
      y: number,
      z: number,
      X: number,
      Y: number,
      Z: number,
    ) {
      let a = project(x, y, z),
        b = project(X, Y, Z);
      c.beginPath();
      c.moveTo(a[0] * scale, a[1] * scale);
      c.lineTo(b[0] * scale, b[1] * scale);
      c.stroke();
    }
    c.strokeStyle = "#ffd084";
    c.lineWidth = 2.6;
    if (id === "m57") {
      for (let z of [-1, 1]) line(0, 0, 0.57 * z, 0, 0, 0.8 * z);
      line(0, -0.57, -0.56, 0, -0.57, 0.56);
      c.lineWidth = 0.8;
      c.setLineDash([3, 5]);
      for (let y of [0, -0.57]) line(0, y, -1, 0, y, 1);
      c.setLineDash([]);
    }
    if (id === "ngc6888" || id === "ngc2359") {
      let glow = c.createRadialGradient(0, 0, 0, 0, 0, 14);
      glow.addColorStop(0, "white");
      glow.addColorStop(0.22, "#bbebff");
      glow.addColorStop(1, "#58ccff00");
      c.fillStyle = glow;
      c.fillRect(-14, -14, 28, 28);
    }
  };
}
