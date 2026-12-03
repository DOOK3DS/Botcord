/* Botcord: interface. Fala com o Rust por window.ipc (JSON) e recebe eventos em
   window.botcord.onBackend(evento). Fora do WebView (ex.: navegador de teste) roda o
   modo de demonstração com dados fictícios. */
(function () {
  'use strict';

  // ------------------------------------------------------------------
  // Ícones (SVG, herdam a cor do texto)
  // ------------------------------------------------------------------
  const svg = (body, cls) =>
    `<svg class="${cls || ''}" width="24" height="24" viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
  const ICON = {
    chevron: svg('<path d="M7 10l5 5 5-5z" fill="currentColor"/>'),
    hash: svg('<path d="M9.5 3.5 7.5 20.5M16.5 3.5 14.5 20.5M4.5 8.5h16M3.5 15.5h16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    speaker: svg('<path d="M11 4.5 6.5 8.5H3.5v7h3L11 19.5z" fill="currentColor"/><path d="M15 8.6a4.5 4.5 0 0 1 0 6.8M17.8 6a8.3 8.3 0 0 1 0 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    mic: svg('<rect x="9" y="3" width="6" height="11" rx="3" fill="currentColor"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M9 21h6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    headphones: svg('<path d="M4.5 14v-2.5a7.5 7.5 0 0 1 15 0V14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><rect x="3" y="13" width="4.5" height="7" rx="2" fill="currentColor"/><rect x="16.5" y="13" width="4.5" height="7" rx="2" fill="currentColor"/>'),
    gear: svg('<circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>'),
    phoneOff: svg('<path d="M3.2 13.4C5.2 11.2 8.4 10 12 10s6.8 1.2 8.8 3.4c.5.6.5 1.4 0 2l-2.2 2.2c-.5.5-1.3.6-1.9.2l-2.3-1.6c-.5-.3-.8-.9-.7-1.5l.1-.9c-.9-.3-1.9-.5-2.9-.5s-2 .2-2.9.5l.1.9c.1.6-.2 1.2-.7 1.5l-2.3 1.6c-.6.4-1.4.3-1.9-.2l-2.2-2.2c-.5-.5-.5-1.4 0-2z" fill="currentColor"/>'),
    signal: svg('<path d="M12 19.1a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8z" fill="currentColor"/><path d="M5.7 14.4a9 9 0 0 1 12.6 0" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/><path d="M2.5 10.6a13.5 13.5 0 0 1 19 0" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>'),
    plus: svg('<path d="M12 5v14M5 12h14" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/>'),
    users: svg('<circle cx="9" cy="8" r="3.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="M2.5 20c.5-3.5 3-5.5 6.5-5.5s6 2 6.5 5.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="17" cy="9" r="2.8" fill="none" stroke="currentColor" stroke-width="2"/><path d="M17.5 14.2c2.4.3 3.9 2 4.2 4.8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    search: svg('<circle cx="11" cy="11" r="6.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="M16 16l4.5 4.5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    chevron: svg('<path d="M6 9l6 6 6-6" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>'),
    check: svg('<path d="M5 12.5l4.5 4.5L19 7.5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>'),
    close: svg('<path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/>'),
    file: svg('<path d="M6 3h8l4 4v14H6z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><path d="M14 3v4h4" fill="none" stroke="currentColor" stroke-width="2"/>'),
    arrow: svg('<path d="M5 12h13M13 6l6 6-6 6" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>'),
    logo: svg('<path d="M7.5 6.5c2-1 3-1.2 4.5-1.3l.4.8c1.3-.2 2.7-.2 4 0l.4-.8c1.5.1 2.5.3 4.5 1.3 1.9 2.8 2.8 5.8 2.9 9.5-1.6 1.3-3.1 2.1-4.6 2.5l-1-1.6c.6-.2 1.2-.5 1.8-.9l-.5-.4c-3.2 1.5-6.8 1.5-10 0l-.5.4c.6.4 1.2.7 1.8.9l-1 1.6c-1.5-.4-3-1.2-4.6-2.5.1-3.7 1-6.7 2.9-9.5zM9.3 13.6c-.9 0-1.6.9-1.6 2s.7 2 1.6 2 1.6-.9 1.6-2-.7-2-1.6-2zm5.4 0c-.9 0-1.6.9-1.6 2s.7 2 1.6 2 1.6-.9 1.6-2-.7-2-1.6-2z" fill="currentColor"/>', 'logo'),
    // Câmera, compartilhar tela e atividades: botões de mídia ainda desativados.
    video: svg('<rect x="3" y="6.5" width="12.5" height="11" rx="2" fill="none" stroke="currentColor" stroke-width="2"/><path d="M15.5 11l4.5-2.6v7.2L15.5 13z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>'),
    screen: svg('<rect x="3" y="4.5" width="18" height="13" rx="2" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 14V8M9.5 10.5L12 8l2.5 2.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 17.5v3M9 20.5h6" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    activity: svg('<path d="M12 2.5c3.2 1.6 5 4.6 5 8.1 0 1.4-.3 2.8-.9 4.1H7.9A11.4 11.4 0 0 1 7 10.6c0-3.5 1.8-6.5 5-8.1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><circle cx="12" cy="10" r="1.8" fill="currentColor"/><path d="M8.6 16.6L6 21l3.6-1.6M15.4 16.6L18 21l-3.6-1.6" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>'),
    megaphone: svg('<path d="M5.5 9.5H9l7.5-4.5v14L9 14.5H5.5A1.5 1.5 0 0 1 4 13v-2a1.5 1.5 0 0 1 1.5-1.5z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><path d="M8.6 14.6V19a1.6 1.6 0 0 0 3.2 0v-3.2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M18.6 9.4a4 4 0 0 1 0 5.2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    // Supressão de ruído (Krisp): ondas de equalizador, ainda desativada.
    noise: svg('<path d="M4 10v4M8 7v10M12 4.5v15M16 7v10M20 10v4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>'),
    micOff: svg('<rect x="9" y="3" width="6" height="11" rx="3" fill="currentColor"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M9 21h6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M4 4l16 16" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>'),
    headphonesOff: svg('<path d="M4.5 14v-2.5a7.5 7.5 0 0 1 15 0V14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><rect x="3" y="13" width="4.5" height="7" rx="2" fill="currentColor"/><rect x="16.5" y="13" width="4.5" height="7" rx="2" fill="currentColor"/><path d="M4 4l16 16" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>'),
    play: svg('<path d="M8 5.4v13.2L19 12z" fill="currentColor"/>'),
  };

  // ------------------------------------------------------------------
  // Utilidades
  // ------------------------------------------------------------------
  const $ = (id) => document.getElementById(id);
  const hasIpc = Boolean(window.ipc && typeof window.ipc.postMessage === 'function');
  const AVATAR_COLORS = ['#5865f2', '#57f287', '#fee75c', '#eb459e', '#ed4245', '#3ba55c', '#faa61a', '#9b84ec'];
  const STATUS_TEXT = { online: 'Online', idle: 'Ausente', dnd: 'Não perturbe', offline: 'Offline', invisible: 'Offline' };

  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function initialsOf(name) {
    const words = String(name || '?').trim().split(/\s+/).filter(Boolean);
    if (words.length === 0) return '?';
    if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
    return (words[0][0] + words[1][0]).toUpperCase();
  }

  function colorFor(id) {
    let hash = 0;
    for (const ch of String(id || '')) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
    return AVATAR_COLORS[hash % AVATAR_COLORS.length];
  }

  function defaultAvatarUrl(id) {
    let index = 0;
    try { index = Number((BigInt(id) >> 22n) % 6n); } catch (_) { index = 0; }
    return `https://cdn.discordapp.com/embed/avatars/${index}.png`;
  }

  function avatarUrl(id, hash) {
    if (!hash) return defaultAvatarUrl(id);
    return `https://cdn.discordapp.com/avatars/${id}/${hash}.png?size=80`;
  }

  // Cores das placas de identificação, iguais às do cliente do Discord/Phoenix.
  const NAMEPLATE_PALETTE = {
    crimson: '#900007', berry: '#893A99', sky: '#0080B7', teal: '#086460',
    forest: '#2D5401', bubble_gum: '#DC3E97', violet: '#730BC8', cobalt: '#0131C2',
    clover: '#047B20', lemon: '#F6CD12', white: '#FFFFFF', black: '#000000',
  };

  const CDN = 'https://cdn.discordapp.com';

  function cdnAsset(path) {
    if (!path || typeof path !== 'string') return null;
    if (/^(https?:|data:|blob:)/i.test(path)) return path;
    return CDN + (path.startsWith('/') ? path : '/' + path);
  }

  // Moldura: o Discord serve o item novo pela loja de colecionáveis e mantém o
  // caminho antigo (avatar-decoration-presets) como alternativa.
  function decoStill(data) {
    const asset = data.asset;
    const sku = data.sku_id || data.skuId;
    if (sku) return `${CDN}/media/v1/collectibles-shop/${sku}/static?asset=${encodeURIComponent(asset)}`;
    return `${CDN}/avatar-decoration-presets/${asset}.png?size=96&passthrough=false`;
  }

  function decoLegacy(data) {
    return `${CDN}/avatar-decoration-presets/${data.asset}.png?size=96&passthrough=false`;
  }

  // Só molduras animadas (asset começando com "a_") têm versão em movimento.
  function decoAnimated(data) {
    const asset = data.asset || '';
    if (!asset.startsWith('a_')) return null;
    return `${CDN}/avatar-decoration-presets/${asset}.webp?size=96&animated=true`;
  }

  // Os colecionáveis podem vir como objeto ({ nameplate }) ou como lista de
  // itens ({ type: 2 } placa, { type: 3 } moldura). Normalizamos os dois.
  function collectibleItems(collectibles) {
    if (!collectibles) return [];
    if (Array.isArray(collectibles)) return collectibles.filter((it) => it && typeof it === 'object');
    if (typeof collectibles !== 'object') return [];
    const items = [];
    if (collectibles.nameplate) items.push({ ...collectibles.nameplate, type: 2 });
    for (const key of ['avatar_frame', 'avatarFrame', 'profile_frame', 'profileFrame']) {
      if (collectibles[key]) items.push({ ...collectibles[key], type: 3 });
    }
    if (!items.length) items.push(collectibles);
    return items;
  }

  function plateOf(collectibles) {
    return collectibleItems(collectibles).find((it) => it && (Number(it.type) === 2 ||
      it.nameplate || it.asset && String(it.asset).startsWith('nameplates/'))) || null;
  }

  function frameOf(collectibles) {
    return collectibleItems(collectibles).find((it) => it && (Number(it.type) === 3 ||
      it.avatar_frame || it.avatarFrame || it.profile_frame || it.profileFrame)) || null;
  }

  // Moldura nova (avatar frame), vinda dos colecionáveis do membro. Pode ter
  // camadas próprias; sem elas, usamos o asset/sku direto na loja.
  function frameInfo(collectibles, product) {
    const frame = frameOf(collectibles);
    const productItem = product && Array.isArray(product.items)
      ? product.items.find((it) => it && (Number(it.type) === 3 || Array.isArray(it.layers)))
      : null;
    if (!frame && !productItem) return null;
    const sku = (frame && (frame.sku_id || frame.skuId || frame.id)) ||
      (productItem && (productItem.sku_id || productItem.skuId)) ||
      (product && (product.sku_id || product.skuId)) || '';
    const layers = (frame && Array.isArray(frame.layers) && frame.layers) ||
      (productItem && Array.isArray(productItem.layers) && productItem.layers) || [];
    const built = layers.map((layer, index) => {
      if (!layer || typeof layer !== 'object') return null;
      const direct = layer.src || (layer.asset && String(layer.asset).startsWith('http') ? layer.asset : null);
      const layerKey = layer.id || layer.asset || layer.type || 'static';
      const url = direct ? cdnAsset(direct)
        : sku && layerKey
          ? `${CDN}/media/v1/collectibles-shop/${sku}/${layerKey}/static`
          : null;
      if (!url) return null;
      const orderKey = String(layer.order ?? index);
      const order = orderKey === 'back' ? 0 : orderKey === 'front' ? 2 : (Number(orderKey) || 0);
      return { url, order };
    }).filter(Boolean);
    if (!built.length && sku) built.push({ url: `${CDN}/media/v1/collectibles-shop/${sku}/static`, order: 0 });
    if (!built.length && frame && frame.asset) built.push({ url: cdnAsset(frame.asset), order: 0 });
    return built.length ? { sku, layers: built.sort((a, b) => a.order - b.order) } : null;
  }

  // Efeito de perfil: o produto colecionável descreve as camadas e o quadro
  // estático. Sem produto, guardamos ao menos o sku para tentar de novo depois.
  function effectInfo(effect, product) {
    if (!effect && !product) return null;
    const items = product && Array.isArray(product.items) ? product.items : [];
    const item = items.find((it) => it && Array.isArray(it.effects) && it.effects.length) ||
      items.find((it) => it && Number(it.type) === 1) || null;
    const effects = item && Array.isArray(item.effects) ? item.effects : [];
    const layers = effects.map((fx, index) => {
      if (!fx) return null;
      const random = Array.isArray(fx.randomizedSources) && fx.randomizedSources.length
        ? fx.randomizedSources[0]
        : null;
      const url = fx.src || random || fx.staticFrameSrc || fx.static_frame_src;
      if (!url) return null;
      return {
        url: cdnAsset(url),
        position: fx.position || 'center',
        zIndex: Number(fx.zIndex ?? fx.z_index ?? (index + 1)) || (index + 1),
      };
    }).filter(Boolean);
    const still = item && (item.staticFrameSrc || item.static_frame_src ||
      item.reducedMotionSrc || item.reduced_motion_src || item.thumbnailPreviewSrc);
    const sku = effect && (effect.sku_id || effect.skuId || effect.id);
    if (!layers.length && !still && !sku) return null;
    return { sku: sku || '', still: still ? cdnAsset(still) : null, layers };
  }

  // Avatar com iniciais por baixo: se a imagem não carregar, as iniciais aparecem.
  // Guarda a moldura (avatar decoration) e a placa (nameplate) de um usuário.
  // Os dados podem chegar pelo Gateway (nível do membro) ou pelo REST; nunca
  // apagamos um dado bom só porque a outra fonte não mandou o campo.
  function noteCosmetics(id, user) {
    if (!id || !user) return;
    const deco = user.avatarDecorationData && user.avatarDecorationData.asset ? user.avatarDecorationData : null;
    const plate = plateOf(user.collectibles);
    const effect = user.profileEffect || (user.collectibles &&
      (user.collectibles.profile_effect || user.collectibles.profileEffect)) || null;
    const frame = frameInfo(user.collectibles, user.profileFrameProduct);
    const fx = effectInfo(effect, user.profileEffectProduct);
    const fxReady = Boolean(fx && ((fx.layers && fx.layers.length) || fx.still));
    const prev = S.cosmetics[id] || {};
    S.cosmetics[id] = {
      ...prev,
      decoration: deco ? decoStill(deco) : prev.decoration || null,
      decorationLegacy: deco ? decoLegacy(deco) : prev.decorationLegacy || null,
      animation: deco ? decoAnimated(deco) : prev.animation || null,
      nameplate: plate ? `${CDN}/assets/collectibles/${plate.asset}static.png` : prev.nameplate || null,
      plateLabel: (plate && plate.label) || prev.plateLabel || '',
      palette: (plate && NAMEPLATE_PALETTE[plate.palette]) || prev.palette || null,
      frame: frame || prev.frame || null,
      effect: fxReady ? fx : (prev.effect || fx || null),
    };
  }

  // O Gateway manda moldura/placa no próprio objeto do membro. Só consultamos o
  // REST de quem chegou sem esses campos (cache antigo), para não gastar minutos
  // da fila do worker com uma consulta por membro.
  function cosmeticsKnown(member) {
    return Boolean(member) && 'avatarDecorationData' in member && 'collectibles' in member;
  }

  // Pede ao Rust a moldura e a placa dos membros que ainda não foram consultados nesta sessão.
  function requestCosmetics(guildId, ids) {
    const fresh = ids.filter((id) => id && !S.cosmeticsAsked.has(id));
    if (!fresh.length) return;
    fresh.forEach((id) => S.cosmeticsAsked.add(id));
    send({ type: 'fetchCosmetics', guildId: guildId || null, userIds: fresh.slice(0, 200) });
  }

  function decoHtml(id) {
    const cos = S.cosmetics[id];
    if (!cos || !cos.decoration) return '';
    const fallback = cos.decorationLegacy && cos.decorationLegacy !== cos.decoration
      ? ` data-fallback="${esc(cos.decorationLegacy)}"`
      : '';
    const anim = cos.animation ? ` data-anim="${esc(cos.animation)}"` : '';
    return `<img class="deco" src="${esc(cos.decoration)}" data-still="${esc(cos.decoration)}"${anim}${fallback} alt="" draggable="false" ` +
      `onerror="if(this.dataset.fallback){this.src=this.dataset.fallback;delete this.dataset.fallback;}else{this.remove();}">`;
  }

  function frameHtml(id) {
    const cos = S.cosmetics[id];
    if (!cos || !cos.frame || !cos.frame.layers || !cos.frame.layers.length) return '';
    const layers = cos.frame.layers.map((layer) =>
      `<img class="avatar-frame-layer" src="${esc(layer.url)}" style="z-index:${Number(layer.order) || 0}" alt="" draggable="false" onerror="this.remove()">`
    ).join('');
    return `<span class="avatar-frame" aria-hidden="true">${layers}</span>`;
  }

  function effectHtml(id) {
    const cos = S.cosmetics[id];
    if (!cos || !cos.effect) return '';
    const fx = cos.effect;
    const layers = fx.layers.map((layer) => {
      const position = typeof layer.position === 'string' ? layer.position : 'center';
      return `<img class="fx-layer" src="${esc(layer.url)}" style="z-index:${layer.zIndex};object-position:${esc(position)}" alt="" draggable="false" onerror="this.remove()">`;
    }).join('');
    const still = fx.still && !fx.layers.length
      ? `<img class="fx-still" src="${esc(fx.still)}" alt="" draggable="false" onerror="this.remove()">`
      : '';
    if (!layers && !still) return '';
    return `<div class="profile-fx" aria-hidden="true">${still}${layers}</div>`;
  }

  function avatarHtml(id, name, hash, status, extraClass) {
    const dot = status ? `<i class="status-dot ${esc(status)}"></i>` : '';
    return `<div class="avatar ${extraClass || ''}" style="--c:${colorFor(id)}">` +
      `<span class="initials">${esc(initialsOf(name))}</span>` +
      `<img src="${esc(avatarUrl(id, hash))}" alt="" draggable="false" onerror="this.remove()">${decoHtml(id)}${frameHtml(id)}${dot}</div>`;
  }

  function guildIconUrl(guild) {
    return `https://cdn.discordapp.com/icons/${guild.id}/${guild.icon}.png?size=96`;
  }

  // Ícone de um servidor em comum; usa as iniciais quando o bot não tem o ícone.
  function mutualGuildHtml(item) {
    const guild = S.guilds.find((g) => g.id === item.id);
    const label = (guild && guild.name) || item.nick || 'Servidor em comum';
    if (guild && guild.icon) {
      return `<span class="pop-mutual-icon" title="${esc(label)}">` +
        `<img src="${esc(guildIconUrl(guild))}" alt="${esc(label)}" loading="lazy" draggable="false" onerror="this.remove()"></span>`;
    }
    return `<span class="pop-mutual-icon fallback" title="${esc(label)}" style="--c:${colorFor(item.id)}">` +
      `${esc(initialsOf(label))}</span>`;
  }

  function hm(timestamp) {
    return new Date(timestamp).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
  }

  function sameDay(a, b) {
    return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
  }

  function headTime(timestamp) {
    const date = new Date(timestamp);
    const now = new Date();
    const yesterday = new Date(now.getTime() - 86400000);
    if (sameDay(date, now)) return `Hoje às ${hm(timestamp)}`;
    if (sameDay(date, yesterday)) return `Ontem às ${hm(timestamp)}`;
    return `${date.toLocaleDateString('pt-BR')} ${hm(timestamp)}`;
  }

  function dividerLabel(timestamp) {
    return new Date(timestamp).toLocaleDateString('pt-BR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
  }

  function displayName(user) {
    if (!user) return 'Usuário';
    return user.globalName || user.username || 'Usuário';
  }

  function formatSize(bytes) {
    if (!bytes && bytes !== 0) return '';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }

  // Ordem igual à do Discord: canais sem categoria primeiro, depois cada categoria.
  function buildSections(channels) {
    const byPosition = (a, b) => (a.position - b.position) || String(a.id).localeCompare(String(b.id));
    const categories = channels.filter((c) => c.type === 4).sort(byPosition);
    const categoryIds = new Set(categories.map((c) => c.id));
    const displayable = (c) => c.type === 0 || c.type === 5 || c.type === 2 || c.type === 13;
    const sections = [];
    const loose = channels.filter((c) => displayable(c) && !(c.parentId && categoryIds.has(c.parentId))).sort(byPosition);
    if (loose.length) sections.push({ category: null, channels: loose });
    for (const category of categories) {
      const children = channels.filter((c) => displayable(c) && c.parentId === category.id).sort(byPosition);
      sections.push({ category, channels: children });
    }
    return sections;
  }

  // ------------------------------------------------------------------
  // Estado
  // ------------------------------------------------------------------
  const S = {
    screen: 'login',
    me: null,
    online: false,
    phase: 'idle',
    guilds: [],
    selectedGuild: null,
    selectedChannel: null,
    dmMode: false,
    selectedDm: null,
    channels: [],
    roles: [],
    messages: [],
    hasMore: false,
    oldestId: null,
    stickBottom: true,
    messageContent: null, // true/false quando online; null antes disso
    members: new Map(), // guildId -> { members: Map(userId -> member), presences: Map(userId -> status) }
    dms: [],
    dmUnread: {},
    voiceUsers: new Map(), // userId -> { channelId, name }
    voice: null, // { channelId, guildId, connected, text }
    muted: false,
    deafened: false,
    presence: 'online', // online | idle | dnd | invisible
    cosmeticsAsked: new Set(), // usuários já consultados (molduras e placas)
    cosmetics: {}, // userId -> moldura e placa de identificação (vindos do Discord)
    layout: { items: [] }, // ordem da lateral e pastas (guardadas no computador)
    openFolders: new Set(),
    drag: null,
    renderPending: false,
    folderEdit: null,
    collapsed: new Set(),
    membersOpen: true,
    search: '',
    profile: null, // { userId, x, y, user, bioOpen }
    profileDetails: {}, // userId -> { bio, pronouns, mutualGuilds }
    customStatuses: new Map(), // "guildId:userId" -> texto do status personalizado
    // Servidores onde o bot já viu esse membro. O endpoint de perfil completo
    // é recusado para bots, então os "servidores em comum" saem daqui.
    userGuilds: new Map(), // userId -> Set(guildId)
    // Seletor de emoji, GIF e figurinha (fica acima do campo de mensagem).
    picker: { open: false, tab: 'emoji', query: '' },
    gifTrending: [],
    gifSearch: {}, // query -> lista de resultados
    gifInFlight: new Set(), // consultas pedidas e ainda sem resposta (ou com erro)
    gifTrendingAsked: false,
    stickerPacks: null,
    stickerPacksAsked: false,
    guildStickers: null, // { guildId, list }
    guildEmojis: new Map(), // guildId -> [{ id, name, animated }]
    devices: null, // { inputs, outputs, input, output }
    settingsOpen: false,
    // Painel de efeitos sonoros (Myinstants): categorias, lista e busca.
    sb: { open: false, cats: null, source: '', sounds: null, loading: false, asked: false, category: null, cache: {} },
    toastTimer: null,
    access: new Map(),
    gs: { open: false, guildId: null, tab: 'overview', confirm: null, openMember: null, memberFilter: '', bans: null },
  };

  const PRESENCE_TEXT = { online: 'Online', idle: 'Ausente', dnd: 'Não perturbe', invisible: 'Invisível' };
  const PHASE_TEXT = {
    idle: 'Desconectado',
    connecting: 'Conectando…',
    authenticating: 'Autenticando…',
    online: 'Online',
    reconnecting: 'Reconectando…',
    failed: 'Desconectado. Tentando de novo…',
  };

  function phaseCode(phase) {
    if (typeof phase === 'string') return phase;
    return Object.keys(phase || {})[0] || 'idle';
  }

  function currentGuild() {
    return S.guilds.find((g) => g.id === S.selectedGuild) || null;
  }

  function membersOf(guildId) {
    return S.members.get(guildId) || { members: new Map(), presences: new Map() };
  }

  function memberOf(userId) {
    const data = membersOf(S.selectedGuild);
    return data.members.get(userId) || null;
  }

  function statusOf(userId) {
    // O próprio bot mostra a presença escolhida no menu de status (online,
    // ausente, não perturbe ou invisível) em vez de sempre "online".
    if (S.me && userId === S.me.id) return S.online ? S.presence : 'offline';
    return membersOf(S.selectedGuild).presences.get(userId) || 'offline';
  }

  function customStatusOf(guildId, userId) {
    return S.customStatuses.get(`${guildId}:${userId}`) || '';
  }

  // Registra em qual servidor o membro apareceu. Vira "servidor em comum".
  function noteMemberGuild(userId, guildId) {
    if (!userId || !guildId) return;
    let set = S.userGuilds.get(userId);
    if (!set) { set = new Set(); S.userGuilds.set(userId, set); }
    set.add(guildId);
  }

  // Servidores em comum entre o bot e o membro, a partir do que o app já viu.
  // O servidor atual vem primeiro; o resto vai por nome. No perfil do próprio
  // bot a seção não aparece: não faz sentido dizer "em comum" consigo mesmo.
  function mutualGuildsOf(userId) {
    if (S.me && userId === S.me.id) return [];
    const ids = S.userGuilds.get(userId);
    if (!ids || !ids.size) return [];
    const items = Array.from(ids, (id) => ({ id, nick: null }));
    items.sort((a, b) => {
      if (a.id === S.selectedGuild) return -1;
      if (b.id === S.selectedGuild) return 1;
      const left = guildById(a.id);
      const right = guildById(b.id);
      return String(left ? left.name : '').localeCompare(String(right ? right.name : ''), 'pt-BR');
    });
    return items;
  }

  function userName(userId) {
    if (S.me && userId === S.me.id) return displayName(S.me);
    const member = memberOf(userId);
    if (member) return member.name;
    for (const dm of S.dms) {
      const recipient = (dm.recipients || []).find((r) => r.id === userId);
      if (recipient) return displayName(recipient);
    }
    const voice = S.voiceUsers.get(userId);
    if (voice && voice.name) return voice.name;
    return 'Usuário';
  }

  function userAvatar(userId) {
    if (S.me && userId === S.me.id) return S.me.avatar;
    const member = memberOf(userId);
    if (member) return member.avatar;
    for (const dm of S.dms) {
      const recipient = (dm.recipients || []).find((r) => r.id === userId);
      if (recipient) return recipient.avatar;
    }
    return null;
  }

  function roleColor(member) {
    if (!member) return null;
    let best = null;
    for (const roleId of member.roles || []) {
      const role = S.roles.find((r) => r.id === roleId);
      if (role && role.color && (!best || role.position > best.position)) best = role;
    }
    if (!best) return null;
    return '#' + best.color.toString(16).padStart(6, '0');
  }

  // ------------------------------------------------------------------
  // Comunicação com o Rust
  // ------------------------------------------------------------------
  function send(message) {
    if (hasIpc) {
      window.ipc.postMessage(JSON.stringify(message));
    } else {
      Demo.handle(message);
    }
  }

  function toast(text, isError) {
    const el = $('toast');
    el.textContent = text;
    el.classList.toggle('error', Boolean(isError));
    el.classList.add('show');
    clearTimeout(S.toastTimer);
    S.toastTimer = setTimeout(() => el.classList.remove('show'), 4200);
  }

  // Eventos vindos do Rust (ou do modo de demonstração).
  const handlers = {
    connected(user) {
      S.me = user;
      noteCosmetics(user.id, user);
      S.screen = 'app';
      S.online = false;
      $('connect-btn').disabled = false;
      $('login-status').textContent = '';
      renderAll();
    },
    connectionFailed(message) {
      S.screen = 'login';
      $('connect-btn').disabled = false;
      $('login-status').textContent = message;
      renderAll();
    },
    tokenPrefill(token) {
      if (typeof token === 'string' && token) $('token-input').value = token;
    },
    tokenSaved() {},
    tokenStorageError(message) {
      toast(`Não foi possível guardar o token: ${message}`, true);
    },
    gatewayPhase(phase) {
      const code = phaseCode(phase);
      S.phase = code;
      S.online = code === 'online';
      S.messageContent = code === 'online' && phase.online ? phase.online.messageContent : null;
      if (S.online && !S.selectedGuild && !S.dmMode && S.guilds.length) {
        chooseGuild(S.guilds[0].id);
        return;
      }
      renderAll();
    },
    gatewayOffline(message) {
      toast(message, true);
    },
    gatewayFailed(data) {
      toast(`${data.message} — ${data.details}`, true);
    },
    guildUpsert(guild) {
      const index = S.guilds.findIndex((g) => g.id === guild.id);
      if (index >= 0) S.guilds[index] = guild; else S.guilds.push(guild);
      if (!S.selectedGuild && !S.dmMode && S.online) {
        chooseGuild(guild.id);
        return;
      }
      renderAll();
    },
    guildRemoved(id) {
      S.guilds = S.guilds.filter((g) => g.id !== id);
      if (S.selectedGuild === id) {
        S.selectedGuild = null;
        S.selectedChannel = null;
        S.channels = [];
        S.messages = [];
      }
      renderAll();
    },
    channelsLoaded(channels) {
      S.channels = channels;
      renderAll();
      renderGuildSettings();
    },
    messagesLoaded(messages) {
      messages.forEach((m) => m.author && noteCosmetics(m.author.id, m.author));
      S.hasMore = messages.length >= 100;
      S.oldestId = messages.length ? messages[0].id : null;
      S.messages = messages;
      S.stickBottom = true;
      renderAll();
    },
    olderMessagesLoaded(messages) {
      messages.forEach((m) => m.author && noteCosmetics(m.author.id, m.author));
      if (!messages.length) {
        S.hasMore = false;
      } else {
        S.oldestId = messages[0].id;
        S.hasMore = messages.length >= 100;
        S.messages = messages.concat(S.messages);
      }
      renderMessages({ keepPosition: true });
    },
    messageCreated(message) {
      if (message.author) noteCosmetics(message.author.id, message.author);
      if (message.channelId === S.selectedChannel) {
        if (!S.messages.some((m) => m.id === message.id)) S.messages.push(message);
        renderMessages();
        renderDmList();
      } else if (!message.guildId) {
        S.dmUnread[message.channelId] = (S.dmUnread[message.channelId] || 0) + 1;
        if (!S.dms.some((dm) => dm.id === message.channelId)) send({ type: 'loadDms' });
        renderSidebar();
      }
    },
    messageSent(message) {
      if (message.channelId === S.selectedChannel) {
        if (!S.messages.some((m) => m.id === message.id)) S.messages.push(message);
        S.stickBottom = true;
        renderMessages();
      }
      if (message.attachments && message.attachments.length) $('composer-input').value = '';
    },
    profileLoaded({ user }) {
      noteCosmetics(user.id, user);
      renderMembers();
      if (S.profile && S.profile.userId === user.id) {
        S.profile.user = user;
        renderProfile();
      }
    },
    profileUpdated({ user }) {
      noteCosmetics(user.id, user);
      S.me = user;
      renderAll();
      if (S.profile && S.profile.isMe) renderProfile();
      toast('Perfil do bot atualizado.');
    },
    profileDetailsLoaded({ userId, details }) {
      if (!userId) return;
      S.profileDetails[userId] = details || {};
      if (S.profile && S.profile.userId === userId) renderProfile();
    },
    cosmeticsLoaded(data) {
      noteCosmetics(data.userId, {
        avatarDecorationData: data.avatarDecorationData,
        collectibles: data.collectibles,
        profileEffect: data.profileEffect,
        profileEffectProduct: data.profileEffectProduct,
        profileFrameProduct: data.profileFrameProduct,
      });
      renderMembers();
      if (S.profile && S.profile.userId === data.userId) renderProfile();
      if (S.me && S.me.id === data.userId) renderUserPanel();
    },
    guildLayout(data) {
      S.layout = { items: (data && data.items) || [] };
      renderGuilds();
    },
    profileImagePicked(data) {
      openImageEditor(data.kind, data.dataUri, data.guildId);
    },
    presenceChanged(data) {
      if (PRESENCE_TEXT[data.status]) {
        S.presence = data.status;
        renderUserPanel();
        renderMembers();
        if (S.profile && S.profile.isMe) renderProfile();
      }
    },
    voiceStatus(data) {
      if (data.connected) {
        S.voice = { channelId: data.channelId, guildId: (S.voice && S.voice.guildId) || S.selectedGuild, connected: true, text: data.text };
      } else if (data.channelId) {
        S.voice = { channelId: data.channelId, guildId: (S.voice && S.voice.guildId) || S.selectedGuild, connected: false, text: data.text };
      } else {
        S.voice = null;
        if (data.text && !/^(Saiu|Saindo)/.test(data.text)) toast(data.text, true);
      }
      renderAll();
    },
    voiceStateChanged(data) {
      if (data.channelId) {
        S.voiceUsers.set(data.userId, { channelId: data.channelId, name: data.name || userName(data.userId) });
      } else {
        S.voiceUsers.delete(data.userId);
      }
      renderSidebar();
    },
    rolesLoaded(data) {
      if (data.guildId === S.selectedGuild) {
        S.roles = data.roles;
        renderMembers();
        renderGuildSettings();
      }
    },
    guildAccess(data) {
      S.access.set(data.guildId, data.access);
      renderSidebar();
      renderGuildSettings();
    },
    adminDone(data) {
      toast(data.message);
      S.gs.bans = null;
      if (data.guildId === S.selectedGuild) {
        send({ type: 'loadChannels', guildId: data.guildId });
        send({ type: 'loadRoles', guildId: data.guildId });
      }
      send({ type: 'loadAccess', guildId: data.guildId });
      loadGuildTab();
      renderGuildSettings();
    },
    guildBans(data) {
      if (data.guildId !== S.gs.guildId) return;
      S.gs.bans = data.bans;
      renderGuildSettings();
    },
    stickerPacksLoaded(packs) {
      S.stickerPacks = Array.isArray(packs) ? packs : [];
      if (S.picker.open && S.picker.tab === 'sticker') renderPickerBody();
    },
    guildStickersLoaded(data) {
      S.guildStickers = { guildId: data.guildId, list: Array.isArray(data.stickers) ? data.stickers : [] };
      if (S.picker.open && S.picker.tab === 'sticker') renderPickerBody();
    },
    gifsLoaded(data) {
      const gifs = Array.isArray(data.gifs) ? data.gifs : [];
      if (!data.query) S.gifTrending = gifs;
      else { S.gifInFlight.delete(data.query); S.gifSearch[data.query] = gifs; }
      if (S.picker.open && S.picker.tab === 'gif') renderPickerBody();
    },
    guildEmojisLoaded(data) {
      S.guildEmojis.set(data.guildId, Array.isArray(data.emojis) ? data.emojis : []);
      if (S.picker.open && S.picker.tab === 'emoji') renderPickerBody();
    },
    soundboardCategories(cats) {
      S.sb.cats = Array.isArray(cats) ? cats : [];
      S.sb.loading = false;
      renderSoundboard();
    },
    soundsLoaded(data) {
      const sounds = Array.isArray(data.sounds) ? data.sounds : [];
      if (S.sb.category) {
        S.sb.cache[S.sb.category] = { source: data.source || '', sounds };
      }
      showSounds(data.source, sounds, S.sb.category);
    },
    soundQueued(data) {
      const seconds = Number(data.seconds || 0);
      const time = seconds ? ` (${seconds.toFixed(1).replace('.', ',')} s)` : '';
      toast(`Tocando "${data.name}"${time} na call.`);
    },
    membersChunk(data) {
      const entry = S.members.get(data.guildId) || { members: new Map(), presences: new Map() };
      for (const member of data.members) {
        entry.members.set(member.userId, member);
        noteCosmetics(member.userId, member);
        noteMemberGuild(member.userId, data.guildId);
      }
      requestCosmetics(data.guildId, data.members.filter((m) => !cosmeticsKnown(m)).map((m) => m.userId));
      for (const [userId, status] of data.presences) entry.presences.set(userId, status);
      S.members.set(data.guildId, entry);
      renderMembers();
    },
    memberUpsert(data) {
      const entry = S.members.get(data.guildId) || { members: new Map(), presences: new Map() };
      entry.members.set(data.member.userId, data.member);
      noteCosmetics(data.member.userId, data.member);
      noteMemberGuild(data.member.userId, data.guildId);
      if (!cosmeticsKnown(data.member)) requestCosmetics(data.guildId, [data.member.userId]);
      S.members.set(data.guildId, entry);
      renderMembers();
    },
    memberRemoved(data) {
      const entry = S.members.get(data.guildId);
      if (entry) {
        entry.members.delete(data.userId);
        entry.presences.delete(data.userId);
      }
      S.customStatuses.delete(`${data.guildId}:${data.userId}`);
      renderMembers();
    },
    presenceUpdate(data) {
      const entry = S.members.get(data.guildId) || { members: new Map(), presences: new Map() };
      entry.presences.set(data.userId, data.status);
      S.members.set(data.guildId, entry);
      renderMembers();
    },
    customStatusChanged(data) {
      const key = `${data.guildId}:${data.userId}`;
      const text = String(data.text || '').trim();
      if (text) S.customStatuses.set(key, text);
      else S.customStatuses.delete(key);
      renderMembers();
      if (S.profile && S.profile.userId === data.userId) renderProfile();
    },
    dmsLoaded(channels) {
      S.dms = channels;
      renderSidebar();
    },
    dmOpened(dm) {
      const index = S.dms.findIndex((item) => item.id === dm.id);
      if (index >= 0) S.dms[index] = dm; else S.dms.unshift(dm);
      selectDm(dm.id);
      toast('Conversa privada aberta.');
    },
    devices(data) {
      S.devices = data;
      renderSettingsLists();
    },
    deviceSaved(data) {
      if (S.devices) {
        if (data.kind === 'input') S.devices.input = data.name; else S.devices.output = data.name;
        renderSettingsLists();
      }
      toast('Salvo. Entra em vigor na próxima conexão de voz.');
    },
    error(message) {
      toast(message, true);
      $('connect-btn').disabled = false;
      // Um pedido do seletor falhou: mostra o estado vazio em vez de "Buscando…".
      S.gifInFlight.clear();
      if (S.picker.open) renderPickerBody();
      if (S.sb.open) {
        S.sb.loading = false;
        renderSoundboard();
      }
    },
  };

  function onBackend(event) {
    try {
      const handler = handlers[event.kind];
      if (handler) handler(event.data);
    } catch (error) {
      console.error(error);
      toast(`Erro na interface: ${error.message}`, true);
    }
  }

  window.botcord = { onBackend };

  // ------------------------------------------------------------------
  // Ações do usuário
  // ------------------------------------------------------------------
  function chooseGuild(guildId) {
    closePicker();
    S.selectedGuild = guildId;
    S.selectedChannel = null;
    S.selectedDm = null;
    S.dmMode = false;
    S.channels = [];
    S.roles = [];
    S.messages = [];
    S.hasMore = false;
    S.oldestId = null;
    S.search = '';
    $('search-input').value = '';
    send({ type: 'loadRoles', guildId });
    send({ type: 'loadChannels', guildId });
    send({ type: 'loadAccess', guildId });
    renderAll();
  }

  function chooseChannel(channelId) {
    S.selectedChannel = channelId;
    S.selectedDm = null;
    S.messages = [];
    S.hasMore = false;
    S.oldestId = null;
    S.stickBottom = true;
    send({ type: 'loadMessages', channelId });
    renderAll();
  }

  function selectDm(dmId) {
    const dm = S.dms.find((item) => item.id === dmId);
    if (!dm) return;
    S.dmMode = true;
    S.selectedGuild = null;
    S.selectedDm = dm;
    S.selectedChannel = dm.id;
    S.messages = [];
    S.hasMore = false;
    S.oldestId = null;
    S.stickBottom = true;
    delete S.dmUnread[dm.id];
    send({ type: 'loadMessages', channelId: dm.id });
    renderAll();
  }

  function openDmHome() {
    S.dmMode = true;
    S.selectedGuild = null;
    S.selectedChannel = null;
    S.selectedDm = null;
    S.messages = [];
    send({ type: 'loadDms' });
    renderAll();
  }

  function clickVoiceChannel(channelId) {
    // Como no Discord, o canal de voz abre o chat da call. A conexão de voz continua
    // separada e sai pelo botão do painel de voz.
    chooseChannel(channelId);
    if (S.voice && S.voice.channelId === channelId) return;
    S.voice = { channelId, guildId: S.selectedGuild, connected: false, text: 'Conectando ao canal de voz…' };
    send({ type: 'joinVoice', guildId: S.selectedGuild, channelId });
    renderAll();
  }

  // Ajuste de imagem: a imagem se move dentro da área e tem zoom, como no Discord.
  // O mesmo editor serve para foto do bot, banner do bot e ícone do servidor.
  const IMAGE_FRAME = { avatar: [240, 240], banner: [400, 142], guild_icon: [240, 240] };
  const IMAGE_OUTPUT = { avatar: [512, 512], banner: [960, 340], guild_icon: [512, 512] };
  const IMAGE_TITLE = { avatar: 'Ajustar foto do bot', banner: 'Ajustar banner do bot', guild_icon: 'Ajustar ícone do servidor' };
  const EDITOR = { kind: null, img: null, natural: [1, 1], zoom: 1, offset: [0, 0], drag: null, guildId: null };

  function editorScale() {
    const [fw, fh] = IMAGE_FRAME[EDITOR.kind];
    const [nw, nh] = EDITOR.natural;
    return Math.max(fw / nw, fh / nh) * EDITOR.zoom;
  }

  function editorDisplayed() {
    const scale = editorScale();
    return [EDITOR.natural[0] * scale, EDITOR.natural[1] * scale];
  }

  function clampEditorOffset(ox, oy) {
    const [fw, fh] = IMAGE_FRAME[EDITOR.kind];
    const [dw, dh] = editorDisplayed();
    const limitX = Math.max(0, dw - fw) / 2;
    const limitY = Math.max(0, dh - fh) / 2;
    return [Math.min(limitX, Math.max(-limitX, ox)), Math.min(limitY, Math.max(-limitY, oy))];
  }

  function setEditorZoom(zoom) {
    EDITOR.zoom = Math.min(4, Math.max(1, zoom));
    EDITOR.offset = clampEditorOffset(EDITOR.offset[0], EDITOR.offset[1]);
    renderImageEditor();
  }

  function renderImageEditor() {
    const [fw, fh] = IMAGE_FRAME[EDITOR.kind];
    const [dw, dh] = editorDisplayed();
    const img = $('image-src');
    img.style.width = dw + 'px';
    img.style.height = dh + 'px';
    img.style.left = (fw - dw) / 2 + EDITOR.offset[0] + 'px';
    img.style.top = (fh - dh) / 2 + EDITOR.offset[1] + 'px';
    $('image-zoom').value = EDITOR.zoom;
    $('image-zoom-label').textContent = `Zoom ${Math.round(EDITOR.zoom * 100)}%`;
  }

  function openImageEditor(kind, dataUri, guildId) {
    if (!IMAGE_FRAME[kind]) return;
    const img = new Image();
    img.onload = () => {
      EDITOR.kind = kind;
      EDITOR.img = img;
      EDITOR.guildId = guildId || null;
      EDITOR.natural = [img.naturalWidth, img.naturalHeight];
      EDITOR.zoom = 1;
      EDITOR.offset = [0, 0];
      const [fw, fh] = IMAGE_FRAME[kind];
      const frame = $('image-frame');
      frame.style.width = fw + 'px';
      frame.style.height = fh + 'px';
      frame.classList.toggle('round', kind === 'avatar' || kind === 'guild_icon');
      frame.classList.toggle('wide', kind === 'banner');
      $('image-src').src = dataUri;
      $('image-title').textContent = IMAGE_TITLE[kind] || 'Ajustar imagem';
      $('image-layer').classList.remove('hidden');
      renderImageEditor();
    };
    img.onerror = () => toast('Não consegui abrir essa imagem.');
    img.src = dataUri;
  }

  function closeImageEditor() {
    $('image-layer').classList.add('hidden');
    EDITOR.kind = null;
    EDITOR.img = null;
    EDITOR.drag = null;
    EDITOR.guildId = null;
  }

  function saveImageEditor() {
    if (!EDITOR.img) return;
    const kind = EDITOR.kind;
    const [fw, fh] = IMAGE_FRAME[kind];
    const [ow, oh] = IMAGE_OUTPUT[kind];
    const scale = editorScale();
    const [dw, dh] = editorDisplayed();
    const left = (fw - dw) / 2 + EDITOR.offset[0];
    const top = (fh - dh) / 2 + EDITOR.offset[1];
    const sx = Math.max(0, -left / scale);
    const sy = Math.max(0, -top / scale);
    const sw = Math.max(1, Math.min(fw / scale, EDITOR.natural[0] - sx));
    const sh = Math.max(1, Math.min(fh / scale, EDITOR.natural[1] - sy));
    const canvas = document.createElement('canvas');
    canvas.width = ow;
    canvas.height = oh;
    const ctx = canvas.getContext('2d');
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(EDITOR.img, sx, sy, sw, sh, 0, 0, ow, oh);
    const dataUri = canvas.toDataURL('image/png');
    if (kind === 'guild_icon') {
      send({ type: 'saveGuildIcon', guildId: EDITOR.guildId, dataUri });
    } else {
      send({ type: 'saveProfileImage', kind, dataUri });
    }
    closeImageEditor();
    toast('Enviando imagem…');
  }

  function setPresence(status) {
    if (!PRESENCE_TEXT[status]) return;
    S.presence = status;
    send({ type: 'setPresence', status });
    // A bolinha muda na hora no card, na lista de membros e no cartão de perfil.
    renderUserPanel();
    renderMembers();
    if (S.profile && S.profile.isMe) renderProfile();
  }

  function toggleStatusMenu(force) {
    const menu = $('status-menu');
    menu.hidden = typeof force === 'boolean' ? !force : !menu.hidden;
  }

  function toggleMute() {
    S.muted = !S.muted;
    send({ type: 'setSelfState', muted: S.muted, deafened: S.deafened });
    renderUserPanel();
  }

  function toggleDeafen() {
    S.deafened = !S.deafened;
    if (S.deafened) S.muted = true;
    send({ type: 'setSelfState', muted: S.muted, deafened: S.deafened });
    renderUserPanel();
  }

  function sendComposer() {
    const input = $('composer-input');
    const content = input.value.trim();
    if (!content || !S.selectedChannel) return;
    input.value = '';
    autosize();
    send({ type: 'sendMessage', channelId: S.selectedChannel, content });
  }

  // ------------------------------------------------------------------
  // Seletor de emoji, GIF e figurinha (fica acima do campo de mensagem)
  // ------------------------------------------------------------------
  // [caractere, nome em minúsculas e sem acento, para a busca]
  const UNICODE_EMOJIS = [
    ['😀', 'sorriso feliz'], ['😃', 'boca aberta'], ['😄', 'olhos fechados'], ['😁', 'sorriso brilhante'],
    ['😆', 'sorrindo muito'], ['😅', 'sorrindo com suor'], ['😂', 'chorando de rir'], ['🤣', 'rolando no chao a rir'],
    ['🙂', 'sorriso leve'], ['😉', 'piscando'], ['😊', 'bochechas coradas'], ['😇', 'anjo sorrindo'],
    ['🥰', 'coracoes na cara'], ['😍', 'olhos de coracao'], ['🤩', 'estrelas nos olhos'], ['😘', 'beijo'],
    ['😗', 'beijo fechado'], ['😋', 'saboreando'], ['😛', 'lingua para fora'], ['😜', 'piscando com lingua'],
    ['🤪', 'maluco'], ['🤭', 'boca na mao'], ['🤫', 'silencio'], ['🤔', 'pensando'],
    ['😐', 'neutro'], ['😑', 'sem expressao'], ['🙄', 'olhando para cima'], ['😏', 'sorrindo de lado'],
    ['😒', 'desanimado'], ['🙁', 'triste leve'], ['😕', 'confuso'], ['🙃', 'de cabeca para baixo'],
    ['😳', 'constrangido'], ['🥺', 'implorando'], ['😢', 'chorando'], ['😭', 'chorando muito'],
    ['😱', 'gritando de susto'], ['😨', 'assustado'], ['😰', 'ansioso'], ['🤗', 'abracando'],
    ['🙏', 'rezando ou por favor'], ['💪', 'forca'], ['👍', 'joinha para cima'], ['👎', 'joinha para baixo'],
    ['👌', 'ok'], ['✌', 'vitoria'], ['🤞', 'dedos cruzados'], ['🤙', 'me liga'],
    ['👈', 'apontando esquerda'], ['👉', 'apontando direita'], ['👆', 'apontando cima'], ['👇', 'apontando baixo'],
    ['✋', 'mao levantada'], ['🖐', 'mao aberta'], ['👏', 'aplausos'], ['🙌', 'maos para o cima'],
    ['👐', 'maos abertas'], ['🤝', 'aperto de mao'], ['❤', 'coracao vermelho'], ['🧡', 'coracao laranja'],
    ['💛', 'coracao amarelo'], ['💚', 'coracao verde'], ['💙', 'coracao azul'], ['💜', 'coracao roxo'],
    ['🖤', 'coracao preto'], ['💔', 'coracao partido'], ['💖', 'coracao brilhante'], ['💕', 'dois coracoes'],
    ['✨', 'brilhos'], ['🔥', 'fogo'], ['⭐', 'estrela'], ['🌟', 'estrela brilhante'],
    ['💫', 'estrela cadente'], ['🎉', 'confete'], ['🎊', 'bolinha de festa'], ['🥳', 'comemorando'],
    ['🐶', 'cachorro'], ['🐱', 'gato'], ['🐭', 'rato'], ['🦊', 'raposa'],
    ['🐻', 'urso'], ['🐼', 'panda'], ['🐨', 'koala'], ['🐯', 'tigrao'],
    ['🦁', 'leao'], ['🐷', 'porco'], ['🐸', 'sapo'], ['🐵', 'macaco'],
    ['🐔', 'galinha'], ['🐧', 'pinguim'], ['🐦', 'passaro'], ['🦉', 'coruja'],
    ['🐝', 'abelha'], ['🦋', 'borboleta'], ['🐢', 'tartaruga'], ['🐙', 'polvo'],
    ['🦀', 'caranguejo'], ['🐟', 'peixe'], ['🐬', 'golfinho'], ['🐳', 'baleia'],
    ['🦄', 'unicornio'], ['🐴', 'cavalo'], ['🐘', 'elefante'], ['🦜', 'papagaio'],
    ['🦩', 'flamingo'], ['🐾', 'patinhas'], ['🌸', 'flor de cerejeira'], ['🌹', 'rosa'],
    ['🌻', 'girassol'], ['🍀', 'trevo da sorte'], ['🌈', 'arcoiris'], ['☀', 'sol'],
    ['🌙', 'lua'], ['❄', 'neve'], ['⚡', 'raio'], ['🍕', 'pizza'],
    ['🍔', 'hamburguer'], ['🍟', 'batata frita'], ['🌭', 'cachorro quente'], ['🌮', 'taco'],
    ['🥪', 'sanduiche'], ['🍜', 'ramen'], ['🍝', 'macarrao'], ['🍣', 'sushi'],
    ['🍳', 'ovo frito'], ['🥞', 'panquecas'], ['🍩', 'rosquinha'], ['🍰', 'bolo'],
    ['🍪', 'biscoito'], ['🍫', 'chocolate'], ['🍬', 'doce'], ['🍦', 'sorvete'],
    ['🥤', 'refrigerante'], ['☕', 'cafe'], ['🍺', 'cerveja'], ['🍷', 'vinho'],
    ['🍎', 'maca'], ['🍌', 'banana'], ['🍇', 'uvas'], ['🍓', 'morango'],
    ['🍉', 'melancia'], ['🍑', 'pessego'], ['🥑', 'abacate'], ['🍅', 'tomate'],
    ['🥕', 'cenoura'], ['🌽', 'milho'], ['🍄', 'cogumelo'], ['🥔', 'batata'],
    ['🎮', 'controle de videogame'], ['🎲', 'dado'], ['🎯', 'dardo'], ['🏀', 'basquete'],
    ['⚽', 'futebol'], ['🎾', 'tenis'], ['🎸', 'guitarra'], ['🎹', 'piano'],
    ['🎤', 'microfone'], ['🎧', 'fones de ouvido'], ['📱', 'celular'], ['💻', 'notebook'],
    ['📷', 'camera'], ['💡', 'lampada'], ['🔒', 'cadeado'], ['🔑', 'chave'],
    ['📝', 'bloco de notas'], ['📌', 'alfinete'], ['🎁', 'presente'], ['🎈', 'balao'],
    ['🏆', 'trofeu'], ['🥇', 'medalha de ouro'], ['✅', 'check verde'], ['❌', 'xis vermelho'],
    ['⚠', 'atencao'], ['🔔', 'sino'], ['🔮', 'bola de cristal'], ['🪄', 'varinha magica'],
    ['🧩', 'quebra cabeca'], ['💎', 'diamante'], ['🚀', 'foguete'], ['✈', 'aviao'],
    ['🚗', 'carro'], ['🚲', 'bicicleta'], ['🗺', 'mapa'], ['🏠', 'casa'],
    ['🌍', 'mundo'], ['💩', 'emoji do cocô'], ['🤡', 'palhaco'], ['💀', 'cranio'],
    ['👻', 'fantasma'], ['🤖', 'robo'],
  ];

  // Última lista de GIFs mostrada; o clique usa o índice guardado aqui.
  let pickerGifs = [];

  function openPicker(tab) {
    if (!S.selectedChannel) return;
    if (S.picker.open && S.picker.tab === tab) { closePicker(); return; }
    S.picker.open = true;
    S.picker.tab = tab;
    S.picker.query = '';
    $('picker-search').value = '';
    ensurePickerData(tab);
    renderPicker();
    $('picker-search').focus();
  }

  function closePicker() {
    S.picker.open = false;
    S.picker.query = '';
    $('picker-search').value = '';
    renderPicker();
  }

  // Pede os dados da aba só uma vez (ou de novo se o servidor mudar).
  function ensurePickerData(tab) {
    if (tab === 'emoji' && S.selectedGuild && !S.guildEmojis.has(S.selectedGuild)) {
      send({ type: 'loadGuildEmojis', guildId: S.selectedGuild });
    }
    if (tab === 'gif' && !S.gifTrendingAsked) {
      S.gifTrendingAsked = true;
      send({ type: 'trendingGifs' });
    }
    if (tab === 'sticker') {
      if (!S.stickerPacksAsked) {
        S.stickerPacksAsked = true;
        send({ type: 'loadStickerPacks' });
      }
      if (S.selectedGuild && (!S.guildStickers || S.guildStickers.guildId !== S.selectedGuild)) {
        send({ type: 'loadGuildStickers', guildId: S.selectedGuild });
      }
    }
  }

  function renderPicker() {
    $('picker').classList.toggle('hidden', !S.picker.open);
    $('gif-btn').classList.toggle('active', S.picker.open && S.picker.tab === 'gif');
    $('sticker-btn').classList.toggle('active', S.picker.open && S.picker.tab === 'sticker');
    $('emoji-btn').classList.toggle('active', S.picker.open && S.picker.tab === 'emoji');
    if (!S.picker.open) { $('picker-body').innerHTML = ''; return; }
    $('picker').querySelectorAll('.picker-tab').forEach((tab) => {
      tab.classList.toggle('active', tab.dataset.pickerTab === S.picker.tab);
    });
    const placeholders = { emoji: 'Buscar emoji', gif: 'Buscar GIFs', sticker: 'Buscar figurinha' };
    $('picker-search').placeholder = placeholders[S.picker.tab] || '';
    renderPickerBody();
  }

  function pickerEmpty(text) {
    return `<div class="picker-empty">${esc(text)}</div>`;
  }

  function renderPickerBody() {
    const body = $('picker-body');
    if (!S.picker.open) { body.innerHTML = ''; return; }
    const query = S.picker.query.trim().toLowerCase();
    if (S.picker.tab === 'emoji') body.innerHTML = emojiPickerHtml(query);
    else if (S.picker.tab === 'gif') body.innerHTML = gifPickerHtml(query);
    else body.innerHTML = stickerPickerHtml(query);
  }

  function emojiPickerHtml(query) {
    const custom = (S.guildEmojis.get(S.selectedGuild) || [])
      .filter((emoji) => !query || String(emoji.name || '').toLowerCase().includes(query));
    const unicode = UNICODE_EMOJIS.filter(([, name]) => !query || name.includes(query));
    if (!custom.length && !unicode.length) return pickerEmpty('Nenhum emoji encontrado');
    let html = '';
    if (custom.length) {
      html += '<div class="picker-section">Do servidor</div><div class="picker-grid">' +
        custom.map((emoji) => {
          const name = String(emoji.name || '');
          const src = emoji.demoSrc ||
            `https://cdn.discordapp.com/emojis/${emoji.id}.${emoji.animated ? 'gif' : 'png'}?size=48&quality=lossless`;
          return `<button class="picker-emoji" type="button" data-emoji-name="${esc(name)}" ` +
            `data-emoji-id="${esc(emoji.id || '')}" data-emoji-animated="${emoji.animated ? 1 : 0}" ` +
            `title=":${esc(name)}:"><img src="${esc(src)}" alt="" data-fallback=":${esc(name)}:" draggable="false"></button>`;
        }).join('') + '</div>';
    }
    if (unicode.length) {
      html += '<div class="picker-section">Emoji</div><div class="picker-grid">' +
        unicode.map(([char, name]) =>
          `<button class="picker-emoji" type="button" data-emoji-char="${esc(char)}" title="${esc(name)}">${char}</button>`
        ).join('') + '</div>';
    }
    return html;
  }

  function gifPickerHtml(query) {
    if (!query) pickerGifs = S.gifTrending;
    else if (S.gifSearch[query]) pickerGifs = S.gifSearch[query];
    else pickerGifs = null;
    if (pickerGifs === null) {
      return pickerEmpty(S.gifInFlight.has(query) ? 'Buscando…' : 'Nenhum GIF encontrado');
    }
    if (!pickerGifs.length) return pickerEmpty(query ? 'Nenhum GIF encontrado' : 'Nenhum GIF por aqui');
    return '<div class="picker-grid picker-gif-grid">' + pickerGifs.map((gif, index) => {
      const src = String(gif.src || gif.url || '');
      const media = /\.(mp4|webm)(\?|$)/i.test(src)
        ? `<video src="${esc(src)}" autoplay loop muted playsinline></video>`
        : `<img src="${esc(src)}" alt="" draggable="false">`;
      return `<button class="picker-gif" type="button" data-gif-index="${index}" title="Enviar GIF">${media}</button>`;
    }).join('') + '</div>';
  }

  function stickerPickerHtml(query) {
    const match = (sticker) => !query || String(sticker.name || '').toLowerCase().includes(query);
    const fromGuild = (S.guildStickers && S.guildStickers.guildId === S.selectedGuild)
      ? S.guildStickers.list.filter(match) : [];
    const fromPacks = (S.stickerPacks || [])
      .map((pack) => ({ pack, items: (pack.stickers || []).filter(match) }))
      .filter((entry) => entry.items.length);
    if (!fromGuild.length && !fromPacks.length) {
      const loading = S.stickerPacks === null ||
        (Boolean(S.selectedGuild) && (!S.guildStickers || S.guildStickers.guildId !== S.selectedGuild));
      return pickerEmpty(loading ? 'Carregando figurinhas…' : 'Nenhuma figurinha encontrada');
    }
    let html = '';
    if (fromGuild.length) html += '<div class="picker-section">Do servidor</div>' + stickerGridHtml(fromGuild);
    for (const { pack, items } of fromPacks) {
      html += `<div class="picker-section">${esc(String(pack.name || 'Pacote'))}</div>` + stickerGridHtml(items);
    }
    return html;
  }

  function stickerGridHtml(items) {
    return '<div class="picker-grid picker-sticker-grid">' + items.map((sticker) => {
      const id = String(sticker.id || '');
      const name = String(sticker.name || 'figurinha');
      const open = `<button class="picker-sticker" type="button" data-sticker-id="${esc(id)}" title="${esc(name)}">`;
      // Figurinha animada (Lottie): o navegador não desenha; fica só o nome.
      if (Number(sticker.format_type) === 3) return `${open}<span class="picker-fallback">${esc(name)}</span></button>`;
      const src = sticker.demoSrc ||
        `https://cdn.discordapp.com/stickers/${id}.${Number(sticker.format_type) === 4 ? 'gif' : 'png'}?size=160`;
      return `${open}<img src="${esc(src)}" alt="${esc(name)}" data-fallback="${esc(name)}" draggable="false"></button>`;
    }).join('') + '</div>';
  }

  function insertComposerText(text) {
    const input = $('composer-input');
    const start = input.selectionStart == null ? input.value.length : input.selectionStart;
    const end = input.selectionEnd == null ? start : input.selectionEnd;
    input.value = input.value.slice(0, start) + text + input.value.slice(end);
    const caret = start + text.length;
    input.setSelectionRange(caret, caret);
    autosize();
    input.focus();
  }

  function autosize() {
    const input = $('composer-input');
    input.style.height = 'auto';
    input.style.height = Math.min(input.scrollHeight, 220) + 'px';
  }

  function openPopout(userId, x, y, anchorEl) {
    const isMe = Boolean(S.me && userId === S.me.id);
    // Quando aberto a partir de um elemento (o card da conta), o retângulo é
    // guardado para o cartão ficar em cima dele, como no Discord.
    let anchor = null;
    if (anchorEl && typeof anchorEl.getBoundingClientRect === 'function') {
      const r = anchorEl.getBoundingClientRect();
      anchor = { left: r.left, top: r.top, bottom: r.bottom };
    }
    S.profile = { userId, isMe, x, y, anchor, user: isMe ? S.me : null, bioOpen: false };
    if (!isMe) send({ type: 'fetchProfile', userId, guildId: S.selectedGuild || null });
    renderProfile();
  }

  function closePopout() {
    S.profile = null;
    $('popout-layer').classList.add('hidden');
  }

  function openSettings() {
    S.settingsOpen = true;
    $('settings-layer').classList.remove('hidden');
    send({ type: 'openSettings' });
    renderSettingsLists();
  }

  function closeSettings() {
    S.settingsOpen = false;
    $('settings-layer').classList.add('hidden');
  }

  // ------------------------------------------------------------------
  // Configurações do servidor. Cada aba aparece só se o bot tiver a permissão
  // correspondente (o Rust calcula isso a partir dos cargos do bot). Ações
  // destrutivas pedem um segundo clique no próprio botão.
  // ------------------------------------------------------------------
  const GS_TABS = [
    { id: 'overview', label: 'Visão geral', allowed: (a) => a.manageGuild },
    { id: 'channels', label: 'Canais', allowed: (a) => a.manageChannels },
    { id: 'roles', label: 'Cargos', allowed: (a) => a.manageRoles },
    {
      id: 'members',
      label: 'Membros',
      allowed: (a) => a.manageNicknames || a.manageRoles || a.moderateMembers || a.kickMembers || a.banMembers,
    },
    { id: 'bans', label: 'Banimentos', allowed: (a) => a.banMembers },
  ];
  const GS_TIMEOUTS = [[10, '10 minutos'], [60, '1 hora'], [1440, '1 dia'], [10080, '1 semana'], [0, 'Remover castigo']];
  const GS_BAN_DAYS = [[0, 'Não apagar mensagens'], [1, 'Apagar o último dia'], [7, 'Apagar os últimos 7 dias']];
  const GS_CHANNEL_KINDS = [[0, 'Texto'], [2, 'Voz'], [4, 'Categoria']];

  function accessOf(guildId) {
    return S.access.get(guildId || S.selectedGuild) || null;
  }

  function adminTabs(guildId) {
    const access = accessOf(guildId);
    return access ? GS_TABS.filter((tab) => tab.allowed(access)) : [];
  }

  function isVoiceType(type) {
    return type === 2 || type === 13;
  }

  function gsAdmin(action) {
    if (!S.gs.guildId) return;
    send({ type: 'admin', guildId: S.gs.guildId, action });
  }

  function openGuildSettings() {
    const guildId = S.selectedGuild;
    if (!guildId) return;
    if (!accessOf(guildId)) {
      toast('Verificando as permissões do bot neste servidor…');
      return;
    }
    const tabs = adminTabs(guildId);
    if (!tabs.length) {
      toast('O bot não tem permissão para configurar este servidor.', true);
      return;
    }
    S.gs = { ...S.gs, open: true, guildId, tab: tabs[0].id, confirm: null, openMember: null, memberFilter: '', bans: null };
    $('guild-settings-layer').classList.remove('hidden');
    loadGuildTab();
    renderGuildSettings();
  }

  function closeGuildSettings() {
    S.gs.open = false;
    $('guild-settings-layer').classList.add('hidden');
  }

  function loadGuildTab() {
    if (S.gs.open && S.gs.tab === 'bans' && S.gs.bans === null) gsAdmin({ action: 'loadBans' });
  }

  function setGsTab(tab) {
    S.gs.tab = tab;
    S.gs.confirm = null;
    loadGuildTab();
    renderGuildSettings();
  }

  function renderGuildSettings() {
    if (!S.gs.open) return;
    const access = accessOf(S.gs.guildId) || {};
    const tabs = adminTabs(S.gs.guildId);
    if (!tabs.length) {
      closeGuildSettings();
      return;
    }
    if (!tabs.some((tab) => tab.id === S.gs.tab)) S.gs.tab = tabs[0].id;
    const guild = S.guilds.find((g) => g.id === S.gs.guildId) || { name: 'Servidor' };
    $('gs-nav').innerHTML =
      `<div class="gs-nav-title">${esc(guild.name)}</div>` +
      tabs
        .map((tab) => `<button class="gs-tab${tab.id === S.gs.tab ? ' active' : ''}" type="button" data-gs-tab="${tab.id}">${tab.label}</button>`)
        .join('') +
      '<div class="gs-nav-note">Aparecem só as áreas que o bot pode administrar neste servidor.</div>';
    const renderers = { overview: gsOverview, channels: gsChannels, roles: gsRoles, members: gsMembers, bans: gsBans };
    $('gs-content').innerHTML = renderers[S.gs.tab](access, guild);
  }

  /// Botão que pede um segundo clique antes de agir (exclusão, expulsão, banimento).
  function gsConfirmButton(act, id, label) {
    const armed = S.gs.confirm === `${act}:${id}`;
    return `<button class="gs-btn danger${armed ? ' armed' : ''}" type="button" data-gs-act="${act}" data-id="${esc(id)}" data-label="${esc(label)}" data-confirm="1">${armed ? 'Confirmar' : label}</button>`;
  }

  function armGsButton(key) {
    S.gs.confirm = key;
    document.querySelectorAll('#gs-content [data-confirm]').forEach((button) => {
      const own = `${button.dataset.gsAct}:${button.dataset.id || ''}` === key;
      button.classList.toggle('armed', own);
      button.textContent = own ? 'Confirmar' : button.dataset.label;
    });
  }

  function gsOverview(access, guild) {
    const icon = guild.icon
      ? `<img src="${esc(guildIconUrl(guild))}" alt="">`
      : `<span>${esc(initialsOf(guild.name))}</span>`;
    return `
      <h2>Visão geral</h2>
      <div class="gs-card">
        <div class="gs-row">
          <div class="gs-icon">${icon}</div>
          <div class="gs-row-text">
            <div class="gs-label">Ícone do servidor</div>
            <div class="gs-sub">Escolha uma imagem PNG ou JPG. Todos os membros veem a mudança.</div>
          </div>
          ${access.manageGuild ? '<button class="gs-btn" type="button" data-gs-act="pickIcon">Trocar ícone</button>' : ''}
        </div>
      </div>
      <div class="gs-card">
        <label class="gs-label" for="gs-guild-name">Nome do servidor</label>
        <div class="gs-inline">
          <input id="gs-guild-name" class="gs-input" maxlength="100" value="${esc(guild.name)}">
          <button class="gs-btn primary" type="button" data-gs-act="renameGuild">Salvar nome</button>
        </div>
      </div>`;
  }

  function gsChannels() {
    const ordered = buildSections(S.channels).flatMap((section) =>
      (section.category ? [section.category] : []).concat(section.channels)
    );
    const parentOptions = ['<option value="">Sem categoria</option>']
      .concat(
        S.channels
          .filter((c) => c.type === 4)
          .map((c) => `<option value="${esc(c.id)}">${esc(c.name)}</option>`)
      )
      .join('');
    const rows = ordered
      .map((channel) => {
        const isCategory = channel.type === 4;
        const isVoice = isVoiceType(channel.type);
        const label = isCategory ? 'Categoria' : isVoice ? 'Voz' : 'Texto';
        const topic = isCategory || isVoice
          ? ''
          : '<input class="gs-input" data-field="topic" maxlength="1024" placeholder="Novo tópico (opcional)">';
        return `
          <div class="gs-item" data-id="${esc(channel.id)}">
            <div class="gs-item-head">
              <span class="gs-kind">${label}</span>
              <input class="gs-input" data-field="name" maxlength="100" value="${esc(channel.name)}">
              <button class="gs-btn" type="button" data-gs-act="saveChannel" data-id="${esc(channel.id)}">Salvar</button>
              ${gsConfirmButton('deleteChannel', channel.id, 'Excluir')}
            </div>
            ${topic ? `<div class="gs-inline">${topic}</div>` : ''}
          </div>`;
      })
      .join('');
    return `
      <h2>Canais</h2>
      <div class="gs-card">
        <div class="gs-label">Criar canal</div>
        <div class="gs-inline">
          <input id="gs-new-channel" class="gs-input" maxlength="100" placeholder="nome-do-canal">
          <select id="gs-new-kind" class="gs-select">${GS_CHANNEL_KINDS.map(([v, l]) => `<option value="${v}">${l}</option>`).join('')}</select>
          <select id="gs-new-parent" class="gs-select">${parentOptions}</select>
          <button class="gs-btn primary" type="button" data-gs-act="createChannel">Criar</button>
        </div>
      </div>
      <div class="gs-list">${rows || '<div class="gs-empty">Nenhum canal carregado.</div>'}</div>`;
  }

  function gsRoles() {
    const roles = (S.roles || []).filter((role) => role.id !== S.gs.guildId && !role.managed);
    const rows = roles
      .map((role) => `
        <div class="gs-item" data-id="${esc(role.id)}">
          <div class="gs-item-head">
            <input type="color" class="gs-color" data-field="color" value="${colorHex(role.color)}" title="Cor do cargo">
            <input class="gs-input" data-field="name" maxlength="100" value="${esc(role.name)}">
            <button class="gs-btn" type="button" data-gs-act="saveRole" data-id="${esc(role.id)}">Salvar</button>
            ${gsConfirmButton('deleteRole', role.id, 'Excluir')}
          </div>
          <label class="gs-check"><input type="checkbox" data-field="hoist" ${role.hoist ? 'checked' : ''}> Exibir separado na lista de membros</label>
        </div>`)
      .join('');
    return `
      <h2>Cargos</h2>
      <div class="gs-card">
        <div class="gs-label">Criar cargo</div>
        <div class="gs-inline">
          <input id="gs-new-role" class="gs-input" maxlength="100" placeholder="nome do cargo">
          <button class="gs-btn primary" type="button" data-gs-act="createRole">Criar</button>
        </div>
      </div>
      <div class="gs-list">${rows || '<div class="gs-empty">Nenhum cargo editável.</div>'}</div>
      <div class="gs-sub gs-note">O Discord só deixa o bot editar cargos abaixo do maior cargo dele na hierarquia do servidor.</div>`;
  }

  function gsMembers() {
    return `
      <h2>Membros</h2>
      <div class="gs-inline">
        <input id="gs-member-filter" class="gs-input" placeholder="Buscar membro" value="${esc(S.gs.memberFilter)}">
      </div>
      <div id="gs-members-list" class="gs-list">${gsMemberRows(accessOf(S.gs.guildId) || {})}</div>`;
  }

  function gsMemberRows(access) {
    const entry = S.members.get(S.gs.guildId);
    const everyone = entry ? [...entry.members.values()] : [];
    if (!everyone.length) return '<div class="gs-empty">Os membros ainda estão sendo carregados pelo Gateway.</div>';
    const query = S.gs.memberFilter.trim().toLowerCase();
    const list = everyone
      .filter((member) => !query || member.name.toLowerCase().includes(query))
      .sort((a, b) => a.name.localeCompare(b.name))
      .slice(0, 100);
    if (!list.length) return '<div class="gs-empty">Nenhum membro com esse nome.</div>';
    const more = everyone.length > list.length
      ? `<div class="gs-sub">Mostrando ${list.length} de ${everyone.length}. Use a busca para achar outros membros.</div>`
      : '';
    return list.map((member) => gsMemberRow(member, access)).join('') + more;
  }

  function refreshMemberList() {
    const list = $('gs-members-list');
    if (list) list.innerHTML = gsMemberRows(accessOf(S.gs.guildId) || {});
  }

  function gsMemberRow(member, access) {
    const open = S.gs.openMember === member.userId;
    const chips = member.roles
      .map((id) => S.roles.find((role) => role.id === id))
      .filter((role) => role && role.id !== S.gs.guildId)
      .map((role) => `<span class="gs-chip" style="--role:${colorHex(role.color)}">${esc(role.name)}</span>`)
      .join('');
    return `
      <div class="gs-item gs-member" data-id="${esc(member.userId)}">
        <div class="gs-item-head">
          ${avatarHtml(member.userId, member.name, member.avatar)}
          <div class="gs-member-name">
            <div>${esc(member.name)}</div>
            <div class="gs-chips">${chips}</div>
          </div>
          <button class="gs-btn" type="button" data-gs-act="toggleMember" data-id="${esc(member.userId)}">${open ? 'Fechar' : 'Gerenciar'}</button>
        </div>
        ${open ? gsMemberPanel(member, access) : ''}
      </div>`;
  }

  function gsMemberPanel(member, access) {
    const blocks = [];
    if (access.manageRoles) {
      const assignable = S.roles.filter((role) => role.id !== S.gs.guildId && !role.managed);
      const checks = assignable
        .map((role) => `<label class="gs-check"><input type="checkbox" data-role-check="${esc(role.id)}" ${member.roles.includes(role.id) ? 'checked' : ''}> ${esc(role.name)}</label>`)
        .join('');
      blocks.push(`
        <div class="gs-block">
          <div class="gs-label">Cargos</div>
          <div class="gs-checks">${checks || '<span class="gs-sub">Nenhum cargo editável.</span>'}</div>
          <button class="gs-btn primary" type="button" data-gs-act="saveMemberRoles" data-id="${esc(member.userId)}">Salvar cargos</button>
        </div>`);
    }
    if (access.manageNicknames) {
      blocks.push(`
        <div class="gs-block">
          <div class="gs-label">Apelido no servidor</div>
          <div class="gs-inline">
            <input class="gs-input" data-field="nick" maxlength="32" placeholder="Vazio remove o apelido">
            <button class="gs-btn primary" type="button" data-gs-act="saveNick" data-id="${esc(member.userId)}">Salvar</button>
          </div>
        </div>`);
    }
    if (access.moderateMembers) {
      const options = GS_TIMEOUTS.map(([value, label]) => `<option value="${value}">${label}</option>`).join('');
      blocks.push(`
        <div class="gs-block">
          <div class="gs-label">Castigo (silenciar)</div>
          <div class="gs-inline">
            <select class="gs-select" data-field="minutes">${options}</select>
            <button class="gs-btn" type="button" data-gs-act="timeout" data-id="${esc(member.userId)}">Aplicar</button>
          </div>
        </div>`);
    }
    if (access.kickMembers || access.banMembers) {
      const days = access.banMembers
        ? `<select class="gs-select" data-field="deleteDays">${GS_BAN_DAYS.map(([value, label]) => `<option value="${value}">${label}</option>`).join('')}</select>`
        : '';
      const kick = access.kickMembers ? gsConfirmButton('kick', member.userId, 'Expulsar') : '';
      const ban = access.banMembers ? gsConfirmButton('ban', member.userId, 'Banir') : '';
      blocks.push(`
        <div class="gs-block">
          <div class="gs-label">Expulsar ou banir</div>
          <div class="gs-inline"><input class="gs-input" data-field="reason" maxlength="512" placeholder="Motivo (vai para o registro de auditoria)"></div>
          <div class="gs-inline">${days}${kick}${ban}</div>
        </div>`);
    }
    return `<div class="gs-panel">${blocks.join('') || '<span class="gs-sub">O bot não tem permissões de moderação aqui.</span>'}</div>`;
  }

  function gsBans() {
    if (S.gs.bans === null) return '<h2>Banimentos</h2><div class="gs-empty">Carregando a lista de banimentos…</div>';
    if (!S.gs.bans.length) return '<h2>Banimentos</h2><div class="gs-empty">Nenhum usuário banido neste servidor.</div>';
    const rows = S.gs.bans
      .map((ban) => `
        <div class="gs-item gs-member">
          <div class="gs-item-head">
            ${avatarHtml(ban.userId, ban.name)}
            <div class="gs-member-name">
              <div>${esc(ban.name)}</div>
              <div class="gs-sub">${esc(ban.reason || 'Sem motivo informado')}</div>
            </div>
            <button class="gs-btn" type="button" data-gs-act="unban" data-id="${esc(ban.userId)}">Remover banimento</button>
          </div>
        </div>`)
      .join('');
    return `<h2>Banimentos</h2><div class="gs-list">${rows}</div>`;
  }

  function handleGsAction(button) {
    const act = button.dataset.gsAct;
    const id = button.dataset.id || '';
    if (button.dataset.confirm) {
      const key = `${act}:${id}`;
      if (S.gs.confirm !== key) {
        armGsButton(key);
        return;
      }
      S.gs.confirm = null;
    }
    const row = button.closest('.gs-item');
    const field = (name) => (row ? row.querySelector(`[data-field="${name}"]`) : null);
    const value = (name) => (field(name) ? field(name).value : '');
    const requireText = (text, message) => {
      if (text) return true;
      toast(message, true);
      return false;
    };
    switch (act) {
      case 'pickIcon':
        send({ type: 'pickGuildIcon', guildId: S.gs.guildId });
        break;
      case 'renameGuild': {
        const name = $('gs-guild-name').value.trim();
        if (requireText(name, 'Digite o nome do servidor.')) gsAdmin({ action: 'renameGuild', name });
        break;
      }
      case 'createChannel': {
        const name = $('gs-new-channel').value.trim();
        const kind = Number($('gs-new-kind').value);
        if (!requireText(name, 'Digite o nome do canal.')) break;
        const parentId = kind === 4 ? null : $('gs-new-parent').value || null;
        gsAdmin({ action: 'createChannel', name, kind, parentId });
        break;
      }
      case 'saveChannel': {
        const name = value('name').trim();
        if (requireText(name, 'O canal precisa de um nome.')) {
          gsAdmin({ action: 'editChannel', channelId: id, name, topic: value('topic').trim() || null });
        }
        break;
      }
      case 'deleteChannel':
        gsAdmin({ action: 'deleteChannel', channelId: id });
        break;
      case 'createRole': {
        const name = $('gs-new-role').value.trim();
        if (requireText(name, 'Digite o nome do cargo.')) gsAdmin({ action: 'createRole', name });
        break;
      }
      case 'saveRole': {
        const name = value('name').trim();
        if (!requireText(name, 'O cargo precisa de um nome.')) break;
        const color = parseInt(value('color').slice(1), 16) || 0;
        gsAdmin({ action: 'editRole', roleId: id, name, color, hoist: Boolean(field('hoist') && field('hoist').checked) });
        break;
      }
      case 'deleteRole':
        gsAdmin({ action: 'deleteRole', roleId: id });
        break;
      case 'toggleMember':
        S.gs.openMember = S.gs.openMember === id ? null : id;
        refreshMemberList();
        break;
      case 'saveMemberRoles': {
        // Cargos gerenciados pelo Discord (de integrações) não aparecem na lista: mantê-los.
        const assignable = S.roles.filter((role) => role.id !== S.gs.guildId && !role.managed).map((role) => role.id);
        const entry = S.members.get(S.gs.guildId);
        const member = entry ? entry.members.get(id) : null;
        const kept = member ? member.roles.filter((roleId) => !assignable.includes(roleId)) : [];
        const checked = [...row.querySelectorAll('[data-role-check]:checked')].map((input) => input.dataset.roleCheck);
        gsAdmin({ action: 'setMemberRoles', userId: id, roles: kept.concat(checked) });
        break;
      }
      case 'saveNick':
        gsAdmin({ action: 'setNickname', userId: id, nick: value('nick').trim() || null });
        break;
      case 'timeout':
        gsAdmin({ action: 'timeout', userId: id, minutes: Number(value('minutes')) });
        break;
      case 'kick':
        gsAdmin({ action: 'kick', userId: id, reason: value('reason').trim() });
        break;
      case 'ban':
        gsAdmin({ action: 'ban', userId: id, reason: value('reason').trim(), deleteDays: Number(value('deleteDays')) });
        break;
      case 'unban':
        gsAdmin({ action: 'unban', userId: id });
        break;
      default:
        break;
    }
  }


  function openLink(url) {
    send({ type: 'openLink', url });
  }

  // ------------------------------------------------------------------
  // Markdown leve (negrito, itálico, código, menções, links)
  // ------------------------------------------------------------------
  function renderContent(text) {
    const blocks = [];
    const inline = [];
    const emojis = [];
    let s = esc(text || '');
    s = s.replace(/```([\s\S]*?)```/g, (_, code) => {
      blocks.push(code.replace(/^[a-zA-Z0-9+-]*\n/, ''));
      return `\u0000${blocks.length - 1}\u0000`;
    });
    s = s.replace(/`([^`\n]+)`/g, (_, code) => {
      inline.push(code);
      return `\u0001${inline.length - 1}\u0001`;
    });
    s = s.replace(/&lt;@!?(\d+)&gt;/g, (_, id) => `<span class="mention">@${esc(userName(id))}</span>`);
    s = s.replace(/&lt;#(\d+)&gt;/g, (_, id) => {
      const channel = S.channels.find((c) => c.id === id);
      return `<span class="mention">#${esc(channel ? channel.name : 'canal')}</span>`;
    });
    s = s.replace(/&lt;(a)?:(\w+):(\d+)&gt;/g, (_, animated, name, id) => {
      const ext = animated ? 'gif' : 'png';
      emojis.push(`<img class="emoji" alt=":${name}:" title=":${name}:" data-fallback=":${name}:" draggable="false" ` +
        `src="https://cdn.discordapp.com/emojis/${id}.${ext}?size=48&quality=lossless">`);
      return `\u0002${emojis.length - 1}\u0002`;
    });
    s = s.replace(/(https?:\/\/[^\s<]+)/g, (url) => `<a href="${url}" data-link="${url}">${url}</a>`);
    s = s.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>');
    s = s.replace(/__([^_\n]+)__/g, '<u>$1</u>');
    s = s.replace(/~~([^~\n]+)~~/g, '<s>$1</s>');
    s = s.replace(/\*([^*\n]+)\*/g, '<em>$1</em>');
    s = s.replace(/(^|[^\w])_([^_\n]+)_(?=[^\w]|$)/g, '$1<em>$2</em>');
    s = s.replace(/\n/g, '<br>');
    s = s.replace(/\u0001(\d+)\u0001/g, (_, i) => `<code>${inline[Number(i)]}</code>`);
    s = s.replace(/\u0000(\d+)\u0000/g, (_, i) => `<pre><code>${blocks[Number(i)].replace(/<br>/g, '\n')}</code></pre>`);
    s = s.replace(/\u0002(\d+)\u0002/g, (_, i) => emojis[Number(i)]);
    return s;
  }

  // ------------------------------------------------------------------
  // Renderização
  // ------------------------------------------------------------------
  function renderAll() {
    $('login').classList.toggle('hidden', S.screen !== 'login');
    $('app').classList.toggle('hidden', S.screen !== 'app');
    if (S.screen !== 'app') return;
    renderGuilds();
    renderSidebar();
    renderVoicePanel();
    renderUserPanel();
    renderChatHeader();
    renderNotice();
    renderMessages();
    renderComposer();
    renderMembers();
    if (S.profile) renderProfile();
  }

  // ------------------------------------------------------------------
  // Lateral de servidores: ordem personalizada e pastas (salvas no computador)
  const FOLDER_COLORS = ['#1abc9c', '#2ecc71', '#3498db', '#9b59b6', '#e91e63', '#f1c40f', '#e67e22', '#e74c3c', '#95a5a6', '#607d8b'];
  const FOLDER_ICON = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6.5A2.5 2.5 0 0 1 5.5 4h4l2 2.5h7A2.5 2.5 0 0 1 21 9v8.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z" fill="currentColor"/></svg>';

  function hexAlpha(hex, alpha) {
    const n = parseInt(hex.slice(1), 16);
    return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
  }
  function guildById(id) { return S.guilds.find((g) => g.id === id); }
  function newFolderId() { return 'f' + Date.now().toString(36) + Math.random().toString(36).slice(2, 7); }
  function findFolder(id) { return S.layout.items.find((item) => item.type === 'folder' && item.id === id); }
  function folderOfGuild(guildId) { return S.layout.items.find((item) => item.type === 'folder' && item.guild_ids.includes(guildId)); }

  // Une a ordem salva com os servidores atuais. Servidores que ainda não chegaram ficam guardados.
  function normalizeLayout() {
    const seen = new Set();
    const items = [];
    for (const item of S.layout.items) {
      if (item.type === 'guild') {
        if (!seen.has(item.id)) { seen.add(item.id); items.push(item); }
      } else if (item.type === 'folder') {
        const ids = item.guild_ids.filter((id) => !seen.has(id));
        ids.forEach((id) => seen.add(id));
        if (ids.length) items.push({ ...item, guild_ids: ids });
      }
    }
    for (const guild of S.guilds) {
      if (!seen.has(guild.id)) { seen.add(guild.id); items.push({ type: 'guild', id: guild.id }); }
    }
    S.layout.items = items;
  }

  function persistLayout() {
    send({ type: 'saveGuildLayout', items: S.layout.items });
  }

  function guildInner(guild) {
    return guild.icon
      ? `<img src="${esc(guildIconUrl(guild))}" alt="" draggable="false" onerror="this.remove()"><span>${esc(initialsOf(guild.name))}</span>`
      : `<span>${esc(initialsOf(guild.name))}</span>`;
  }

  function guildButton(guild, inFolder) {
    const active = !S.dmMode && guild.id === S.selectedGuild ? ' active' : '';
    const extra = inFolder ? ' in-folder' : '';
    return `<button class="guild${active}${extra}" type="button" draggable="true" data-guild="${esc(guild.id)}" title="${esc(guild.name)}">${guildInner(guild)}</button>`;
  }

  function folderHtml(folder) {
    const guilds = folder.guild_ids.map(guildById).filter(Boolean);
    if (!guilds.length) return '';
    const open = S.openFolders.has(folder.id);
    const hasActive = !S.dmMode && guilds.some((g) => g.id === S.selectedGuild);
    const style = `--fc:${folder.color};--fa:${hexAlpha(folder.color, 0.15)}`;
    const title = `${esc(folder.name)}`;
    if (open) {
      const head = `<button class="folder-btn open-head" type="button" draggable="true" data-folder="${esc(folder.id)}" style="${style}" title="${title}">${FOLDER_ICON}</button>`;
      return `<div class="folder-group"><div class="folder-open">${head}${guilds.map((g) => guildButton(g, true)).join('')}</div></div>`;
    }
    const cells = guilds.slice(0, 4).map((guild) =>
      `<span class="slot">${guild.icon ? `<img src="${esc(guildIconUrl(guild))}" alt="">` : esc(initialsOf(guild.name))}</span>`);
    while (cells.length < 4) cells.push('<span class="slot"></span>');
    const cls = `folder-btn mini-grid${hasActive ? ' has-active' : ''}`;
    return `<div class="folder-group"><button class="${cls}" type="button" draggable="true" data-folder="${esc(folder.id)}" style="${style}" title="${title} (${guilds.length})">${cells.join('')}</button></div>`;
  }

  function renderGuilds() {
    // Não troca os elementos durante um arraste: o navegador cancelaria o arraste.
    if (S.drag) { S.renderPending = true; return; }
    normalizeLayout();
    const list = $('guild-list');
    list.innerHTML = S.layout.items.map((item) => {
      if (item.type === 'guild') {
        const guild = guildById(item.id);
        return guild ? guildButton(guild, false) : '';
      }
      return folderHtml(item);
    }).join('');
    $('home-btn').classList.toggle('active', S.dmMode);
    if (!$('home-btn').innerHTML) $('home-btn').innerHTML = ICON.logo;
  }

  function toggleFolder(id) {
    if (S.openFolders.has(id)) S.openFolders.delete(id); else S.openFolders.add(id);
    renderGuilds();
  }

  function clearDropMarks() {
    document.querySelectorAll('#guild-list .drop-before, #guild-list .drop-after, #guild-list .drop-into, #guild-list .dragging').forEach((el) => {
      el.classList.remove('drop-before', 'drop-after', 'drop-into', 'dragging');
    });
  }

  // Descobre onde o arraste caiu: borda de cima (antes), de baixo (depois) ou meio (juntar).
  function dropZone(event) {
    const el = event.target.closest('[data-guild],[data-folder]');
    if (!el || !S.drag) return { el: null };
    const isFolder = el.hasAttribute('data-folder');
    const id = isFolder ? el.dataset.folder : el.dataset.guild;
    if (S.drag.id === id) return { el: null };
    const rect = el.getBoundingClientRect();
    const ratio = (event.clientY - rect.top) / rect.height;
    let zone = ratio < 0.25 ? 'before' : ratio > 0.75 ? 'after' : 'middle';
    if (zone === 'middle') {
      if (isFolder) zone = S.drag.kind === 'guild' ? 'into' : (ratio < 0.5 ? 'before' : 'after');
      else zone = S.drag.kind === 'guild' ? 'combine' : (ratio < 0.5 ? 'before' : 'after');
    }
    return { el, zone, target: { kind: isFolder ? 'folder' : 'guild', id } };
  }

  function removeGuildFromLayout(guildId) {
    S.layout.items.forEach((item) => {
      if (item.type === 'folder') item.guild_ids = item.guild_ids.filter((id) => id !== guildId);
    });
    S.layout.items = S.layout.items.filter((item) => item.type === 'guild' ? item.id !== guildId : item.guild_ids.length > 0);
  }

  function topIndexOf(kind, id) {
    if (kind === 'folder') return S.layout.items.findIndex((item) => item.type === 'folder' && item.id === id);
    const direct = S.layout.items.findIndex((item) => item.type === 'guild' && item.id === id);
    if (direct >= 0) return direct;
    return S.layout.items.findIndex((item) => item.type === 'folder' && item.guild_ids.includes(id));
  }

  function applyDrop(drag, target, zone) {
    if (zone === 'combine') {
      if (drag.kind !== 'guild') return;
      const folder = folderOfGuild(target.id);
      if (folder) {
        if (folder.guild_ids.includes(drag.id)) return;
        removeGuildFromLayout(drag.id);
        folder.guild_ids.push(drag.id);
      } else {
        removeGuildFromLayout(drag.id);
        const index = topIndexOf('guild', target.id);
        if (index < 0) S.layout.items.push({ type: 'guild', id: drag.id });
        else {
          S.layout.items[index] = {
            type: 'folder',
            id: newFolderId(),
            name: 'Nova pasta',
            color: FOLDER_COLORS[2],
            guild_ids: [target.id, drag.id],
          };
        }
      }
    } else if (zone === 'into') {
      if (drag.kind !== 'guild') return;
      const folder = findFolder(target.id);
      if (!folder || folder.guild_ids.includes(drag.id)) return;
      removeGuildFromLayout(drag.id);
      folder.guild_ids.push(drag.id);
    } else {
      // antes ou depois: muda a posição no nível de cima
      let entry;
      if (drag.kind === 'folder') {
        const from = S.layout.items.findIndex((item) => item.type === 'folder' && item.id === drag.id);
        if (from < 0) return;
        [entry] = S.layout.items.splice(from, 1);
      } else {
        removeGuildFromLayout(drag.id);
        entry = { type: 'guild', id: drag.id };
      }
      const index = topIndexOf(target.kind, target.id);
      if (index < 0) S.layout.items.push(entry);
      else S.layout.items.splice(zone === 'before' ? index : index + 1, 0, entry);
    }
    normalizeLayout();
    persistLayout();
    renderGuilds();
  }

  function openFolderSettings(id) {
    const folder = findFolder(id);
    if (!folder) return;
    S.folderEdit = { id, color: folder.color };
    $('folder-name').value = folder.name;
    renderFolderEditor();
    $('folder-layer').classList.remove('hidden');
    $('folder-name').focus();
  }

  function renderFolderEditor() {
    const color = S.folderEdit.color;
    $('folder-preview').style.setProperty('--fc', color);
    $('folder-swatches').innerHTML = FOLDER_COLORS.map((c) =>
      `<button type="button" class="folder-swatch${c === color ? ' selected' : ''}" data-color="${c}" style="--sw:${c}" title="${c}">${c === color ? '✓' : ''}</button>`).join('');
  }

  function closeFolderSettings() {
    $('folder-layer').classList.add('hidden');
    S.folderEdit = null;
  }

  function saveFolderSettings() {
    const folder = S.folderEdit && findFolder(S.folderEdit.id);
    if (folder) {
      folder.name = $('folder-name').value.trim().slice(0, 32) || 'Pasta';
      folder.color = S.folderEdit.color;
      persistLayout();
      renderGuilds();
    }
    closeFolderSettings();
  }

  function deleteFolder() {
    if (!S.folderEdit) return;
    const index = S.layout.items.findIndex((item) => item.type === 'folder' && item.id === S.folderEdit.id);
    if (index >= 0) {
      const folder = S.layout.items[index];
      S.layout.items.splice(index, 1, ...folder.guild_ids.map((id) => ({ type: 'guild', id })));
      S.openFolders.delete(folder.id);
      persistLayout();
      renderGuilds();
    }
    closeFolderSettings();
  }

  function openFolderMenu(id, x, y) {
    closeCtxMenu();
    const menu = document.createElement('div');
    menu.className = 'ctx-menu';
    menu.id = 'ctx-menu';
    menu.innerHTML = `<button type="button" data-ctx="settings" data-folder="${esc(id)}">Configurações de pasta</button>` +
      `<button type="button" data-ctx="close-all">Fechar todas as pastas</button>`;
    document.body.appendChild(menu);
    menu.style.left = Math.max(8, Math.min(x, window.innerWidth - menu.offsetWidth - 8)) + 'px';
    menu.style.top = Math.max(8, Math.min(y, window.innerHeight - menu.offsetHeight - 8)) + 'px';
  }

  function closeCtxMenu() {
    const menu = $('ctx-menu');
    if (menu) menu.remove();
  }

  // Menu de contexto do usuário (clique direito), no estilo do Phoenix/Discord.
  function openUserMenu(userId, guildId, x, y) {
    if (!userId) return;
    closeCtxMenu();
    const me = Boolean(S.me && S.me.id === userId);
    const entry = guildId ? S.members.get(guildId) : null;
    const member = entry ? entry.members.get(userId) : null;
    const name = member ? member.name : userName(userId);
    const access = guildId ? accessOf(guildId) : null;
    const menu = document.createElement('div');
    menu.className = 'ctx-menu user-menu';
    menu.id = 'ctx-menu';
    let html = `<div class="ctx-head">${avatarHtml(userId, name, member ? member.avatar : null)}` +
      `<span>${esc(name)}</span></div>`;
    html += `<button type="button" data-ctx="profile" data-user="${esc(userId)}">Ver perfil</button>`;
    if (!me) {
      html += `<button type="button" data-ctx="mention" data-user="${esc(userId)}">Mencionar</button>`;
      html += `<button type="button" data-ctx="dm" data-user="${esc(userId)}">Mensagem privada</button>`;
    }
    html += `<button type="button" data-ctx="copy-id" data-user="${esc(userId)}">Copiar ID</button>`;
    if (!me && access && access.manageRoles && guildId) {
      const current = new Set(member ? member.roles : []);
      const roles = S.roles
        .filter((role) => role.id !== guildId && !role.managed)
        .sort((a, b) => b.position - a.position);
      if (roles.length) {
        html += '<div class="ctx-sep"></div><div class="ctx-label">Cargos</div>';
        html += roles.map((role) => {
          const on = current.has(role.id);
          const dot = role.color ? `<i class="ctx-dot" style="--c:${colorHex(role.color)}"></i>` : '';
          return `<button type="button" data-ctx="role" data-guild="${esc(guildId)}" data-user="${esc(userId)}" ` +
            `data-role="${esc(role.id)}">${dot}<span class="ctx-check">${on ? '✓' : ''}</span>${esc(role.name)}</button>`;
        }).join('');
      }
    }
    menu.innerHTML = html;
    document.body.appendChild(menu);
    menu.style.left = Math.max(8, Math.min(x, window.innerWidth - menu.offsetWidth - 8)) + 'px';
    menu.style.top = Math.max(8, Math.min(y, window.innerHeight - menu.offsetHeight - 8)) + 'px';
  }

  // Insere a menção no cursor do campo de mensagem.
  function insertMention(userId) {
    const input = $('composer-input');
    if (!S.selectedChannel) {
      toast('Abra um canal para mencionar alguém.', true);
      return;
    }
    const mention = `<@${userId}> `;
    const start = input.selectionStart ?? input.value.length;
    const end = input.selectionEnd ?? start;
    input.value = input.value.slice(0, start) + mention + input.value.slice(end);
    input.focus();
    input.selectionStart = input.selectionEnd = start + mention.length;
    autosize();
  }

  function dmName(dm) {
    if (dm.name) return dm.name;
    const names = (dm.recipients || []).map(displayName);
    return names.length ? names.join(', ') : 'Conversa vazia';
  }

  function renderDmList() {
    if (!S.dmMode) return;
    const list = $('sidebar-list');
    const keep = list.scrollTop;
    const rows = S.dms.map((dm) => {
      const active = S.selectedDm && S.selectedDm.id === dm.id ? ' active' : '';
      const first = (dm.recipients || [])[0] || {};
      const unread = S.dmUnread[dm.id] || 0;
      const avatar = dm.recipients && dm.recipients.length === 1
        ? avatarHtml(first.id, displayName(first), first.avatar, null, 'dm-avatar')
        : `<div class="avatar" style="--c:#5865f2"><span class="initials">${esc(initialsOf(dmName(dm)))}</span></div>`;
      return `<div class="row dm${active}" data-dm="${esc(dm.id)}">${avatar}` +
        `<span class="label">${esc(dmName(dm))}</span>` +
        (unread ? `<span class="unread">${unread}</span>` : '') + `</div>`;
    }).join('');
    list.innerHTML = `<div class="sidebar-label plain">Mensagens diretas</div>${rows}`;
    list.scrollTop = keep;
  }

  function renderSidebar() {
    const list = $('sidebar-list');
    const keep = list.scrollTop;
    const title = $('sidebar-title');
    const chevron = $('sidebar-chevron');
    if (S.dmMode) {
      // Como no Discord, a coluna de DMs começa pela busca; o título fica na lista.
      $('sidebar-header').classList.add('hidden');
      $('dm-search').classList.remove('hidden');
      list.innerHTML = '';
      renderDmList();
      list.scrollTop = keep;
      return;
    }
    $('dm-search').classList.add('hidden');
    $('sidebar-header').classList.remove('hidden');
    const guild = currentGuild();
    title.textContent = guild ? guild.name : 'Selecione um servidor';
    const canAdmin = Boolean(guild) && adminTabs(guild.id).length > 0;
    $('sidebar-header').classList.toggle('can-admin', canAdmin);
    chevron.innerHTML = guild ? (canAdmin ? ICON.gear : ICON.chevron) : '';
    if (!guild) {
      list.innerHTML = '<div class="empty-list" style="padding:12px 8px">Aguardando o Gateway do Discord…</div>';
      return;
    }
    let html = '';
    for (const section of buildSections(S.channels)) {
      if (section.category) {
        const collapsed = S.collapsed.has(section.category.id);
        html += `<div class="sidebar-label${collapsed ? ' collapsed' : ''}" data-cat="${esc(section.category.id)}">${ICON.chevron}<span>${esc(section.category.name.toUpperCase())}</span></div>`;
        if (collapsed) continue;
      }
      for (const channel of section.channels) html += channelRow(channel);
    }
    list.innerHTML = html || '<div class="empty-list" style="padding:12px 8px">Nenhum canal de texto ou voz.</div>';
    list.scrollTop = keep;
  }

  function channelRow(channel) {
    if (channel.type === 2 || channel.type === 13) {
      const live = S.voice && S.voice.channelId === channel.id;
      const users = [...S.voiceUsers.entries()].filter(([, v]) => v.channelId === channel.id);
      const rowClass = (live ? ' voice-live' : '') + (channel.id === S.selectedChannel ? ' active' : '');
      const usersHtml = users.length
        ? `<div class="voice-users">${users.map(([userId, v]) => `<div class="voice-user">${avatarHtml(userId, v.name, userAvatar(userId))}<span>${esc(v.name || userName(userId))}</span></div>`).join('')}</div>`
        : '';
      return `<div class="row${rowClass}" data-voice="${esc(channel.id)}">${ICON.speaker}<span class="label">${esc(channel.name)}</span></div>${usersHtml}`;
    }
    const active = channel.id === S.selectedChannel ? ' active' : '';
    return `<div class="row${active}" data-channel="${esc(channel.id)}">${ICON.hash}<span class="label">${esc(channel.name)}</span></div>`;
  }

  function renderVoicePanel() {
    const panel = $('voice-panel');
    const open = Boolean(S.voice);
    panel.classList.toggle('hidden', !open);
    // O card embaixo cresce durante a call: o rail reserva espaço para os ícones.
    document.body.classList.toggle('in-voice', open);
    if (!open) {
      if (S.sb.open) {
        S.sb.open = false;
        renderSoundboard();
      }
      return;
    }
    const title = $('voice-title');
    title.textContent = S.voice.connected ? 'Voz conectada' : (S.voice.text || 'Conectando…');
    title.classList.toggle('pending', !S.voice.connected);
    const ping = $('voice-ping');
    ping.innerHTML = ICON.signal;
    ping.classList.toggle('pending', !S.voice.connected);
    const channel = S.channels.find((c) => c.id === S.voice.channelId);
    const guild = S.guilds.find((g) => g.id === S.voice.guildId);
    $('voice-sub').textContent = [channel ? channel.name : 'Canal de voz', guild ? guild.name : ''].filter(Boolean).join(' / ');
    $('voice-leave').innerHTML = ICON.phoneOff;
    // Supressão de ruído ainda sem função: aparece desativada, como no Discord.
    $('noise-btn').innerHTML = ICON.noise;
    // Câmera, tela e atividades seguem desativadas; só o megafone é ativo.
    $('video-btn').innerHTML = ICON.video;
    $('share-btn').innerHTML = ICON.screen;
    $('activity-btn').innerHTML = ICON.activity;
    const board = $('soundboard-btn');
    board.innerHTML = ICON.megaphone;
    board.classList.toggle('lit', S.sb.open);
    board.title = S.sb.open ? 'Fechar efeitos sonoros' : 'Efeitos sonoros';
  }

  function renderUserPanel() {
    const me = S.me;
    if (!me) return;
    $('me-avatar').outerHTML = avatarHtml(me.id, displayName(me), me.avatar, S.online ? S.presence : 'offline').replace('<div class="avatar ', '<div id="me-avatar" class="avatar ');
    $('me-name').textContent = displayName(me);
    $('me-sub').textContent = S.online ? PRESENCE_TEXT[S.presence] : (PHASE_TEXT[S.phase] || 'Desconectado');
    document.querySelectorAll('.status-option').forEach((option) => {
      option.classList.toggle('active', option.dataset.status === S.presence);
    });
    // Placa de identificação do próprio bot, no mesmo desenho da lista de membros.
    const card = $('me-card');
    const cos = S.cosmetics[me.id] || {};
    const plate = cos.nameplate;
    card.classList.toggle('has-plate', Boolean(plate));
    if (plate) {
      card.style.setProperty('--plate', hexToRgb(cos.palette || '#5865f2'));
      card.style.setProperty('--plate-url', `url('${String(plate).replace(/['"\\]/g, '')}')`);
    } else {
      card.style.removeProperty('--plate');
      card.style.removeProperty('--plate-url');
    }
    const mute = $('mute-btn');
    mute.innerHTML = S.muted ? ICON.micOff : ICON.mic;
    mute.title = S.muted ? 'Ativar microfone' : 'Desativar microfone';
    $('mute-split').classList.toggle('off', S.muted);
    $('mute-chev').innerHTML = ICON.chevron;
    const deafen = $('deafen-btn');
    deafen.innerHTML = S.deafened ? ICON.headphonesOff : ICON.headphones;
    deafen.title = S.deafened ? 'Ativar saída de áudio' : 'Silenciar saída de áudio';
    $('deafen-split').classList.toggle('off', S.deafened);
    $('deafen-chev').innerHTML = ICON.chevron;
    $('settings-btn').innerHTML = ICON.gear;
  }

  // ------------------------------------------------------------------
  // Painel de efeitos sonoros (sons públicos do Myinstants)
  // ------------------------------------------------------------------
  function renderSoundboard() {
    $('soundboard').classList.toggle('hidden', !S.sb.open);
    if (!S.sb.open) return;
    $('sb-search-icon').innerHTML = ICON.search;
    $('soundboard-close').innerHTML = ICON.close;
    const cats = Array.isArray(S.sb.cats) ? S.sb.cats : [];
    $('sb-cats').innerHTML = cats.map((cat) =>
      `<button class="sb-cat${S.sb.category === cat.slug ? ' active' : ''}" type="button" data-cat="${esc(cat.slug)}">${esc(cat.name)}</button>`
    ).join('');
    const box = $('sb-list');
    if (S.sb.loading) {
      box.innerHTML = '<div class="sb-empty">Carregando…</div>';
      return;
    }
    const sounds = Array.isArray(S.sb.sounds) ? S.sb.sounds : [];
    if (!sounds.length) {
      box.innerHTML = `<div class="sb-empty">${S.sb.source ? 'Nenhum som encontrado.' : 'Escolha uma categoria ou busque um som.'}</div>`;
      return;
    }
    box.innerHTML = sounds.map((sound, index) =>
      `<button class="sb-row" type="button" data-sound="${index}" title="Tocar no microfone">` +
      `<span class="sb-play">${ICON.play}</span><span class="sb-name">${esc(sound.name)}</span></button>`
    ).join('');
  }

  function showSounds(source, sounds, category) {
    S.sb.source = source || '';
    S.sb.sounds = Array.isArray(sounds) ? sounds : [];
    S.sb.category = category || null;
    S.sb.loading = false;
    renderSoundboard();
  }

  function loadCategory(slug) {
    const hit = S.sb.cache[slug];
    if (hit) {
      showSounds(hit.source, hit.sounds, slug);
      return;
    }
    S.sb.category = slug;
    S.sb.loading = true;
    S.sb.sounds = null;
    S.sb.source = '';
    send({ type: 'loadSounds', category: slug });
    renderSoundboard();
  }

  function searchSounds(query) {
    const text = String(query || '').trim();
    if (!text) return;
    S.sb.category = null;
    S.sb.loading = true;
    S.sb.sounds = null;
    send({ type: 'searchSounds', query: text });
    renderSoundboard();
  }

  function toggleSoundboard(force) {
    const open = typeof force === 'boolean' ? force : !S.sb.open;
    S.sb.open = open;
    if (open) {
      toggleStatusMenu(false);
      if (!S.sb.asked) {
        S.sb.asked = true;
        S.sb.loading = true;
        send({ type: 'loadSoundboard' });
      }
    }
    renderVoicePanel();
    renderSoundboard();
  }

  function renderChatHeader() {
    const title = $('chat-title');
    const membersBtn = $('members-btn');
    $('search-icon').innerHTML = ICON.search;
    membersBtn.innerHTML = ICON.users;
    if (S.dmMode && S.selectedDm) {
      const dm = S.selectedDm;
      const first = (dm.recipients || [])[0] || {};
      const avatar = dm.recipients && dm.recipients.length === 1
        ? avatarHtml(first.id, displayName(first), first.avatar)
        : '';
      title.innerHTML = `${avatar}<span>${esc(dmName(dm))}</span>`;
      membersBtn.classList.add('hidden');
    } else if (S.dmMode) {
      title.innerHTML = '<span>Selecione uma conversa</span>';
      membersBtn.classList.add('hidden');
    } else {
      const channel = S.channels.find((c) => c.id === S.selectedChannel);
      if (channel) {
        title.innerHTML = `${isVoiceType(channel.type) ? ICON.speaker : ICON.hash}<span>${esc(channel.name)}</span>`;
      } else {
        title.innerHTML = '<span>Selecione um canal</span>';
      }
      membersBtn.classList.toggle('hidden', !channel);
      membersBtn.classList.toggle('on', S.membersOpen);
    }
    $('chat-header').querySelectorAll('.title svg').forEach((svgEl) => svgEl.setAttribute('width', '24'));
  }

  function renderNotice() {
    const el = $('notice');
    if (S.online && S.messageContent === false) {
      el.innerHTML = '<strong>O Discord não está enviando o conteúdo das mensagens.</strong> ' +
        'Textos, anexos, GIFs, figurinhas e embeds de bots aparecem vazios. Ative a intenção ' +
        '<em>Message Content</em> em Developer Portal → seu app → Bot → Privileged Gateway Intents e reconecte.';
      el.classList.remove('hidden');
    } else {
      el.classList.add('hidden');
    }
  }

  function renderComposer() {
    const input = $('composer-input');
    const attach = $('attach-btn');
    attach.innerHTML = ICON.plus;
    const channel = S.channels.find((c) => c.id === S.selectedChannel);
    let placeholder = 'Selecione um canal';
    if (S.dmMode && S.selectedDm) placeholder = `Conversar com ${dmName(S.selectedDm)}`;
    else if (channel) {
      placeholder = isVoiceType(channel.type) ? `Conversar no chat de ${channel.name}` : `Conversar em #${channel.name}`;
    }
    input.placeholder = placeholder;
    const enabled = Boolean(S.selectedChannel);
    input.disabled = !enabled;
    attach.disabled = !enabled;
  }

  function renderMessages(options) {
    const el = $('messages');
    const previousTop = el.scrollTop;
    const previousHeight = el.scrollHeight;
    const nearBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
    const search = S.search;
    const list = search
      ? S.messages.filter((m) => (m.content || '').toLowerCase().includes(search))
      : S.messages;

    if (!S.selectedChannel) {
      el.innerHTML = `<div class="messages-empty"><div class="big">${ICON.hash}</div>` +
        `<h2>${S.dmMode ? 'Nenhuma conversa aberta' : 'Escolha um canal'}</h2>` +
        `<div>${S.dmMode ? 'Escolha uma conversa na lista ou abra uma pelo ID do usuário.' : 'Selecione um canal de texto na barra lateral para ver as mensagens.'}</div></div>`;
      return;
    }

    let html = '';
    if (S.hasMore && !search) {
      html += '<button class="load-more" type="button" id="load-more">Carregar mensagens anteriores</button>';
    }
    if (!list.length) {
      html += `<div class="messages-empty"><div>${search ? 'Nenhuma mensagem encontrada.' : 'Ainda não há mensagens neste canal.'}</div></div>`;
    }
    list.forEach((message, index) => {
      const prev = list[index - 1];
      const current = new Date(message.timestamp);
      const newDay = !prev || !sameDay(new Date(prev.timestamp), current);
      if (newDay) html += `<div class="divider"><span>${esc(dividerLabel(message.timestamp))}</span></div>`;
      const gap = prev ? (current - new Date(prev.timestamp)) / 60000 : Infinity;
      const compact = !newDay && prev && prev.author.id === message.author.id && gap < 7 && gap >= 0;
      html += messageHtml(message, compact);
    });
    el.innerHTML = html;

    if (options && options.keepPosition) {
      el.scrollTop = el.scrollHeight - previousHeight + previousTop;
    } else if (S.stickBottom || nearBottom) {
      el.scrollTop = el.scrollHeight;
      S.stickBottom = true;
    } else {
      el.scrollTop = previousTop;
    }
    S.stickBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
  }

  // Cor do embed (inteiro do Discord) em hexadecimal.
  function colorHex(value) {
    return typeof value === 'number' && value ? '#' + value.toString(16).padStart(6, '0') : '#4e5058';
  }

  // "#rrggbb" para "r,g,b", usado nos gradientes das placas.
  function hexToRgb(hex) {
    const value = String(hex || '').replace('#', '');
    if (value.length !== 6) return '88,101,242';
    return [0, 2, 4].map((i) => parseInt(value.slice(i, i + 2), 16)).join(',');
  }

  // Forma de onda da mensagem de voz: barras proporcionais aos bytes em base64.
  function waveformHtml(waveform) {
    let bytes = [];
    try {
      bytes = Array.from(atob(waveform), (ch) => ch.charCodeAt(0));
    } catch (_) { bytes = []; }
    if (!bytes.length) return '';
    const bars = [];
    const step = Math.max(1, Math.floor(bytes.length / 48));
    for (let i = 0; i < bytes.length && bars.length < 48; i += step) {
      const h = Math.max(2, Math.round((bytes[i] / 255) * 24));
      bars.push(`<i style="height:${h}px"></i>`);
    }
    return `<div class="wave">${bars.join('')}</div>`;
  }

  function attachmentHtml(att, message) {
    const type = att.contentType || '';
    const name = att.filename || 'arquivo';
    const url = esc(att.url);
    const meta = `<div class="att-meta">${esc(name)}${att.size ? ' · ' + esc(formatSize(att.size)) : ''}</div>`;
    const isAudio = type.startsWith('audio/') || /\.(ogg|mp3|wav|m4a|flac|opus)$/i.test(name);
    if (isAudio) {
      const voice = (message.flags & 8192) !== 0;
      const dur = att.durationSecs ? ` · ${Math.round(att.durationSecs)}s` : '';
      return `<div class="att-audio${voice ? ' voice' : ''}">` +
        (voice ? '<div class="att-label">Mensagem de voz' + esc(dur) + '</div>' : '') +
        (voice && att.waveform ? waveformHtml(att.waveform) : '') +
        `<audio controls preload="metadata" src="${url}"></audio>` +
        (voice ? '' : meta) + `</div>`;
    }
    const isVideo = type.startsWith('video/') || /\.(mp4|webm|mov|m4v)$/i.test(name);
    if (isVideo) {
      return `<div class="att-video-wrap"><video class="att-video" controls preload="metadata" src="${url}"></video>${meta}</div>`;
    }
    const isImage = type.startsWith('image/') || /\.(png|jpe?g|gif|webp|avif)$/i.test(name);
    if (isImage) {
      return `<img class="att-img" src="${url}" alt="${esc(name)}" data-url="${url}" draggable="false">`;
    }
    return `<div class="att-file" data-url="${url}">${ICON.file}<div class="meta"><div class="name">${esc(name)}</div>` +
      `<div class="size">${esc(formatSize(att.size))}</div></div></div>`;
  }

  // Figurinhas: PNG e APNG (1, 2), GIF (4) e Lottie (3, animação em JSON que não é desenhada aqui).
  function stickerHtml(sticker) {
    const name = sticker.name || 'figurinha';
    if (sticker.format_type === 3) {
      return `<div class="sticker-fallback">Figurinha animada: ${esc(name)}</div>`;
    }
    const ext = sticker.format_type === 4 ? 'gif' : 'png';
    return `<img class="sticker" alt="${esc(name)}" title="${esc(name)}" data-fallback="${esc(name)}" ` +
      `src="https://cdn.discordapp.com/stickers/${esc(sticker.id)}.${ext}?size=160" draggable="false">`;
  }

  // Embeds: cartões de webhooks e bots, GIFs do seletor (gifv), imagens e links.
  function embedHtml(e) {
    const color = colorHex(e.color);
    if (e.type === 'gifv' && e.video && e.video.url) {
      return `<div class="emb emb-media" style="border-left-color:${color}">` +
        `<video class="emb-video" src="${esc(e.video.url)}" autoplay loop muted playsinline></video></div>`;
    }
    let inner = '';
    if (e.author && e.author.name) {
      inner += `<div class="emb-author">${e.author.icon_url ? `<img class="emb-author-icon" src="${esc(e.author.icon_url)}" alt="" onerror="this.remove()">` : ''}` +
        `<span>${renderContent(e.author.name)}</span></div>`;
    }
    if (e.title) {
      inner += e.url
        ? `<div class="emb-title"><a href="${esc(e.url)}" data-link="${esc(e.url)}">${renderContent(e.title)}</a></div>`
        : `<div class="emb-title">${renderContent(e.title)}</div>`;
    }
    if (e.description) inner += `<div class="emb-desc">${renderContent(e.description)}</div>`;
    if (Array.isArray(e.fields) && e.fields.length) {
      inner += '<div class="emb-fields">' + e.fields.map((f) =>
        `<div class="emb-field${f.inline ? ' inline' : ''}"><div class="emb-fname">${renderContent(f.name)}</div>` +
        `<div class="emb-fvalue">${renderContent(f.value)}</div></div>`).join('') + '</div>';
    }
    if (e.image && e.image.url) {
      inner += `<img class="emb-image" src="${esc(e.image.url)}" data-url="${esc(e.image.url)}" alt="" onerror="this.remove()">`;
    }
    if (e.type === 'video' && e.video && e.video.url) {
      inner += `<video class="emb-video" src="${esc(e.video.url)}" controls preload="metadata"></video>`;
    }
    const thumb = e.thumbnail && e.thumbnail.url
      ? `<img class="emb-thumb" src="${esc(e.thumbnail.url)}" alt="" onerror="this.remove()">`
      : '';
    const footer = (e.footer && e.footer.text) || e.timestamp;
    if (footer) {
      inner += `<div class="emb-footer">${e.footer && e.footer.text ? esc(e.footer.text) : ''}` +
        `${e.footer && e.footer.text && e.timestamp ? ' · ' : ''}${e.timestamp ? esc(new Date(e.timestamp).toLocaleString('pt-BR', { dateStyle: 'short', timeStyle: 'short' })) : ''}</div>`;
    }
    return `<div class="emb" style="border-left-color:${color}">${thumb}${inner}</div>`;
  }

  // Botões e menus: não dá para responder às interações, então aparecem desativados.
  function componentsHtml(rows) {
    return rows.filter((row) => Array.isArray(row.components)).map((row) =>
      '<div class="cmp-row">' + row.components.map((c) => {
        if (c.type === 2) {
          const label = renderContent(c.label || 'Botão');
          if (c.style === 5 && c.url) return `<a class="cmp-btn link" data-link="${esc(c.url)}">${label}</a>`;
          const styles = { 1: 'primary', 2: 'secondary', 3: 'success', 4: 'danger' };
          return `<button class="cmp-btn ${styles[c.style] || 'secondary'}" type="button" disabled>${label}</button>`;
        }
        if (c.type === 3) return `<div class="cmp-select">${renderContent(c.placeholder || 'Selecione uma opção')}</div>`;
        return '';
      }).join('') + '</div>').join('');
  }

  // Mensagens de sistema (entrada e impulsos de servidor).
  const SYSTEM_TEXT = {
    7: 'entrou no servidor.',
    8: 'impulsionou o servidor!',
    9: 'impulsionou o servidor! O servidor alcançou o nível 1!',
    10: 'impulsionou o servidor! O servidor alcançou o nível 2!',
    11: 'impulsionou o servidor! O servidor alcançou o nível 3!',
  };

  function messageHtml(message, compact) {
    const author = message.author || {};
    const name = author.globalName || author.username || 'Usuário';
    const member = memberOf(author.id);
    const color = roleColor(member);
    const style = color ? ` style="color:${color}"` : '';
    const bot = author.bot ? '<span class="bot-tag">APP</span>' : '';

    if (SYSTEM_TEXT[message.type]) {
      return `<div class="msg sys-msg" data-msg="${esc(message.id)}">` +
        `<div class="msg-left"><span class="sys-icon">${ICON.arrow}</span></div>` +
        `<div class="msg-body"><div class="content"><span class="author"${style}>${esc(name)}</span> ${esc(SYSTEM_TEXT[message.type])}` +
        `<span class="time"> ${esc(hm(message.timestamp))}</span></div></div></div>`;
    }

    const body = message.content ? renderContent(message.content) : '';
    const stickers = (message.stickerItems || []).map(stickerHtml).join('');
    const attachments = (message.attachments || []).map((att) => attachmentHtml(att, message)).join('');
    const embeds = (message.embeds || []).map(embedHtml).join('');
    const components = componentsHtml(message.components || []);
    const hasParts = body || stickers || attachments || embeds || components;
    let fallback = '';
    if (!hasParts) {
      fallback = S.messageContent === false
        ? '<div class="content-missing">Conteúdo não recebido: ative a intenção Message Content no Developer Portal.</div>'
        : `<div class="content-missing">Mensagem sem conteúdo compatível (tipo ${esc(message.type)}).</div>`;
    }

    const left = compact
      ? `<span class="time-small">${hm(message.timestamp)}</span>`
      : avatarHtml(author.id, name, author.avatar, null, 'author-avatar');
    const head = compact
      ? ''
      : `<div class="msg-head"><span class="author" data-user="${esc(author.id)}"${style}>${esc(name)}</span>${bot}<span class="time">${esc(headTime(message.timestamp))}</span></div>`;
    return `<div class="msg${compact ? ' compact' : ''}" data-msg="${esc(message.id)}">` +
      `<div class="msg-left" data-user="${esc(author.id)}">${left}</div>` +
      `<div class="msg-body">${head}` +
      (body ? `<div class="content">${body}</div>` : '') +
      stickers + attachments + embeds + components + fallback + `</div></div>`;
  }

  function renderMembers() {
    const el = $('members');
    const guild = currentGuild();
    const visible = !S.dmMode && guild && S.selectedChannel && S.membersOpen;
    el.classList.toggle('hidden', !visible);
    if (!visible) return;
    const data = membersOf(guild.id);
    const hoisted = S.roles
      .filter((r) => r.hoist && !r.managed && r.id !== guild.id)
      .sort((a, b) => b.position - a.position);
    const groups = new Map();
    const online = [];
    const offline = [];
    for (const member of data.members.values()) {
      const status = statusOf(member.userId);
      const isOnline = status !== 'offline' && status !== 'invisible';
      if (!isOnline) { offline.push({ member, status }); continue; }
      const role = hoisted.find((r) => (member.roles || []).includes(r.id));
      if (role) {
        if (!groups.has(role.id)) groups.set(role.id, []);
        groups.get(role.id).push({ member, status });
      } else {
        online.push({ member, status });
      }
    }
    const byName = (a, b) => a.member.name.localeCompare(b.member.name, 'pt-BR');
    let html = '';
    const row = (entry) => {
      const { member, status } = entry;
      const color = roleColor(member);
      const style = color ? ` style="color:${color}"` : '';
      const offlineClass = status === 'offline' || status === 'invisible' ? ' offline' : '';
      // Placa de identificação: gradiente na cor da paleta + imagem da placa à
      // direita, sumindo perto do texto (como no Phoenix).
      const cos = S.cosmetics[member.userId] || {};
      const plate = cos.nameplate;
      const plateClass = plate ? ' has-plate' : '';
      const plateStyle = plate
        ? ` style="--plate:${hexToRgb(cos.palette || '#5865f2')};--plate-url:url('${esc(plate)}')"`
        : '';
      // Status personalizado: segunda linha discreta, como no Discord.
      const custom = offlineClass ? '' : customStatusOf(guild.id, member.userId);
      const statusClass = custom ? ' has-status' : '';
      const statusTitle = custom ? ` title="${esc(custom)}"` : '';
      const nameBlock = custom
        ? `<span class="mtext"><span class="mname"${style}>${esc(member.name)}</span>` +
          `<span class="mstatus">${esc(custom)}</span></span>`
        : `<span class="mname"${style}>${esc(member.name)}</span>`;
      return `<div class="member${offlineClass}${plateClass}${statusClass}" data-user="${esc(member.userId)}"${plateStyle}${statusTitle}>` +
        avatarHtml(member.userId, member.name, member.avatar, status) +
        nameBlock + (member.bot ? '<span class="bot-tag">APP</span>' : '') + '</div>';
    };
    for (const role of hoisted) {
      const list = groups.get(role.id);
      if (!list || !list.length) continue;
      list.sort(byName);
      html += `<div class="members-label">${esc(role.name)} — ${list.length}</div>` + list.map(row).join('');
    }
    if (online.length) {
      online.sort(byName);
      html += `<div class="members-label">Online — ${online.length}</div>` + online.map(row).join('');
    }
    if (offline.length) {
      offline.sort(byName);
      html += `<div class="members-label">Offline — ${offline.length}</div>` + offline.map(row).join('');
    }
    el.innerHTML = html || '<div class="empty-list" style="padding:12px 8px">Nenhum membro carregado ainda.</div>';
  }

  function renderProfile() {
    const p = S.profile;
    const layer = $('popout-layer');
    if (!p) { layer.classList.add('hidden'); return; }
    layer.classList.remove('hidden');
    const user = p.user || (p.isMe ? S.me : null);
    const member = p.isMe ? null : memberOf(p.userId);
    const details = S.profileDetails[p.userId] || {};
    const name = user ? displayName(user) : (member ? member.name : userName(p.userId));
    const username = user && user.username ? user.username : '';
    const status = p.isMe ? (S.online ? S.presence : 'offline') : statusOf(p.userId);
    const bio = String(details.bio || (member && member.bio) || '').trim();
    const pronouns = String(details.pronouns || '').trim();
    // Junta o que veio do endpoint (quando liberado) com o que o app aprendeu
    // ao carregar as listas de membros. O servidor atual vence na ordenação.
    const mutual = (() => {
      const seen = new Set();
      const merged = [];
      for (const item of [...(Array.isArray(details.mutualGuilds) ? details.mutualGuilds : []), ...mutualGuildsOf(p.userId)]) {
        if (!item || !item.id || seen.has(item.id)) continue;
        seen.add(item.id);
        merged.push(item);
      }
      merged.sort((a, b) => {
        if (a.id === S.selectedGuild) return -1;
        if (b.id === S.selectedGuild) return 1;
        return 0;
      });
      return merged;
    })();
    const banner = user && user.banner
      ? `background-image:url(https://cdn.discordapp.com/banners/${user.id}/${user.banner}.png?size=600);background-color:${colorFor(p.userId)}`
      : `background-color:${roleColor(member) || colorFor(p.userId)}`;
    const hash = user ? user.avatar : (member ? member.avatar : null);
    const avatar = `<div class="pop-avatar"><div class="avatar" style="--c:${colorFor(p.userId)};width:100%;height:100%">` +
      `<span class="initials">${esc(initialsOf(name))}</span>` +
      `<img src="${esc(avatarUrl(p.userId, hash))}" alt="" draggable="false" onerror="this.remove()"></div>` +
      `${decoHtml(p.userId)}${frameHtml(p.userId)}<i class="status-dot ${esc(status)}"></i></div>`;
    const cos = S.cosmetics[p.userId] || {};
    const plate = cos.nameplate
      ? `<div class="nameplate" style="--plate:${hexToRgb(cos.palette || '#5865f2')};--plate-url:url('${esc(cos.nameplate)}')"><span>${esc(cos.plateLabel || '')}</span></div>`
      : '';
    // No próprio bot o rótulo segue o menu de status ("Invisível" inclusive);
    // nos outros membros, invisível aparece como Offline, como no Discord.
    const statusLabel = p.isMe && S.online
      ? (PRESENCE_TEXT[status] || 'Offline')
      : (STATUS_TEXT[status] || 'Offline');
    const custom = p.isMe ? '' : customStatusOf(S.selectedGuild, p.userId);
    const customBlock = custom
      ? `<div class="pop-custom-status">${esc(custom).replace(/\n/g, '<br>')}</div>`
      : '';
    // Bio: mesmo sem o perfil completo (bloqueado para bots), usamos a bio do
    // servidor quando o objeto do membro a traz.
    const longBio = bio.length > 150 || bio.split('\n').length > 3;
    const bioBlock = bio
      ? `<div class="pop-bio${longBio && !p.bioOpen ? ' clamped' : ''}">` +
        `<div class="pop-bio-text">${esc(bio).replace(/\n/g, '<br>')}</div>` +
        (longBio
          ? `<button class="pop-bio-more" type="button" data-action="bio-toggle">${p.bioOpen ? 'Ver menos' : 'Ver biografia completa'}</button>`
          : '') +
        `</div>`
      : '';
    const mutualBlock = mutual.length
      ? `<div class="pop-section pop-mutual"><div class="pop-label">` +
        `${mutual.length === 1 ? '1 servidor em comum' : `${mutual.length} servidores em comum`}</div>` +
        `<div class="pop-mutual-row">${mutual.slice(0, 12).map(mutualGuildHtml).join('')}</div></div>`
      : '';
    let actions;
    if (p.isMe) {
      actions = `<div class="pop-section"><div class="pop-label">Perfil do bot</div>` +
        `<div class="pop-row"><button class="btn-secondary" type="button" data-action="avatar">Trocar foto</button>` +
        `<button class="btn-secondary" type="button" data-action="banner">Trocar banner</button></div>` +
        `<div class="pop-label" style="margin-top:12px">Nome do bot</div>` +
        `<input class="pop-input" id="bot-name" type="text" maxlength="32" value="${esc(name)}" spellcheck="false">` +
        `<button class="pop-btn-primary" type="button" data-action="save-name">Salvar nome</button>` +
        `<div class="pop-note">O Discord limita essas alterações. Se aparecer erro de limite, aguarde alguns minutos.</div></div>`;
    } else {
      actions = `<button class="pop-btn-primary" type="button" data-action="dm" data-user="${esc(p.userId)}">Enviar mensagem privada</button>` +
        `<div class="pop-note">O bot só consegue enviar DMs a membros de servidores em comum.</div>`;
    }
    const pop = $('popout');
    pop.innerHTML = effectHtml(p.userId) +
      `<div class="pop-banner" style="${banner}"></div>` +
      `<div class="pop-avatar-row">${avatar}</div>${plate}` +
      `<div class="pop-body">` +
      `<div class="pop-name">${esc(name)}</div>` +
      (username ? `<div class="pop-user">${esc(username)}</div>` : '') +
      (pronouns ? `<div class="pop-pronouns">${esc(pronouns)}</div>` : '') +
      `<div class="pop-status"><span class="dot ${esc(status)}"></span>${esc(statusLabel)}</div>` +
      customBlock + bioBlock + mutualBlock +
      `<div class="pop-divider"></div>${actions}</div>`;
    // Posiciona ao lado do clique, sem sair da janela. Vindo do card da conta,
    // abre por cima dele e alinhado à esquerda, como no Discord.
    const width = 340;
    const height = pop.offsetHeight;
    let left;
    let top;
    if (p.anchor) {
      left = Math.max(8, Math.min(p.anchor.left, window.innerWidth - width - 8));
      top = Math.max(8, p.anchor.top - height - 8);
    } else {
      left = Math.max(8, Math.min(p.x - width - 12 < 8 ? p.x + 12 : p.x - width - 12, window.innerWidth - width - 8));
      top = Math.max(8, Math.min(p.y - 40, window.innerHeight - height - 8));
    }
    pop.style.left = left + 'px';
    pop.style.top = top + 'px';
  }

  function renderSettingsLists() {
    if (!S.settingsOpen) return;
    const devices = S.devices || { inputs: [], outputs: [], input: null, output: null };
    const build = (list, selected, kind) => {
      const rows = [`<div class="opt default${!selected ? ' selected' : ''}" data-kind="${kind}" data-index="-1">` +
        `<span class="check-slot">${!selected ? ICON.check : ''}</span><span class="opt-text">Padrão do sistema</span></div>`];
      list.forEach((name, index) => {
        const isSelected = selected === name;
        rows.push(`<div class="opt${isSelected ? ' selected' : ''}" data-kind="${kind}" data-index="${index}">` +
          `<span class="check-slot">${isSelected ? ICON.check : ''}</span><span class="opt-text" title="${esc(name)}">${esc(name)}</span></div>`);
      });
      if (!list.length) rows.push('<div class="empty-list">Nenhum dispositivo encontrado.</div>');
      return rows.join('');
    };
    $('input-list').innerHTML = build(devices.inputs || [], devices.input, 'input');
    $('output-list').innerHTML = build(devices.outputs || [], devices.output, 'output');
  }

  // ------------------------------------------------------------------
  // Eventos da página
  // ------------------------------------------------------------------
  function bindEvents() {
    $('login-logo').innerHTML = ICON.logo;
    $('connect-btn').addEventListener('click', () => {
      const token = $('token-input').value.trim();
      if (!token) {
        $('login-status').textContent = 'Cole o token do bot para entrar.';
        return;
      }
      $('login-status').textContent = 'Conectando…';
      $('connect-btn').disabled = true;
      send({ type: 'connect', token, remember: $('remember').checked });
    });
    $('token-input').addEventListener('keydown', (event) => {
      if (event.key === 'Enter') $('connect-btn').click();
    });

    $('guild-list').addEventListener('click', (event) => {
      const folder = event.target.closest('[data-folder]');
      if (folder) { toggleFolder(folder.dataset.folder); return; }
      const button = event.target.closest('[data-guild]');
      if (button) chooseGuild(button.dataset.guild);
    });
    $('guild-list').addEventListener('contextmenu', (event) => {
      const folder = event.target.closest('[data-folder]');
      if (!folder) return;
      event.preventDefault();
      openFolderMenu(folder.dataset.folder, event.clientX, event.clientY);
    });
    $('guild-list').addEventListener('dragstart', (event) => {
      const el = event.target.closest('[data-guild],[data-folder]');
      if (!el) return;
      S.drag = el.hasAttribute('data-folder')
        ? { kind: 'folder', id: el.dataset.folder }
        : { kind: 'guild', id: el.dataset.guild };
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData('text/plain', S.drag.id);
      requestAnimationFrame(() => el.classList.add('dragging'));
    });
    $('guild-list').addEventListener('dragover', (event) => {
      if (!S.drag) return;
      const { el, zone } = dropZone(event);
      if (!el) return;
      event.preventDefault();
      clearDropMarks();
      el.classList.add(zone === 'into' || zone === 'combine' ? 'drop-into' : zone === 'before' ? 'drop-before' : 'drop-after');
    });
    $('guild-list').addEventListener('dragleave', (event) => {
      if (!event.relatedTarget || !$('guild-list').contains(event.relatedTarget)) clearDropMarks();
    });
    $('guild-list').addEventListener('drop', (event) => {
      if (!S.drag) return;
      event.preventDefault();
      const { el, zone, target } = dropZone(event);
      const drag = S.drag;
      S.drag = null;
      clearDropMarks();
      if (el) applyDrop(drag, target, zone);
      else if (S.renderPending) { S.renderPending = false; renderGuilds(); }
    });
    $('guild-list').addEventListener('dragend', () => {
      S.drag = null;
      clearDropMarks();
      if (S.renderPending) { S.renderPending = false; renderGuilds(); }
    });

    // Limpa as marcas de arraste mesmo que o arraste termine fora da lateral.
    document.addEventListener('dragend', () => {
      S.drag = null;
      clearDropMarks();
      if (S.renderPending) { S.renderPending = false; renderGuilds(); }
    });
    document.addEventListener('drop', () => clearDropMarks());

    $('folder-close').addEventListener('click', closeFolderSettings);
    $('folder-save').addEventListener('click', saveFolderSettings);
    $('folder-delete').addEventListener('click', deleteFolder);
    $('folder-swatches').addEventListener('click', (event) => {
      const swatch = event.target.closest('[data-color]');
      if (!swatch || !S.folderEdit) return;
      S.folderEdit.color = swatch.dataset.color;
      renderFolderEditor();
    });
    $('folder-layer').addEventListener('click', (event) => {
      if (event.target === $('folder-layer')) closeFolderSettings();
    });
    document.addEventListener('click', (event) => {
      const item = event.target.closest('[data-ctx]');
      if (item) {
        const ctx = item.dataset.ctx;
        const userId = item.dataset.user;
        if (ctx === 'settings') openFolderSettings(item.dataset.folder);
        if (ctx === 'close-all') { S.openFolders.clear(); renderGuilds(); }
        if (ctx === 'profile' && userId) openPopout(userId, event.clientX, event.clientY);
        if (ctx === 'dm' && userId) send({ type: 'openDm', recipientId: userId });
        if (ctx === 'mention' && userId) insertMention(userId);
        if (ctx === 'copy-id' && userId) {
          navigator.clipboard.writeText(userId).then(
            () => toast('ID copiado.'),
            () => toast('Não foi possível copiar o ID.', true),
          );
        }
        if (ctx === 'role' && userId && item.dataset.role) {
          const guildId = item.dataset.guild;
          const entry = S.members.get(guildId);
          const member = entry && entry.members.get(userId);
          const roles = new Set(member ? member.roles : []);
          const role = item.dataset.role;
          if (roles.has(role)) roles.delete(role); else roles.add(role);
          if (member) member.roles = [...roles];
          renderMembers();
          send({ type: 'admin', guildId, action: { action: 'setMemberRoles', userId, roles: [...roles] } });
        }
        closeCtxMenu();
        return;
      }
      if (!event.target.closest('#ctx-menu')) closeCtxMenu();
    });
    $('home-btn').addEventListener('click', openDmHome);

    $('sidebar-list').addEventListener('click', (event) => {
      const label = event.target.closest('[data-cat]');
      if (label) {
        const id = label.dataset.cat;
        if (S.collapsed.has(id)) S.collapsed.delete(id); else S.collapsed.add(id);
        renderSidebar();
        return;
      }
      const voice = event.target.closest('[data-voice]');
      if (voice) { clickVoiceChannel(voice.dataset.voice); return; }
      const channel = event.target.closest('[data-channel]');
      if (channel) { chooseChannel(channel.dataset.channel); return; }
      const dm = event.target.closest('[data-dm]');
      if (dm) selectDm(dm.dataset.dm);
    });

    $('dm-input').addEventListener('keydown', (event) => {
      if (event.key !== 'Enter') return;
      const id = event.target.value.trim();
      if (!/^\d{5,}$/.test(id)) {
        toast('Digite o ID numérico do usuário para abrir a conversa.', true);
        return;
      }
      event.target.value = '';
      send({ type: 'openDm', recipientId: id });
      toast('Abrindo conversa privada…');
    });

    $('voice-leave').addEventListener('click', () => {
      if (S.voice) send({ type: 'leaveVoice', guildId: S.voice.guildId || S.selectedGuild });
    });
    $('me-card').addEventListener('click', (event) => {
      if (event.target.closest('#me-avatar')) {
        event.stopPropagation();
        toggleStatusMenu();
        return;
      }
      if (S.me) {
        toggleStatusMenu(false);
        // Âncora no próprio card: o cartão de perfil abre por cima dele.
        openPopout(S.me.id, 0, 0, $('me-card'));
      }
    });
    $('mute-btn').addEventListener('click', toggleMute);
    // Os chevrons do microfone e da saída abrem as configurações de voz,
    // que já listam os dispositivos de entrada e saída.
    $('mute-chev').addEventListener('click', openSettings);
    $('deafen-chev').addEventListener('click', openSettings);
    document.querySelectorAll('.status-option').forEach((option) => {
      option.addEventListener('click', (event) => {
        event.stopPropagation();
        setPresence(option.dataset.status);
        toggleStatusMenu(false);
      });
    });
    document.addEventListener('click', (event) => {
      if (!event.target.closest('#status-menu') && !event.target.closest('#me-avatar')) toggleStatusMenu(false);
      // O caminho do evento (e não o alvo atual): clicar numa categoria reescreve
      // o HTML do painel e desanexa o botão, o que faria o clique parecer externo.
      const path = typeof event.composedPath === 'function' ? event.composedPath() : [];
      const inside = path.some((el) => el && (el.id === 'soundboard' || el.id === 'soundboard-btn'));
      if (S.sb.open && !inside) toggleSoundboard(false);
    });
    $('deafen-btn').addEventListener('click', toggleDeafen);
    $('settings-btn').addEventListener('click', openSettings);
    $('soundboard-btn').addEventListener('click', () => toggleSoundboard());
    $('soundboard-close').addEventListener('click', () => toggleSoundboard(false));
    $('sb-credit').addEventListener('click', () => openLink('https://www.myinstants.com'));
    $('sb-cats').addEventListener('click', (event) => {
      const chip = event.target.closest('[data-cat]');
      if (chip) loadCategory(chip.dataset.cat);
    });
    $('sb-list').addEventListener('click', (event) => {
      const row = event.target.closest('[data-sound]');
      if (!row) return;
      const sound = (S.sb.sounds || [])[Number(row.dataset.sound)];
      if (!sound) return;
      // O som sai pelo microfone: sem call conectada não há para onde enviá-lo.
      if (!S.voice || !S.voice.connected) {
        toast('Entre em um canal de voz para tocar o efeito sonoro.', true);
        return;
      }
      send({ type: 'playSound', url: sound.url, name: sound.name });
    });
    $('sb-input').addEventListener('keydown', (event) => {
      if (event.key !== 'Enter') return;
      event.preventDefault();
      searchSounds(event.target.value);
    });
    $('image-close').addEventListener('click', closeImageEditor);
    $('image-cancel').addEventListener('click', closeImageEditor);
    $('image-save').addEventListener('click', saveImageEditor);
    $('image-zoom-in').addEventListener('click', () => setEditorZoom(EDITOR.zoom + 0.25));
    $('image-zoom-out').addEventListener('click', () => setEditorZoom(EDITOR.zoom - 0.25));
    $('image-zoom').addEventListener('input', (event) => setEditorZoom(parseFloat(event.target.value)));
    const frame = $('image-frame');
    frame.addEventListener('pointerdown', (event) => {
      EDITOR.drag = { x: event.clientX, y: event.clientY, origin: [...EDITOR.offset] };
      frame.setPointerCapture(event.pointerId);
    });
    frame.addEventListener('pointermove', (event) => {
      if (!EDITOR.drag) return;
      const [ox, oy] = EDITOR.drag.origin;
      EDITOR.offset = clampEditorOffset(ox + event.clientX - EDITOR.drag.x, oy + event.clientY - EDITOR.drag.y);
      renderImageEditor();
    });
    frame.addEventListener('pointerup', () => { EDITOR.drag = null; });
    frame.addEventListener('pointercancel', () => { EDITOR.drag = null; });

    $('members-btn').addEventListener('click', () => {
      S.membersOpen = !S.membersOpen;
      renderChatHeader();
      renderMembers();
    });

    // Molduras animadas: o quadro em movimento só é baixado quando o ponteiro
    // passa pelo avatar (economiza dados), como faz o cliente do Discord.
    const decoHost = (node) => node && node.closest ? node.closest('.member, .user-id, .pop-avatar') : null;
    const playDeco = (host, play) => {
      const img = host.querySelector('img.deco');
      if (!img || !img.dataset.anim) return;
      const next = play ? img.dataset.anim : img.dataset.still;
      if (next && img.getAttribute('src') !== next) img.setAttribute('src', next);
    };
    document.addEventListener('pointerover', (event) => {
      const host = decoHost(event.target);
      if (host) playDeco(host, true);
    });
    document.addEventListener('pointerout', (event) => {
      const host = decoHost(event.target);
      if (!host) return;
      if (event.relatedTarget && host.contains(event.relatedTarget)) return;
      playDeco(host, false);
    });
    $('search-input').addEventListener('input', (event) => {
      S.search = event.target.value.trim().toLowerCase();
      renderMessages();
    });

    $('messages').addEventListener('click', (event) => {
      const more = event.target.closest('#load-more');
      if (more && S.oldestId) {
        send({ type: 'loadMessages', channelId: S.selectedChannel, before: S.oldestId });
        return;
      }
      const link = event.target.closest('a[data-link]');
      if (link) { event.preventDefault(); openLink(link.dataset.link); return; }
      const file = event.target.closest('[data-url]');
      if (file) { openLink(file.dataset.url); return; }
      const user = event.target.closest('[data-user]');
      if (user && user.dataset.user) openPopout(user.dataset.user, event.clientX, event.clientY);
    });
    $('messages').addEventListener('error', (event) => {
      const img = event.target;
      if (img.tagName === 'IMG' && img.dataset.fallback) {
        if (img.classList.contains('emoji')) {
          img.replaceWith(document.createTextNode(img.dataset.fallback));
          return;
        }
        const box = document.createElement('div');
        box.className = 'sticker-fallback';
        box.textContent = img.dataset.fallback;
        img.replaceWith(box);
      }
    }, true);
    $('messages').addEventListener('load', (event) => {
      if (event.target.tagName === 'IMG' && S.stickBottom) {
        const el = $('messages');
        el.scrollTop = el.scrollHeight;
      }
    }, true);
    $('messages').addEventListener('scroll', (event) => {
      const el = event.target;
      S.stickBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
    });

    $('composer-input').addEventListener('input', autosize);
    $('composer-input').addEventListener('keydown', (event) => {
      if (event.key === 'Enter' && !event.shiftKey) {
        event.preventDefault();
        sendComposer();
      }
    });
    $('composer').addEventListener('submit', (event) => event.preventDefault());
    $('attach-btn').addEventListener('click', () => {
      if (!S.selectedChannel) return;
      send({ type: 'uploadFile', channelId: S.selectedChannel, caption: $('composer-input').value.trim() });
    });

    // Seletor de emoji, GIF e figurinha.
    $('emoji-btn').addEventListener('click', () => openPicker('emoji'));
    $('gif-btn').addEventListener('click', () => openPicker('gif'));
    $('sticker-btn').addEventListener('click', () => openPicker('sticker'));
    $('picker-close').addEventListener('click', closePicker);
    $('picker').querySelector('.picker-tabs').addEventListener('click', (event) => {
      const tab = event.target.closest('[data-picker-tab]');
      if (!tab) return;
      S.picker.tab = tab.dataset.pickerTab;
      S.picker.query = '';
      $('picker-search').value = '';
      ensurePickerData(S.picker.tab);
      renderPicker();
      $('picker-search').focus();
    });
    let pickerSearchTimer = null;
    $('picker-search').addEventListener('input', (event) => {
      S.picker.query = event.target.value;
      clearTimeout(pickerSearchTimer);
      if (S.picker.tab !== 'gif') { renderPickerBody(); return; }
      const query = S.picker.query.trim();
      // Marca como "em andamento" já na digitação para mostrar "Buscando…".
      if (query) S.gifInFlight.add(query);
      renderPickerBody();
      if (!query) return;
      pickerSearchTimer = setTimeout(() => {
        const settled = S.picker.query.trim();
        if (!settled || S.picker.tab !== 'gif') return;
        if (S.gifSearch[settled]) {
          S.gifInFlight.delete(settled);
          renderPickerBody();
          return;
        }
        send({ type: 'searchGifs', query: settled });
        renderPickerBody();
      }, 350);
    });
    $('picker-body').addEventListener('click', (event) => {
      const char = event.target.closest('[data-emoji-char]');
      if (char) { insertComposerText(char.dataset.emojiChar); return; }
      const custom = event.target.closest('[data-emoji-name]');
      if (custom) {
        const name = custom.dataset.emojiName;
        const id = custom.dataset.emojiId;
        const animated = custom.dataset.emojiAnimated === '1';
        insertComposerText(id ? `<${animated ? 'a' : ''}:${name}:${id}>` : `:${name}:`);
        return;
      }
      const gif = event.target.closest('[data-gif-index]');
      if (gif) {
        const item = pickerGifs[Number(gif.dataset.gifIndex)];
        if (!item || !S.selectedChannel) return;
        send({ type: 'sendGif', channelId: S.selectedChannel, gifUrl: String(item.url || item.src || '') });
        closePicker();
        return;
      }
      const sticker = event.target.closest('[data-sticker-id]');
      if (sticker) {
        if (!S.selectedChannel) return;
        send({ type: 'sendSticker', channelId: S.selectedChannel, stickerId: sticker.dataset.stickerId });
        closePicker();
      }
    });
    $('picker-body').addEventListener('error', (event) => {
      const img = event.target;
      if (img.tagName !== 'IMG' || !img.dataset.fallback) return;
      const span = document.createElement('span');
      span.className = 'picker-fallback';
      span.textContent = img.dataset.fallback;
      img.replaceWith(span);
    }, true);
    document.addEventListener('pointerdown', (event) => {
      if (!S.picker.open) return;
      if (event.target.closest('#picker') || event.target.closest('.composer-actions')) return;
      closePicker();
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && S.picker.open) closePicker();
    });

    $('members').addEventListener('click', (event) => {
      const row = event.target.closest('[data-user]');
      if (row) openPopout(row.dataset.user, event.clientX, event.clientY);
    });
    $('members').addEventListener('contextmenu', (event) => {
      const row = event.target.closest('[data-user]');
      if (!row) return;
      event.preventDefault();
      openUserMenu(row.dataset.user, S.selectedGuild, event.clientX, event.clientY);
    });
    $('me-card').addEventListener('contextmenu', (event) => {
      if (!S.me) return;
      event.preventDefault();
      openUserMenu(S.me.id, S.selectedGuild, event.clientX, event.clientY);
    });
    $('messages').addEventListener('contextmenu', (event) => {
      const user = event.target.closest('[data-user]');
      if (!user || !user.dataset.user) return;
      event.preventDefault();
      openUserMenu(user.dataset.user, S.selectedGuild, event.clientX, event.clientY);
    });

    $('popout-layer').addEventListener('click', (event) => {
      if (event.target === $('popout-layer')) { closePopout(); return; }
      const action = event.target.closest('[data-action]');
      if (!action) return;
      const kind = action.dataset.action;
      if (kind === 'bio-toggle') {
        if (S.profile) {
          S.profile.bioOpen = !S.profile.bioOpen;
          renderProfile();
        }
        return;
      }
      if (kind === 'avatar') send({ type: 'updateAvatar' });
      if (kind === 'banner') send({ type: 'updateBanner' });
      if (kind === 'save-name') send({ type: 'updateName', name: $('bot-name').value });
      if (kind === 'dm') {
        send({ type: 'openDm', recipientId: action.dataset.user });
        closePopout();
      }
    });

    $('settings-close').innerHTML = ICON.close;
    $('settings-layer').addEventListener('click', (event) => {
      if (event.target === $('settings-layer')) { closeSettings(); return; }
      const option = event.target.closest('.opt');
      if (!option || !S.devices) return;
      const kind = option.dataset.kind;
      const index = Number(option.dataset.index);
      const list = kind === 'input' ? S.devices.inputs : S.devices.outputs;
      const name = index >= 0 ? list[index] : null;
      send({ type: 'pickDevice', kind, name });
    });
    $('settings-close').addEventListener('click', closeSettings);

    $('sidebar-header').addEventListener('click', () => {
      if (!currentGuild()) return;
      if (!accessOf()) {
        toast('Verificando as permissões do bot neste servidor…');
        return;
      }
      if (adminTabs().length) openGuildSettings();
      else toast('O bot não tem permissão para configurar este servidor.', true);
    });
    $('gs-close').innerHTML = ICON.close;
    $('gs-close').addEventListener('click', closeGuildSettings);
    $('guild-settings-layer').addEventListener('click', (event) => {
      if (event.target === $('guild-settings-layer')) closeGuildSettings();
    });
    $('gs-nav').addEventListener('click', (event) => {
      const tab = event.target.closest('[data-gs-tab]');
      if (tab) setGsTab(tab.dataset.gsTab);
    });
    $('gs-content').addEventListener('click', (event) => {
      const button = event.target.closest('[data-gs-act]');
      if (button) handleGsAction(button);
    });
    $('gs-content').addEventListener('input', (event) => {
      if (event.target.id !== 'gs-member-filter') return;
      S.gs.memberFilter = event.target.value;
      refreshMemberList();
    });

    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        if (S.profile) closePopout();
        if (S.settingsOpen) closeSettings();
        if (S.gs.open) closeGuildSettings();
        if (!$('image-layer').classList.contains('hidden')) closeImageEditor();
        if (!$('folder-layer').classList.contains('hidden')) closeFolderSettings();
        closeCtxMenu();
      }
    });
    document.addEventListener('contextmenu', (event) => {
      if (!event.target.closest('input, textarea')) event.preventDefault();
    });
  }

  bindEvents();
  renderAll();

  // ------------------------------------------------------------------
  // Modo de demonstração (apenas fora do aplicativo; dados fictícios)
  // ------------------------------------------------------------------
  const Demo = (function () {
    const ME = { id: '900000000000000001', username: 'botdemo', globalName: 'Bot Demo', avatar: null, banner: null, bot: true };
    const GUILD = { id: '800000000000000001', name: 'Servidor de Exemplo', icon: null };
    const GUILD2 = { id: '800000000000000002', name: 'Estúdio Pixel', icon: null };
    const CHANNELS = [
      { id: '700000000000000001', name: 'INFORMAÇÕES', type: 4, parentId: null, position: 0 },
      { id: '700000000000000002', name: 'avisos', type: 5, parentId: '700000000000000001', position: 0 },
      { id: '700000000000000003', name: 'regras', type: 0, parentId: '700000000000000001', position: 1 },
      { id: '700000000000000004', name: 'geral', type: 0, parentId: null, position: 0 },
      { id: '700000000000000005', name: 'ideias', type: 0, parentId: null, position: 1 },
      { id: '700000000000000006', name: 'TEXTO EXTRA', type: 4, parentId: null, position: 1 },
      { id: '700000000000000007', name: 'Sala de voz', type: 2, parentId: '700000000000000008', position: 0 },
      { id: '700000000000000009', name: 'Jogos', type: 2, parentId: '700000000000000008', position: 1 },
      { id: '700000000000000008', name: 'VOZ', type: 4, parentId: null, position: 2 },
    ];
    const ROLES = [
      { id: '800000000000000001', name: '@everyone', color: 0, position: 0, managed: false, hoist: false },
      { id: '600000000000000001', name: 'Moderação', color: 0x57f287, position: 3, managed: false, hoist: true },
      { id: '600000000000000002', name: 'Artistas', color: 0xeb459e, position: 2, managed: false, hoist: true },
    ];
    const MEMBERS = [
      ['900000000000000001', 'Bot Demo', [], 'online'],
      ['100000000000000001', 'Ana Lima', ['600000000000000001'], 'online'],
      ['100000000000000002', 'Bruno Costa', ['600000000000000002'], 'idle'],
      ['100000000000000003', 'Carla Souza', ['600000000000000002'], 'online'],
      ['100000000000000004', 'Diego Alves', [], 'online'],
      ['100000000000000005', 'Elisa Rocha', [], 'dnd'],
      ['100000000000000006', 'Fábio Mota', [], 'offline'],
      ['100000000000000007', 'Gabi Nunes', [], 'offline'],
      ['100000000000000008', 'Hugo Dias', ['600000000000000001'], 'offline'],
    ];
    const names = (id) => { const m = MEMBERS.find((x) => x[0] === id); return m ? m[1] : 'Usuário'; };
    const author = (id) => ({ id, username: names(id).toLowerCase().replace(/\s/g, ''), globalName: names(id), avatar: null, bot: false });
    const img = 'data:image/svg+xml;utf8,' + encodeURIComponent(
      '<svg xmlns="http://www.w3.org/2000/svg" width="480" height="270"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff9a5a"/><stop offset="1" stop-color="#3b2f6b"/></linearGradient></defs><rect width="480" height="270" fill="url(#g)"/><circle cx="380" cy="80" r="46" fill="#ffd166" opacity=".9"/><path d="M0 220 L120 130 L220 200 L330 120 L480 230 L480 270 L0 270Z" fill="#1e1f22" opacity=".7"/><text x="24" y="50" font-family="Arial" font-size="26" fill="#fff">Captura de exemplo</text></svg>');
    const now = Date.now();
    const at = (minutesAgo) => new Date(now - minutesAgo * 60000).toISOString();
    const MESSAGES = [
      { id: '500000000000000001', channelId: '700000000000000004', guildId: GUILD.id, content: 'Bom dia, pessoal! Quem vai na call hoje à noite?', timestamp: at(260), author: author('100000000000000001'), attachments: [] },
      { id: '500000000000000002', channelId: '700000000000000004', guildId: GUILD.id, content: 'Eu vou! Só preciso terminar uma coisa antes.', timestamp: at(258), author: author('100000000000000002'), attachments: [] },
      { id: '500000000000000003', channelId: '700000000000000004', guildId: GUILD.id, content: 'Bora. Vou fazer **pizza** pra quem chegar primeiro, combinado? Lembrem de olhar o canal de #avisos.', timestamp: at(250), author: author('100000000000000003'), attachments: [] },
      { id: '500000000000000004', channelId: '700000000000000004', guildId: GUILD.id, content: 'Segue a captura do projeto que estou testando:', timestamp: at(240), author: author('100000000000000004'), attachments: [{ id: '1', filename: 'captura.png', url: img, contentType: 'image/png', size: 2048 }] },
      { id: '500000000000000005', channelId: '700000000000000004', guildId: GUILD.id, content: 'Ficou ótimo! O link é https://exemplo.com/projeto', timestamp: at(238), author: author('100000000000000005'), attachments: [] },
      { id: '500000000000000006', channelId: '700000000000000004', guildId: GUILD.id, content: '```\nfn main() {\n    println!("olá");\n}\n```', timestamp: at(60), author: author('100000000000000001'), attachments: [] },
      { id: '500000000000000007', channelId: '700000000000000004', guildId: GUILD.id, content: 'Marcando o <@100000000000000002> pra ver se ele topa.', timestamp: at(30), author: author('100000000000000003'), attachments: [] },
      { id: '500000000000000008', channelId: '700000000000000004', guildId: GUILD.id, content: 'Topo sim! Já estou com o microfone pronto.', timestamp: at(29), author: author('100000000000000002'), attachments: [] },
      { id: '500000000000000009', channelId: '700000000000000004', guildId: GUILD.id, content: 'Planilha de roteiro: `roteiro-final.pdf`', timestamp: at(4), author: author('100000000000000004'), attachments: [{ id: '2', filename: 'roteiro-final.pdf', url: 'https://exemplo.com/roteiro-final.pdf', contentType: 'application/pdf', size: 482000 }] },
      { id: '500000000000000010', channelId: '700000000000000004', guildId: GUILD.id, content: 'Estou no servidor agora. Até mais tarde!', timestamp: at(1), author: author('100000000000000005'), attachments: [] },
    ];
    const WEBHOOK_AUTHOR = { id: '950000000000000001', username: 'Lorita', globalName: 'Lorita', avatar: null, bot: true };
    const JOIN = { id: '500000000000000011', channelId: '700000000000000004', guildId: GUILD.id, type: 7, flags: 0, content: '', timestamp: at(45), author: author('100000000000000008'), attachments: [], embeds: [], stickerItems: [], components: [] };
    const WELCOME = { id: '500000000000000012', channelId: '700000000000000004', guildId: GUILD.id, type: 0, flags: 0, webhookId: '960000000000000001', content: '', timestamp: at(44), author: WEBHOOK_AUTHOR, attachments: [], stickerItems: [], components: [
      { type: 1, components: [{ type: 2, style: 5, label: 'Ver regras', url: 'https://exemplo.com/regras' }, { type: 2, style: 1, label: 'Apresentar-se' }] },
    ], embeds: [
      { type: 'rich', title: 'Bem-vindo(a) ao servidor!', description: 'Olá, <@100000000000000008>! Leia as **regras** e apresente-se em #geral.', color: 0x5865f2, thumbnail: { url: 'https://exemplo.com/logo.png' }, fields: [{ name: 'Membros', value: '142', inline: true }, { name: 'Canal de voz', value: 'Sala de voz', inline: true }], footer: { text: 'Mensagem automática' }, timestamp: at(44) },
    ] };
    const GIF_MSG = { id: '500000000000000013', channelId: '700000000000000004', guildId: GUILD.id, type: 0, flags: 0, content: 'https://tenor.com/view/exemplo', timestamp: at(20), author: author('100000000000000003'), attachments: [], stickerItems: [{ id: '880000000000000001', name: 'Joinha', format_type: 4 }], components: [], embeds: [
      { type: 'image', url: 'https://tenor.com/view/exemplo', image: { url: img } },
    ] };
    const VOICE_MSG = { id: '500000000000000014', channelId: '700000000000000004', guildId: GUILD.id, type: 0, flags: 8192, content: '', timestamp: at(15), author: author('100000000000000002'), embeds: [], stickerItems: [], components: [], attachments: [{ id: '3', filename: 'voice-message.ogg', url: 'https://exemplo.com/voice.ogg', contentType: 'audio/ogg', size: 22000, durationSecs: 12.4, waveform: 'AAAAAAAAAAAAAAAAAAAAAAAAAAACAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0+P0BBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWltcXV5fYGFiY2RlZmdoaWprbG1ub3BxcnN0dXZ3eHl6e3x9fn+AgYKDhIWGh4iJiouMjY6PkJGSk5SVlpeYmZqbnJ2en6ChoqOkpaanqKmqq6ytrq+wsbKztLW2t7i5uru8vb6/wMHCw8TFxsfIycrLzM3Oz9DR0tPU1dbX2Nna29zd3t/g4eLj5OXm5+jp6uvs7e7v8PHy8/T19vf4+fr7/P3+/w==' }] };
    const VIDEO_MSG = { id: '500000000000000015', channelId: '700000000000000004', guildId: GUILD.id, type: 0, flags: 0, content: 'Gravei um clipe rápido', timestamp: at(12), author: author('100000000000000005'), embeds: [], stickerItems: [], components: [], attachments: [{ id: '4', filename: 'clipe.mp4', url: 'https://exemplo.com/clipe.mp4', contentType: 'video/mp4', size: 5400000 }] };
    MESSAGES.splice(5, 0, JOIN, WELCOME, GIF_MSG, VOICE_MSG, VIDEO_MSG);
    const DMS = [
      { id: '400000000000000001', type: 1, name: null, lastMessageId: null, recipients: [{ id: '100000000000000002', username: 'bruno', globalName: 'Bruno Costa', avatar: null, bot: false }] },
      { id: '400000000000000002', type: 1, name: null, lastMessageId: null, recipients: [{ id: '100000000000000003', username: 'carla', globalName: 'Carla Souza', avatar: null, bot: false }] },
    ];
    const DM_MESSAGES = [
      { id: '600100000000000001', channelId: '400000000000000001', guildId: null, content: 'Oi! Você consegue me mandar o arquivo de novo?', timestamp: at(90), author: author('100000000000000002'), attachments: [] },
    ];
    const DEMO_VOICE = [
      ['100000000000000001', '700000000000000007'],
      ['100000000000000003', '700000000000000007'],
    ];
    const svgBox = (label, c1, c2, w, h) => 'data:image/svg+xml;utf8,' + encodeURIComponent(
      `<svg xmlns='http://www.w3.org/2000/svg' width='${w}' height='${h}'>` +
      `<defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'>` +
      `<stop offset='0' stop-color='${c1}'/><stop offset='1' stop-color='${c2}'/></linearGradient></defs>` +
      `<rect width='${w}' height='${h}' fill='url(#g)'/>` +
      `<text x='${w / 2}' y='${h / 2}' text-anchor='middle' font-family='Arial' font-size='22' fill='#fff'>${label}</text></svg>`);
    const DEMO_GIFS = [
      { url: 'https://tenor.com/view/gato-dancando-1', src: svgBox('Gato dancando', '#ff9a5a', '#3b2f6b', 320, 200), width: 320, height: 200 },
      { url: 'https://tenor.com/view/festa-confete-2', src: svgBox('Festa!', '#5865f2', '#eb459e', 320, 180), width: 320, height: 180 },
      { url: 'https://tenor.com/view/oi-telefonema-3', src: svgBox('Oi!', '#23a559', '#06d6a0', 280, 200), width: 280, height: 200 },
      { url: 'https://tenor.com/view/perfeito-estrela-4', src: svgBox('Perfeito', '#f0b232', '#f23f43', 320, 210), width: 320, height: 210 },
      { url: 'https://tenor.com/view/boa-noite-lua-5', src: svgBox('Boa noite', '#404249', '#111214', 300, 190), width: 300, height: 190 },
    ];
    const DEMO_EMOJIS = [
      { id: '900000000000000001', name: 'botcord', animated: false, demoSrc: svgBox('B', '#5865f2', '#4752c4', 96, 96) },
      { id: '900000000000000002', name: 'risada', animated: true, demoSrc: svgBox('XD', '#f0b232', '#f23f43', 96, 96) },
      { id: '900000000000000003', name: 'afogo', animated: false, demoSrc: svgBox('?', '#06d6a0', '#118ab2', 96, 96) },
    ];
    const DEMO_GUILD_STICKERS = [
      { id: '880000000000000021', name: 'Servidor', format_type: 1, demoSrc: svgBox('Servidor', '#5865f2', '#3b2f6b', 160, 160) },
      { id: '880000000000000022', name: 'Olha so', format_type: 1, demoSrc: svgBox('Olha', '#23a559', '#06d6a0', 160, 160) },
    ];
    const DEMO_STICKER_PACKS = [
      { id: '700000000000000001', name: 'Pacote de teste', stickers: [
        { id: '880000000000000031', name: 'Joinha', format_type: 1, demoSrc: svgBox('+1', '#23a559', '#232428', 160, 160) },
        { id: '880000000000000032', name: 'Boa noite', format_type: 1, demoSrc: svgBox('Zzz', '#404249', '#111214', 160, 160) },
        { id: '880000000000000033', name: 'Vamos la', format_type: 4, demoSrc: svgBox('Go!', '#eb459e', '#5865f2', 160, 160) },
      ] },
    ];

    const DEMO_CATEGORIES = [
      { name: 'Games', slug: 'games' },
      { name: 'Memes', slug: 'memes' },
      { name: 'Reactions', slug: 'reactions' },
      { name: 'Sound Effects', slug: 'sound%20effects' },
      { name: 'Anime & Manga', slug: 'anime%20&%20manga' },
      { name: 'Viral', slug: 'viral' },
    ];
    const DEMO_SOUNDS = [
      { name: 'Risada maluca', url: 'https://www.myinstants.com/media/sounds/risada.mp3' },
      { name: 'Bom dia hadouken', url: 'https://www.myinstants.com/media/sounds/bom-dia-hadouken.mp3' },
      { name: 'Foguete 12x1', url: 'https://www.myinstants.com/media/sounds/foguete.mp3' },
      { name: 'Vine boom', url: 'https://www.myinstants.com/media/sounds/vine-boom.mp3' },
      { name: 'Vai com Deus', url: 'https://www.myinstants.com/media/sounds/vai-com-deus.mp3' },
      { name: 'Meteoro na sua casa', url: 'https://www.myinstants.com/media/sounds/meteoro.mp3' },
    ];

    function emit(event, delay) {
      setTimeout(() => onBackend(event), delay || 20);
    }

    function membersPayload(guildId) {
      const members = MEMBERS.map(([userId, name, roles]) => ({ userId, name, avatar: null, roles, bot: userId === ME.id, status: '' }));
      const presences = MEMBERS.map(([userId, , , status]) => [userId, status]);
      return { guildId, members, presences };
    }

    function handle(message) {
      switch (message.type) {
        case 'ready':
          break;
        case 'connect':
          emit({ kind: 'connected', data: ME });
          // A placa do próprio bot, para conferir o visual do cartão no painel.
          emit({ kind: 'cosmeticsLoaded', data: {
            userId: ME.id,
            avatarDecorationData: null,
            collectibles: { nameplate: { asset: 'nameplates/x/', label: 'Placa do Bot', palette: 'bubble_gum' } },
            profileEffect: null,
            profileEffectProduct: null,
            profileFrameProduct: null,
          }}, 30);
          emit({ kind: 'gatewayPhase', data: 'connecting' }, 40);
          emit({ kind: 'guildUpsert', data: GUILD }, 80);
          emit({ kind: 'guildUpsert', data: GUILD2 }, 90);
          emit({ kind: 'gatewayPhase', data: { online: { messageContent: !new URLSearchParams(window.location.search).get('nocontent') } } }, 120);
          emit({ kind: 'dmsLoaded', data: DMS }, 140);
          emit({ kind: 'customStatusChanged', data: { guildId: GUILD.id, userId: '100000000000000001', text: 'ouvindo o silêncio e planejando a próxima call' } }, 150);
          emit({ kind: 'customStatusChanged', data: { guildId: GUILD.id, userId: '100000000000000003', text: '🍕 pizza em breve' } }, 160);
          if (new URLSearchParams(window.location.search).get('voice')) {
            emit({ kind: 'voiceStatus', data: { channelId: '700000000000000007', connected: true, text: 'Voz conectada' } }, 200);
            DEMO_VOICE.forEach(([userId, channelId], i) => emit({ kind: 'voiceStateChanged', data: { userId, channelId, name: names(userId) } }, 210 + i * 5));
          }
          break;
        case 'loadChannels':
          emit({ kind: 'channelsLoaded', data: CHANNELS });
          break;
        case 'loadRoles':
          emit({ kind: 'rolesLoaded', data: { guildId: message.guildId, roles: ROLES } });
          emit({ kind: 'membersChunk', data: membersPayload(message.guildId) }, 40);
          break;
        case 'fetchCosmetics': {
          const svgUri = (svg) => 'data:image/svg+xml;utf8,' + encodeURIComponent(svg);
          const ring = svgUri("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'><defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'><stop offset='0' stop-color='#ffd166'/><stop offset='1' stop-color='#ef476f'/></linearGradient></defs><circle cx='50' cy='50' r='46' fill='none' stroke='url(%23g)' stroke-width='6'/><circle cx='16' cy='16' r='5' fill='#ffd166'/><circle cx='84' cy='16' r='5' fill='#ef476f'/><circle cx='16' cy='84' r='5' fill='#06d6a0'/><circle cx='84' cy='84' r='5' fill='#118ab2'/></svg>");
          const sparkle = svgUri("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 340 600'><circle cx='90' cy='90' r='46' fill='#ffd166' opacity='.22'/><circle cx='250' cy='140' r='34' fill='#ef476f' opacity='.2'/><circle cx='70' cy='330' r='26' fill='#06d6a0' opacity='.2'/><circle cx='270' cy='420' r='40' fill='#118ab2' opacity='.18'/><path d='M170 40l6 18 18 6-18 6-6 18-6-18-18-6 18-6z' fill='#ffd166' opacity='.8'/><path d='M290 250l5 14 14 5-14 5-5 14-5-14-14-5 14-5z' fill='#ef476f' opacity='.7'/></svg>");
          for (const id of message.userIds || []) {
            if (id === '100000000000000001') {
              emit({ kind: 'cosmeticsLoaded', data: {
                userId: id,
                avatarDecorationData: null,
                collectibles: {
                  nameplate: { asset: 'nameplates/x/', label: 'Placa da Ana', palette: 'bubble_gum' },
                  avatar_frame: { sku_id: 'demo', layers: [{ id: 'demo', order: 'front', src: ring }] },
                },
                profileEffect: { id: 'demo' },
                profileEffectProduct: { items: [{ type: 1, staticFrameSrc: sparkle, effects: [{ src: sparkle, position: 'center', zIndex: 1 }] }] },
                profileFrameProduct: { items: [{ type: 3, layers: [{ id: 'demo', order: 'front', src: ring }] }] },
              }});
            } else if (id === '100000000000000002') {
              emit({ kind: 'cosmeticsLoaded', data: {
                userId: id,
                avatarDecorationData: null,
                collectibles: { nameplate: { asset: 'nameplates/x/', label: 'Placa do Bruno', palette: 'sky' } },
                profileEffect: null,
                profileEffectProduct: null,
                profileFrameProduct: null,
              }});
            }
          }
          break;
        }
        case 'loadMessages': {
          const list = message.channelId.startsWith('4') ? DM_MESSAGES : MESSAGES;
          if (message.before) emit({ kind: 'olderMessagesLoaded', data: [] });
          else emit({ kind: 'messagesLoaded', data: list.filter((m) => m.channelId === message.channelId) });
          break;
        }
        case 'loadDms':
          emit({ kind: 'dmsLoaded', data: DMS });
          break;
        case 'fetchProfile': {
          const member = MEMBERS.find((m) => m[0] === message.userId);
          emit({ kind: 'profileLoaded', data: { user: { id: message.userId, username: member ? member[1].toLowerCase().replace(/\s/g, '') : 'usuario', globalName: member ? member[1] : null, avatar: null, banner: null, bot: false } } });
          if (message.userId === '100000000000000001') {
            emit({ kind: 'profileDetailsLoaded', data: { userId: message.userId, details: {
              bio: 'Somos poeira de estrelas com a habilidade repentina de questionar o próprio universo.\n\nA vida não é um quebra-cabeça para ser resolvido, mas um mistério para ser vivido.',
              pronouns: 'ela/dela',
              mutualGuilds: [{ id: GUILD.id }, { id: GUILD2.id }],
            } } });
          }
          break;
        }
        case 'loadAccess': {
          const params = new URLSearchParams(window.location.search);
          const full = !params.get('noadmin');
          const access = {
            administrator: full, manageGuild: full, manageChannels: true, manageRoles: full,
            manageNicknames: full, kickMembers: full, banMembers: full, moderateMembers: full,
          };
          emit({ kind: 'guildAccess', data: { guildId: message.guildId, access } });
          break;
        }
        case 'admin':
          if (message.action.action === 'loadBans') {
            emit({ kind: 'guildBans', data: { guildId: message.guildId, bans: [{ userId: '100000000000000009', name: 'Spammer', reason: 'Spam de links' }] } });
          } else {
            emit({ kind: 'adminDone', data: { guildId: message.guildId, message: '(demo) Ação simulada: ' + message.action.action } });
          }
          break;
        case 'pickGuildIcon':
          emit({ kind: 'adminDone', data: { guildId: message.guildId, message: '(demo) Ícone do servidor trocado' } });
          break;
        case 'openDm':
          emit({ kind: 'dmOpened', data: DMS[0] });
          break;
        case 'joinVoice':
          emit({ kind: 'voiceStatus', data: { channelId: message.channelId, connected: false, text: 'Entrando no canal de voz…' } });
          emit({ kind: 'voiceStatus', data: { channelId: message.channelId, connected: true, text: 'Voz conectada' } }, 300);
          break;
        case 'leaveVoice':
          emit({ kind: 'voiceStatus', data: { channelId: null, connected: false, text: 'Saiu do canal de voz' } });
          break;
        case 'openSettings':
          emit({ kind: 'devices', data: { inputs: ['Microfone (USB Audio)', 'Headset (Bluetooth)'], outputs: ['Alto-falantes (Realtek)', 'Headset (USB)'], input: 'Microfone (USB Audio)', output: null } });
          break;
        case 'pickDevice':
          emit({ kind: 'deviceSaved', data: { kind: message.kind, name: message.name } });
          break;
        case 'sendMessage': {
          const sent = { id: String(Date.now()), channelId: message.channelId, guildId: GUILD.id, content: message.content, timestamp: new Date().toISOString(), author: { id: ME.id, username: ME.username, globalName: ME.globalName, avatar: null, bot: true }, attachments: [] };
          emit({ kind: 'messageSent', data: sent });
          break;
        }
        case 'loadGuildEmojis':
          emit({ kind: 'guildEmojisLoaded', data: { guildId: message.guildId, emojis: DEMO_EMOJIS } });
          break;
        case 'trendingGifs':
          emit({ kind: 'gifsLoaded', data: { query: null, gifs: DEMO_GIFS } });
          break;
        case 'searchGifs': {
          const gifQuery = String(message.query || '').toLowerCase();
          const hits = DEMO_GIFS.filter((gif) => gif.url.includes(gifQuery));
          emit({ kind: 'gifsLoaded', data: { query: message.query, gifs: hits } });
          break;
        }
        case 'loadStickerPacks':
          emit({ kind: 'stickerPacksLoaded', data: DEMO_STICKER_PACKS });
          break;
        case 'loadGuildStickers':
          emit({ kind: 'guildStickersLoaded', data: { guildId: message.guildId, stickers: DEMO_GUILD_STICKERS } });
          break;
        case 'sendGif': {
          const gif = DEMO_GIFS.find((item) => item.url === message.gifUrl) || DEMO_GIFS[0];
          emit({ kind: 'messageSent', data: { id: String(Date.now()), channelId: message.channelId, guildId: GUILD.id, content: message.gifUrl, timestamp: new Date().toISOString(), author: { id: ME.id, username: ME.username, globalName: ME.globalName, avatar: null, bot: true }, attachments: [], embeds: [{ type: 'image', url: gif.url, image: { url: gif.src } }] } });
          break;
        }
        case 'sendSticker': {
          const allStickers = [...DEMO_GUILD_STICKERS, ...DEMO_STICKER_PACKS.flatMap((pack) => pack.stickers)];
          const sticker = allStickers.find((item) => item.id === message.stickerId) || allStickers[0];
          emit({ kind: 'messageSent', data: { id: String(Date.now()), channelId: message.channelId, guildId: GUILD.id, content: '', timestamp: new Date().toISOString(), author: { id: ME.id, username: ME.username, globalName: ME.globalName, avatar: null, bot: true }, attachments: [], embeds: [], stickerItems: [{ id: sticker.id, name: sticker.name, format_type: sticker.format_type }] } });
          break;
        }
        case 'loadSoundboard':
          emit({ kind: 'soundboardCategories', data: DEMO_CATEGORIES });
          break;
        case 'loadSounds':
          emit({ kind: 'soundsLoaded', data: { source: message.category, sounds: DEMO_SOUNDS } });
          break;
        case 'searchSounds': {
          const term = String(message.query || '').toLowerCase();
          const found = DEMO_SOUNDS.filter((sound) => sound.name.toLowerCase().includes(term));
          emit({ kind: 'soundsLoaded', data: { source: `Busca: ${message.query}`, sounds: found } });
          break;
        }
        case 'playSound':
          emit({ kind: 'soundQueued', data: { name: message.name, seconds: 1.4 } });
          break;
        default:
          break;
      }
    }

    function start() {
      const params = new URLSearchParams(window.location.search);
      if (params.get('login') === '1') return;
      send({ type: 'connect', token: 'demo', remember: false });
    }

    return { handle, start };
  })();

  // Só depois de Demo existir: avisa o Rust que a página está pronta, ou roda a demonstração.
  if (hasIpc) {
    send({ type: 'ready' });
  } else if (window.location.search.indexOf('demo') >= 0) {
    Demo.start();
  }
})();
