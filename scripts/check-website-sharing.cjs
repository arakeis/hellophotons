// Read-only checks. Run with a local Playwright installation; see website/sharing/README.md.
const assert = require('node:assert/strict');
const { readFileSync, writeFileSync, mkdirSync } = require('node:fs');
const { resolve, extname, sep } = require('node:path');
const { createServer } = require('node:http');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

const root = resolve(__dirname, '../website');
const title = 'HelloPhotons – Deep-Sky Astrophotography Stacking & Processing';
const description = 'From stacking to final image processing, HelloPhotons helps you bring out the best in your deep-sky images. Explore, compare and refine your results.';
const frenchDescription = 'HelloPhotons empile vos photos du ciel profond et vous accompagne étape par étape jusqu’à l’image finale. Logiciel libre pour Mac, Windows et Linux.';
const canonical = 'https://www.hellophotons.org/';
const imageURL = canonical + 'images/og-image.jpg';
const expected = {
  'og:type': 'website', 'og:site_name': 'HelloPhotons', 'og:locale': 'en_US',
  'og:url': canonical, 'og:title': title, 'og:description': description,
  'og:image': imageURL, 'og:image:type': 'image/jpeg',
  'og:image:width': '1200', 'og:image:height': '630',
  'twitter:card': 'summary_large_image', 'twitter:title': title,
  'twitter:description': description, 'twitter:image': imageURL,
};
const bots = ['Discordbot/2.0', 'LinkedInBot/1.0', 'facebookexternalhit/1.1', 'Twitterbot/1.0', 'WhatsApp/2.0'];

async function checkMetadata(page, initial = true) {
  const tags = await page.locator('meta[name], meta[property]').evaluateAll(nodes => nodes.map(n => [n.getAttribute('property') || n.name, n.content]));
  assert.equal(new Set(tags.map(([name]) => name)).size, tags.length, 'duplicate metadata');
  const values = Object.fromEntries(tags);
  for (const [name, value] of Object.entries(expected)) assert.equal(values[name], value, name);
  for (const name of ['og:image:alt', 'twitter:image:alt']) assert(values[name]?.includes('Western Veil Nebula'));
  assert.equal(await page.locator('link[rel=canonical]').count(), 1);
  assert.equal(await page.locator('link[rel=canonical]').getAttribute('href'), canonical);
  assert.equal(await page.locator('title').count(), 1);
  if (initial) {
    assert.equal(await page.title(), title);
    assert.equal(values.description, description);
  }
}

async function main() {
  let server;
  const publicMode = process.argv.includes('--public');
  let base = canonical;
  if (!publicMode) {
    server = createServer((req, res) => {
      try {
        const path = resolve(root, '.' + decodeURIComponent(new URL(req.url, 'http://localhost').pathname));
        assert(path === root || path.startsWith(root + sep));
        const file = path === root ? resolve(root, 'index.html') : path;
        res.setHeader('Content-Type', ({ '.html': 'text/html; charset=utf-8', '.jpg': 'image/jpeg', '.png': 'image/png' })[extname(file)] || 'application/octet-stream');
        res.end(readFileSync(file));
      } catch { res.writeHead(404).end(); }
    });
    await new Promise(done => server.listen(0, '127.0.0.1', done));
    base = `http://127.0.0.1:${server.address().port}/`;
  }
  let browser;
  const report = { mode: publicMode ? 'public' : 'local', bots: [], languages: [] };
  try {
    browser = await chromium.launch({ executablePath: process.env.CHROME_BIN || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true });
    for (const userAgent of bots) {
      for (const locale of ['fr-FR', 'en-US']) {
        const context = await browser.newContext({ userAgent, locale, javaScriptEnabled: false });
        try {
          const page = await context.newPage();
          const response = await page.goto(base);
          assert.equal(response.status(), 200);
          assert.equal(response.url(), base, 'unexpected root redirect');
          await checkMetadata(page);
          const image = await context.request.get(new URL('images/og-image.jpg', base).href);
          assert.equal(image.status(), 200);
          assert.match(image.headers()['content-type'], /^image\/jpeg(?:;|$)/);
          const bytes = await image.body();
          assert.deepEqual(bytes, readFileSync(resolve(root, 'images/og-image.jpg')));
          assert(bytes.length < 300 * 1024, 'oversized sharing image');
          // Decode the actual HTTP response without JavaScript.
          await page.goto(new URL('images/og-image.jpg', base).href);
          const dimensions = await page.locator('img').evaluate(img => [img.naturalWidth, img.naturalHeight]);
          assert.deepEqual(dimensions, [1200, 630]);
          report.bots.push({ userAgent, locale, status: 200, imageBytes: bytes.length });
        } finally { await context.close(); }
      }
    }
    for (const [locale, saved, wanted] of [['fr-FR', null, 'fr'], ['en-US', null, 'en'], ['de-DE', null, 'en'], ['en-US', 'fr', 'fr'], ['fr-FR', 'en', 'en'], ['fr-FR', 'invalid', 'fr'], ['fr-FR', 'blocked', 'fr']]) {
      const context = await browser.newContext({ locale });
      try {
        if (saved) await context.addInitScript(value => {
          if (value === 'blocked') {
            Storage.prototype.getItem = Storage.prototype.setItem = () => { throw new Error('Storage disabled'); };
          } else localStorage.setItem('hellophotons-language', value);
        }, saved);
        const page = await context.newPage();
        const errors = [];
        page.on('pageerror', e => errors.push(e.message));
        await page.goto(base);
        assert.equal(await page.locator('html').getAttribute('lang'), wanted);
        await checkMetadata(page, false);
        assert.equal(await page.locator('meta[name=description]').getAttribute('content'), wanted === 'fr' ? frenchDescription : description);
        assert.match(await page.locator('h1').innerText(), wanted === 'fr' ? /Traitez vos photos du ciel/ : /Process your sky photos/);
        const other = wanted === 'fr' ? 'en' : 'fr';
        await page.locator(`[data-lang=${other}]`).click();
        assert.equal(await page.locator('html').getAttribute('lang'), other);
        await checkMetadata(page, false);
        await page.locator(`[data-lang=${wanted}]`).click();
        assert.equal(await page.locator('meta[name=description]').getAttribute('content'), wanted === 'fr' ? frenchDescription : description);
        await checkMetadata(page, false);
        assert.deepEqual(errors, []);
        report.languages.push({ locale, saved, wanted, switching: 'OK' });
      } finally { await context.close(); }
    }
    // A user choice must survive reloading in both languages.
    const context = await browser.newContext({ locale: 'en-US' });
    try {
      const page = await context.newPage();
      await page.goto(base);
      for (const language of ['fr', 'en']) {
        await page.locator(`[data-lang=${language}]`).click();
        await page.reload();
        assert.equal(await page.locator('html').getAttribute('lang'), language);
        await page.locator('#alpha details.info summary').click();
        const help = await page.locator('#alpha details.info').innerText();
        assert.match(help, language === 'fr' ? /Confidentialité et sécurité.*Ouvrir quand même/ : /Privacy & Security.*Open Anyway/);
        assert.match(help, /macOS 15/);
        assert.match(help, /SHA-256/);
        await checkMetadata(page, false);
      }
    } finally { await context.close(); }
    mkdirSync(resolve(__dirname, '../target/diagnostics/website-sharing'), { recursive: true });
    writeFileSync(resolve(__dirname, `../target/diagnostics/website-sharing/check-${report.mode}.json`), JSON.stringify(report, null, 2));
    console.log(`${report.mode}: 10 bot/language combinations, JPEG 1200×630, 7 visitor preferences, language switching and persistence OK`);
  } finally {
    if (browser) await browser.close();
    if (server) await new Promise(done => server.close(done));
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
