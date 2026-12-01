//! Tokens visuais do design aprovado no WebView (ui/web/app.css).
//! Os valores são os mesmos das variáveis CSS (`--bg-guilds`, `--bg-side`, ...),
//! para que a versão GPUI e a versão WebView fiquem visualmente iguais.
#![allow(dead_code)]

/// Trilho de servidores (--bg-guilds).
pub const BG_GUILDS: u32 = 0x1e1f22;
/// Barra lateral de canais e lista de membros (--bg-side).
pub const BG_SIDE: u32 = 0x2b2d31;
/// Área de conversa (--bg-chat).
pub const BG_CHAT: u32 = 0x313338;
/// Caixa de digitação (--bg-input).
pub const BG_INPUT: u32 = 0x383a40;
/// Hover de linhas (--bg-hover).
pub const BG_HOVER: u32 = 0x35373c;
/// Linha ativa (--bg-active).
pub const BG_ACTIVE: u32 = 0x404249;
/// Cartões flutuantes, popouts e menus (--bg-floating).
pub const BG_FLOATING: u32 = 0x111214;
/// Painel do usuário na base da barra lateral (--bg-user).
pub const BG_USER: u32 = 0x232428;
/// Linhas divisórias (--divider).
pub const DIVIDER: u32 = 0x3f4147;
/// Separador sob cabeçalhos (sombra 0 1px 0 rgba(4,4,5,.2) sobre o fundo).
pub const BORDER_DARK: u32 = 0x1f2023;
/// Bordas de código e de anexos (#1e1f22).
pub const CODE_BORDER: u32 = 0x1e1f22;
/// Fundo de bloco de código (#2b2d31).
pub const CODE_BG: u32 = 0x2b2d31;
/// Barra de embed sem cor definida (#4e5058).
pub const EMBED_BORDER: u32 = 0x4e5058;
/// Hover de botões secundários (#4e5058).
pub const BUTTON_HOVER: u32 = 0x4e5058;
/// Fundo de botões de bot (cmp-btn secondary, #4e5058).
pub const BUTTON_SECONDARY: u32 = 0x4e5058;
/// Menção (.mention: rgba(88,101,242,.3) sobre o fundo) e texto da menção (#c9cdfb).
pub const MENTION_BG: u32 = 0x5865f24d;
pub const MENTION_TEXT: u32 = 0xc9cdfb;

pub const TEXT: u32 = 0xdbdee1;
pub const TEXT_STRONG: u32 = 0xf2f3f5;
pub const TEXT_2: u32 = 0xb5bac1;
pub const TEXT_MUTED: u32 = 0x949ba4;
pub const WHITE: u32 = 0xffffff;

pub const BRAND: u32 = 0x5865f2;
pub const BRAND_HOVER: u32 = 0x4752c4;
pub const GREEN: u32 = 0x23a559;
pub const GREEN_DARK: u32 = 0x248046;
pub const YELLOW: u32 = 0xf0b232;
pub const RED: u32 = 0xf23f43;
pub const DANGER: u32 = 0xda373c;
pub const DANGER_HOVER: u32 = 0xa1262a;
pub const LINK: u32 = 0x00a8fc;
pub const OFFLINE: u32 = 0x80848e;
