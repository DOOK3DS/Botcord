const { chromium } = require('playwright');
const base = 'file://' + process.env.SC + '/preview/index.html';
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1280, height: 800 } });
  await p.goto(base + '?demo=1');
  await p.waitForTimeout(500);
  await p.click('[data-channel="700000000000000004"]');
  await p.waitForTimeout(300);
  await p.evaluate(() => { document.querySelector('.emb').scrollIntoView({ block: 'center' }); });
  await p.waitForTimeout(300);
  await p.screenshot({ path: process.env.SC + '/preview/media-3.png' });
  await p.evaluate(() => { document.querySelector('.att-audio.voice').scrollIntoView({ block: 'center' }); });
  await p.waitForTimeout(300);
  await p.screenshot({ path: process.env.SC + '/preview/media-4.png' });
  await b.close();
})();
