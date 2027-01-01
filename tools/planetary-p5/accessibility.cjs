// Exerce les composants livrés et les aperçus P4. Les échanges Tauri sont simulés.
// Le scénario window.py vérifie séparément le traitement natif et ses exports.
const assert = require("node:assert/strict");
const { readFileSync, readdirSync } = require("node:fs");
const { resolve } = require("node:path");
const { chromium, webkit } = require("playwright-core");
const { buildSync } = require("../../app/node_modules/esbuild");

const root = resolve(__dirname, "../..");
const cases = JSON.parse(readFileSync(resolve(root, "target/diagnostics/planetary-p4/cases.json")));
const jupiter = cases.find(c => c.id === "jup");
const assets = resolve(root, "app/dist/assets");
const css = readdirSync(assets).filter(s => /^(index|series)-.*\.css$/.test(s))
  .map(s => readFileSync(resolve(assets, s), "utf8")).join("\n");
const script = buildSync({
  stdin: {
    resolveDir: resolve(root, "app/src/ui/planetary"),
    contents: 'export {Planetary} from "./controller.ts"; export {neutral} from "./finish-model.ts";'
  },
  bundle: true, write: false, format: "iife", globalName: "ui", loader: { ".css": "empty" }
}).outputFiles[0].text;

async function check(browser, lang, scale) {
  const page = await browser.newPage({
    viewport: { width: Math.round(800 / scale), height: Math.round(568 / scale) },
    deviceScaleFactor: scale, reducedMotion: "reduce"
  });
  page.setDefaultTimeout(5000);
  // Origine isolée pour crypto.randomUUID, aucune requête réseau.
  await page.route("https://planetary.test/", route => route.fulfill({
    contentType: "text/html", body: `<!doctype html><html lang="${lang}"><title>P5</title><style>${css}</style><body></body></html>`
  }));
  await page.goto("https://planetary.test/");
  await page.evaluate(({ lang, rows, images }) => {
    window.__HP_TEST_LANG__ = lang;
    // Le classement et les six mesures sont des données de test pour les commandes.
    window.tasks = [];
    const count = 241, side = 2 * rows[0].half;
    const disk = { x: side/2, y: side/2, previewHalf: side/2 };
    const png = Uint8Array.from(atob(images[0]), ch => ch.charCodeAt(0));
    const frame = new Uint8Array(png.length + 8);
    frame.set(png, 8);
    window.__TAURI_INTERNALS__ = {
      transformCallback: () => 1,
      async invoke(command, { action, task, track, progress, sessionId, requestId }) {
        switch (command) {
          case "planetary_inspect": return {
            sessionId: "test", name: "Jupiter.ser", description: {
              width: side, height: side, declared: count, readable: count, format: "rggb8",
              camera: "P5", telescope: "", observer: "", timeTable: "absent"
            }
          };
          case "planetary_close": return;
          case "planetary_frame": {
            if (!track) return frame.buffer;
            const crop = new Uint8Array(png.length + 16);
            crop.set(png, 16);
            await new Promise(resolve => setTimeout(resolve, 120));
            return crop.buffer;
          }
          case "planetary_stack_preview": return png.buffer;
          case "planetary_task":
            window.tasks.push(task);
            if (task.operation === "analyze") {
              if (window.slowRead) {
                progress.onmessage({ sessionId, requestId, fraction: 0.05 });
                await new Promise(resolve => { window.finishRead = resolve; });
                progress.onmessage({ sessionId, requestId, fraction: 0.16, scan: { from: 0, scores: [1] } });
                await new Promise(resolve => { window.finishScan = resolve; });
              }
              return { analysisId: "test", usable: count, rejected: 0 };
            }
            if (task.operation === "stack") {
              const {percent, exclude} = task.options.selection;
              const limit = Math.ceil(count * percent / 100);
              const frames = limit - exclude.filter(i => i < limit).length;
              return { stackId: "full-" + percent, reference: 0, frames, partialPixels: 320 };
            }
            if (task.operation === "compare") return {
              samples: [5,10,25,50,75,100].map(rate => ({
                rate, frames: Math.ceil(count * rate / 100), detail: 120-rate, grain: 1/rate, stackId: String(rate)
              }))
            };
            throw Error(task.operation);
          case "planetary_ranking": return {
            ranked: Array.from({length: count}, (_,index) => ({
              index, score: count-index, disk, shift: { dx: 0, dy: 0 }
            })), rejected: []
          };
          case "planetary_finish_open": return {
            finishId: "test", name: "Jupiter", width: side, height: side, channels: 3, count,
            percent: 25, raw: images[0], recipe: ui.neutral(), passes: 0
          };
          case "planetary_finish":
            if (action.kind === "close") return;
            if (action.kind === "preview") return { preview: images[0] };
            throw Error(action.kind);
        }
        if (command !== "planetary_series") throw Error(command);
        switch (action.kind) {
          case "open": return { series: { rows, errors: [] }, path: action.path };
          case "preview": return { preview: images[rows.findIndex(r => r.id === action.id)] };
          case "measure": return rows.map(r => ({
            ...r, geometry: { x: r.half, y: r.half, equatorialPx: r.radius }
          }));
          default: throw Error(action.kind);
        }
      }
    };
  }, { lang, rows: jupiter.rows, images: jupiter.images });
  await page.addScriptTag({ content: script });
  await page.addScriptTag({ path: require.resolve("axe-core/axe.min.js") });
  const keyboard = page.keyboard;
  // Sur macOS, WebKit peut réserver Tab aux champs texte. Option+Tab inclut les boutons.
  let tab = "Tab";
  const dialog = page.locator("dialog[open]");
  async function audit(step) {
    const close = dialog.locator("header [data-close]");
    assert.equal(await close.textContent(), "×", step);
    assert.equal(await close.getAttribute("aria-label"), lang === "fr" ? "Fermer" : "Close", step);
    const issues = await dialog.evaluate(async el => {
      const result = await axe.run(el);
      return result.violations.map(v => [v.id, v.nodes.map(n => n.target)]);
    });
    assert.deepEqual(issues, [], step);
    assert(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1), step + " width");
  }
  async function focus(selector) {
    await page.waitForSelector(selector + ":focus");
    const visible = await dialog.locator(selector).evaluate(el => {
      const r = el.getBoundingClientRect();
      return el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
    });
    assert(visible, selector + " obscured");
  }
  await page.evaluate(async () => {
    window.inspector = new ui.Planetary();
    await inspector.show("Jupiter.ser");
  });
  await audit("tracking");
  await page.locator("[data-inspect]").click();
  await page.waitForSelector("[data-photo][data-frame]");
  await audit("inspection");
  await focus(".pv-seek input");
  await keyboard.press("ArrowRight");
  await page.waitForSelector('[data-photo][data-frame="1"]');
  if (scale === 1) await page.evaluate(() => { window.slowRead = true; });
  await page.locator("[data-analyze]").click();
  if (scale === 1) {
    await page.waitForFunction(() => typeof window.finishRead === "function");
    // Les événements internes ne deviennent ni une étape ni une progression visible.
    assert.equal(await dialog.locator("[data-slow-read]").count(), 0);
    assert.equal(await dialog.locator(".pv-live h3").innerText(), lang === "fr" ? "Chargement…" : "Loading…");
    assert.equal(await dialog.locator(".pv-live .pv-read b").innerText(), "0 / 241");
    assert.equal(await dialog.locator(".pv-live progress").evaluate(el => el.value), 0);
    await audit("before-first-measure");
    await page.evaluate(() => window.finishRead());
    await page.waitForSelector('.pv-live[data-measured="1"]');
    assert.equal(await dialog.locator(".pv-live h3").innerText(),
      lang === "fr" ? "Mesure de la netteté" : "Measuring sharpness");
    await page.evaluate(() => window.finishScan());
  }
  await page.waitForSelector("[data-rank]");
  await audit("ranking");
  await page.locator("[data-peer]").click();
  await page.waitForSelector('.pv-sorted canvas[data-image="1"]');
  await page.locator("[data-peer]").click();
  await page.waitForSelector('.pv-sorted canvas[data-image="0"]');
  const rank = page.locator("[data-rank]");
  await rank.focus();
  await keyboard.press("ArrowRight");
  assert.equal(await rank.inputValue(), "2");
  await page.locator('[data-rate="50"]').click();
  const direct = page.locator("[data-direct]");
  assert.equal(await dialog.locator(".btn.reco:visible").count(), 1);
  assert(await direct.evaluate(el => el.classList.contains("reco")));
  assert.equal(await direct.innerText(), lang === "fr" ? "Empiler 121 images" : "Stack 121 frames");
  await page.locator("[data-exclude]").click();
  assert.match(await direct.innerText(), /120/);
  await page.locator("[data-reset-exclude]").click();
  await direct.focus();
  await focus("[data-direct]");
  await keyboard.press("Enter");
  await page.waitForSelector("[data-result]");
  const tasks = await page.evaluate(() => window.tasks);
  assert.deepEqual(tasks.map(t => t.operation), ["analyze", "stack"]);
  assert.deepEqual(tasks[1].options.selection, { percent: 50, exclude: [] });
  assert.match(await dialog.locator("[data-result] h3").innerText(), /121.*241.*50/);
  await page.locator("[data-review]").click();
  await page.locator("[data-compare]").click();
  await page.waitForSelector(".pv-chart");
  assert.equal(await page.locator('[data-rate="50"]').getAttribute("aria-pressed"), "true");
  await page.locator('[data-rate="25"]').click();
  await audit("balance");
  await page.locator("[data-stack]").click();
  await page.waitForSelector(".pf-layer canvas[data-image]");
  await audit("stack");
  assert.equal(await dialog.locator(".btn.reco:visible").count(), 1);
  await page.locator("[data-review]").click();
  await page.locator('[data-rate="50"]').click();
  await page.locator("[data-cancel-trial]").click();
  await page.waitForSelector("[data-finish]");
  await keyboard.press("Escape");
  await page.evaluate(() => inspector.show("Jupiter.hellophotons"));
  await page.waitForSelector('.pf-dialog[data-ready="true"]');
  await audit("finishing");
  await page.locator("[data-layers] > summary").click();
  await page.locator("[data-summary]").click();
  await page.waitForSelector("[data-summary-panel]");
  await audit("summary");
  assert.equal(await dialog.locator(".btn.reco:visible").count(), 1);
  await page.locator("[data-formats]").click();
  await page.locator("input[value=tiff]").click();
  await page.locator("input[value=png]").click();
  assert.match(await page.locator("[data-filename]").textContent(), /-social\.png$/);
  await audit("formats");
  await page.locator("[data-return]").click();
  await page.locator("[data-edit]").click();
  await page.waitForSelector("[data-editor]");
  const cut = page.locator(".pf-cut");
  await cut.focus();
  await keyboard.press("End");
  assert.equal(await cut.getAttribute("aria-valuenow"), "100");
  await keyboard.press("Home");
  assert.equal(await cut.getAttribute("aria-valuenow"), "0");
  await keyboard.press("Escape");
  await page.waitForSelector(".pf-dialog", { state: "detached" });
  await page.evaluate(() => inspector.series(["a.ser", "b.ser"]));
  await audit("batch");
  await keyboard.press("Escape");
  await page.evaluate(() => inspector.series(["project/series.json"]));
  await audit("player");
  await focus("[data-close]");
  await keyboard.press(tab);
  if (browser.browserType() === webkit && process.platform === "darwin" &&
      !(await dialog.locator("[data-zoom]:focus").count())) {
    tab = "Alt+Tab";
    await dialog.locator("[data-close]").focus();
    await keyboard.press(tab);
  }
  await focus("[data-zoom]");
  await keyboard.press("Space");
  const transform = () => page.locator("canvas").evaluate(el => getComputedStyle(el).transform);
  const initial = await transform();
  await keyboard.press("ArrowUp");
  await keyboard.press("ArrowLeft");
  assert.notEqual(await transform(), initial);
  assert.equal(await dialog.evaluate(el => el.getAnimations({ subtree: true }).length), 0);
  for (const selector of ["[data-prev]", "[data-play]", "[data-next]", "[data-speed]", ".ps-track button:first-child"]) {
    await keyboard.press(tab);
    await focus(selector);
  }
  await keyboard.press("ArrowRight");
  await focus(".ps-track button:nth-child(2)");
  await keyboard.press(tab);
  await focus("[data-keep]");
  await keyboard.press("Space");
  await page.waitForSelector(".ps-skip");
  assert.equal(await page.getByRole("img", { name: /Jupiter/ }).count(), 1);
  assert.equal(await page.getByRole("button", { name: /Hors sélection|Outside selection/ }).count(), 1);
  await keyboard.press(tab);
  await focus("[data-notes]");
  await keyboard.press(tab);
  await focus("[data-compare]");
  await keyboard.press("Enter");
  await focus("[data-back]");
  await audit("comparison");
  await keyboard.press("Enter");
  await focus("[data-compare]");
  await page.locator(".ps-review summary").click();
  await audit("review");
  await page.locator(".ps-review summary").click();
  const playback = await measure(page);
  console.log(JSON.stringify({ lang, scale, tab, ...playback }));
  await page.close();
}

async function measure(page) {
  assert.equal(await page.evaluate(() => document.visibilityState), "visible");
  await page.selectOption("[data-speed]", "6");
  await page.locator("[data-play]").click();
  await page.waitForSelector('[data-playing="true"]');
  const samples = await page.evaluate(() => new Promise(resolve => {
    const dialog = document.querySelector(".ps-dialog[open]"), points = [];
    const timeout = setTimeout(() => resolve(points), 10000);
    function tick(time) {
      const id = dialog.dataset.current;
      if (id !== points.at(-1)?.id) points.push({ time, id });
      if (points.length === 31) {
        clearTimeout(timeout);
        resolve(points);
      } else requestAnimationFrame(tick);
    }
    requestAnimationFrame(tick);
  }));
  await page.locator("[data-play]").click();
  assert.equal(samples.length, 31);
  const order = jupiter.rows.filter((_, i) => i !== 1).map(r => String(r.id));
  const start = order.indexOf(samples[0].id);
  assert(start >= 0);
  for (const [i, sample] of samples.entries()) assert.equal(sample.id, order[(start + i) % order.length]);
  const intervals = samples.slice(1).map((s, i) => s.time - samples[i].time).sort((a,b) => a-b);
  return { fps: 30000 / (samples.at(-1).time - samples[0].time), p95Ms: intervals[28], maxMs: intervals[29] };
}

(async () => {
  const useWebKit = process.argv.includes("--webkit");
  const browser = useWebKit ? await webkit.launch() : await chromium.launch({ channel: "chrome" });
  try {
    console.log(useWebKit ? "WebKit" : "Chrome", browser.version());
    for (const lang of ["fr", "en"]) {
      for (const scale of [1, 1.25, 1.5, 2]) await check(browser, lang, scale);
    }
  } finally { await browser.close(); }
})();
