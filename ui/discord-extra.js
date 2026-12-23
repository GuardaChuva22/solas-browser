'use strict';
/* ═══════════════════════════ Solas — Discord Extra (Perfis Nitro, Menus, Moderação, Configurações & Inbox) ═══════════════════════════
 * Módulo acoplado a DiscordUI via init(ctx). Mantém o código limpo e modular:
 *  - Stage 1: Mini Perfil flutuante ancorado (gradiente Nitro theme_colors, banner, moldura, badges, Rich Presence, nota, DM rápida)
 *  - Stage 2: Perfil Completo Modal (clicando na foto do mini perfil · Sobre mim, Servidores em comum, Amigos em comum)
 *  - Menus contextuais completos (usuário, servidor, pasta, canal/categoria, DM, mensagem) + Moderação real
 *  - Configurações Completas do Discord em 2 colunas com botão ESC
 *  - Caixa de Entrada (Menções + Não lidas com bulkAck)
 */

window.DiscordExtra = (() => {
  let ctx = null;
  let miniProfEl = null;
  let miniProfState = null; // { uid, guildId, anchor }
  let fullProfState = null; // { uid, guildId, tab, mutualFriends }
  let settingsEl = null;
  let settingsTab = 'account';
  let inboxEl = null;
  let inboxTab = 'mentions';
  let inboxMentions = null;
  let bansModalState = null; // { guildId, listEl }
  let inviteModalState = null; // { outEl }
  let pendingQuickDm = null; // { uid, content }

  /* ── Permissões Discord (BigInt u64) ── */
  const PERM = {
    KICK: 1n << 1n,
    BAN: 1n << 2n,
    ADMIN: 1n << 3n,
    MANAGE_CH: 1n << 4n,
    MANAGE_GUILD: 1n << 5n,
    MANAGE_MSG: 1n << 13n,
    MUTE_VOICE: 1n << 22n,
    DEAF_VOICE: 1n << 23n,
    MOVE_VOICE: 1n << 24n,
    CHANGE_NICK: 1n << 26n,
    MANAGE_NICKS: 1n << 27n,
    MANAGE_ROLES: 1n << 28n,
    TIMEOUT: 1n << 40n,
  };

  /* ── Ícones extras para menus e configurações (Lucide) ── */
  const XI = {
    user: ICONS.user,
    userPlus: ICONS.userPlus,
    userMinus: ICONS.userMinus,
    ban: ICONS.ban,
    clock: ICONS.clock,
    shield: ICONS.shield,
    bell: ICONS.bell,
    bellOff: ICONS.bellOff,
    inbox: ICONS.inbox,
    check: ICONS.check,
    more: ICONS.ellipsis,
    tag: ICONS.tag,
    thread: ICONS.messagesSquare,
    palette: ICONS.palette,
    keyboard: ICONS.keyboard,
    cpu: ICONS.cpu,
    image: ICONS.image,
    info: ICONS.info,
    sparkle: ICONS.sparkles,
    mic: ICONS.mic,
    headset: ICONS.headphones,
    gif: ICONS.imagePlay,
    hangup: ICONS.phoneOff,
  };

  const PUBLIC_FLAG_BADGES = [
    [1 << 0, 'Funcionário do Discord', '5e74e9b61934fc1f67c65515d1f7e60d'],
    [1 << 1, 'Dono de Servidor Parceiro', '3f9748e53446a137a052f3454e2de41e'],
    [1 << 2, 'Eventos do HypeSquad', 'bf01d1073931f921909045f3a39fd264'],
    [1 << 3, 'Caçador de Bugs Nível 1', '2717692c7dca7289b35297368a940dd0'],
    [1 << 6, 'HypeSquad Bravery', '8a88d63823d8a71cd5e390baa45efa02'],
    [1 << 7, 'HypeSquad Brilliance', '011940fd013da3f7fb926e4a1cd2e618'],
    [1 << 8, 'HypeSquad Balance', '3aa41de486fa12454c3761e8e223442e'],
    [1 << 9, 'Apoiador Inicial', '7060786766c9c840eb3019e725d2b358'],
    [1 << 14, 'Caçador de Bugs Nível 2', '848f79194d4be5ff5f81505cbd0ce1e6'],
    [1 << 17, 'Desenvolvedor Inicial Verificado', '6df5892e0f35b051f8b61eace34f4967'],
    [1 << 18, 'Ex-aluno de Moderação', 'fee1624003e2fee35cb398e125dc479b'],
    [1 << 22, 'Desenvolvedor Ativo', '6bdc42827a38498929a4920da12695d9'],
  ];

  const ACCENT_PRESETS = ['#5865f2', '#eb459e', '#57f287', '#fee75c', '#ed4245', '#1abc9c', '#e67e22', '#9b59b6', '#2b2d31'];

  function init(bridge) {
    ctx = bridge;
    // Fecha mini perfil ou inbox ao clicar fora
    document.addEventListener('mousedown', (e) => {
      if (miniProfEl && !miniProfEl.contains(e.target) && !e.target.closest('#layers')) {
        closeMiniProfile();
      }
      if (inboxEl && !inboxEl.contains(e.target) && !e.target.closest('[data-dc-inbox-btn]') && !e.target.closest('#layers')) {
        closeInbox();
      }
    });
  }

  /* ───────────────────────────── helpers ───────────────────────────── */
  function hasPerm(guild, bit) {
    if (!guild) return false;
    if (ctx.DC.me && guild.owner_id === ctx.DC.me.id) return true;
    try {
      const p = BigInt(guild.my_perms || '0');
      return (p & PERM.ADMIN) !== 0n || (p & bit) !== 0n;
    } catch { return false; }
  }

  function normalizeSingleKey(e) {
    const code = e.code || '';
    if (/^Key([A-Z])$/.test(code)) return code.slice(3);
    if (/^Digit([0-9])$/.test(code)) return code.slice(5);
    if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
    if (/^Numpad([0-9]|Add|Subtract|Multiply|Divide)$/.test(code)) return code;
    const direct = {
      Space: 'Space', Tab: 'Tab', Enter: 'Enter', Backspace: 'Backspace',
      Insert: 'Insert', Delete: 'Delete', Home: 'Home', End: 'End',
      PageUp: 'PageUp', PageDown: 'PageDown',
      ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right',
      CapsLock: 'CapsLock', Pause: 'Pause', ScrollLock: 'ScrollLock',
      Backquote: 'Backquote', Minus: 'Minus', Equal: 'Equal',
      BracketLeft: 'BracketLeft', BracketRight: 'BracketRight', Backslash: 'Backslash',
      Semicolon: 'Semicolon', Quote: 'Quote', Comma: 'Comma', Period: 'Period', Slash: 'Slash',
      ControlLeft: 'Ctrl', ControlRight: 'Ctrl', AltLeft: 'Alt', AltRight: 'Alt',
      ShiftLeft: 'Shift', ShiftRight: 'Shift',
    };
    return direct[code] || null;
  }

  function formatKeyCombo(e) {
    // Ignora pressionar apenas um modificador isolado enquanto espera a tecla principal
    if (['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) return null;
    const k = normalizeSingleKey(e);
    if (!k) return null;
    const parts = [];
    if (e.ctrlKey) parts.push('Ctrl');
    if (e.altKey) parts.push('Alt');
    if (e.shiftKey) parts.push('Shift');
    if (e.metaKey) parts.push('Win');
    parts.push(k);
    return parts.join('+');
  }

  function intToHex(n) {
    if (n == null || isNaN(Number(n))) return '';
    return '#' + (Number(n) >>> 0).toString(16).padStart(6, '0').slice(-6);
  }

  function snowflakeDate(id) {
    if (!id || !/^\d+$/.test(String(id))) return null;
    try {
      const ms = Number((BigInt(id) >> 22n) + 1420070400000n);
      const d = new Date(ms);
      return isNaN(d) ? null : d;
    } catch { return null; }
  }

  function fmtDateShort(d) {
    if (!d) return '';
    const dt = d instanceof Date ? d : new Date(d);
    if (isNaN(dt)) return '';
    return dt.toLocaleDateString('pt-BR', { day: 'numeric', month: 'short', year: 'numeric' });
  }

  function fmtElapsed(startMs) {
    if (!startMs) return '';
    const sec = Math.max(0, Math.floor((Date.now() - startMs) / 1000));
    const h = Math.floor(sec / 3600);
    const m = Math.floor((sec % 3600) / 60);
    const s = sec % 60;
    const pad = (x) => (x < 10 ? '0' : '') + x;
    return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
  }

  function resolveAssetUrl(appId, raw) {
    if (!raw) return '';
    if (raw.startsWith('mp:external/')) return `https://media.discordapp.net/${raw.slice(3)}`;
    if (raw.startsWith('spotify:')) return `https://i.scdn.co/image/${raw.slice(8)}`;
    if (/^https?:\/\//i.test(raw)) return raw;
    if (appId) return `https://cdn.discordapp.com/app-assets/${appId}/${raw}.png`;
    return '';
  }

  function profileBannerUrl(uid, guildId, hash, isGuild, forcePng = false) {
    if (!uid || !hash) return '';
    // IMPORTANTE: Discord CDN só aceita potências de 2 em ?size= (512, 1024)! 480 dá HTTP 400!
    const ext = hash.startsWith('a_') ? 'gif' : (forcePng ? 'png' : 'webp');
    if (isGuild && guildId) {
      return `https://cdn.discordapp.com/guilds/${guildId}/users/${uid}/banners/${hash}.${ext}?size=1024`;
    }
    return `https://cdn.discordapp.com/banners/${uid}/${hash}.${ext}?size=1024`;
  }

  function makeBannerImg(uid, guildId, hash, isGuild) {
    if (!uid || !hash) return null;
    const url = profileBannerUrl(uid, guildId, hash, isGuild, false);
    const img = h('img.dc-banner-img', { src: url, alt: '', decoding: 'async', draggable: 'false' });
    img.onerror = () => {
      if (!img.dataset.triedPng) {
        img.dataset.triedPng = '1';
        img.src = profileBannerUrl(uid, guildId, hash, isGuild, true);
      } else if (isGuild && !img.dataset.triedGlobal) {
        img.dataset.triedGlobal = '1';
        img.src = profileBannerUrl(uid, null, hash, false, true);
      } else {
        img.remove();
      }
    };
    return img;
  }

  function buildProfileEffectImgs(extra) {
    const layers = extra?.profile_effect_layers;
    if (!Array.isArray(layers) || !layers.length) return [];
    return layers.map((l) => {
      const img = h('img.dc-prof-effect', { src: l.src, alt: '', loading: 'lazy', decoding: 'async', draggable: 'false' });
      img.onerror = () => img.remove();
      return img;
    });
  }

  function profileAvatarUrl(user, guildId, memberAvatar, size = 128) {
    if (guildId && memberAvatar && user?.id) {
      const ext = memberAvatar.startsWith('a_') ? 'gif' : 'webp';
      return `https://cdn.discordapp.com/guilds/${guildId}/users/${user.id}/avatars/${memberAvatar}.${ext}?size=${size}`;
    }
    return ctx.avatarUrl(user, size);
  }

  function buildBadges(user, extra) {
    const out = [];
    const seen = new Set();
    if (extra?.badges?.length) {
      for (const b of extra.badges) {
        if (!b.icon || seen.has(b.id || b.icon)) continue;
        seen.add(b.id || b.icon);
        out.push({ icon: b.icon, desc: b.description || b.id || '' });
      }
    } else if (user?.public_flags) {
      const f = Number(user.public_flags) || 0;
      for (const [bit, desc, icon] of PUBLIC_FLAG_BADGES) {
        if ((f & bit) && !seen.has(icon)) {
          seen.add(icon);
          out.push({ icon, desc });
        }
      }
      if (user.premium_type > 0 && !seen.has('nitro')) {
        out.push({ icon: '2ba85e8026a8614b640c2837bcdfe21b', desc: 'Assinante Nitro' });
      }
    }
    return out;
  }

  function buildClanTag(clan) {
    if (!clan || !clan.tag) return null;
    const imgUrl = clan.guild_id && clan.badge
      ? `https://cdn.discordapp.com/clan-badges/${clan.guild_id}/${clan.badge}.png?size=32`
      : '';
    return h('span.dc-clan-tag', { title: `Tag de clã: ${clan.tag}` },
      imgUrl ? h('img', { src: imgUrl, alt: '', loading: 'lazy', onerror: (e) => e.target.remove() }) : null,
      clan.tag);
  }

  function buildRichActivityCard(pres) {
    if (!pres || !pres.activities?.length) return null;
    const a = pres.activities.find((x) => x.type !== 4);
    if (!a || !a.name) return null;
    const verbs = { 0: 'Jogando', 1: 'Transmitindo', 2: 'Ouvindo', 3: 'Assistindo', 5: 'Competindo em' };
    const lgUrl = resolveAssetUrl(a.application_id, a.assets?.large_image);
    const smUrl = resolveAssetUrl(a.application_id, a.assets?.small_image);
    const elapsed = a.timestamps?.start ? `${fmtElapsed(a.timestamps.start)} decorrido` : '';
    return h('div.dc-act-card', null,
      h('div.dc-act-k', null, `${verbs[a.type] || 'Em atividade'}${a.type === 2 && a.name === 'Spotify' ? ' Spotify' : ''}`),
      h('div.dc-act-row', null,
        lgUrl ? h('div.dc-act-art', null,
          h('img.lg', { src: lgUrl, alt: '', title: a.assets?.large_text || a.name, onerror: (e) => e.target.parentElement.remove() }),
          smUrl ? h('img.sm', { src: smUrl, alt: '', title: a.assets?.small_text || '', onerror: (e) => e.target.remove() }) : null) : null,
        h('div.dc-act-info', null,
          h('b', null, a.type === 2 && a.details ? a.details : a.name),
          a.type === 2 && a.state ? h('span', null, `por ${a.state}`) : (a.details ? h('span', null, a.details) : null),
          a.type !== 2 && a.state ? h('span', null, a.state) : null,
          elapsed ? h('span', { style: 'color:var(--dc-green);font-variant-numeric:tabular-nums' }, elapsed) : null)));
  }

  function customStatusOf(uid, pres) {
    if (ctx.DC.me && uid === ctx.DC.me.id && ctx.DC.me.custom_status) {
      const cs = ctx.DC.me.custom_status;
      if (cs.text || cs.emoji_name) return { text: cs.text || '', emoji_id: cs.emoji_id, emoji_name: cs.emoji_name };
    }
    const c = pres?.activities?.find((a) => a.type === 4);
    if (c && (c.state || c.emoji?.name)) {
      return { text: c.state || '', emoji_id: c.emoji?.id, emoji_name: c.emoji?.name, animated: c.emoji?.animated };
    }
    return null;
  }

  function applyProfileTheme(el, extra, user) {
    const tc = extra?.theme_colors;
    if (Array.isArray(tc) && tc.length >= 2) {
      el.classList.add('themed');
      el.style.setProperty('--pc1', intToHex(tc[0]));
      el.style.setProperty('--pc2', intToHex(tc[1]));
    } else {
      el.classList.remove('themed');
      const ac = extra?.accent_color ?? user?.accent_color;
      if (ac != null) {
        const hex = intToHex(ac);
        el.style.setProperty('--pc1', hex);
        el.style.setProperty('--pc2', hex);
      } else {
        el.style.removeProperty('--pc1');
        el.style.removeProperty('--pc2');
      }
    }
  }

  function buildProfileAvatar(user, guildId, member, status, sizePx, clickFn = null) {
    const wrap = h('span.dc-av-wrap', { style: `width:100%;height:100%` });
    const name = ctx.displayName(user, member);
    const fb = () => h('span.dc-av-fb', { style: `--c:${letterColor(name)};font-size:${Math.round(sizePx * 0.36)}px` }, (name[0] || '?').toUpperCase());
    const url = profileAvatarUrl(user, guildId, member?.avatar, sizePx > 80 ? 256 : 128);
    if (url) {
      const img = h('img.dc-av', { src: url, alt: '', draggable: 'false' });
      img.onerror = () => {
        const fallbackGlobal = ctx.avatarUrl(user, 128);
        if (fallbackGlobal && img.src !== fallbackGlobal) { img.src = fallbackGlobal; return; }
        img.replaceWith(fb());
      };
      wrap.append(img);
    } else wrap.append(fb());
    if (user?.avatar_decoration && settings.dcShowDecos !== false) {
      const deco = h('img.dc-av-deco', {
        src: `https://cdn.discordapp.com/avatar-decoration-presets/${user.avatar_decoration}.png?size=256&passthrough=true`,
        alt: '',
      });
      deco.onerror = () => deco.remove();
      wrap.append(deco);
    }
    if (status) wrap.append(h('span.dc-st.' + status, user?.id ? { dataset: { stUid: user.id } } : null));
    if (clickFn) {
      wrap.append(h('span.dc-mp-av-hover', null, 'Ver perfil'));
    }
    return wrap;
  }

  /* ═══════════════════════════ STAGE 1: MINI PERFIL ANCORADO ═══════════════════════════ */
  function closeMiniProfile() {
    if (!miniProfEl) return;
    miniProfEl.remove();
    miniProfEl = null;
    miniProfState = null;
    Overlay.sync({ focusPage: false });
  }

  function positionMiniProfile(el, anchor) {
    const W = innerWidth, H = innerHeight;
    const r = el.getBoundingClientRect();
    const mw = r.width || 312, mh = Math.min(r.height || 380, H - 20);
    let x = (W - mw) / 2, y = (H - mh) / 2;
    if (anchor && anchor.nodeType === 1) {
      const a = anchor.getBoundingClientRect();
      // Se couber à direita (ex.: avatar de mensagem), abre à direita; senão abre à esquerda (ex.: lista de membros)
      const drawerRect = ctx.getDrawerEl()?.getBoundingClientRect();
      const maxRight = ctx.isDocked() && drawerRect ? Math.min(W - 10, drawerRect.right + 16) : W - 10;
      if (a.right + 10 + mw <= maxRight) x = a.right + 10;
      else if (a.left - 10 - mw >= 8) x = a.left - 10 - mw;
      else x = clamp(a.right + 8, 8, W - mw - 8);
      y = clamp(a.top - 12, 10, H - mh - 10);
    } else if (anchor && typeof anchor.x === 'number') {
      x = anchor.x + 12 + mw <= W - 8 ? anchor.x + 12 : Math.max(8, anchor.x - mw - 12);
      y = clamp(anchor.y - 20, 10, H - mh - 10);
    }
    el.style.left = Math.round(clamp(x, 8, W - mw - 8)) + 'px';
    el.style.top = Math.round(clamp(y, 8, H - mh - 8)) + 'px';
  }

  function openMiniProfile(uid, guildId = null, anchor = null) {
    if (!uid) return;
    // Toggle se clicar de novo no mesmo usuário
    if (miniProfState && miniProfState.uid === uid && miniProfState.guildId === guildId) {
      closeMiniProfile();
      return;
    }
    closeMiniProfile();
    closeInbox();

    const el = h('div.dc-mini-prof', { dataset: { uid } });
    miniProfEl = el;
    miniProfState = { uid, guildId, anchor };

    const cacheKey = `${uid}:${guildId || ''}`;
    const cached = ctx.DC.profileCache.get(cacheKey) || null;

    paintMiniProfile(el, uid, guildId, cached);
    document.body.append(el);
    positionMiniProfile(el, anchor);
    Overlay.sync({ focusPage: false });
    Sound.play('open');

    // Busca perfil enriquecido (Nitro theme_colors, banner, badges, bio, conexões, cargos) em segundo plano
    ctx.dcSend('fetchProfile', { userId: uid, guildId });
  }

  function paintMiniProfile(el, uid, guildId, extra) {
    const DC = ctx.DC;
    const baseUser = DC.users.get(uid) || { id: uid, username: 'Carregando…' };
    const user = extra?.user ? Object.assign({}, baseUser, extra.user) : baseUser;
    const pres = ctx.userPresence(uid);
    const g = guildId ? DC.guildMap.get(guildId) : null;
    const cachedMem = g ? DC.guildMembers.get(g.id)?.get(uid) : null;
    const mem = extra?.guild_member || cachedMem;
    const isMe = DC.me && user.id === DC.me.id;
    const rel = DC.relationships.get(uid);

    applyProfileTheme(el, extra, user);

    const bHash = extra?.banner || mem?.banner || user.banner;
    const bIsGuild = !!(extra?.banner_is_guild || (mem?.banner && bHash === mem.banner));
    const accentHex = intToHex(extra?.accent_color ?? user.accent_color);
    const bannerStyle = !bHash && accentHex && !extra?.theme_colors ? `background:${accentHex}` : '';
    const bannerImg = makeBannerImg(user.id, guildId, bHash, bIsGuild);

    // Botões no canto superior direito do banner
    const topActs = [];
    if (!isMe) {
      if (!rel || rel.type === 0) {
        topActs.push(h('button.dc-mp-act', {
          title: 'Adicionar amigo',
          onclick: (e) => {
            e.stopPropagation();
            ctx.dcSend('addFriend', { username: user.username });
            Sound.play('click');
          },
        }, svg(XI.userPlus)));
      } else if (rel.type === 3) {
        topActs.push(h('button.dc-mp-act', {
          title: 'Aceitar pedido de amizade',
          style: 'background:var(--dc-green)',
          onclick: (e) => {
            e.stopPropagation();
            ctx.dcSend('acceptFriend', { userId: user.id });
            Sound.play('star');
          },
        }, svg(XI.check)));
      }
      topActs.push(h('button.dc-mp-act', {
        title: 'Mais ações e moderação',
        onclick: (e) => {
          e.stopPropagation();
          const r = e.currentTarget.getBoundingClientRect();
          userContextMenu(user, g, { x: r.left, y: r.bottom + 6 });
        },
      }, svg(XI.more)));
    } else {
      topActs.push(h('button.dc-mp-act', {
        title: 'Editar perfil',
        onclick: (e) => { e.stopPropagation(); closeMiniProfile(); openSettingsOverlay('profiles'); },
      }, svg(ctx.DI.edit)));
    }

    // Balão de status personalizado
    const cs = customStatusOf(uid, pres);
    let bubbleEl = null;
    if (cs) {
      bubbleEl = h('div.dc-mp-bubble', { title: cs.text },
        cs.emoji_id
          ? h('img', { src: `https://cdn.discordapp.com/emojis/${cs.emoji_id}.${cs.animated ? 'gif' : 'webp'}?size=32`, style: 'width:14px;height:14px;vertical-align:-2px;margin-right:4px' })
          : (cs.emoji_name ? cs.emoji_name + ' ' : ''),
        cs.text);
    }

    const badges = buildBadges(user, extra);
    const pronouns = extra?.pronouns || user.pronouns || '';
    const bio = extra?.bio ?? user.bio ?? '';

    // Cargos do servidor
    const roleIds = mem?.roles || [];
    const roles = g ? roleIds.map((id) => g.roles?.[id]).filter(Boolean).sort((a, b) => (b.position || 0) - (a.position || 0)) : [];
    const canManageRoles = g && hasPerm(g, PERM.MANAGE_ROLES);

    // Timeout ativo?
    const timeoutUntil = mem?.communication_disabled_until && new Date(mem.communication_disabled_until) > new Date()
      ? new Date(mem.communication_disabled_until) : null;

    // Nota pessoal
    const curNote = DC.notes.get(uid) || '';
    const noteTa = h('textarea.dc-note-in', {
      rows: 1,
      placeholder: 'Clique para adicionar uma nota…',
      value: curNote,
    }, curNote);
    const saveNote = () => {
      const val = noteTa.value.trim();
      if (val === (DC.notes.get(uid) || '')) return;
      if (val) DC.notes.set(uid, val); else DC.notes.delete(uid);
      ctx.dcSend('setNote', { userId: uid, note: val });
      toast('Nota salva');
    };
    noteTa.addEventListener('blur', saveNote);
    noteTa.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); noteTa.blur(); }
    });

    // Input de mensagem rápida (DM direta)
    let dmInput = null;
    if (!isMe && (!rel || rel.type !== 2)) {
      dmInput = h('input.dc-mp-dm-in', {
        placeholder: `Conversar com @${ctx.displayName(user, mem)}`,
        autocomplete: 'off',
      });
      dmInput.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && dmInput.value.trim()) {
          e.preventDefault();
          sendQuickDm(user.id, dmInput.value.trim());
          closeMiniProfile();
        }
      });
    }

    const avBox = h('div.dc-mp-av', {
      title: 'Clique para abrir o perfil completo',
      onclick: (e) => {
        e.stopPropagation();
        closeMiniProfile();
        openFullProfile(user.id, guildId);
      },
    }, buildProfileAvatar(user, guildId, mem, pres.status || 'offline', 76, true));

    const bodyKids = [
      h('div.dc-mp-name', null,
        h('span', null, ctx.displayName(user, mem)),
        user.bot ? h('span.dc-bot-tag', null, 'APP') : null,
        settings.dcShowClan !== false ? buildClanTag(user.clan) : null),
      h('div.dc-mp-sub', null,
        h('span', null, `@${user.username}`),
        pronouns ? h('span', { style: 'opacity:.7' }, `· ${pronouns}`) : null,
        extra?.profile_effect ? h('span', { style: 'color:#c9a6ff;font-size:10.5px;display:inline-flex;align-items:center;gap:2px' }, svg(XI.sparkle), 'Efeito Nitro') : null),
      badges.length ? h('div.dc-badges', null, badges.map((b) =>
        h('span.dc-badge-ico', { title: b.desc },
          h('img', { src: `https://cdn.discordapp.com/badge-icons/${b.icon}.png`, alt: b.desc, loading: 'lazy', onerror: (e) => e.target.parentElement.remove() })))) : null,
      timeoutUntil ? h('div', { style: 'margin-top:8px;padding:5px 8px;border-radius:7px;background:rgba(242,63,67,.16);border:1px solid rgba(242,63,67,.35);color:#ff9497;font-size:11.5px;display:flex;align-items:center;gap:6px' },
        svg(XI.clock), `De castigo até ${timeoutUntil.toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' })}`) : null,
      buildRichActivityCard(pres),
      bio ? h('div.dc-prof-sec', null, h('h4', null, 'Sobre mim'), h('div', { style: 'max-height:84px;overflow:hidden', html: ctx.renderMarkdownHtml(bio, g) })) : null,
      (roles.length || canManageRoles) ? h('div.dc-prof-sec', null,
        h('h4', null, roles.length ? `Cargos (${roles.length})` : 'Cargos'),
        h('div.dc-roles', null,
          ...roles.slice(0, 14).map((r) =>
            h('span.dc-role-pill', { style: r.color ? `--rc:${intToHex(r.color)}` : null }, h('i'), r.name)),
          canManageRoles ? h('button.dc-role-pill', {
            style: 'cursor:pointer;font-weight:700;padding:2px 8px',
            title: 'Gerenciar cargos',
            onclick: () => { closeMiniProfile(); openManageRolesModal(g, user, roleIds); },
          }, '+') : null)) : null,
      h('div.dc-prof-sec', null, h('h4', null, 'Nota'), noteTa),
      dmInput,
    ];

    const shell = h('div.dc-prof-shell', null,
      ...buildProfileEffectImgs(extra),
      h('div.dc-mp-banner', { style: bannerStyle },
        bannerImg,
        topActs.length ? h('div.dc-mp-topacts', null, ...topActs) : null),
      h('div.dc-mp-head', null, avBox, bubbleEl),
      h('div.dc-mp-body', null, ...bodyKids));

    el.replaceChildren(shell);
  }

  function sendQuickDm(uid, content) {
    const existing = ctx.DC.dms.find((d) => d.type === 1 && (d.recipient_ids || []).includes(uid));
    if (existing) {
      const nonce = String(Date.now()) + String(Math.floor(Math.random() * 1000));
      ctx.dcSend('sendMessage', { channelId: existing.id, content, nonce });
      ctx.selectChannel(existing.id);
      toast('Mensagem enviada!');
      Sound.play('tick');
    } else {
      pendingQuickDm = { uid, content };
      ctx.dcSend('openDm', { userId: uid });
    }
  }

  /* ═══════════════════════════ STAGE 2: PERFIL COMPLETO MODAL ═══════════════════════════ */
  function openFullProfile(uid, guildId = null) {
    if (!uid) return;
    closeMiniProfile();
    const cacheKey = `${uid}:${guildId || ''}`;
    const cached = ctx.DC.profileCache.get(cacheKey) || null;
    const card = h('div.dc-full-prof', { dataset: { fullProfileUid: uid } });
    fullProfState = { uid, guildId, tab: 'about', mutualFriends: null, card };
    paintFullProfile(cached);
    ctx.openModal(card);
    ctx.dcSend('fetchProfile', { userId: uid, guildId });
    if (!ctx.DC.me || uid !== ctx.DC.me.id) {
      ctx.dcSend('fetchMutualFriends', { userId: uid });
    }
  }

  function paintFullProfile(extra = null) {
    if (!fullProfState || !fullProfState.card) return;
    const { uid, guildId, tab, card } = fullProfState;
    const DC = ctx.DC;
    const baseUser = DC.users.get(uid) || { id: uid, username: 'Carregando…' };
    const user = extra?.user ? Object.assign({}, baseUser, extra.user) : baseUser;
    const pres = ctx.userPresence(uid);
    const g = guildId ? DC.guildMap.get(guildId) : null;
    const cachedMem = g ? DC.guildMembers.get(g.id)?.get(uid) : null;
    const mem = extra?.guild_member || cachedMem;
    const isMe = DC.me && user.id === DC.me.id;
    const rel = DC.relationships.get(uid);

    applyProfileTheme(card, extra, user);

    const bHash = extra?.banner || mem?.banner || user.banner;
    const bIsGuild = !!(extra?.banner_is_guild || (mem?.banner && bHash === mem.banner));
    const accentHex = intToHex(extra?.accent_color ?? user.accent_color);
    const bannerStyle = !bHash && accentHex && !extra?.theme_colors ? `background:${accentHex}` : '';
    const bannerImg = makeBannerImg(user.id, guildId, bHash, bIsGuild);

    // Botões de ação principais no cabeçalho do perfil completo
    const acts = [];
    if (isMe) {
      acts.push(h('button.btn.primary.sm', {
        onclick: () => { ctx.closeModal(); openSettingsOverlay('profiles'); },
      }, svg(ctx.DI.edit), 'Editar perfil'));
    } else {
      acts.push(h('button.btn.primary.sm', {
        onclick: () => { ctx.closeModal(); ctx.openDmWithUser(user.id); },
      }, 'Enviar mensagem'));
      if (!rel || rel.type === 0) {
        acts.push(h('button.btn.sm', {
          onclick: () => { ctx.dcSend('addFriend', { username: user.username }); Sound.play('click'); },
        }, svg(XI.userPlus), 'Adicionar'));
      } else if (rel.type === 1) {
        acts.push(h('button.btn.sm', {
          title: 'Remover amigo',
          onclick: () => { ctx.dcSend('removeRelationship', { userId: user.id }); Sound.play('click'); },
        }, svg(XI.userMinus), 'Amigos'));
      } else if (rel.type === 3) {
        acts.push(h('button.btn.sm', {
          style: 'background:var(--dc-green);color:#fff;border-color:transparent',
          onclick: () => { ctx.dcSend('acceptFriend', { userId: user.id }); Sound.play('star'); },
        }, 'Aceitar amigo'));
      } else if (rel.type === 2) {
        acts.push(h('button.btn.sm', {
          onclick: () => { ctx.dcSend('removeRelationship', { userId: user.id }); Sound.play('click'); },
        }, 'Desbloquear'));
      }
      acts.push(h('button.dc-hbtn', {
        title: 'Mais opções / Moderação',
        onclick: (e) => {
          const r = e.currentTarget.getBoundingClientRect();
          userContextMenu(user, g, { x: r.left, y: r.bottom + 6 });
        },
      }, svg(XI.more)));
    }

    const badges = buildBadges(user, extra);
    const pronouns = extra?.pronouns || user.pronouns || '';
    const bio = extra?.bio ?? user.bio ?? '';
    const createdAt = snowflakeDate(user.id);
    const joinedAt = mem?.joined_at ? new Date(mem.joined_at) : null;
    const roleIds = mem?.roles || [];
    const roles = g ? roleIds.map((id) => g.roles?.[id]).filter(Boolean).sort((a, b) => (b.position || 0) - (a.position || 0)) : [];

    const mutGuilds = extra?.mutual_guilds || [];
    const mutFriendsCount = fullProfState.mutualFriends ? fullProfState.mutualFriends.length : (extra?.mutual_friends_count || 0);

    // Conteúdo da aba ativa
    const tabBody = h('div.dc-fp-body');
    if (tab === 'about') {
      const curNote = DC.notes.get(uid) || '';
      const noteTa = h('textarea.dc-note-in', { rows: 2, placeholder: 'Adicionar nota sobre este usuário…', value: curNote }, curNote);
      noteTa.addEventListener('blur', () => {
        const val = noteTa.value.trim();
        if (val === (DC.notes.get(uid) || '')) return;
        if (val) DC.notes.set(uid, val); else DC.notes.delete(uid);
        ctx.dcSend('setNote', { userId: uid, note: val });
        toast('Nota salva');
      });

      tabBody.append(...[
        bio ? h('div.dc-prof-sec', { style: 'margin-top:0;padding-top:0;border-top:0' },
          h('h4', null, 'Sobre mim'),
          h('div', { html: ctx.renderMarkdownHtml(bio, g) })) : null,
        buildRichActivityCard(pres),
        h('div.dc-prof-sec', { style: !bio ? 'margin-top:0;padding-top:0;border-top:0' : null },
          h('h4', null, 'Membro desde'),
          h('div', { style: 'display:flex;gap:18px;flex-wrap:wrap;font-size:12.5px' },
            createdAt ? h('span', null, h('b', null, 'Discord: '), fmtDateShort(createdAt)) : null,
            joinedAt && g ? h('span', null, h('b', null, `${g.name}: `), fmtDateShort(joinedAt)) : null,
            extra?.premium_since ? h('span', null, h('b', null, 'Nitro: '), fmtDateShort(extra.premium_since)) : null)),
        roles.length ? h('div.dc-prof-sec', null,
          h('h4', null, `Cargos em ${g.name} (${roles.length})`),
          h('div.dc-roles', null, roles.map((r) =>
            h('span.dc-role-pill', { style: r.color ? `--rc:${intToHex(r.color)}` : null }, h('i'), r.name)))) : null,
        extra?.connected_accounts?.length ? h('div.dc-prof-sec', null,
          h('h4', null, 'Conexões'),
          h('div.dc-conn-grid', null, extra.connected_accounts.map((c) =>
            h('div.dc-conn-chip', null,
              h('b', { title: c.name }, c.name),
              c.verified ? h('span', { title: 'Verificado', style: 'color:var(--dc-green)' }, '✓') : null,
              h('small', null, c.type))))) : null,
        h('div.dc-prof-sec', null, h('h4', null, 'Nota pessoal'), noteTa),
      ].filter(Boolean));
    } else if (tab === 'guilds') {
      if (!mutGuilds.length) {
        tabBody.append(h('div', { style: 'padding:24px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Nenhum servidor em comum encontrado.'));
      } else {
        for (const mg of mutGuilds) {
          const guildObj = DC.guildMap.get(mg.id);
          if (!guildObj) continue;
          const ic = ctx.guildIconUrl(guildObj, 64);
          tabBody.append(
            h('div.dc-mutual-row', {
              onclick: () => { ctx.closeModal(); ctx.selectGuild(guildObj.id); },
            },
              ic ? h('img', { src: ic, alt: '' }) : h('span.dc-av-fb', { style: `--c:${letterColor(guildObj.name)}` }, guildObj.name[0]?.toUpperCase() || '?'),
              h('div', { style: 'min-width:0;flex:1' },
                h('div', { style: 'font-weight:600;font-size:13px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap' }, guildObj.name),
                mg.nick ? h('div', { style: 'font-size:11.5px;color:var(--dc-text3)' }, `Apelido: ${mg.nick}`) : null)));
        }
      }
    } else if (tab === 'friends') {
      const mfs = fullProfState.mutualFriends;
      if (!mfs) {
        tabBody.append(h('div', { style: 'padding:24px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Carregando amigos em comum…'));
      } else if (!mfs.length) {
        tabBody.append(h('div', { style: 'padding:24px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Nenhum amigo em comum.'));
      } else {
        for (const f of mfs) {
          const fp = ctx.userPresence(f.id);
          tabBody.append(
            h('div.dc-mutual-row', {
              onclick: () => openFullProfile(f.id, guildId),
            },
              ctx.avatarEl(f, { status: fp.status }),
              h('div', { style: 'min-width:0;flex:1' },
                h('div', { style: 'font-weight:600;font-size:13px' }, ctx.displayName(f)),
                h('div', { style: 'font-size:11.5px;color:var(--dc-text3)' }, `@${f.username}`))));
        }
      }
    }

    const tabsBar = h('div.dc-fp-tabs', null,
      h('button.dc-fp-tab' + (tab === 'about' ? '.on' : ''), {
        onclick: () => { fullProfState.tab = 'about'; Sound.play('tick'); paintFullProfile(extra); },
      }, 'Sobre mim'),
      !isMe ? h('button.dc-fp-tab' + (tab === 'guilds' ? '.on' : ''), {
        onclick: () => { fullProfState.tab = 'guilds'; Sound.play('tick'); paintFullProfile(extra); },
      }, `Servidores em comum (${mutGuilds.length})`) : null,
      !isMe ? h('button.dc-fp-tab' + (tab === 'friends' ? '.on' : ''), {
        onclick: () => { fullProfState.tab = 'friends'; Sound.play('tick'); paintFullProfile(extra); },
      }, `Amigos em comum (${mutFriendsCount})`) : null);

    const shell = h('div.dc-prof-shell', null,
      ...buildProfileEffectImgs(extra),
      h('div.dc-fp-banner', { style: bannerStyle },
        bannerImg,
        h('div.dc-mp-topacts', null,
          h('button.dc-mp-act', { title: 'Fechar (Esc)', onclick: () => ctx.closeModal() }, svg(ctx.DI.x)))),
      h('div.dc-fp-head', null,
        h('div.dc-fp-av', null, buildProfileAvatar(user, guildId, mem, pres.status || 'offline', 96, false)),
        h('div.dc-fp-actions', null, ...acts)),
      h('div', { style: 'padding:10px 20px 4px' },
        h('div.dc-mp-name', { style: 'font-size:20px' },
          h('span', null, ctx.displayName(user, mem)),
          user.bot ? h('span.dc-bot-tag', null, 'APP') : null,
          settings.dcShowClan !== false ? buildClanTag(user.clan) : null),
        h('div.dc-mp-sub', null,
          h('span', null, `@${user.username}`),
          pronouns ? h('span', { style: 'opacity:.7' }, `· ${pronouns}`) : null),
        badges.length ? h('div.dc-badges', null, badges.map((b) =>
          h('span.dc-badge-ico', { title: b.desc },
            h('img', { src: `https://cdn.discordapp.com/badge-icons/${b.icon}.png`, alt: b.desc, loading: 'lazy', onerror: (e) => e.target.parentElement.remove() })))) : null),
      tabsBar,
      tabBody);

    card.replaceChildren(shell);
  }

  /* ═══════════════════════════ MENUS CONTEXTUAIS COMPLETOS ═══════════════════════════ */

  function userContextMenu(user, guild, at, voiceState = null) {
    if (typeof menu !== 'function' || !user?.id) return;
    const DC = ctx.DC;
    if (guild && !voiceState) {
      voiceState = (DC.voiceStates.get(guild.id) || []).find((v) => v.user_id === user.id) || null;
    }
    const isMe = DC.me && user.id === DC.me.id;
    const rel = DC.relationships.get(user.id);
    const isOwner = guild && guild.owner_id === user.id;
    const cachedMem = guild ? DC.guildMembers.get(guild.id)?.get(user.id) : null;
    const canNick = guild && ((isMe && hasPerm(guild, PERM.CHANGE_NICK)) || (!isMe && !isOwner && hasPerm(guild, PERM.MANAGE_NICKS)));
    const canRoles = guild && hasPerm(guild, PERM.MANAGE_ROLES);
    const canTimeout = guild && !isMe && !isOwner && hasPerm(guild, PERM.TIMEOUT);
    const canKick = guild && !isMe && !isOwner && hasPerm(guild, PERM.KICK);
    const canBan = guild && !isMe && !isOwner && hasPerm(guild, PERM.BAN);
    const canVoiceMute = guild && voiceState && !isMe && hasPerm(guild, PERM.MUTE_VOICE);
    const canVoiceDeaf = guild && voiceState && !isMe && hasPerm(guild, PERM.DEAF_VOICE);
    const canVoiceMove = guild && voiceState && !isMe && hasPerm(guild, PERM.MOVE_VOICE);

    const items = [
      { label: 'Perfil completo', icon: XI.user, run: () => openFullProfile(user.id, guild?.id || null) },
      ctx.refs().textarea && {
        label: 'Mencionar',
        icon: ctx.DI.at,
        run: () => {
          const ta = ctx.refs().textarea;
          if (!ta) return;
          ta.value += (ta.value && !ta.value.endsWith(' ') ? ' ' : '') + `<@${user.id}> `;
          ta.focus();
          ta.dispatchEvent(new Event('input'));
        },
      },
      !isMe && { label: 'Enviar mensagem', icon: ctx.DI.send, run: () => { closeMiniProfile(); ctx.openDmWithUser(user.id); } },
      !isMe && { label: 'Adicionar/editar nota', icon: ctx.DI.edit, run: () => openNoteModal(user) },
    ];

    if (canNick || canRoles) {
      items.push('-');
      if (canNick) {
        items.push({
          label: isMe ? 'Editar apelido no servidor' : 'Alterar apelido do membro',
          icon: ctx.DI.edit,
          run: () => openNicknameModal(guild, user, isMe, isMe ? (DC.myGuildNicks.get(guild.id) || '') : (cachedMem?.nick || '')),
        });
      }
      if (canRoles) {
        items.push({
          label: 'Gerenciar cargos…',
          icon: XI.tag,
          run: () => openManageRolesModal(guild, user, cachedMem?.roles || []),
        });
      }
    }

    if (!isMe) {
      const curVol = Math.round((DC.voice?.userVolumes?.get(user.id) ?? 1) * 100);
      const isLocMuted = !!(DC.voice?.mutedUsers?.has(user.id));
      const volPct = h('span', { style: 'font-size:11px;font-weight:700;color:var(--dc-text2);min-width:36px;text-align:right' }, `${curVol}%`);
      const volIn = h('input', {
        type: 'range', min: 0, max: 200, step: 2, value: curVol,
        style: 'width:100%;accent-color:var(--dc-accent);cursor:pointer;margin-top:4px',
      });
      volIn.addEventListener('input', (e) => {
        e.stopPropagation();
        const v = Number(volIn.value);
        volPct.textContent = `${v}%`;
        if (DC.voice?.userVolumes) DC.voice.userVolumes.set(user.id, v / 100);
        ctx.dcSend('setUserAudio', { userId: user.id, volume: v / 100 });
      });
      const volRow = h('div', {
        style: 'padding:6px 10px 4px',
        onclick: (e) => e.stopPropagation(),
        onmousedown: (e) => e.stopPropagation(),
      },
        h('div', { style: 'display:flex;align-items:center;justify-content:space-between;font-size:11.5px;color:var(--dc-text2)' },
          h('span', null, 'Volume do usuário'), volPct),
        volIn);
      items.push('-');
      items.push({ el: volRow });
      items.push({
        label: isLocMuted ? 'Reativar áudio (local)' : 'Silenciar para mim (local)',
        icon: isLocMuted ? XI.mic : ctx.DI.micoff,
        run: () => {
          const next = !isLocMuted;
          if (DC.voice?.mutedUsers) {
            if (next) DC.voice.mutedUsers.add(user.id); else DC.voice.mutedUsers.delete(user.id);
          }
          ctx.dcSend('setUserAudio', { userId: user.id, muted: next });
          toast(next ? `${ctx.displayName(user)} silenciado localmente` : `Áudio de ${ctx.displayName(user)} reativado`);
        },
      });
    }

    if (!isMe) {
      items.push('-');
      if (!rel || rel.type === 0) {
        items.push({ label: 'Adicionar amigo', icon: XI.userPlus, run: () => ctx.dcSend('addFriend', { username: user.username }) });
      } else if (rel.type === 1) {
        items.push({ label: 'Remover amigo', icon: XI.userMinus, run: () => ctx.dcSend('removeRelationship', { userId: user.id }) });
      } else if (rel.type === 3) {
        items.push({ label: 'Aceitar pedido de amizade', icon: XI.check, run: () => ctx.dcSend('acceptFriend', { userId: user.id }) });
        items.push({ label: 'Recusar pedido', icon: ctx.DI.x, run: () => ctx.dcSend('removeRelationship', { userId: user.id }) });
      } else if (rel.type === 4) {
        items.push({ label: 'Cancelar pedido enviado', icon: ctx.DI.x, run: () => ctx.dcSend('removeRelationship', { userId: user.id }) });
      }
      if (rel?.type === 2) {
        items.push({ label: 'Desbloquear usuário', icon: XI.check, run: () => ctx.dcSend('removeRelationship', { userId: user.id }) });
      } else {
        items.push({ label: 'Bloquear usuário', icon: XI.ban, danger: true, run: () => confirmBlockUser(user) });
      }
    }

    if (canVoiceMute || canVoiceDeaf || canVoiceMove) {
      items.push('-');
      if (canVoiceMute) {
        items.push({
          label: voiceState.mute ? 'Reativar microfone (servidor)' : 'Silenciar no servidor',
          icon: ctx.DI.micoff,
          run: () => ctx.dcSend('modifyVoiceMember', { guildId: guild.id, userId: user.id, mute: !voiceState.mute }),
        });
      }
      if (canVoiceDeaf) {
        items.push({
          label: voiceState.deaf ? 'Reativar áudio (servidor)' : 'Ensurdecer no servidor',
          icon: ctx.DI.deaf,
          run: () => ctx.dcSend('modifyVoiceMember', { guildId: guild.id, userId: user.id, deaf: !voiceState.deaf }),
        });
      }
      if (canVoiceMove) {
        items.push({
          label: 'Mover para canal de voz…',
          icon: ctx.DI.vol,
          run: () => openMoveVoiceModal(guild, user, voiceState.channel_id),
        });
        items.push({
          label: 'Desconectar da chamada',
          icon: ctx.DI.exit,
          danger: true,
          run: () => ctx.dcSend('modifyVoiceMember', { guildId: guild.id, userId: user.id, disconnect: true }),
        });
      }
    }

    if (canTimeout || canKick || canBan) {
      items.push('-');
      if (canTimeout) items.push({ label: 'Colocar de castigo (Timeout)…', icon: XI.clock, danger: true, run: () => openTimeoutModal(guild, user) });
      if (canKick) items.push({ label: `Expulsar ${ctx.displayName(user)}…`, icon: ctx.DI.exit, danger: true, run: () => openKickModal(guild, user) });
      if (canBan) items.push({ label: `Banir ${ctx.displayName(user)}…`, icon: XI.ban, danger: true, run: () => openBanModal(guild, user) });
    }

    items.push('-');
    items.push({ label: `Copiar @${user.username}`, icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(user.username || ''); toast('Usuário copiado'); } });
    if (settings.dcDevMode !== false) {
      items.push({ label: 'Copiar ID do usuário', icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(user.id); toast('ID copiado'); } });
    }

    menu(items, at);
  }

  function openMoveVoiceModal(guild, user, currentChannelId) {
    const DC = ctx.DC;
    const vStates = DC.voiceStates.get(guild.id) || [];
    const vcs = (guild.channels || [])
      .filter((c) => (c.type === 2 || c.type === 13) && c.can_view !== false)
      .sort((a, b) => (a.position || 0) - (b.position || 0));
    const list = vcs.length
      ? vcs.map((ch) => {
        const cur = ch.id === currentChannelId;
        const cnt = vStates.filter((v) => v.channel_id === ch.id).length;
        const cntTxt = ch.user_limit > 0 ? `${cnt}/${ch.user_limit}` : `${cnt}`;
        return h('div.dc-role-chk' + (cur ? '.on' : ''), {
          style: cur ? 'opacity:.65;cursor:default' : null,
          onclick: () => {
            if (cur) return;
            ctx.closeModal();
            ctx.DiscordSound.play('moved');
            ctx.dcSend('modifyVoiceMember', { guildId: guild.id, userId: user.id, channelId: ch.id });
          },
        },
          svg(ctx.DI.vol),
          h('span', { style: 'flex:1;font-size:13px;font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap' }, ch.name || 'Canal de voz'),
          h('small', { style: 'color:var(--dc-text3);font-size:11px' }, cur ? 'Atual' : cntTxt));
      })
      : [h('div', { style: 'padding:18px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Nenhum canal de voz disponível.')];

    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Mover ${ctx.displayName(user)}`),
      h('p.sub', null, 'Escolha o canal de voz de destino (você também pode arrastar e soltar direto na barra lateral).'),
      h('div', { style: 'max-height:260px;overflow:auto;display:flex;flex-direction:column;gap:5px;margin:8px 0' }, ...list),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'))));
  }

  function guildContextMenu(guild, at) {
    if (typeof menu !== 'function' || !guild) return;
    const DC = ctx.DC;
    const muted = ctx.isGuildMuted(guild.id);
    const isOwner = DC.me && guild.owner_id === DC.me.id;
    const firstText = (guild.channels || []).find((c) => (c.type === 0 || c.type === 5) && c.can_view !== false);
    const canManageCh = hasPerm(guild, PERM.MANAGE_CH);
    const canBan = hasPerm(guild, PERM.BAN);
    const canNick = hasPerm(guild, PERM.CHANGE_NICK);

    menu([
      { label: 'Marcar servidor como lido', icon: XI.check, run: () => markGuildRead(guild) },
      firstText && { label: 'Convidar pessoas…', icon: XI.userPlus, run: () => openCreateInviteModal(guild, firstText) },
      '-',
      {
        label: muted ? 'Reativar som do servidor' : 'Silenciar servidor',
        icon: muted ? XI.bell : XI.bellOff,
        run: () => ctx.dcSend('updateGuildSettings', { guildId: guild.id, patch: { muted: !muted } }),
      },
      { label: 'Notificações do servidor…', icon: XI.bell, run: () => openGuildNotifModal(guild) },
      canNick && {
        label: 'Editar meu apelido no servidor',
        icon: ctx.DI.edit,
        run: () => openNicknameModal(guild, DC.me, true, DC.myGuildNicks.get(guild.id) || ''),
      },
      '-',
      canManageCh && { label: 'Criar canal…', icon: ctx.DI.plus, run: () => openCreateChannelModal(guild, null) },
      canBan && { label: 'Banimentos do servidor…', icon: XI.ban, run: () => openServerBansModal(guild) },
      { label: 'Informações do servidor', icon: XI.info, run: () => openGuildInfoModal(guild) },
      settings.dcDevMode !== false && { label: 'Copiar ID do servidor', icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(guild.id); toast('ID do servidor copiado'); } },
      !isOwner && '-',
      !isOwner && { label: 'Sair do servidor…', icon: ctx.DI.exit, danger: true, run: () => confirmLeaveGuild(guild) },
    ], at);
  }

  function folderContextMenu(folder, guildIds, at) {
    if (typeof menu !== 'function') return;
    const fid = String(folder.id);
    const isOpen = ctx.DC.openFolders.has(fid);
    menu([
      {
        label: 'Marcar pasta como lida',
        icon: XI.check,
        run: () => {
          const items = [];
          for (const gid of guildIds) {
            const g = ctx.DC.guildMap.get(gid);
            if (!g) continue;
            for (const ch of g.channels || []) {
              if (ch.last_message_id && ctx.isChannelUnread(ch)) {
                items.push({ channel_id: ch.id, message_id: ch.last_message_id });
              }
            }
          }
          if (items.length) ctx.markChannelsRead(items);
          toast(`Pasta "${folder.name || 'Pasta'}" marcada como lida`);
        },
      },
      {
        label: isOpen ? 'Recolher pasta' : 'Abrir pasta',
        icon: ctx.DI.folder,
        run: () => {
          if (isOpen) ctx.DC.openFolders.delete(fid); else ctx.DC.openFolders.add(fid);
          Sound.play('tick');
          ctx.renderGuildRail();
        },
      },
    ], at);
  }

  function channelContextMenu(guild, ch, at) {
    if (typeof menu !== 'function' || !guild || !ch) return;
    const isCat = ch.type === 4;
    const muted = ctx.isChannelMuted(guild.id, ch.id);
    const canManageCh = hasPerm(guild, PERM.MANAGE_CH);
    const gs = ctx.DC.guildSettings.get(guild.id) || {};
    const curOv = gs.channel_overrides?.[ch.id] || {};

    menu([
      !isCat && ch.last_message_id && {
        label: 'Marcar como lido',
        icon: XI.check,
        run: () => ctx.markChannelsRead([{ channel_id: ch.id, message_id: ch.last_message_id }]),
      },
      {
        label: muted ? 'Reativar canal' : 'Silenciar canal',
        icon: muted ? XI.bell : XI.bellOff,
        run: () => ctx.dcSend('updateGuildSettings', {
          guildId: guild.id,
          patch: { channel_overrides: { [ch.id]: { muted: !muted, message_notifications: curOv.message_notifications ?? 3 } } },
        }),
      },
      !isCat && { label: 'Criar convite para este canal…', icon: XI.userPlus, run: () => openCreateInviteModal(guild, ch) },
      canManageCh && '-',
      canManageCh && isCat && { label: 'Criar canal nesta categoria…', icon: ctx.DI.plus, run: () => openCreateChannelModal(guild, ch.id) },
      canManageCh && { label: 'Editar canal…', icon: ctx.DI.edit, run: () => openEditChannelModal(guild, ch) },
      canManageCh && { label: 'Excluir canal…', icon: ctx.DI.trash, danger: true, run: () => confirmDeleteChannel(guild, ch) },
      '-',
      { label: 'Copiar link do canal', icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(`https://discord.com/channels/${guild.id}/${ch.id}`); toast('Link copiado'); } },
      settings.dcDevMode !== false && { label: 'Copiar ID do canal', icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(ch.id); toast('ID copiado'); } },
      { label: 'Abrir no Discord Web (nova aba)', icon: ctx.DI.ext, run: () => newTab(`https://discord.com/channels/${guild.id}/${ch.id}`, { activate: true }) },
    ], at);
  }

  function dmContextMenu(dm, at) {
    if (typeof menu !== 'function' || !dm) return;
    const peer = dm.type === 1 ? ctx.dmPeer(dm) : null;
    const muted = ctx.isChannelMuted('null', dm.id);
    menu([
      peer && { label: 'Ver perfil completo', icon: XI.user, run: () => openFullProfile(peer.id, null) },
      dm.last_message_id && {
        label: 'Marcar como lido',
        icon: XI.check,
        run: () => ctx.markChannelsRead([{ channel_id: dm.id, message_id: dm.last_message_id }]),
      },
      {
        label: muted ? 'Reativar conversa' : 'Silenciar conversa',
        icon: muted ? XI.bell : XI.bellOff,
        run: () => ctx.dcSend('updateGuildSettings', {
          guildId: 'null',
          patch: { channel_overrides: { [dm.id]: { muted: !muted } } },
        }),
      },
      '-',
      settings.dcDevMode !== false && { label: 'Copiar ID da conversa', icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(dm.id); toast('ID copiado'); } },
      {
        label: dm.type === 3 ? 'Sair do grupo' : 'Fechar DM',
        icon: ctx.DI.x,
        danger: true,
        run: () => ctx.dcSend('closeDm', { channelId: dm.id }),
      },
    ], at);
  }

  function messageContextMenu(msg, guild, at) {
    if (typeof menu !== 'function' || !msg || msg._pending) return;
    const DC = ctx.DC;
    const isMe = DC.me && msg.author?.id === DC.me.id;
    const ch = ctx.currentChannel();
    const isDm = !guild;
    const canManage = isDm || ch?.can_manage === true || hasPerm(guild, PERM.MANAGE_MSG);
    const link = guild
      ? `https://discord.com/channels/${guild.id}/${msg.channel_id}/${msg.id}`
      : `https://discord.com/channels/@me/${msg.channel_id}/${msg.id}`;

    const quickRow = h('div.mrow', { style: 'gap:4px;padding:4px 8px;justify-content:space-between' },
      ...['👍', '❤️', '😂', '🔥', '👀'].map((em) =>
        h('button.dc-ma', {
          style: 'font-size:15px',
          onclick: () => { Pop.hide({ instant: true }); ctx.dcSend('react', { channelId: msg.channel_id, messageId: msg.id, emoji: em, add: true }); Sound.play('tick'); },
        }, em)),
      h('button.dc-ma', {
        title: 'Mais emojis',
        onclick: () => { Pop.hide({ instant: true }); ctx.toggleEmojiPicker({ kind: 'react', channelId: msg.channel_id, messageId: msg.id }); },
      }, svg(ctx.DI.emoji)));

    menu([
      { el: quickRow },
      '-',
      { label: 'Responder', icon: ctx.DI.reply, run: () => ctx.startReply(msg) },
      isMe && { label: 'Editar mensagem', icon: ctx.DI.edit, run: () => { DC.editingId = msg.id; ctx.renderFeed(); } },
      canManage && {
        label: msg.pinned ? 'Desafixar mensagem' : 'Fixar mensagem',
        icon: ctx.DI.pin,
        run: () => ctx.dcSend('setPin', { channelId: msg.channel_id, messageId: msg.id, pin: !msg.pinned }),
      },
      guild && !msg.thread && (ch?.type === 0 || ch?.type === 5) && {
        label: 'Criar tópico…',
        icon: XI.thread,
        run: () => openCreateThreadModal(msg),
      },
      '-',
      msg.content && { label: 'Copiar texto', icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(msg.content); toast('Texto copiado'); } },
      { label: 'Copiar link da mensagem', icon: ctx.DI.ext, run: () => { navigator.clipboard.writeText(link); toast('Link copiado'); } },
      settings.dcDevMode !== false && { label: 'Copiar ID da mensagem', icon: ctx.DI.copy, run: () => { navigator.clipboard.writeText(msg.id); toast('ID copiado'); } },
      (isMe || canManage) && '-',
      (isMe || canManage) && { label: 'Excluir mensagem…', icon: ctx.DI.trash, danger: true, run: () => ctx.confirmDeleteMessage(msg) },
    ], at);
  }

  function markGuildRead(guild) {
    if (!guild) return;
    const items = [];
    for (const ch of guild.channels || []) {
      if (ch.last_message_id && (ctx.isChannelUnread(ch) || ctx.channelMentions(ch.id) > 0)) {
        items.push({ channel_id: ch.id, message_id: ch.last_message_id });
      }
    }
    if (items.length) ctx.markChannelsRead(items);
    toast(`${guild.name} marcado como lido`);
  }

  /* ═══════════════════════════ MODAIS DE MODERAÇÃO E GERENCIAMENTO ═══════════════════════════ */

  function openTimeoutModal(guild, user) {
    let durSec = 600;
    const reasonF = UI.field({ placeholder: 'Motivo (opcional, registrado no log de auditoria)' });
    const opts = [
      ['60', '60 segundos'],
      ['300', '5 minutos'],
      ['600', '10 minutos'],
      ['3600', '1 hora'],
      ['86400', '1 dia'],
      ['604800', '1 semana'],
      ['0', 'Remover castigo'],
    ];
    const sel = UI.select(opts, '600', (v) => { durSec = Number(v); }, { label: 'Duração do castigo' });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Colocar ${ctx.displayName(user)} de castigo`),
      h('p.sub', null, `Em ${guild.name} · impede enviar mensagens, reagir e falar em voz.`),
      UI.row('Duração', null, sel),
      h('div', { style: 'margin-top:10px' }, reasonF),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.danger', {
          onclick: () => {
            const until = durSec > 0 ? new Date(Date.now() + durSec * 1000).toISOString() : null;
            ctx.dcSend('timeoutMember', { guildId: guild.id, userId: user.id, until, reason: reasonF.input.value.trim() || null });
            ctx.closeModal();
          },
        }, durSec > 0 ? 'Aplicar castigo' : 'Remover castigo'))));
  }

  function openKickModal(guild, user) {
    const reasonF = UI.field({ placeholder: 'Motivo da expulsão (opcional)', autofocus: true });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Expulsar ${ctx.displayName(user)}?`),
      h('p.sub', null, `Remove @${user.username} de ${guild.name}. Ele poderá entrar novamente com um convite.`),
      reasonF,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.danger', {
          onclick: () => {
            ctx.dcSend('kickMember', { guildId: guild.id, userId: user.id, reason: reasonF.input.value.trim() || null });
            ctx.closeModal();
          },
        }, 'Expulsar'))));
  }

  function openBanModal(guild, user) {
    let delSec = 0;
    const reasonF = UI.field({ placeholder: 'Motivo do banimento (opcional)', autofocus: true });
    const delSel = UI.select([
      ['0', 'Não excluir mensagens'],
      ['3600', 'Última hora'],
      ['86400', 'Últimas 24 horas'],
      ['604800', 'Últimos 7 dias'],
    ], '0', (v) => { delSec = Number(v); });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Banir ${ctx.displayName(user)}?`),
      h('p.sub', null, `Bane permanentemente @${user.username} de ${guild.name}.`),
      UI.row('Excluir histórico de mensagens', null, delSel),
      h('div', { style: 'margin-top:10px' }, reasonF),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.danger', {
          onclick: () => {
            ctx.dcSend('banMember', { guildId: guild.id, userId: user.id, deleteSeconds: delSec, reason: reasonF.input.value.trim() || null });
            ctx.closeModal();
          },
        }, 'Banir usuário'))));
  }

  function openManageRolesModal(guild, user, currentRoles) {
    const selected = new Set(currentRoles || []);
    const allRoles = Object.values(guild.roles || {})
      .filter((r) => r.id !== guild.id)
      .sort((a, b) => (b.position || 0) - (a.position || 0));
    const listEl = h('div.dc-role-list');
    const draw = () => {
      listEl.replaceChildren(...allRoles.map((r) => {
        const on = selected.has(r.id);
        const col = r.color ? intToHex(r.color) : '#99aab5';
        return h('div.dc-role-chk' + (on ? '.on' : ''), {
          onclick: () => {
            if (selected.has(r.id)) selected.delete(r.id); else selected.add(r.id);
            Sound.play('tick');
            draw();
          },
        },
          h('span', { style: `width:10px;height:10px;border-radius:50%;background:${col};flex:none` }),
          h('span', { style: 'flex:1;font-size:13px' }, r.name),
          h('span', { style: 'font-size:13px;color:var(--dc-blurple);font-weight:700' }, on ? '✓' : ''));
      }));
    };
    draw();
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Cargos de ${ctx.displayName(user)}`),
      h('p.sub', null, `Clique para marcar ou desmarcar cargos em ${guild.name}.`),
      listEl,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.primary', {
          onclick: () => {
            ctx.dcSend('setMemberRoles', { guildId: guild.id, userId: user.id, roles: [...selected] });
            ctx.closeModal();
          },
        }, 'Salvar cargos'))));
  }

  function openNicknameModal(guild, user, isMe, curNick) {
    const f = UI.field({ placeholder: 'Deixe vazio para usar o nome padrão', value: curNick || '', autofocus: true });
    const submit = () => {
      const nick = f.input.value.trim();
      if (isMe) ctx.dcSend('updateMyGuildNick', { guildId: guild.id, nick });
      else ctx.dcSend('setMemberNick', { guildId: guild.id, userId: user.id, nick });
      ctx.closeModal();
    };
    f.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, isMe ? 'Editar meu apelido' : `Alterar apelido de ${ctx.displayName(user)}`),
      h('p.sub', null, `Servidor: ${guild.name}`),
      f,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => { f.input.value = ''; submit(); } }, 'Limpar apelido'),
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.primary', { onclick: submit }, 'Salvar'))));
  }

  function openNoteModal(user) {
    const cur = ctx.DC.notes.get(user.id) || '';
    const f = UI.field({ placeholder: 'Escreva uma nota privada…', value: cur, autofocus: true });
    const submit = () => {
      const val = f.input.value.trim();
      if (val) ctx.DC.notes.set(user.id, val); else ctx.DC.notes.delete(user.id);
      ctx.dcSend('setNote', { userId: user.id, note: val });
      ctx.closeModal();
      toast('Nota salva');
    };
    f.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Nota sobre ${ctx.displayName(user)}`),
      h('p.sub', null, 'Visível apenas para você na sua conta do Discord.'),
      f,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.primary', { onclick: submit }, 'Salvar'))));
  }

  function confirmBlockUser(user) {
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Bloquear ${ctx.displayName(user)}?`),
      h('p.sub', null, 'Você não receberá mais DMs diretas deste usuário e ele será removido dos amigos.'),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.danger', { onclick: () => { ctx.dcSend('blockUser', { userId: user.id }); ctx.closeModal(); } }, 'Bloquear'))));
  }

  function openCreateInviteModal(guild, ch) {
    let maxAge = 86400;
    const outEl = h('div', { style: 'margin-top:12px' });
    inviteModalState = { outEl };
    const ageSel = UI.select([
      ['1800', '30 minutos'],
      ['3600', '1 hora'],
      ['21600', '6 horas'],
      ['86400', '24 horas'],
      ['604800', '7 dias'],
      ['0', 'Nunca expira'],
    ], '86400', (v) => { maxAge = Number(v); });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Convidar para ${guild.name}`),
      h('p.sub', null, `Canal de destino: #${ch.name}`),
      UI.row('Validade do link', null, ageSel),
      outEl,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => { inviteModalState = null; ctx.closeModal(); } }, 'Fechar'),
        h('button.btn.primary', {
          onclick: () => {
            outEl.replaceChildren(h('div', { style: 'font-size:12px;color:var(--dc-text3)' }, 'Gerando link…'));
            ctx.dcSend('createInvite', { channelId: ch.id, maxAge, maxUses: 0 });
          },
        }, 'Gerar convite'))));
  }

  function openGuildNotifModal(guild) {
    const gs = ctx.DC.guildSettings.get(guild.id) || {};
    let level = gs.message_notifications ?? 1;
    let supEv = !!gs.suppress_everyone;
    let supRoles = !!gs.suppress_roles;
    let muted = !!gs.muted;
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Notificações · ${guild.name}`),
      h('p.sub', null, 'Sincronizado diretamente com sua conta no Discord.'),
      UI.row('Silenciar servidor inteiro', null, UI.toggle(muted, (v) => { muted = v; })),
      UI.row('Alertar para', null, UI.seg([['0', 'Todas'], ['1', '@Menções'], ['2', 'Nada']], String(level), (v) => { level = Number(v); })),
      UI.row('Suprimir @everyone e @here', null, UI.toggle(supEv, (v) => { supEv = v; })),
      UI.row('Suprimir menções de cargo', null, UI.toggle(supRoles, (v) => { supRoles = v; })),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.primary', {
          onclick: () => {
            ctx.dcSend('updateGuildSettings', {
              guildId: guild.id,
              patch: { muted, message_notifications: level, suppress_everyone: supEv, suppress_roles: supRoles },
            });
            ctx.closeModal();
            toast('Notificações salvas');
          },
        }, 'Salvar'))));
  }

  function openServerBansModal(guild) {
    const listEl = h('div.dc-role-list', { style: 'max-height:320px' },
      h('div', { style: 'padding:20px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Carregando lista de banimentos…'));
    bansModalState = { guildId: guild.id, listEl, bans: [] };
    ctx.openModal(h('div.dc-modal', { style: 'width:min(480px,100%)' },
      h('h3', null, `Banimentos · ${guild.name}`),
      h('p.sub', null, 'Usuários banidos deste servidor.'),
      listEl,
      h('div.dlg-actions', null, h('button.btn.primary', { onclick: () => { bansModalState = null; ctx.closeModal(); } }, 'Fechar'))));
    ctx.dcSend('fetchBans', { guildId: guild.id });
  }

  function renderBansList() {
    if (!bansModalState) return;
    const { guildId, listEl, bans } = bansModalState;
    if (!bans.length) {
      listEl.replaceChildren(h('div', { style: 'padding:24px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Nenhum usuário banido neste servidor.'));
      return;
    }
    listEl.replaceChildren(...bans.map((b) =>
      h('div.dc-role-chk', { style: 'cursor:default' },
        ctx.avatarEl(b.user, { size: 'sm' }),
        h('div', { style: 'flex:1;min-width:0' },
          h('div', { style: 'font-weight:600;font-size:13px' }, ctx.displayName(b.user), h('span', { style: 'font-weight:400;color:var(--dc-text3);margin-left:6px;font-size:11.5px' }, `@${b.user.username}`)),
          b.reason ? h('div', { style: 'font-size:11.5px;color:var(--dc-text2);overflow:hidden;text-overflow:ellipsis;white-space:nowrap' }, `Motivo: ${b.reason}`) : null),
        h('button.btn.sm', { onclick: () => ctx.dcSend('unbanMember', { guildId, userId: b.user.id }) }, 'Desbanir'))));
  }

  function openGuildInfoModal(guild) {
    const ic = ctx.guildIconUrl(guild, 128);
    const created = snowflakeDate(guild.id);
    const owner = guild.owner_id ? ctx.DC.users.get(guild.owner_id) : null;
    const chCount = (guild.channels || []).filter((c) => c.type !== 4).length;
    const roleCount = Object.keys(guild.roles || {}).length;
    ctx.openModal(h('div.dc-modal', null,
      h('div', { style: 'display:flex;align-items:center;gap:14px;margin-bottom:14px' },
        ic ? h('img', { src: ic, style: 'width:58px;height:58px;border-radius:16px;object-fit:cover' })
          : h('span.dc-av-fb', { style: `width:58px;height:58px;border-radius:16px;font-size:20px;flex:none;--c:${letterColor(guild.name)}` }, guild.name[0]?.toUpperCase() || '?'),
        h('div', null,
          h('h3', { style: 'margin:0 0 3px' }, guild.name),
          h('div', { style: 'font-size:12px;color:var(--dc-text2)' }, `ID: ${guild.id}`))),
      UI.row('Membros', null, h('span', { style: 'font-weight:600' }, String(guild.member_count || '—'))),
      UI.row('Canais', null, h('span', { style: 'font-weight:600' }, String(chCount))),
      UI.row('Cargos · Emojis', null, h('span', { style: 'font-weight:600' }, `${roleCount} · ${(guild.emojis || []).length}`)),
      owner ? UI.row('Dono', null, h('span', null, `@${owner.username}`)) : null,
      created ? UI.row('Criado em', null, h('span', null, fmtDateShort(created))) : null,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => { navigator.clipboard.writeText(guild.id); toast('ID copiado'); } }, 'Copiar ID'),
        h('button.btn.primary', { onclick: () => ctx.closeModal() }, 'Fechar'))));
  }

  function confirmLeaveGuild(guild) {
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Sair de ${guild.name}?`),
      h('p.sub', null, 'Você precisará de um novo convite para voltar a este servidor.'),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.danger', { onclick: () => { ctx.dcSend('leaveGuild', { guildId: guild.id }); ctx.closeModal(); } }, 'Sair do servidor'))));
  }

  function openCreateChannelModal(guild, parentId) {
    let kind = 0;
    const nameF = UI.field({ placeholder: 'novo-canal', autofocus: true });
    const submit = () => {
      const name = nameF.input.value.trim();
      if (!name) return;
      ctx.dcSend('createChannel', { guildId: guild.id, name, kind, parentId });
      ctx.closeModal();
    };
    nameF.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, 'Criar canal'),
      h('p.sub', null, `Em ${guild.name}`),
      UI.row('Tipo', null, UI.seg([['0', 'Texto'], ['2', 'Voz'], ['4', 'Categoria']], '0', (v) => { kind = Number(v); })),
      h('div', { style: 'margin-top:10px' }, nameF),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.primary', { onclick: submit }, 'Criar canal'))));
  }

  function openEditChannelModal(guild, ch) {
    const nameF = UI.field({ placeholder: 'Nome do canal', value: ch.name || '', autofocus: true });
    const topicF = UI.field({ placeholder: 'Tópico / descrição do canal', value: ch.topic || '' });
    let slow = ch.rate_limit_per_user || 0;
    let nsfw = !!ch.nsfw;
    const slowSel = UI.select([
      ['0', 'Desligado'], ['5', '5 segundos'], ['10', '10 segundos'], ['30', '30 segundos'],
      ['60', '1 minuto'], ['300', '5 minutos'], ['900', '15 minutos'],
    ], String(slow), (v) => { slow = Number(v); });

    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Editar #${ch.name}`),
      h('p.sub', null, `Servidor: ${guild.name}`),
      h('div', { style: 'display:flex;flex-direction:column;gap:8px;margin-bottom:8px' }, nameF, ch.type !== 4 && ch.type !== 2 ? topicF : null),
      ch.type === 0 || ch.type === 5 ? UI.row('Modo lento', null, slowSel) : null,
      ch.type !== 4 ? UI.row('Canal com restrição de idade (+18)', null, UI.toggle(nsfw, (v) => { nsfw = v; })) : null,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.primary', {
          onclick: () => {
            const patch = { name: nameF.input.value.trim() || ch.name };
            if (ch.type !== 4 && ch.type !== 2) {
              patch.topic = topicF.input.value.trim();
              patch.rate_limit_per_user = slow;
            }
            if (ch.type !== 4) patch.nsfw = nsfw;
            ctx.dcSend('editChannel', { channelId: ch.id, patch });
            ctx.closeModal();
          },
        }, 'Salvar alterações'))));
  }

  function confirmDeleteChannel(guild, ch) {
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, `Excluir #${ch.name}?`),
      h('p.sub', null, `Esta ação remove permanentemente o canal em ${guild.name}. Não é possível desfazer.`),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.danger', { onclick: () => { ctx.dcSend('deleteChannel', { channelId: ch.id }); ctx.closeModal(); } }, 'Excluir canal'))));
  }

  function openCreateThreadModal(msg) {
    const f = UI.field({ placeholder: 'Nome do tópico…', value: (msg.content || '').slice(0, 48), autofocus: true });
    const submit = () => {
      const name = f.input.value.trim();
      if (!name) return;
      ctx.dcSend('createThread', { channelId: msg.channel_id, messageId: msg.id, name });
      ctx.closeModal();
    };
    f.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } });
    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, 'Criar tópico a partir da mensagem'),
      h('p.sub', null, 'Inicia uma conversa organizada vinculada a esta mensagem.'),
      f,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        h('button.btn.primary', { onclick: submit }, 'Criar tópico'))));
  }

  /* ═══════════════════════════ CONFIGURAÇÕES COMPLETAS DO DISCORD (2 COLUNAS) ═══════════════════════════ */

  function stopMicTestIfActive() {
    if (ctx.DC?.voice?.micTesting) {
      ctx.DC.voice.micTesting = false;
      ctx.dcSend('micTest', { on: false });
    }
  }

  function closeSettingsOverlay() {
    if (!settingsEl) return;
    stopMicTestIfActive();
    settingsEl.remove();
    settingsEl = null;
    Sound.play('shut');
  }

  function openSettingsOverlay(tab = 'account') {
    closeMiniProfile();
    closeInbox();
    ctx.closeModal();
    settingsTab = tab;
    if (!settingsEl) {
      settingsEl = h('div.dc-settings-overlay');
      ctx.getDrawerEl().append(settingsEl);
      Sound.play('open');
    }
    ctx.dcSend('stats');
    if (tab === 'voice') ctx.dcSend('listAudioDevices');
    renderSettingsOverlay();
  }

  /* ── Modal de Verificação E2EE (DAVE v1) ── */
  function openDaveCodeModal() {
    const v = ctx.DC.voice || {};
    const code = v.privacyCode || '';
    ctx.openModal(h('div.dc-modal', null,
      h('h3', { style: 'display:flex;align-items:center;gap:8px' }, svg(XI.shield), 'Criptografia de Voz DAVE v1 (E2EE)'),
      h('p.sub', null, v.e2ee
        ? 'Sua chamada está protegida ponta a ponta com o protocolo oficial DAVE v1 (MLS + SFrame) rodando 100% em Rust nativo.'
        : 'Sessão de voz ativa com transporte AEAD XChaCha20-Poly1305. A negociação E2EE DAVE v1 é concluída automaticamente ao entrar com outros participantes compatíveis.'),
      code ? h('div', {
        style: 'padding:12px 14px;border-radius:10px;background:var(--dc-card);border:1px solid color-mix(in srgb,var(--dc-green) 36%,transparent);font:600 15px/1.6 ui-monospace,Consolas,monospace;letter-spacing:.08em;text-align:center;user-select:text',
      }, code) : null,
      h('div.dlg-actions', null,
        code ? h('button.btn', {
          onclick: () => { navigator.clipboard.writeText(code); toast('Código de privacidade copiado!'); Sound.play('star'); },
        }, svg(ctx.DI.copy), 'Copiar código') : null,
        h('button.btn.primary', { onclick: () => ctx.closeModal() }, 'Fechar'))));
  }

  /* ── Modal de Nova DM / Grupo DM ── */
  function openNewDmModal() {
    const DC = ctx.DC;
    const friends = [...DC.relationships.values()]
      .filter((r) => r.type === 1)
      .map((r) => DC.users.get(r.id) || { id: r.id, username: r.id })
      .sort((a, b) => ctx.displayName(a).localeCompare(ctx.displayName(b)));
    const picked = new Set();
    const listEl = h('div', { style: 'max-height:260px;overflow:auto;display:flex;flex-direction:column;gap:4px;margin:8px 0' });
    const goBtn = h('button.btn.primary', { disabled: true }, 'Iniciar conversa');

    const syncBtn = () => {
      goBtn.disabled = picked.size === 0;
      goBtn.textContent = picked.size > 1 ? `Criar grupo (${picked.size})` : 'Iniciar conversa';
    };

    const drawList = (q = '') => {
      const ql = q.trim().toLowerCase();
      const rows = friends.filter((u) => !ql || ctx.displayName(u).toLowerCase().includes(ql) || (u.username || '').toLowerCase().includes(ql));
      if (!rows.length) {
        listEl.replaceChildren(h('div', { style: 'padding:18px;text-align:center;color:var(--dc-text3);font-size:12.5px' },
          friends.length ? 'Nenhum amigo encontrado.' : 'Você ainda não tem amigos carregados.'));
        return;
      }
      listEl.replaceChildren(...rows.map((u) => {
        const on = picked.has(u.id);
        const p = ctx.userPresence(u.id);
        return h('div.dc-role-chk' + (on ? '.on' : ''), {
          onclick: () => {
            if (picked.has(u.id)) picked.delete(u.id);
            else if (picked.size < 9) picked.add(u.id);
            else { toast('Máximo de 9 amigos por grupo.'); return; }
            Sound.play('tick');
            syncBtn();
            drawList(searchF.input.value);
          },
        },
          h('input', { type: 'checkbox', checked: on, onclick: (e) => e.stopPropagation() }),
          ctx.avatarEl(u, { size: 'sm', status: p.status }),
          h('div', { style: 'min-width:0;flex:1' },
            h('div', { style: 'font-weight:600;font-size:13px' }, ctx.displayName(u)),
            h('div', { style: 'font-size:11px;color:var(--dc-text3)' }, `@${u.username}`)));
      }));
    };

    const searchF = UI.field({ placeholder: 'Filtrar amigos…', autofocus: true, onInput: (v) => drawList(v) });
    goBtn.onclick = () => {
      const ids = [...picked];
      if (!ids.length) return;
      ctx.closeModal();
      if (ids.length === 1) ctx.openDmWithUser(ids[0]);
      else ctx.dcSend('createGroupDm', { userIds: ids });
    };
    drawList();

    ctx.openModal(h('div.dc-modal', null,
      h('h3', null, 'Nova mensagem direta ou grupo'),
      h('p.sub', null, 'Selecione 1 amigo para DM privada ou até 9 amigos para criar um grupo.'),
      searchF,
      listEl,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
        goBtn)));
  }

  function maskEmail(em) {
    if (!em) return 'Nenhum';
    const [u, d] = em.split('@');
    if (!d) return '••••••';
    return '•'.repeat(Math.min(8, u.length)) + '@' + d;
  }
  function maskPhone(ph) {
    if (!ph) return 'Nenhum';
    return '•'.repeat(Math.max(4, ph.length - 4)) + ph.slice(-4);
  }

  let revealEmail = false, revealPhone = false;
  let profDraft = null;
  let selectedGuildNickId = '';

  function renderSettingsOverlay() {
    if (!settingsEl) return;
    const DC = ctx.DC;
    const me = DC.me || {};

    const navItem = (id, label, icon, danger = false) =>
      h('button.dc-set-item' + (settingsTab === id ? '.on' : '') + (danger ? '.danger' : ''), {
        onclick: () => {
          if (id === 'logout') {
            ctx.openModal(h('div.dc-modal', null,
              h('h3', null, 'Sair da conta do Discord?'),
              h('p.sub', null, 'Seu token salvo no cofre DPAPI do Windows será removido.'),
              h('div.dlg-actions', null,
                h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'),
                h('button.btn.danger', { onclick: () => { ctx.closeModal(); closeSettingsOverlay(); ctx.dcSend('logout'); } }, 'Sair da conta'))));
            return;
          }
          if (settingsTab === 'voice' && id !== 'voice') stopMicTestIfActive();
          settingsTab = id;
          Sound.play('tick');
          if (id === 'advanced') ctx.dcSend('stats');
          if (id === 'voice') ctx.dcSend('listAudioDevices');
          renderSettingsOverlay();
        },
      }, svg(icon), h('span', null, label));

    const nav = h('nav.dc-set-nav', null,
      h('div.dc-set-cat', null, 'Configurações de Usuário'),
      navItem('account', 'Minha conta', XI.user),
      navItem('profiles', 'Perfis', ctx.DI.edit),
      navItem('privacy', 'Privacidade e DPAPI', XI.shield),
      navItem('friends', 'Amigos e Bloqueados', ctx.DI.friends),
      h('div.dc-set-sep'),
      h('div.dc-set-cat', null, 'Configurações do App'),
      navItem('appearance', 'Aparência', XI.palette),
      navItem('voice', 'Voz e Áudio', XI.mic),
      navItem('text', 'Texto e Imagens', XI.image),
      navItem('notifications', 'Notificações', XI.bell),
      navItem('keybinds', 'Atalhos de Teclado', XI.keyboard),
      navItem('advanced', 'Avançado e Motor Rust', XI.cpu),
      h('div.dc-set-sep'),
      navItem('logout', 'Sair da conta', ctx.DI.exit, true),
      h('div', { style: 'margin-top:auto;padding:12px 10px 4px;font-size:10.5px;color:var(--dc-text3)' }, 'Solas Discord · Rust nativo'));

    const pane = h('div.dc-set-pane');
    const titleMap = {
      account: 'Minha conta',
      profiles: 'Perfis',
      privacy: 'Privacidade e Segurança',
      friends: 'Amigos e Bloqueados',
      appearance: 'Aparência',
      voice: 'Voz e Áudio',
      text: 'Texto e Imagens',
      notifications: 'Notificações',
      keybinds: 'Atalhos de Teclado',
      advanced: 'Avançado e Motor Rust',
    };
    const escBtn = h('button.dc-esc-btn', { title: 'Fechar configurações (Esc)', onclick: closeSettingsOverlay },
      h('span.ring', null, svg(ctx.DI.x)),
      h('small', null, 'ESC'));
    pane.append(h('div.dc-set-head', null, h('h2', null, titleMap[settingsTab] || 'Configurações'), escBtn));

    if (settingsTab === 'account') {
      const acHex = intToHex(me.accent_color);
      const bStyle = !me.banner && acHex ? `background:${acHex}` : '';
      const bImg = makeBannerImg(me.id, null, me.banner, false);

      const editNameModal = () => {
        const f = UI.field({ placeholder: 'Nome exibido', value: me.global_name || '', autofocus: true });
        const go = () => { ctx.dcSend('updateMyAccount', { globalName: f.input.value.trim() }); ctx.closeModal(); };
        f.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
        ctx.openModal(h('div.dc-modal', null,
          h('h3', null, 'Alterar nome exibido'),
          h('p.sub', null, 'Como as outras pessoas veem você no Discord.'),
          f,
          h('div.dlg-actions', null, h('button.btn', { onclick: () => ctx.closeModal() }, 'Cancelar'), h('button.btn.primary', { onclick: go }, 'Salvar'))));
      };

      pane.append(
        h('div.dc-acct-card', null,
          h('div.dc-mp-banner', { style: bStyle }, bImg),
          h('div', { style: 'padding:0 16px 14px;display:flex;align-items:flex-end;gap:14px' },
            h('div.dc-mp-av', { style: 'cursor:default' }, buildProfileAvatar(me, null, null, DC.myStatus || 'online', 76, false)),
            h('div', { style: 'flex:1;min-width:0;padding-bottom:6px' },
              h('div', { style: 'font:700 17px/1.2 var(--font-d)' }, ctx.displayName(me)),
              h('div', { style: 'font-size:12px;color:var(--dc-text2)' }, `@${me.username || ''}`)),
            h('button.btn.primary.sm', { style: 'margin-bottom:6px', onclick: () => { settingsTab = 'profiles'; renderSettingsOverlay(); } }, 'Editar perfil')),
          h('div.dc-acct-inner', null,
            h('div.dc-acct-row', null,
              h('div', null, h('small', null, 'Nome exibido'), h('span', null, me.global_name || 'Não definido')),
              h('button.btn.sm', { onclick: editNameModal }, 'Editar')),
            h('div.dc-acct-row', null,
              h('div', null, h('small', null, 'Nome de usuário'), h('span', null, `@${me.username || ''}`)),
              h('button.btn.sm', { onclick: () => { navigator.clipboard.writeText(me.username || ''); toast('Copiado'); } }, 'Copiar')),
            h('div.dc-acct-row', null,
              h('div', null, h('small', null, 'E-mail'), h('span', null, revealEmail ? (me.email || 'Nenhum') : maskEmail(me.email))),
              me.email ? h('button.btn.sm', { onclick: () => { revealEmail = !revealEmail; renderSettingsOverlay(); } }, revealEmail ? 'Ocultar' : 'Mostrar') : null),
            h('div.dc-acct-row', null,
              h('div', null, h('small', null, 'Telefone'), h('span', null, revealPhone ? (me.phone || 'Nenhum') : maskPhone(me.phone))),
              me.phone ? h('button.btn.sm', { onclick: () => { revealPhone = !revealPhone; renderSettingsOverlay(); } }, revealPhone ? 'Ocultar' : 'Mostrar') : null))),
        h('div.sec', null,
          h('h3', null, 'Segurança da conta'),
          UI.row('Autenticação de dois fatores (2FA)', me.mfa_enabled ? 'Protegida com 2FA ativo na sua conta Discord' : 'Recomendado ativar no Discord oficial',
            UI.badge(me.mfa_enabled ? 'Ativo' : 'Desligado', me.mfa_enabled ? 'ok' : '')),
          UI.row('Assinatura', me.premium_type === 2 ? 'Discord Nitro' : me.premium_type === 1 ? 'Nitro Classic' : me.premium_type === 3 ? 'Nitro Basic' : 'Conta gratuita',
            me.premium_type > 0 ? UI.badge('Nitro', 'ok') : null)));
    } else if (settingsTab === 'profiles') {
      if (!profDraft) {
        profDraft = {
          bio: me.bio || '',
          pronouns: me.pronouns || '',
          accentHex: me.accent_color != null ? intToHex(me.accent_color) : '#5865f2',
        };
      }
      if (!selectedGuildNickId && DC.guilds.length) selectedGuildNickId = DC.guilds[0].id;

      // Preview ao vivo do mini-perfil
      const previewCard = h('div.dc-acct-card', { style: 'max-width:340px' });
      const drawPreview = () => {
        const bImg = makeBannerImg(me.id, null, me.banner, false);
        const bStyle = !me.banner ? `background:${profDraft.accentHex}` : '';
        previewCard.replaceChildren(
          h('div.dc-mp-banner', { style: bStyle }, bImg),
          h('div.dc-mp-head', null, h('div.dc-mp-av', { style: 'cursor:default' }, buildProfileAvatar(me, null, null, DC.myStatus || 'online', 76, false))),
          h('div.dc-mp-body', null,
            h('div.dc-mp-name', null, ctx.displayName(me)),
            h('div.dc-mp-sub', null, `@${me.username || ''}`, profDraft.pronouns ? ` · ${profDraft.pronouns}` : ''),
            profDraft.bio ? h('div.dc-prof-sec', null, h('h4', null, 'Sobre mim'), h('div', { html: ctx.renderMarkdownHtml(profDraft.bio) })) : null));
      };
      drawPreview();

      const prField = UI.field({ placeholder: 'Ex.: ele/dele, ela/dela…', value: profDraft.pronouns, onInput: (v) => { profDraft.pronouns = v; drawPreview(); } });
      const bioTa = h('textarea.dc-note-in', {
        rows: 3,
        style: 'background:var(--dc-input);border:1px solid var(--dc-border-s);padding:8px 10px;min-height:74px;max-height:140px',
        placeholder: 'Fale um pouco sobre você (aceita Markdown do Discord)…',
        value: profDraft.bio,
      }, profDraft.bio);
      bioTa.addEventListener('input', () => { profDraft.bio = bioTa.value; drawPreview(); });

      const swatches = h('div', { style: 'display:flex;gap:7px;flex-wrap:wrap;align-items:center' },
        ...ACCENT_PRESETS.map((hex) => UI.swatch(hex, {
          on: profDraft.accentHex.toLowerCase() === hex,
          onClick: () => { profDraft.accentHex = hex; renderSettingsOverlay(); },
        })));

      const saveProfBtn = UI.button('Salvar perfil no Discord', {
        variant: 'primary',
        onClick: () => {
          const acInt = parseInt(profDraft.accentHex.replace('#', ''), 16);
          ctx.dcSend('updateMyProfile', {
            bio: profDraft.bio,
            pronouns: profDraft.pronouns,
            accentColor: isNaN(acInt) ? null : acInt,
          });
        },
      });

      // Editor de apelido por servidor
      const guildOpts = DC.guilds.map((g) => [g.id, g.name]);
      const curNick = DC.myGuildNicks.get(selectedGuildNickId) || '';
      const gNickF = UI.field({ placeholder: 'Apelido neste servidor (vazio = padrão)', value: curNick });
      const guildSection = DC.guilds.length ? h('div.sec', null,
        h('h3', null, 'Perfil por servidor'),
        UI.row('Escolha o servidor', null, UI.select(guildOpts, selectedGuildNickId, (v) => { selectedGuildNickId = v; renderSettingsOverlay(); }, { width: 220 })),
        h('div', { style: 'display:flex;gap:8px;margin-top:8px' },
          gNickF,
          UI.button('Salvar apelido', {
            variant: 'primary',
            size: 'sm',
            onClick: () => ctx.dcSend('updateMyGuildNick', { guildId: selectedGuildNickId, nick: gNickF.input.value.trim() }),
          }))) : null;

      pane.append(...[
        h('div', { style: 'display:grid;grid-template-columns:1fr auto;gap:20px;align-items:start' },
          h('div', null,
            h('div.dc-field-group', null, h('label', null, 'Pronomes'), prField),
            h('div.dc-field-group', null, h('label', null, 'Sobre mim'), bioTa),
            h('div.dc-field-group', null, h('label', null, 'Cor do banner (quando não houver imagem)'), swatches),
            h('div', { style: 'margin-top:12px' }, saveProfBtn)),
          previewCard),
        guildSection,
      ].filter(Boolean));
    } else if (settingsTab === 'privacy') {
      pane.append(
        h('div.sec', null,
          h('h3', null, 'Cofre criptografado nativo (Windows DPAPI)'),
          UI.row('Armazenamento de sessão', 'Seu token é criptografado com CryptProtectData vinculada à sua conta do Windows. O arquivo em %LOCALAPPDATA%\\Solas\\data\\discord_auth.bin não contém texto puro.', UI.badge('DPAPI Ativo', 'ok')),
          UI.row('Isolamento de UI', 'O token nunca volta para o JavaScript da interface — todas as requisições REST e WebSocket rodam em Rust puro.', UI.badge('Protegido', 'ok')),
          UI.row('Zero rastreadores do Discord Web', 'Sem Electron, sem Chromium duplicado, sem analytics do cliente web.', UI.badge('Nativo Rust', 'ok'))),
        h('div.sec', null,
          h('h3', null, 'Preferências rápidas'),
          UI.row('Notificações de DMs e menções', 'Exibe aviso flutuante do Solas quando a gaveta estiver fechada', UI.toggle(settings.dcToasts !== false, (v) => { settings.dcToasts = v; save('settings'); })),
          UI.row('Sons de notificação', 'Reproduz som suave quando alguém te menciona ou envia DM', UI.toggle(settings.dcSounds !== false, (v) => { settings.dcSounds = v; save('settings'); }))));
    } else if (settingsTab === 'friends') {
      const addF = UI.field({ placeholder: 'Nome de usuário exato (ex.: usuario123)' });
      const sendAdd = () => {
        const u = addF.input.value.trim();
        if (!u) return;
        ctx.dcSend('addFriend', { username: u });
        addF.input.value = '';
      };
      addF.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') sendAdd(); });

      const rels = [...DC.relationships.values()];
      const pending = rels.filter((r) => r.type === 3 || r.type === 4);
      const blocked = rels.filter((r) => r.type === 2);

      pane.append(
        h('div.sec', null,
          h('h3', null, 'Adicionar amigo'),
          h('div', { style: 'display:flex;gap:8px' }, addF, UI.button('Enviar pedido', { variant: 'primary', size: 'sm', onClick: sendAdd }))),
        h('div.sec', null,
          h('h3', null, `Pedidos pendentes (${pending.length})`),
          pending.length ? pending.map((r) => {
            const u = DC.users.get(r.id) || { id: r.id, username: r.id };
            return h('div.dc-role-chk', { style: 'cursor:default;margin-bottom:5px' },
              ctx.avatarEl(u, { size: 'sm' }),
              h('div', { style: 'flex:1;min-width:0' },
                h('div', { style: 'font-weight:600;font-size:13px' }, ctx.displayName(u)),
                h('div', { style: 'font-size:11px;color:var(--dc-text3)' }, r.type === 3 ? 'Pedido recebido' : 'Pedido enviado')),
              r.type === 3 ? h('button.btn.primary.sm', { onclick: () => ctx.dcSend('acceptFriend', { userId: u.id }) }, 'Aceitar') : null,
              h('button.btn.sm', { onclick: () => ctx.dcSend('removeRelationship', { userId: u.id }) }, r.type === 3 ? 'Recusar' : 'Cancelar'));
          }) : UI.empty('Nenhum pedido pendente.')),
        h('div.sec', null,
          h('h3', null, `Usuários bloqueados (${blocked.length})`),
          blocked.length ? blocked.map((r) => {
            const u = DC.users.get(r.id) || { id: r.id, username: r.id };
            return h('div.dc-role-chk', { style: 'cursor:default;margin-bottom:5px' },
              ctx.avatarEl(u, { size: 'sm' }),
              h('div', { style: 'flex:1;font-weight:600;font-size:13px' }, ctx.displayName(u), h('span', { style: 'font-weight:400;color:var(--dc-text3);margin-left:6px' }, `@${u.username}`)),
              h('button.btn.sm', { onclick: () => ctx.dcSend('removeRelationship', { userId: u.id }) }, 'Desbloquear'));
          }) : UI.empty('Nenhum usuário bloqueado.')));
    } else if (settingsTab === 'appearance') {
      const fsVal = h('span', { style: 'font-size:12px;color:var(--dc-text2);min-width:34px;text-align:right' }, `${settings.dcFontSize || 14}px`);
      const gapVal = h('span', { style: 'font-size:12px;color:var(--dc-text2);min-width:34px;text-align:right' }, `${settings.dcMsgGap ?? 12}px`);
      pane.append(
        h('div.sec', null,
          h('h3', null, 'Tema e Estilo'),
          UI.row('Estilo visual', 'Vidro acompanha o Acrylic/Mica do Solas · Clássico usa cinza fosco Discord',
            UI.seg([['glass', 'Vidro Solas'], ['classic', 'Clássico']], settings.dcTheme || 'glass', (v) => { settings.dcTheme = v; ctx.syncLayoutVars(); save('settings'); })),
          UI.row('Exibição das mensagens', 'Modo compacto mostra mais mensagens por tela',
            UI.seg([['cozy', 'Confortável'], ['compact', 'Compacto']], settings.dcCompact ? 'compact' : 'cozy', (v) => { settings.dcCompact = v === 'compact'; ctx.syncLayoutVars(); save('settings'); })),
          UI.row('Encaixar ao lado das páginas (Split-View)', 'Divide a janela do Solas em vez de abrir como gaveta flutuante',
            UI.toggle(ctx.isDocked(), (v) => ctx.setDocked(v)))),
        h('div.sec', null,
          h('h3', null, 'Tipografia e Espaçamento'),
          UI.row('Tamanho da fonte no chat', 'Ajusta o texto das mensagens ao vivo',
            h('div', { style: 'display:flex;align-items:center;gap:8px' },
              UI.slider({ min: 12, max: 17, step: 1, value: settings.dcFontSize || 14, width: 130, onInput: (v) => { settings.dcFontSize = v; fsVal.textContent = v + 'px'; ctx.syncLayoutVars(); save('settings'); } }),
              fsVal)),
          UI.row('Espaço entre grupos de mensagens', 'Distância vertical entre autores diferentes',
            h('div', { style: 'display:flex;align-items:center;gap:8px' },
              UI.slider({ min: 4, max: 20, step: 2, value: settings.dcMsgGap ?? 12, width: 130, onInput: (v) => { settings.dcMsgGap = v; gapVal.textContent = v + 'px'; ctx.syncLayoutVars(); save('settings'); } }),
              gapVal))),
        h('div.sec', null,
          h('h3', null, 'Cosméticos Nitro e Identidade'),
          UI.row('Exibir molduras de avatar (Avatar Decorations)', 'Mostra molduras animadas/estáticas do Discord nos avatares',
            UI.toggle(settings.dcShowDecos !== false, (v) => { settings.dcShowDecos = v; save('settings'); ctx.renderFeed(); ctx.renderUserBar(); })),
          UI.row('Exibir tags de clã / servidor', 'Mostra a insígnia curta ao lado do nome do usuário',
            UI.toggle(settings.dcShowClan !== false, (v) => { settings.dcShowClan = v; save('settings'); ctx.renderFeed(); }))));
    } else if (settingsTab === 'voice') {
      const vc = DC.voice || {};
      const devs = vc.audioDevices || { inputs: [], outputs: [] };
      const inOpts = [['', 'Padrão do Windows'], ...(devs.inputs || []).map((d) => [d.name, d.default ? `${d.name} (Padrão)` : d.name])];
      const outOpts = [['', 'Padrão do Windows'], ...(devs.outputs || []).map((d) => [d.name, d.default ? `${d.name} (Padrão)` : d.name])];
      const curIn = settings.dcInputDev || '';
      const curOut = settings.dcOutputDev || '';
      const inVol = Math.round((settings.dcInputVol ?? 1) * 100);
      const outVol = Math.round((settings.dcOutputVol ?? 1) * 100);
      const vadTh = settings.dcVadThresh ?? 0.015;
      const vadPct = Math.min(96, Math.max(4, Math.round(Math.pow(vadTh, 0.55) * 100)));

      const pushAudioCfg = () => {
        ctx.dcSend('updateVoiceSettings', {
          inputDevice: settings.dcInputDev || '',
          outputDevice: settings.dcOutputDev || '',
          inputVolume: settings.dcInputVol ?? 1,
          outputVolume: settings.dcOutputVol ?? 1,
          vadThreshold: settings.dcVadThresh ?? 0.015,
          pttMode: !!settings.dcPttMode,
        });
        save('settings');
      };

      const inVolLbl = h('span', { style: 'font-size:12px;color:var(--dc-text2);min-width:40px;text-align:right' }, `${inVol}%`);
      const outVolLbl = h('span', { style: 'font-size:12px;color:var(--dc-text2);min-width:40px;text-align:right' }, `${outVol}%`);
      const threshLine = h('div.dc-mic-thresh#dc-mic-thresh', { style: `left:${vadPct}%` });
      const micFill = h('div.dc-mic-fill#dc-mic-fill', { style: 'width:0%' });

      let capturingPtt = false;
      const pttBtn = h('button.dc-kb-rec', {
        onclick: () => {
          if (capturingPtt) return;
          capturingPtt = true;
          pttBtn.classList.add('recording');
          pttBtn.textContent = 'Pressione tecla ou Mouse4/5…';
          const done = (val) => {
            window.removeEventListener('keydown', onKey, true);
            window.removeEventListener('mousedown', onMouse, true);
            capturingPtt = false;
            pttBtn.classList.remove('recording');
            if (val) {
              settings.dcPttKey = val;
              save('settings');
              ctx.syncDiscordKeybinds();
            }
            pttBtn.textContent = settings.dcPttKey || 'V';
          };
          const onKey = (e) => {
            e.preventDefault(); e.stopPropagation();
            if (e.key === 'Escape') { done(null); return; }
            const k = normalizeSingleKey(e);
            if (k) done(k);
          };
          const onMouse = (e) => {
            if (e.button === 3 || e.button === 4 || e.button === 1) {
              e.preventDefault(); e.stopPropagation();
              done(e.button === 3 ? 'Mouse4' : e.button === 4 ? 'Mouse5' : 'Mouse3');
            }
          };
          window.addEventListener('keydown', onKey, true);
          window.addEventListener('mousedown', onMouse, true);
        },
      }, settings.dcPttKey || 'V');

      const sndVol = Math.round((settings.dcSoundVol ?? 0.85) * 100);
      const sndVolLbl = h('span', { style: 'font-size:12px;color:var(--dc-text2);min-width:40px;text-align:right' }, `${sndVol}%`);

      pane.append(
        h('div.sec', null,
          h('div', { style: 'display:flex;align-items:center;justify-content:space-between;margin-bottom:8px' },
            h('h3', { style: 'margin:0' }, 'Dispositivos de Áudio (WASAPI Nativo)'),
            UI.button('Atualizar lista', { size: 'sm', icon: ctx.DI.refresh, onClick: () => ctx.dcSend('listAudioDevices') })),
          UI.row('Dispositivo de entrada (Microfone)', 'Captura nativa via Windows WASAPI sem WebRTC',
            UI.select(inOpts, curIn, (v) => { settings.dcInputDev = v; pushAudioCfg(); if (vc.micTesting) { ctx.dcSend('micTest', { on: false }); setTimeout(() => ctx.dcSend('micTest', { on: true }), 120); } }, { width: 250 })),
          UI.row('Dispositivo de saída (Fones / Caixas)', 'Reprodução mixada em 48 kHz estéreo com controle individual',
            UI.select(outOpts, curOut, (v) => { settings.dcOutputDev = v; pushAudioCfg(); }, { width: 250 })),
          UI.row('Volume de entrada', 'Ganho aplicado ao seu microfone',
            h('div', { style: 'display:flex;align-items:center;gap:8px' },
              UI.slider({ min: 0, max: 200, step: 5, value: inVol, width: 150, onInput: (v) => { settings.dcInputVol = v / 100; inVolLbl.textContent = v + '%'; pushAudioCfg(); } }),
              inVolLbl)),
          UI.row('Volume de saída', 'Volume geral dos participantes nas chamadas',
            h('div', { style: 'display:flex;align-items:center;gap:8px' },
              UI.slider({ min: 0, max: 200, step: 5, value: outVol, width: 150, onInput: (v) => { settings.dcOutputVol = v / 100; outVolLbl.textContent = v + '%'; pushAudioCfg(); } }),
              outVolLbl))),
        h('div.sec', null,
          h('h3', null, 'Modo de Entrada e Teste de Microfone'),
          UI.row('Modo de ativação', 'Detecção automática de voz (VAD) ou apertar para falar (Push-to-Talk)',
            UI.seg([['vad', 'Detecção de Voz'], ['ptt', 'Push-to-Talk']], settings.dcPttMode ? 'ptt' : 'vad', (v) => {
              settings.dcPttMode = v === 'ptt';
              pushAudioCfg();
              ctx.syncDiscordKeybinds();
              renderSettingsOverlay();
            })),
          settings.dcPttMode
            ? UI.row('Atalho Push-to-Talk', 'Segure esta tecla enquanto estiver em chamada para falar', pttBtn)
            : UI.row('Sensibilidade de voz (limiar VAD)', 'A linha branca no medidor abaixo indica o ponto de ativação',
                UI.slider({
                  min: 2, max: 120, step: 2, value: Math.round(vadTh * 1000), width: 160,
                  onInput: (v) => {
                    settings.dcVadThresh = v / 1000;
                    const p = Math.min(96, Math.max(4, Math.round(Math.pow(settings.dcVadThresh, 0.55) * 100)));
                    threshLine.style.left = `${p}%`;
                    pushAudioCfg();
                  },
                })),
          h('div', { style: 'margin-top:10px;display:flex;flex-direction:column;gap:8px' },
            h('div.dc-mic-meter', null, micFill, threshLine),
            h('div', { style: 'display:flex;align-items:center;justify-content:space-between;gap:10px' },
              h('span', { style: 'font-size:11.5px;color:var(--dc-text3)' },
                vc.micTesting ? 'Captando áudio ao vivo pelo WASAPI… fale para ver o medidor.' : 'Teste seu microfone e ajuste a sensibilidade antes de entrar em call.'),
              UI.button(vc.micTesting ? 'Parar teste' : 'Testar microfone', {
                variant: vc.micTesting ? 'danger' : 'primary',
                size: 'sm',
                icon: XI.mic,
                onClick: () => {
                  vc.micTesting = !vc.micTesting;
                  ctx.dcSend('micTest', { on: vc.micTesting });
                  renderSettingsOverlay();
                },
              })))),
        h('div.sec', null,
          h('h3', null, 'Efeitos Sonoros Oficiais do Discord'),
          UI.row('Ativar sons do Discord', 'Usa os sons originais do Discord (mute, deafen, entrar/sair de call, mensagem)',
            UI.toggle(settings.dcSounds !== false, (v) => { settings.dcSounds = v; save('settings'); })),
          UI.row('Volume dos efeitos sonoros', 'Volume independente dos sons do navegador Solas',
            h('div', { style: 'display:flex;align-items:center;gap:8px' },
              UI.slider({ min: 0, max: 100, step: 5, value: sndVol, width: 150, onInput: (v) => { settings.dcSoundVol = v / 100; sndVolLbl.textContent = v + '%'; save('settings'); } }),
              sndVolLbl)),
          h('div', { style: 'display:flex;gap:6px;flex-wrap:wrap;margin-top:8px' },
            UI.button('Testar Mute', { size: 'sm', onClick: () => ctx.DiscordSound.play('mute') }),
            UI.button('Testar Deafen', { size: 'sm', onClick: () => ctx.DiscordSound.play('deafen') }),
            UI.button('Testar Entrar', { size: 'sm', onClick: () => ctx.DiscordSound.play('join') }),
            UI.button('Testar Mensagem', { size: 'sm', onClick: () => ctx.DiscordSound.play('message') }))),
        h('div.sec', null,
          h('h3', null, 'Motor de Voz Nativo em Rust'),
          UI.row('Protocolo e Criptografia', 'Voice Gateway v8 · AEAD XChaCha20-Poly1305 · DAVE v1 (MLS + SFrame)', UI.badge('DAVE v1 E2EE', 'ok')),
          UI.row('Codec de Áudio', 'Opus 48 kHz Estéreo (2.5–120 ms) + Jitter Buffer + FEC/PLC', UI.badge('Opus Nativo', 'ok'))));
    } else if (settingsTab === 'text') {
      pane.append(
        h('div.sec', null,
          h('h3', null, 'Mídia, GIFs e Embeds'),
          UI.row('Reproduzir GIFs automaticamente', 'Se desligado, GIFs pausam até você passar o mouse por cima',
            UI.toggle(settings.dcAutoGif !== false, (v) => { settings.dcAutoGif = v; save('settings'); ctx.renderFeed(); })),
          UI.row('Exibir prévias de links e embeds', 'Cards ricos de sites, bots e vídeos no chat',
            UI.toggle(settings.dcShowEmbeds !== false, (v) => { settings.dcShowEmbeds = v; save('settings'); ctx.renderFeed(); })),
          UI.row('Exibir reações nas mensagens', 'Pills de emoji abaixo das mensagens',
            UI.toggle(settings.dcShowReactions !== false, (v) => { settings.dcShowReactions = v; save('settings'); ctx.renderFeed(); }))));
    } else if (settingsTab === 'notifications') {
      const mutedGuilds = DC.guilds.filter((g) => ctx.isGuildMuted(g.id));
      pane.append(
        h('div.sec', null,
          h('h3', null, 'Alertas'),
          UI.row('Sons de mensagem', 'Toca som suave ao receber DMs ou @menções', UI.toggle(settings.dcSounds !== false, (v) => { settings.dcSounds = v; save('settings'); })),
          UI.row('Notificações flutuantes do Solas', 'Exibe notificação quando a gaveta estiver fechada', UI.toggle(settings.dcToasts !== false, (v) => { settings.dcToasts = v; save('settings'); }))),
        h('div.sec', null,
          h('h3', null, `Servidores silenciados (${mutedGuilds.length})`),
          mutedGuilds.length ? mutedGuilds.map((g) =>
            h('div.dc-role-chk', { style: 'cursor:default;margin-bottom:5px' },
              h('span', { style: 'flex:1;font-size:13px;font-weight:500' }, g.name),
              h('button.btn.sm', { onclick: () => ctx.dcSend('updateGuildSettings', { guildId: g.id, patch: { muted: false } }) }, 'Reativar')))
            : UI.empty('Nenhum servidor silenciado.')));
    } else if (settingsTab === 'keybinds') {
      const kbList = ctx.getDiscordKeybinds();
      const KB_ACTIONS = [
        ['toggle_mute', 'Alternar Silenciar Microfone (Mute)'],
        ['toggle_deaf', 'Alternar Ensurdecer (Deafen)'],
        ['disconnect_voice', 'Desconectar da chamada de voz'],
        ['push_to_talk', 'Push-to-Talk (Segurar para falar)'],
        ['push_to_mute', 'Push-to-Mute (Segurar para silenciar)'],
        ['toggle_discord', 'Abrir / fechar gaveta do Discord'],
      ];
      const persistKbs = () => {
        save('settings');
        ctx.syncDiscordKeybinds();
      };

      const kbRowsEl = h('div.dc-kb-list', null, ...(kbList.length ? kbList.map((kb, idx) => {
        const isHold = kb.action === 'push_to_talk' || kb.action === 'push_to_mute';
        let recording = false;
        const recBtn = h('button.dc-kb-rec', {
          title: isHold ? 'Clique e aperte uma tecla ou botão lateral do mouse (Mouse4/Mouse5)' : 'Clique e pressione a combinação de teclas (Esc cancela, Backspace limpa)',
          onclick: () => {
            if (recording) return;
            recording = true;
            recBtn.classList.add('recording');
            recBtn.textContent = isHold ? 'Aperte tecla / Mouse4…' : 'Pressione atalho…';
            const stopRec = (newCombo) => {
              window.removeEventListener('keydown', onKey, true);
              window.removeEventListener('mousedown', onMouse, true);
              recording = false;
              recBtn.classList.remove('recording');
              if (newCombo !== undefined) {
                kb.combo = newCombo;
                persistKbs();
              }
              recBtn.textContent = kb.combo || 'Sem atalho';
            };
            const onKey = (e) => {
              e.preventDefault(); e.stopPropagation();
              if (e.key === 'Escape') { stopRec(undefined); return; }
              if (e.key === 'Backspace' && !e.ctrlKey && !e.altKey && !e.shiftKey) { stopRec(''); return; }
              if (isHold) {
                const k = normalizeSingleKey(e);
                if (k) stopRec(k);
              } else {
                const c = formatKeyCombo(e);
                if (c) stopRec(c);
              }
            };
            const onMouse = (e) => {
              if (!isHold) return;
              if (e.button === 3 || e.button === 4 || e.button === 1) {
                e.preventDefault(); e.stopPropagation();
                stopRec(e.button === 3 ? 'Mouse4' : e.button === 4 ? 'Mouse5' : 'Mouse3');
              }
            };
            window.addEventListener('keydown', onKey, true);
            window.addEventListener('mousedown', onMouse, true);
          },
        }, kb.combo || 'Sem atalho');

        return h('div.dc-kb-row', null,
          UI.select(KB_ACTIONS, kb.action, (v) => { kb.action = v; persistKbs(); renderSettingsOverlay(); }, { width: 250 }),
          recBtn,
          UI.toggle(kb.enabled !== false, (v) => { kb.enabled = v; persistKbs(); }),
          h('button.dc-hbtn', {
            title: 'Remover atalho',
            style: 'margin-left:auto;color:var(--dc-red)',
            onclick: () => { kbList.splice(idx, 1); persistKbs(); renderSettingsOverlay(); },
          }, svg(ctx.DI.trash)));
      }) : [UI.empty('Nenhum atalho configurado. Clique em "Adicionar atalho" para criar.')]));

      const navRows = [
        ['Abrir / fechar gaveta do Discord', 'Ctrl+Shift+D'],
        ['Acesso rápido (servidores, canais e DMs)', 'Ctrl+P'],
        ['Buscar mensagens no canal / servidor atual', 'Ctrl+F'],
        ['Canal anterior / próximo canal', 'Alt+↑ / Alt+↓'],
        ['Marcar servidor atual como lido', 'Shift+Esc'],
        ['Editar sua última mensagem no canal', '↑ (campo vazio)'],
        ['Excluir mensagem sem confirmação', 'Shift+Clique'],
        ['Fechar modal / perfil / configurações', 'Esc'],
      ];
      pane.append(
        h('div.sec', null,
          h('div', { style: 'display:flex;align-items:center;justify-content:space-between;gap:10px;margin-bottom:8px;flex-wrap:wrap' },
            h('div', null,
              h('h3', { style: 'margin:0' }, 'Atalhos Globais do Discord'),
              h('div', { style: 'font-size:11.5px;color:var(--dc-text3);margin-top:2px' }, 'Funcionam em todo o Windows — inclusive dentro de jogos em tela cheia e com o Solas na bandeja.')),
            UI.button('Adicionar atalho', {
              variant: 'primary',
              size: 'sm',
              icon: ctx.DI.plus,
              onClick: () => {
                kbList.push({ id: 'kb-' + Date.now(), action: 'toggle_mute', combo: '', enabled: true });
                persistKbs();
                renderSettingsOverlay();
              },
            })),
          kbRowsEl),
        h('div.sec', null,
          h('h3', null, 'Atalhos de Navegação'),
          h('table.dc-key-tbl', null,
            h('tbody', null, ...navRows.map(([desc, k]) => h('tr', null, h('td', null, desc), h('td', null, UI.kbd(k))))))));
    } else if (settingsTab === 'advanced') {
      const st = DC.stats;
      pane.append(
        h('div.sec', null,
          h('h3', null, 'Desenvolvedor e Inicialização'),
          UI.row('Modo Desenvolvedor', 'Adiciona "Copiar ID" em todos os menus de botão direito', UI.toggle(settings.dcDevMode !== false, (v) => { settings.dcDevMode = v; save('settings'); })),
          UI.row('Conectar automaticamente ao abrir o Solas', 'Mantém o Gateway Rust vivo em segundo plano', UI.toggle(settings.dcAutoConnect !== false, (v) => { settings.dcAutoConnect = v; save('settings'); }))),
        h('div.sec', null,
          h('h3', null, 'Telemetria do Motor Rust'),
          h('div#dc-set-stats', { style: 'padding:12px 14px;border-radius:10px;background:var(--dc-card);border:1px solid var(--dc-border);font-size:12.5px;line-height:1.7;color:var(--dc-text2)' },
            st ? [
              `Gateway: ${st.connected ? 'Conectado (zlib-stream TLS)' : 'Desconectado'} · Ping: ${st.ping != null ? st.ping + ' ms' : '—'}`, h('br'),
              `Servidores: ${st.guilds} · DMs: ${st.dms} · Usuários em cache: ${st.users}`, h('br'),
              `Mensagens em RAM (LRU máx. 24 canais): ${st.cachedMessages}`,
            ] : 'Consultando motor Rust…'),
          h('div', { style: 'display:flex;gap:8px;margin-top:12px;flex-wrap:wrap' },
            UI.button('Reconectar Gateway', { icon: ctx.DI.refresh, onClick: () => { ctx.dcSend('reconnect'); toast('Reconectando Gateway…'); } }),
            UI.button('Limpar cache em RAM', { icon: ctx.DI.trash, onClick: () => { DC.messages.clear(); ctx.dcSend('clearCache'); ctx.dcSend('stats'); } }))));
    }

    settingsEl.replaceChildren(nav, pane);
  }

  /* ═══════════════════════════ CAIXA DE ENTRADA (MENÇÕES & NÃO LIDAS) ═══════════════════════════ */
  function closeInbox() {
    if (!inboxEl) return;
    inboxEl.remove();
    inboxEl = null;
  }

  function toggleInbox() {
    if (inboxEl) { closeInbox(); Sound.play('shut'); return; }
    closeMiniProfile();
    inboxEl = h('div.dc-inbox-pop');
    ctx.getDrawerEl().append(inboxEl);
    Sound.play('open');
    if (inboxTab === 'mentions') ctx.dcSend('fetchMentions');
    renderInbox();
  }

  function renderInbox() {
    if (!inboxEl) return;
    const DC = ctx.DC;
    const unreadItems = [];
    for (const dm of DC.dms) {
      if (ctx.isChannelMuted('null', dm.id)) continue;
      if (ctx.isChannelUnread(dm) || ctx.channelMentions(dm.id) > 0) {
        unreadItems.push({ ch: dm, guild: null, title: ctx.dmTitle(dm), sub: 'Mensagem direta', mentions: ctx.channelMentions(dm.id) });
      }
    }
    for (const g of DC.guilds) {
      if (ctx.isGuildMuted(g.id)) continue;
      for (const ch of g.channels || []) {
        if ((ch.type !== 0 && ch.type !== 5) || ch.can_view === false || ctx.isChannelMuted(g.id, ch.id)) continue;
        if (ctx.isChannelUnread(ch) || ctx.channelMentions(ch.id) > 0) {
          unreadItems.push({ ch, guild: g, title: '#' + ch.name, sub: g.name, mentions: ctx.channelMentions(ch.id) });
        }
      }
    }

    const head = h('div.dc-inbox-head', null,
      h('button.dc-ftab' + (inboxTab === 'mentions' ? '.on' : ''), {
        onclick: () => { inboxTab = 'mentions'; Sound.play('tick'); ctx.dcSend('fetchMentions'); renderInbox(); },
      }, 'Menções'),
      h('button.dc-ftab' + (inboxTab === 'unreads' ? '.on' : ''), {
        onclick: () => { inboxTab = 'unreads'; Sound.play('tick'); renderInbox(); },
      }, `Não lidas (${unreadItems.length})`),
      inboxTab === 'unreads' && unreadItems.length ? h('button.btn.sm', {
        style: 'margin-left:auto',
        onclick: () => {
          ctx.markChannelsRead(unreadItems.filter((x) => x.ch.last_message_id).map((x) => ({ channel_id: x.ch.id, message_id: x.ch.last_message_id })));
          renderInbox();
          toast('Tudo marcado como lido!');
        },
      }, 'Marcar tudo lido') : h('button.dc-hbtn', { style: 'margin-left:auto', onclick: closeInbox }, svg(ctx.DI.x)));

    const body = h('div.dc-inbox-body');
    if (inboxTab === 'mentions') {
      if (!inboxMentions) {
        body.append(h('div', { style: 'padding:24px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Buscando menções recentes…'));
      } else if (!inboxMentions.length) {
        body.append(h('div', { style: 'padding:24px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Nenhuma menção recente.'));
      } else {
        for (const m of inboxMentions) {
          body.append(
            h('div.dc-pin-card', {
              onclick: () => { closeInbox(); ctx.selectChannel(m.channel_id); setTimeout(() => ctx.jumpToMessage(m.id), 450); },
            },
              h('div.dc-pin-h', null, ctx.avatarEl(m.author, { size: 'sm' }), h('b', null, ctx.displayName(m.author)), h('small', null, ctx.fmtTime(m.timestamp, true))),
              h('div.dc-pin-txt', null, m.content || '📎 Anexo')));
        }
      }
    } else {
      if (!unreadItems.length) {
        body.append(h('div', { style: 'padding:24px;text-align:center;color:var(--dc-text3);font-size:12.5px' }, 'Tudo em dia! Nenhuma conversa não lida.'));
      } else {
        for (const it of unreadItems.slice(0, 40)) {
          body.append(
            h('div.dc-role-chk', {
              style: 'margin-bottom:5px',
              onclick: () => { closeInbox(); ctx.selectChannel(it.ch.id); },
            },
              h('div', { style: 'flex:1;min-width:0' },
                h('div', { style: 'font-weight:600;font-size:13px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap' }, it.title),
                h('div', { style: 'font-size:11px;color:var(--dc-text3)' }, it.sub)),
              it.mentions > 0 ? h('span.dc-ch-badge', null, String(it.mentions)) : null,
              it.ch.last_message_id ? h('button.dc-hbtn', {
                title: 'Marcar como lido',
                onclick: (e) => {
                  e.stopPropagation();
                  ctx.markChannelsRead([{ channel_id: it.ch.id, message_id: it.ch.last_message_id }]);
                  renderInbox();
                },
              }, svg(XI.check)) : null));
        }
      }
    }
    inboxEl.replaceChildren(head, body);
  }

  /* ═══════════════════════════ EVENTOS DO MOTOR RUST ═══════════════════════════ */
  function handleEvent(ev, d) {
    switch (ev) {
      case 'profile': {
        if (d.user?.id) {
          const prev = ctx.DC.users.get(d.user.id) || {};
          ctx.DC.users.set(d.user.id, Object.assign({}, prev, d.user));
          const key = `${d.user.id}:${d.guild_id || ''}`;
          ctx.DC.profileCache.set(key, d);
          if (miniProfEl && miniProfState?.uid === d.user.id) {
            paintMiniProfile(miniProfEl, d.user.id, miniProfState.guildId, d);
            positionMiniProfile(miniProfEl, miniProfState.anchor);
          }
          if (fullProfState?.uid === d.user.id && fullProfState.card?.isConnected) {
            paintFullProfile(d);
          }
        }
        return true;
      }
      case 'mutualFriends':
        if (fullProfState && fullProfState.uid === d.user_id && fullProfState.card?.isConnected) {
          fullProfState.mutualFriends = d.users || [];
          const cached = ctx.DC.profileCache.get(`${fullProfState.uid}:${fullProfState.guildId || ''}`) || null;
          paintFullProfile(cached);
        }
        return true;
      case 'bans':
        if (bansModalState && bansModalState.guildId === d.guild_id) {
          bansModalState.bans = d.bans || [];
          renderBansList();
        }
        return true;
      case 'unbanned':
        if (bansModalState && bansModalState.guildId === d.guild_id) {
          bansModalState.bans = bansModalState.bans.filter((b) => b.user.id !== d.user_id);
          renderBansList();
        }
        toast('Usuário desbanido!');
        return true;
      case 'inviteCreated':
        if (inviteModalState?.outEl?.isConnected) {
          inviteModalState.outEl.replaceChildren(
            h('div', { style: 'display:flex;gap:8px;align-items:center;padding:8px 10px;border-radius:8px;background:var(--dc-card);border:1px solid var(--dc-border-s)' },
              h('code', { style: 'flex:1;font-size:12.5px;user-select:text' }, d.url),
              h('button.btn.primary.sm', { onclick: () => { navigator.clipboard.writeText(d.url); toast('Link de convite copiado!'); Sound.play('star'); } }, 'Copiar')));
        }
        navigator.clipboard.writeText(d.url || '').catch(() => {});
        toast(`Convite criado e copiado: ${d.url}`);
        Sound.play('star');
        return true;
      case 'mentions':
        inboxMentions = d.messages || [];
        if (inboxEl && inboxTab === 'mentions') renderInbox();
        return true;
      case 'meUpdated':
        if (ctx.DC.me) {
          if (d.user) Object.assign(ctx.DC.me, d.user);
          if (d.bio !== undefined && d.bio !== null) ctx.DC.me.bio = d.bio;
          if (d.pronouns !== undefined && d.pronouns !== null) ctx.DC.me.pronouns = d.pronouns;
          if (d.accent_color !== undefined) ctx.DC.me.accent_color = d.accent_color;
        }
        profDraft = null;
        ctx.renderUserBar();
        if (settingsEl) renderSettingsOverlay();
        if (d.notice) { toast(d.notice); Sound.play('star'); }
        return true;
      case 'myNickUpdated':
        if (d.nick) ctx.DC.myGuildNicks.set(d.guild_id, d.nick);
        else ctx.DC.myGuildNicks.delete(d.guild_id);
        toast('Apelido no servidor salvo!');
        Sound.play('star');
        return true;
      case 'threadCreated':
        if (d.thread?.id) {
          const g = ctx.DC.guildMap.get(d.thread.guild_id);
          if (g) {
            g.threads ||= [];
            if (!g.threads.some((t) => t.id === d.thread.id)) g.threads.push(d.thread);
            ctx.renderSidebar();
          }
          ctx.selectChannel(d.thread.id);
          toast(`Tópico "${d.thread.name}" criado!`);
        }
        return true;
      case 'notice':
        if (d.message) { toast(d.message); Sound.play('star'); }
        return true;
      case 'dmOpened':
        if (pendingQuickDm && d.channel?.id) {
          const q = pendingQuickDm;
          pendingQuickDm = null;
          const nonce = String(Date.now()) + String(Math.floor(Math.random() * 1000));
          ctx.dcSend('sendMessage', { channelId: d.channel.id, content: q.content, nonce });
          toast('Mensagem enviada!');
        }
        return false; // deixa discord.js abrir a DM normalmente
      case 'audioDevices':
        if (ctx.DC.voice) ctx.DC.voice.audioDevices = d;
        if (settingsEl && settingsTab === 'voice') renderSettingsOverlay();
        return true;
      case 'micLevel': {
        if (d.error) toast(d.error);
        const bar = document.getElementById('dc-mic-fill');
        if (bar) {
          const pct = Math.min(100, Math.round(Math.pow(Math.max(0, d.level || 0), 0.55) * 100));
          bar.style.width = `${pct}%`;
        }
        return true;
      }
      case 'stats':
        if (settingsEl && settingsTab === 'advanced') renderSettingsOverlay();
        return false;
      case 'guildSettings':
      case 'relationshipUpsert':
      case 'relationshipDelete':
        if (settingsEl && (settingsTab === 'notifications' || settingsTab === 'friends')) renderSettingsOverlay();
        return false;
    }
    return false;
  }

  function handleEscape() {
    if (settingsEl) { closeSettingsOverlay(); return true; }
    if (miniProfEl) { closeMiniProfile(); return true; }
    if (inboxEl) { closeInbox(); return true; }
    return false;
  }

  function closeAll() {
    closeMiniProfile();
    closeInbox();
    stopMicTestIfActive();
    if (settingsEl) { settingsEl.remove(); settingsEl = null; }
  }

  return {
    init,
    PERM,
    XI,
    hasPerm,
    buildClanTag,
    profileBannerUrl,
    makeBannerImg,
    openMiniProfile,
    closeMiniProfile,
    openFullProfile,
    openSettingsOverlay,
    closeSettingsOverlay,
    openDaveCodeModal,
    openNewDmModal,
    toggleInbox,
    closeInbox,
    userContextMenu,
    guildContextMenu,
    folderContextMenu,
    channelContextMenu,
    dmContextMenu,
    messageContextMenu,
    markGuildRead,
    handleEvent,
    handleEscape,
    closeAll,
    isMiniProfileOpen: () => !!miniProfEl,
  };
})();
