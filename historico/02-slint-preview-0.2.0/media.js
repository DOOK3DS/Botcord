const { chromium } = require('playwright');
const base = 'file:///tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/preview/index.html';
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(base + '?demo=1');
  await page.waitForTimeout(500);
  await page.click('[data-channel="700000000000000004"]');
  await page.waitForTimeout(400);
  await page.evaluate(() => { document.getElementById('messages').scrollTop = 0; });
  await page.waitForTimeout(200);
  const pieces = await page.evaluate(() => ({
    sys: document.querySelectorAll('.sys-msg').length,
    emb: document.querySelectorAll('.emb').length,
    sticker: document.querySelectorAll('.sticker, .sticker-fallback').length,
    audio: document.querySelectorAll('.att-audio audio').length,
    video: document.querySelectorAll('.att-video').length,
    cmp: document.querySelectorAll('.cmp-btn').length,
  }));
  console.log(JSON.stringify(pieces));
  await page.screenshot({ path: process.env.SC + '/preview/media-1.png' });
  await page.evaluate(() => { const m = document.getElementById('messages'); m.scrollTop = m.scrollHeight; });
  await page.waitForTimeout(300);
  await page.screenshot({ path: process.env.SC + '/preview/media-2.png' });
  await page.goto(base + '?demo=1&nocontent=1');
  await page.waitForTimeout(500);
  await page.click('[data-channel="700000000000000004"]');
  await page.waitForTimeout(300);
  console.log('notice visible:', await page.isVisible('#notice'));
  console.log('errors', JSON.stringify(errors));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
