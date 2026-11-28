const { chromium } = require('playwright');
const base = 'file:///tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/preview/index.html';
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  page.on('console', (m) => { if (m.type() === 'error') errors.push('console: ' + m.text()); });
  const shot = async (name, url, action) => {
    await page.goto(url);
    await page.waitForTimeout(700);
    if (action) await action(page);
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${process.env.SC}/preview/${name}.png` });
  };
  await shot('login', base);
  await shot('main', base + '?demo=1');
  await shot('chat', base + '?demo=1', async (p) => { await p.click('[data-channel="700000000000000004"]'); });
  await shot('voice', base + '?demo=1&voice=1', async (p) => { await p.click('[data-channel="700000000000000004"]'); });
  await shot('profile', base + '?demo=1', async (p) => { await p.click('[data-channel="700000000000000004"]'); await p.waitForTimeout(300); await p.click('.msg-left[data-user="100000000000000003"]'); });
  await shot('settings', base + '?demo=1', async (p) => { await p.click('#settings-btn'); await p.waitForTimeout(300); });
  await shot('dm', base + '?demo=1', async (p) => { await p.click('#home-btn'); await p.waitForTimeout(300); await p.click('[data-dm="400000000000000001"]'); });
  await shot('me', base + '?demo=1', async (p) => { await p.click('#me-card'); });
  console.log('errors:', JSON.stringify(errors, null, 1));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
