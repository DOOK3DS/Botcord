const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
  await p.goto('file:///tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/preview2/index.html?demo=1&voice=1');
  await p.waitForTimeout(150);
  await p.click('#connect-btn').catch(() => {});
  await p.waitForTimeout(700);
  await p.click('text=geral');
  await p.waitForTimeout(700);
  await p.screenshot({ path: '/tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/preview2/target-msgs.png' });
  await b.close();
})();
