const { chromium } = require('playwright');
const base = 'file:///tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/preview2/index.html';
const shots = '/tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/preview2';
const assert = (cond, msg) => { if (!cond) throw new Error('FALHA: ' + msg); console.log('ok -', msg); };
(async () => {
  const browser = await chromium.launch();
  const errors = [];
  const open = async (query) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource|ERR_/.test(m.text())) errors.push(m.text()); });
    await page.goto(base + '?demo=1' + query);
    await page.waitForTimeout(150);
    await page.click('#connect-btn').catch(() => {});
    await page.waitForTimeout(700);
    return page;
  };

  // 1) Bot com permissão total
  let page = await open('&voice=1');
  await page.waitForSelector('#sidebar-header.can-admin', { timeout: 4000 });
  assert(true, 'cabeçalho do servidor ganha a engrenagem quando o bot é administrador');
  await page.click('#sidebar-header');
  await page.waitForSelector('#guild-settings-layer:not(.hidden)');
  const tabs = await page.$$eval('.gs-tab', (els) => els.map((e) => e.textContent.trim()));
  assert(tabs.join('|') === 'Visão geral|Canais|Cargos|Membros|Banimentos', 'todas as abas aparecem para o administrador: ' + tabs.join(', '));
  await page.screenshot({ path: shots + '/gs-overview.png' });

  await page.click('[data-gs-tab="channels"]');
  assert((await page.textContent('#gs-content')).includes('Criar canal'), 'aba Canais mostra a criação de canal');
  await page.screenshot({ path: shots + '/gs-channels.png' });

  await page.click('[data-gs-tab="roles"]');
  assert((await page.$$('#gs-content .gs-item')).length >= 2, 'aba Cargos lista os cargos editáveis');

  await page.click('[data-gs-tab="members"]');
  await page.click('#gs-members-list [data-gs-act="toggleMember"]');
  const panel = await page.textContent('.gs-panel');
  assert(panel.includes('Salvar cargos') && panel.includes('Expulsar') && panel.includes('Aplicar'), 'painel do membro mostra cargos, castigo e expulsão');
  await page.screenshot({ path: shots + '/gs-members.png' });

  // Confirmação em dois cliques para expulsar
  await page.click('.gs-panel [data-gs-act="kick"]');
  assert((await page.textContent('.gs-panel')).includes('Confirmar'), 'expulsar pede confirmação no próprio botão');

  await page.click('[data-gs-tab="bans"]');
  await page.waitForSelector('text=Spammer', { timeout: 2000 });
  assert(true, 'aba Banimentos carrega a lista pedida ao Rust');

  // Esc fecha o painel
  await page.keyboard.press('Escape');
  await page.waitForSelector('#guild-settings-layer.hidden', { state: 'attached' });
  assert(true, 'Esc fecha as configurações do servidor');

  // Clique no canal de voz: abre o chat da call e conecta
  await page.click('[data-voice="700000000000000007"]');
  await page.waitForTimeout(450);
  const title = await page.textContent('#chat-title');
  assert(title.includes('Sala de voz'), 'clicar no canal de voz abre o chat dele: ' + title.trim());
  const voiceTitle = await page.textContent('#voice-title');
  assert(voiceTitle.includes('Voz conectada'), 'o bot entra na call ao abrir o chat de voz');
  await page.click('[data-voice="700000000000000007"]');
  await page.waitForTimeout(200);
  assert(!(await page.$eval('#voice-panel', (e) => e.classList.contains('hidden'))), 'clicar de novo no canal não desconecta da call');
  await page.screenshot({ path: shots + '/voice-chat.png' });
  await page.close();

  // 2) Bot sem permissão de administração: só Canais
  page = await open('&noadmin=1');
  await page.waitForSelector('#sidebar-header.can-admin', { timeout: 4000 });
  await page.click('#sidebar-header');
  await page.waitForSelector('#guild-settings-layer:not(.hidden)');
  const limited = await page.$$eval('.gs-tab', (els) => els.map((e) => e.textContent.trim()));
  assert(limited.join('|') === 'Canais', 'bot sem administrador vê só as áreas permitidas: ' + limited.join(', '));
  await page.close();

  assert(errors.length === 0, 'sem erros de página: ' + errors.join(' | '));
  await browser.close();
  console.log('TUDO OK');
})().catch((e) => { console.error(e.message); process.exit(1); });
