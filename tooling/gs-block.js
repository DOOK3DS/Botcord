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

