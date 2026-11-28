const { chromium } = require('playwright');
const base = 'file:///tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/preview/index.html';
const assert = (cond, msg) => { if (!cond) throw new Error('FALHA: ' + msg); console.log('ok -', msg); };
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (m.type() === 'error' && !/ERR_TUNNEL|Failed to load resource/.test(m.text())) errors.push(m.text()); });
  // Captura o que a interface enviaria ao Rust.
  await page.goto(base + '?demo=1');
  await page.evaluate(() => { window.__sent = []; window.ipc = { postMessage: (s) => window.__sent.push(JSON.parse(s)) }; });
  await page.reload(); // recarrega sem demo: não há ipc antes do reload, então injetamos via init script abaixo
  await page.addInitScript(() => { window.__sent = []; window.ipc = { postMessage: (s) => window.__sent.push(JSON.parse(s)) }; });
  await page.goto(base);
  await page.waitForTimeout(300);
  // Login: envia connect com token e remember
  await page.fill('#token-input', 'token-de-teste');
  await page.click('#connect-btn');
  const sent1 = await page.evaluate(() => window.__sent);
  assert(sent1.some((m) => m.type === 'ready'), 'página avisa o Rust que está pronta');
  assert(sent1.some((m) => m.type === 'connect' && m.token === 'token-de-teste' && m.remember === true), 'login envia connect com token e lembrar');
  // Simula o Rust respondendo como o Gateway faria
  const emit = (kind, data) => page.evaluate(([k, d]) => window.botcord.onBackend({ kind: k, data: d }), [kind, data]);
  const user = { id: '900', username: 'bot', globalName: 'Bot', avatar: null, banner: null, bot: true };
  await emit('connected', user);
  await emit('gatewayPhase', { online: { messageContent: true } });
  await emit('guildUpsert', { id: '800', name: 'Servidor', icon: null });
  await page.waitForTimeout(100);
  let sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'loadChannels' && m.guildId === '800'), 'ao entrar no servidor pede os canais ao Rust');
  await emit('channelsLoaded', [
    { id: '1', name: 'geral', type: 0, parentId: null, position: 0 },
    { id: '2', name: 'Sala', type: 2, parentId: null, position: 1 },
  ]);
  await emit('messagesLoaded', []);
  await page.click('[data-channel="1"]');
  sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'loadMessages' && m.channelId === '1'), 'abrir canal pede o histórico');
  // Envio de mensagem pelo Enter
  await page.fill('#composer-input', 'olá **mundo**');
  await page.press('#composer-input', 'Enter');
  sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'sendMessage' && m.channelId === '1' && m.content === 'olá **mundo**'), 'Enter envia a mensagem');
  await emit('messageSent', { id: '77', channelId: '1', guildId: '800', content: 'olá **mundo**', timestamp: new Date().toISOString(), author: { id: '900', username: 'bot', globalName: 'Bot', avatar: null, bot: true }, attachments: [] });
  const bodyHtml = await page.innerHTML('#messages');
  assert(bodyHtml.includes('<strong>mundo</strong>'), 'mensagem enviada aparece com negrito');
  // Voz: entrar, conectar e sair
  await page.click('[data-voice="2"]');
  sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'joinVoice' && m.channelId === '2' && m.guildId === '800'), 'clicar no canal de voz pede entrada');
  await emit('voiceStatus', { channelId: '2', connected: true, text: 'Voz conectada' });
  assert(!(await page.isHidden('#voice-panel')), 'painel de voz aparece quando conectado');
  await page.click('#voice-leave');
  sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'leaveVoice' && m.guildId === '800'), 'botão de desconectar pede saída');
  await emit('voiceStatus', { channelId: null, connected: false, text: 'Saiu do canal de voz' });
  assert(await page.isHidden('#voice-panel'), 'painel some depois de sair');
  // Mudo e surdina
  await page.click('#mute-btn');
  sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'setSelfState' && m.muted === true), 'mudo envia estado ao Rust');
  // Configurações: abrir e escolher saída
  await page.click('#settings-btn');
  await emit('devices', { inputs: ['Mic A'], outputs: ['Saida B'], input: null, output: null });
  await page.click('#output-list .opt[data-index="0"]');
  sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'pickDevice' && m.kind === 'output' && m.name === 'Saida B'), 'escolher saída envia o dispositivo');
  await page.keyboard.press('Escape');
  assert(await page.isHidden('#settings-layer'), 'Esc fecha as configurações');
  // DM por ID
  await page.click('#home-btn');
  await page.fill('#dm-input', '123456789');
  await page.press('#dm-input', 'Enter');
  sent = await page.evaluate(() => window.__sent);
  assert(sent.some((m) => m.type === 'openDm' && m.recipientId === '123456789'), 'abrir DM pelo ID envia o pedido');
  // Erro do Rust aparece como aviso
  await emit('error', 'Conecte-se com o token do bot primeiro.');
  assert((await page.textContent('#toast')).includes('Conecte-se'), 'erro do Rust aparece no aviso');
  assert(errors.length === 0, 'nenhum erro de JavaScript: ' + JSON.stringify(errors));
  await browser.close();
  console.log('TODOS OS FLUXOS OK');
})().catch((e) => { console.error(e.message); process.exit(1); });
