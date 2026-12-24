import { t } from "./i18n/session.ts";
// Visionneuse WebGL2 avec repli Canvas 2D.
//
// Principe :
// - Rust envoie des « couches » : des images RGBA 8 bits qui couvrent un rectangle de l'image.
//   * la couche « base » couvre toute l'image, en ~2 000 px de large (envoyée une fois) ;
//   * la couche « détail » couvre seulement la zone visible, à la résolution de l'écran
//     (demandée quand on s'arrête de bouger).
// - Le zoom et le déplacement redessinent les couches déjà reçues.

/** Un rectangle en pixels de l'image d'origine. */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ViewPosition {
  fitted: boolean;
  center: [number, number];
  scale: number;
}

/** Une couche d’affichage reçue de Rust. */
type Layer = {
  rect: Rect;
  pxW: number;
} & ({ tex: WebGLTexture } | { bitmap: HTMLCanvasElement });

interface WebGlSurface {
  gl: WebGL2RenderingContext;
  program: WebGLProgram;
  rect: WebGLUniformLocation;
  view: WebGLUniformLocation;
  canvas: WebGLUniformLocation;
}

type View = { x: number; y: number; scale: number };

export type Side = "before" | "after";

const VERT = `#version 300 es
in vec2 a_pos;               // coin du carré, entre 0 et 1
uniform vec4 u_rect;         // rectangle couvert par la couche (pixels d'image)
uniform vec3 u_view;         // vue : x et y d'image en haut à gauche de l'écran, échelle
uniform vec2 u_canvas;       // taille du canvas en pixels
out vec2 v_uv;
void main() {
  vec2 img = u_rect.xy + a_pos * u_rect.zw;           // position dans l'image
  vec2 scr = (img - u_view.xy) * u_view.z;            // position à l'écran
  vec2 clip = scr / u_canvas * 2.0 - 1.0;
  gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
  v_uv = a_pos;
}`;

const FRAG = `#version 300 es
precision mediump float;
in vec2 v_uv;
uniform sampler2D u_tex;
out vec4 color;
void main() { color = texture(u_tex, v_uv); }`;

export class Viewer {
  readonly canvas: HTMLCanvasElement;
  readonly mode: "webgl2" | "canvas2d" | "unavailable";
  private readonly webGl: WebGlSurface | null;
  private readonly ctx: CanvasRenderingContext2D | null;
  private canvasDirty = true;
  private lastCanvasDraw?: View & { split: number | null };

  imgW = 0;
  imgH = 0;
  /** Vue : coordonnées d'image du coin haut-gauche de l'écran, et pixels d'écran par pixel d'image. */
  view: View = { x: 0, y: 0, scale: 1 };
  /** Vrai tant que l'utilisateur n'a ni zoomé ni déplacé l'image : elle suit alors la taille de la zone. */
  private autoFit = true;
  /** Position du comparateur (0 à 1 de la largeur), ou null si le comparateur est fermé. */
  split: number | null = null;

  private layers: Record<Side, { base?: Layer; detail?: Layer }> = { before: {}, after: {} };

  constructor(canvas: HTMLCanvasElement) {
    let gl: WebGL2RenderingContext | null = null;
    let webGl: WebGlSurface | null = null;
    try {
      gl = canvas.getContext("webgl2", { antialias: false, premultipliedAlpha: false });
      if (gl) webGl = initWebGl(gl);
    } catch (error) {
      console.warn(t("ui.viewer.couldNotInitialiseTheWebglDisplay"), error);
    }
    if (gl && !webGl) {
      // Un canvas déjà associé à WebGL2 ne peut pas recevoir un contexte 2D.
      const replacement = canvas.cloneNode(false) as HTMLCanvasElement;
      canvas.replaceWith(replacement);
      canvas = replacement;
    }
    this.canvas = canvas;
    this.webGl = webGl;
    this.ctx = webGl ? null : canvas.getContext("2d", { alpha: false });
    this.mode = webGl ? "webgl2" : this.ctx ? "canvas2d" : "unavailable";
  }

  /** Taille du canvas en pixels réels de l'écran (écrans Retina compris). */
  resize(): void {
    const dpr = window.devicePixelRatio || 1;
    const w = Math.round(this.canvas.clientWidth * dpr);
    const h = Math.round(this.canvas.clientHeight * dpr);
    if (this.canvas.width === w && this.canvas.height === h) return;
    const [oldW, oldH] = [this.canvas.width, this.canvas.height];
    this.canvas.width = w;
    this.canvas.height = h;
    this.canvasDirty = true;
    if (this.autoFit) {
      // Zone agrandie (fenêtre en plein écran, grand écran, panneau déplacé) : l'image s'y réajuste.
      this.fitView();
    } else {
      // Zoom choisi par l'utilisateur : on garde le même point de l'image au centre.
      this.view.x += (oldW - w) / 2 / this.view.scale;
      this.view.y += (oldH - h) / 2 / this.view.scale;
    }
  }

  setImage(w: number, h: number): void {
    for (const side of ["before", "after"] as Side[]) {
      this.drop(side, "base");
      this.drop(side, "detail");
    }
    this.imgW = w;
    this.imgH = h;
    this.fit();
  }

  /** Image entière ajustée à la zone d'affichage. */
  fit(): void {
    this.autoFit = true;
    this.resize();
    this.fitView();
  }

  position(): ViewPosition {
    const {x, y, scale} = this.view;
    return {
      fitted: this.autoFit,
      center: [x + this.canvas.width / (2 * scale), y + this.canvas.height / (2 * scale)],
      scale,
    };
  }

  restorePosition({fitted, center, scale}: ViewPosition): void {
    this.fit();
    if (fitted || !Array.isArray(center) || center.length !== 2 || !center.every(Number.isFinite) || !Number.isFinite(scale)) return;
    const s = Math.min(32, Math.max(0.02, scale));
    this.autoFit = false;
    this.view = { x: center[0] - this.canvas.width / (2 * s), y: center[1] - this.canvas.height / (2 * s), scale: s };
  }

  private fitView(): void {
    if (!this.imgW || !this.imgH || !this.canvas.width || !this.canvas.height) return;
    const s = Math.min(this.canvas.width / this.imgW, this.canvas.height / this.imgH) * 0.98;
    this.view = {
      scale: s,
      x: this.imgW / 2 - this.canvas.width / 2 / s,
      y: this.imgH / 2 - this.canvas.height / 2 / s,
    };
  }

  /** Zoom d'un facteur `k` autour d'un point de l'écran (en pixels du canvas). */
  zoomAt(k: number, cx: number, cy: number): void {
    this.autoFit = false;
    const s = Math.min(Math.max(this.view.scale * k, 0.02), 32);
    const ix = this.view.x + cx / this.view.scale;
    const iy = this.view.y + cy / this.view.scale;
    this.view = { scale: s, x: ix - cx / s, y: iy - cy / s };
  }

  /** 100 % : un pixel d'image = un pixel d'écran, centré sur le milieu de la vue. */
  actualSize(): void {
    this.zoomAt(1 / this.view.scale, this.canvas.width / 2, this.canvas.height / 2);
  }

  pan(dx: number, dy: number): void {
    this.autoFit = false;
    this.view.x -= dx / this.view.scale;
    this.view.y -= dy / this.view.scale;
  }

  /** La partie de l'image visible à l'écran (limitée aux bords de l'image). */
  visibleRect(): Rect {
    const x0 = Math.max(0, this.view.x);
    const y0 = Math.max(0, this.view.y);
    const x1 = Math.min(this.imgW, this.view.x + this.canvas.width / this.view.scale);
    const y1 = Math.min(this.imgH, this.view.y + this.canvas.height / this.view.scale);
    return { x: x0, y: y0, w: Math.max(0, x1 - x0), h: Math.max(0, y1 - y0) };
  }

  /** Pixels d'écran par pixel d'image de la couche de base : au-delà, il faut une couche de détail. */
  baseScale(side: Side): number {
    const b = this.layers[side].base;
    return b ? b.pxW / b.rect.w : 0;
  }

  /** Met à jour une couche dans le moteur d’affichage actif. */
  upload(side: Side, kind: "base" | "detail", rect: Rect, pxW: number, pxH: number, rgba: Uint8Array<ArrayBuffer>): void {
    const old = this.layers[side][kind];
    if (this.webGl) {
      const { gl } = this.webGl;
      const tex = old && "tex" in old ? old.tex : gl.createTexture();
      if (!tex) return;
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, pxW, pxH, 0, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      this.layers[side][kind] = { tex, rect, pxW };
    } else if (this.ctx) {
      const bitmap = old && "bitmap" in old ? old.bitmap : document.createElement("canvas");
      if (bitmap.width !== pxW) bitmap.width = pxW;
      if (bitmap.height !== pxH) bitmap.height = pxH;
      const ctx = bitmap.getContext("2d");
      if (!ctx) return;
      const pixels = new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength);
      ctx.putImageData(new ImageData(pixels, pxW, pxH), 0, 0);
      this.layers[side][kind] = { bitmap, rect, pxW };
      this.canvasDirty = true;
    }
  }

  drop(side: Side, kind: "base" | "detail"): void {
    const l = this.layers[side][kind];
    if (!l) return;
    if ("tex" in l) this.webGl?.gl.deleteTexture(l.tex);
    else this.canvasDirty = true;
    delete this.layers[side][kind];
  }

  hasDetail(side: Side): boolean {
    return !!this.layers[side].detail;
  }

  /** Dessine une image. Appelé à chaque image d'écran. */
  draw(): void {
    this.resize();
    if (this.webGl) this.drawWebGl(this.webGl);
    else if (this.ctx) this.drawCanvas(this.ctx);
  }

  private drawWebGl(surface: WebGlSurface): void {
    const { gl } = surface;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(0.016, 0.024, 0.04, 1);
    gl.disable(gl.SCISSOR_TEST);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(surface.program);
    gl.uniform3f(surface.view, this.view.x, this.view.y, this.view.scale);
    gl.uniform2f(surface.canvas, this.canvas.width, this.canvas.height);

    if (this.split === null) {
      this.drawWebGlSide(surface, "after");
      return;
    }
    // Comparateur : « avant » à gauche de la ligne, « après » à droite (découpe par la carte graphique).
    const sx = Math.round(this.split * this.canvas.width);
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, 0, sx, this.canvas.height);
    this.drawWebGlSide(surface, "before");
    gl.scissor(sx, 0, this.canvas.width - sx, this.canvas.height);
    this.drawWebGlSide(surface, "after");
    gl.disable(gl.SCISSOR_TEST);
  }

  private drawWebGlSide({ gl, rect }: WebGlSurface, side: Side): void {
    const { base, detail } = this.layers[side];
    for (const l of [base, detail]) {
      if (!l || !("tex" in l)) continue;
      gl.bindTexture(gl.TEXTURE_2D, l.tex);
      // Au-delà de 100 % de la texture, on montre les pixels nets plutôt que flous.
      const mag = this.view.scale > (l.pxW / l.rect.w) * 1.5 ? gl.NEAREST : gl.LINEAR;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, mag);
      gl.uniform4f(rect, l.rect.x, l.rect.y, l.rect.w, l.rect.h);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
  }

  private drawCanvas(ctx: CanvasRenderingContext2D): void {
    const { width, height } = this.canvas;
    const { x, y, scale } = this.view;
    const last = this.lastCanvasDraw;
    if (!this.canvasDirty && last?.x === x && last.y === y && last.scale === scale && last.split === this.split) return;
    this.lastCanvasDraw = { x, y, scale, split: this.split };
    this.canvasDirty = false;
    ctx.fillStyle = "#04060a";
    ctx.fillRect(0, 0, width, height);
    if (this.split === null) {
      this.drawCanvasSide(ctx, "after", 0, width);
    } else {
      const sx = Math.round(this.split * width);
      this.drawCanvasSide(ctx, "before", 0, sx);
      this.drawCanvasSide(ctx, "after", sx, width - sx);
    }
  }

  private drawCanvasSide(ctx: CanvasRenderingContext2D, side: Side, left: number, width: number): void {
    if (!width) return;
    ctx.save();
    ctx.beginPath();
    ctx.rect(left, 0, width, this.canvas.height);
    ctx.clip();
    const { base, detail } = this.layers[side];
    const { x, y, scale } = this.view;
    for (const layer of [base, detail]) {
      if (!layer || !("bitmap" in layer)) continue;
      const { rect, bitmap, pxW } = layer;
      ctx.imageSmoothingEnabled = scale <= pxW / rect.w * 1.5;
      ctx.drawImage(bitmap, (rect.x - x) * scale, (rect.y - y) * scale, rect.w * scale, rect.h * scale);
    }
    ctx.restore();
  }
}

function initWebGl(gl: WebGL2RenderingContext): WebGlSurface {
  const shader = (type: number, source: string) => {
    const handle = gl.createShader(type);
    if (!handle) throw new Error(t("ui.viewer.webglShaderUnavailable"));
    gl.shaderSource(handle, source);
    gl.compileShader(handle);
    if (!gl.getShaderParameter(handle, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(handle) ?? t("ui.viewer.invalidWebglShader"));
    return handle;
  };
  const program = gl.createProgram();
  const buffer = gl.createBuffer();
  if (!program || !buffer) throw new Error(t("ui.viewer.couldNotAllocateWebglResources"));
  gl.attachShader(program, shader(gl.VERTEX_SHADER, VERT));
  gl.attachShader(program, shader(gl.FRAGMENT_SHADER, FRAG));
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? t("ui.viewer.invalidWebglProgram"));
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
  const a = gl.getAttribLocation(program, "a_pos");
  gl.enableVertexAttribArray(a);
  gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  const rect = gl.getUniformLocation(program, "u_rect");
  const view = gl.getUniformLocation(program, "u_view");
  const canvas = gl.getUniformLocation(program, "u_canvas");
  if (!rect || !view || !canvas || gl.isContextLost()) throw new Error(t("ui.viewer.webglContextUnusable"));
  return { gl, program, rect, view, canvas };
}
