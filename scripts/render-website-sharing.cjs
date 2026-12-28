const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const { mkdirSync } = require('node:fs');
const { resolve } = require('node:path');
const { pathToFileURL } = require('node:url');

async function main() {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_BIN || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless: true,
  });
  try {
    const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 1 });
    await page.goto(pathToFileURL(resolve(__dirname, '../website/sharing/og-image.html')).href);
    await page.locator('img').evaluateAll(images => Promise.all(images.map(image => image.decode())));
    await page.evaluate(() => document.fonts.ready);
    mkdirSync(resolve(__dirname, '../website/images'), { recursive: true });
    await page.locator('.card').screenshot({
      path: resolve(__dirname, '../website/images/og-image.jpg'), type: 'jpeg', quality: 90,
    });
    console.log('website/images/og-image.jpg · 1200 × 630');
  } finally { await browser.close(); }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
