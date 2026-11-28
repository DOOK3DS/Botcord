//! Peças visuais reutilizáveis, com as medidas do WebView aprovado.

use gpui::prelude::*;
use gpui::{div, img, px, rgb, rgba, AnyElement, App, ClickEvent, FontWeight, ImageSource, SharedString, Window};

use super::icons;
use super::theme::*;
use crate::models::Guild;

/// Ícone de 20px por padrão; `size` em pixels lógicos.
pub fn icon(name: &'static str, size: f32, color: u32) -> impl IntoElement {
    gpui::svg()
        .path(icons::path(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// Cor padrão de avatar sem foto, escolhida pelo ID (como as cores padrão do Discord).
pub fn default_avatar_color(id: &str) -> u32 {
    const PALETTE: [u32; 5] = [0x5865f2, 0x57f287, 0xfee75c, 0xeb459e, 0xed4245];
    let sum: usize = id.bytes().map(|b| b as usize).sum();
    PALETTE[sum % PALETTE.len()]
}

fn status_dot(status: &str, size: f32, ring: u32) -> impl IntoElement {
    let color = match status {
        "online" => GREEN,
        "idle" => YELLOW,
        "dnd" => RED,
        _ => OFFLINE,
    };
    let large = size >= 32.0;
    let dot = div()
        .absolute()
        .right(px(-2.))
        .bottom(px(-2.))
        .size(px(if large { 14. } else { 10. }))
        .rounded_full()
        .bg(rgb(color))
        .border_color(rgb(ring));
    if large { dot.border_3() } else { dot.border_2() }
}

/// Avatar circular: foto do CDN quando existe, senão iniciais em cor padrão.
/// `status` desenha o indicador de presença; `ring` é a cor do fundo da região (recorte do ponto).
pub fn avatar(
    user_id: &str,
    hash: Option<&str>,
    name: &str,
    size: f32,
    status: Option<&str>,
    ring: u32,
    bot: bool,
) -> AnyElement {
    let content = match hash.filter(|value| !value.is_empty()) {
        Some(hash) => {
            let extension = if hash.starts_with("a_") { "gif" } else { "png" };
            let url = format!("https://cdn.discordapp.com/avatars/{user_id}/{hash}.{extension}?size=80");
            img(ImageSource::from(SharedString::from(url)))
                .size(px(size))
                .rounded_full()
                .into_any_element()
        }
        None => {
            let initial = name.chars().next().unwrap_or('D').to_uppercase().to_string();
            div()
                .size(px(size))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(if bot { BRAND } else { default_avatar_color(user_id) }))
                .text_color(rgb(WHITE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px((size * 0.42).round()))
                .child(initial)
                .into_any_element()
        }
    };
    let mut root = div().relative().size(px(size)).flex_none().rounded_full().child(content);
    if let Some(status) = status {
        root = root.child(status_dot(status, size, ring));
    }
    root.into_any_element()
}

/// Ícone do servidor: imagem do CDN ou letra inicial (o contêiner corta o formato).
pub fn guild_content(guild: &Guild, size: f32) -> AnyElement {
    if let Some(hash) = guild.icon.as_deref().filter(|value| !value.is_empty()) {
        let extension = if hash.starts_with("a_") { "gif" } else { "png" };
        let url = format!("https://cdn.discordapp.com/icons/{}/{hash}.{extension}?size=96", guild.id);
        img(ImageSource::from(SharedString::from(url)))
            .size(px(size))
            .into_any_element()
    } else {
        let letter = guild.name.chars().next().unwrap_or('D').to_uppercase().to_string();
        div()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(TEXT))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(15.))
            .child(letter)
            .into_any_element()
    }
}

/// Botão de ícone de 32px (barra do chat, painel do usuário, cabeçalhos).
pub fn icon_button(
    id: &'static str,
    name: &'static str,
    color: u32,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(32.))
        .rounded(px(4.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|style| style.bg(rgba(0x4e505899)))
        .child(icon(name, 20., color))
        .on_click(on_click)
}

/// Botão secundário (32px, fundo --bg-active), usado nos painéis.
pub fn tool_button(
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: SharedString = label.into();
    div()
        .id(label.to_string())
        .h(px(32.))
        .px(px(14.))
        .rounded(px(3.))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(BG_ACTIVE))
        .hover(|style| style.bg(rgb(BUTTON_HOVER)))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT_STRONG))
        .cursor_pointer()
        .child(label)
        .on_click(on_click)
}

/// Botão principal de largura total (azul da marca).
pub fn primary_button(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w_full()
        .h(px(44.))
        .rounded(px(3.))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(BRAND))
        .hover(|style| style.bg(rgb(BRAND_HOVER)))
        .text_size(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(WHITE))
        .cursor_pointer()
        .child(label)
        .on_click(on_click)
}

/// Linha de configuração com interruptor (verde quando ligado).
pub fn switch_row(
    label: &'static str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(label)
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(14.))
                .text_color(rgb(TEXT))
                .child(label),
        )
        .child(
            div()
                .relative()
                .w(px(40.))
                .h(px(24.))
                .flex_none()
                .rounded_full()
                .bg(rgb(if active { GREEN } else { BG_ACTIVE }))
                .child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .left(px(if active { 20. } else { 4. }))
                        .size(px(16.))
                        .rounded_full()
                        .bg(rgb(WHITE)),
                ),
        )
}
