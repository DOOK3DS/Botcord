const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch(); const p = await b.newPage();
  p.on('pageerror', (e) => console.log('PAGEERROR', e.message));
  p.on('console', (m) => { if (m.type()==='error') console.log('CONSOLE', m.text()); });
  await p.goto('file://' + process.env.SC + '/preview/index.html?demo=1');
  await p.waitForTimeout(500);
  await b.close();
})();
