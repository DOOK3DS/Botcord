//! Montagem da interface GPUI com o design aprovado no WebView (ui/web/app.css e app.js).
//!
//! Este arquivo só decide o que é desenhado. Estado, comandos e eventos ficam em
//! ui_gpui.rs e são chamados daqui sem alteração de comportamento.

use base64::Engine as _;
use gpui::prelude::*;
use gpui::{
    div, img, px, rgb, rgba, AnyElement, App, ClickEvent, Context, Div, FontWeight, HighlightStyle, ImageSource,
    IntoElement, SharedString, Stateful, StyledText, Window,
};
use super::image_edit;
use gpui::Entity;
use gpui_component::input::{Input, InputState, Textarea};

use super::theme::*;
use super::widgets::{
    avatar, close_button, guild_content, header_button, icon, icon_button, option_row, primary_button,
    secondary_button, small_primary_button, switch_row, tool_button,
};
use super::{BotcordUi, ComposerPanel, GsTab, VoiceUser};
use crate::admin::AdminAction;
use crate::events::UiCommand;
use crate::models::{Attachment, Channel, DiscordMessage, DiscordUser, DmChannel, Member, MessageAuthor, Role};

// ---------------------------------------------------------------------------
// Funções auxiliares de texto, tempo e mídia
// ---------------------------------------------------------------------------

fn display_name(author: &MessageAuthor) -> String {
    author
        .global_name
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| author.username.clone())
}

fn user_name(user: &DiscordUser) -> String {
    user.global_name
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| user.username.clone())
}

fn dm_title(dm: &DmChannel) -> String {
    if let Some(name) = dm.name.clone().filter(|value| !value.is_empty()) {
        return name;
    }
    let names: Vec<String> = dm.recipients.iter().map(display_name).collect();
    if names.is_empty() {
        "Conversa vazia".to_owned()
    } else {
        names.join(", ")
    }
}

fn is_offline(status: &str) -> bool {
    status.is_empty() || status == "offline" || status == "invisible"
}

fn member_status(status: &str) -> &str {
    if is_offline(status) { "offline" } else { status }
}

/// Data e hora do Discord (ISO 8601) convertidas para o fuso local, como toLocaleTimeString no WebView.
fn local_time(timestamp: &str) -> Option<chrono::DateTime<chrono::Local>> {
    chrono::DateTime::parse_from_rfc3339(timestamp)
        .ok()
        .map(|value| value.with_timezone(&chrono::Local))
}

/// "HH:MM" no horário local.
fn time_hm(timestamp: &str) -> String {
    match local_time(timestamp) {
        Some(time) => time.format("%H:%M").to_string(),
        None => timestamp.get(11..16).unwrap_or("").to_owned(),
    }
}

/// "DD/MM/AAAA HH:MM" no horário local (cabeçalho da mensagem ao passar o mouse).
fn time_full(timestamp: &str) -> String {
    match local_time(timestamp) {
        Some(time) => time.format("%d/%m/%Y %H:%M").to_string(),
        None => time_hm(timestamp),
    }
}

/// Dia local usado para separar as mensagens por data.
fn day_key(timestamp: &str) -> String {
    match local_time(timestamp) {
        Some(time) => time.format("%Y-%m-%d").to_string(),
        None => timestamp.get(0..10).unwrap_or("").to_owned(),
    }
}

fn day_label(timestamp: &str) -> String {
    match local_time(timestamp) {
        Some(time) => time.format("%d/%m/%Y").to_string(),
        None => timestamp.get(0..10).unwrap_or("").to_owned(),
    }
}

fn minute_of_day(timestamp: &str) -> Option<i64> {
    let time = local_time(timestamp)?;
    use chrono::Timelike;
    Some(i64::from(time.hour()) * 60 + i64::from(time.minute()))
}

/// Mensagens seguidas do mesmo autor, no mesmo dia e com menos de 7 minutos, ficam agrupadas.
fn groups_together(previous: &DiscordMessage, current: &DiscordMessage) -> bool {
    if day_key(&previous.timestamp) != day_key(&current.timestamp) || previous.author.id != current.author.id {
        return false;
    }
    match (minute_of_day(&previous.timestamp), minute_of_day(&current.timestamp)) {
        (Some(before), Some(after)) => after >= before && after - before < 7,
        _ => false,
    }
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn format_duration(seconds: f64) -> String {
    let total = seconds.round().max(0.0) as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// Separa o texto em trechos normais e blocos de código ```...```.
/// Retorna (é_código, texto). Se o bloco começa com uma linha de linguagem, ela é removida.
fn code_segments(text: &str) -> Vec<(bool, String)> {
    let mut segments = Vec::new();
    for (index, part) in text.split("```").enumerate() {
        if index % 2 == 0 {
            if !part.trim().is_empty() {
                segments.push((false, part.trim_matches('\n').to_owned()));
            }
        } else {
            let mut code = part;
            if let Some((first, rest)) = part.split_once('\n') {
                if !first.trim().is_empty() && !first.trim().contains(' ') {
                    code = rest;
                }
            }
            segments.push((true, code.trim_matches('\n').to_owned()));
        }
    }
    segments
}

/// Troca emojis personalizados `<:nome:id>` por `:nome:` para não mostrar a sintaxe crua.
fn plain_emoji(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        if tail.starts_with("<:") || tail.starts_with("<a:") {
            if let Some(end) = tail.find('>') {
                let inner = &tail[..end];
                let name = inner
                    .trim_start_matches("<a:")
                    .trim_start_matches("<:")
                    .split(':')
                    .next()
                    .unwrap_or("");
                out.push_str(&format!(":{name}:"));
                rest = &tail[end + 1..];
                continue;
            }
        }
        out.push('<');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

/// Marcas invisíveis que `message_text` põe em volta das menções, para destacá-las na hora de desenhar.
const MENTION_START: char = '\u{1}';
const MENTION_END: char = '\u{2}';

fn bold_style() -> HighlightStyle {
    HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() }
}

fn code_style() -> HighlightStyle {
    HighlightStyle { background_color: Some(rgb(CODE_BG).into()), ..Default::default() }
}

fn mention_style() -> HighlightStyle {
    HighlightStyle {
        color: Some(rgb(MENTION_TEXT).into()),
        background_color: Some(rgba(MENTION_BG).into()),
        font_weight: Some(FontWeight::MEDIUM),
        ..Default::default()
    }
}

/// Texto com **negrito**, `código` e menções destacadas (como o WebView). Marcações sem fechamento ficam como texto.
fn rich_text(text: &str) -> StyledText {
    let mut out = String::new();
    let mut runs: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    let mut bold_from: Option<usize> = None;
    let mut code_from: Option<usize> = None;
    let mut mention_from: Option<usize> = None;
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if rest.starts_with("**") {
            match bold_from.take() {
                Some(start) => runs.push((start..out.len(), bold_style())),
                None => bold_from = Some(out.len()),
            }
            rest = &rest[2..];
        } else if ch == '`' {
            match code_from.take() {
                Some(start) => runs.push((start..out.len(), code_style())),
                None => code_from = Some(out.len()),
            }
            rest = &rest[1..];
        } else if ch == MENTION_START {
            mention_from = Some(out.len());
            rest = &rest[ch.len_utf8()..];
        } else if ch == MENTION_END {
            if let Some(start) = mention_from.take() {
                runs.push((start..out.len(), mention_style()));
            }
            rest = &rest[ch.len_utf8()..];
        } else {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    // O GPUI exige trechos ordenados e sem sobreposição: mantém o primeiro de cada par conflitante.
    runs.sort_by_key(|(range, _)| range.start);
    let mut kept: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    let mut last_end = 0;
    for (range, style) in runs {
        if range.start >= last_end && range.start < range.end {
            last_end = range.end;
            kept.push((range, style));
        }
    }
    StyledText::new(out).with_highlights(kept)
}

/// Remove as marcas de menção (usado dentro de blocos de código, onde não há formatação).
fn strip_marks(text: &str) -> String {
    text.chars().filter(|ch| *ch != MENTION_START && *ch != MENTION_END).collect()
}

/// Barras da forma de onda de uma mensagem de voz (base64, 1 byte por amostra).
fn waveform_bars(encoded: &str) -> Vec<f32> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).unwrap_or_default();
    if bytes.is_empty() {
        return Vec::new();
    }
    let step = (bytes.len() / 48).max(1);
    bytes
        .iter()
        .step_by(step)
        .take(48)
        .map(|value| 4.0 + (f32::from(*value) / 255.0) * 22.0)
        .collect()
}

fn rail_item(
    id: String,
    active: bool,
    content: AnyElement,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let group = format!("rail-{id}");
    // Indicador lateral: 40px quando ativo, 20px no hover (como ::before do WebView).
    let pill = div().absolute().left(px(-14.)).w(px(8.)).rounded(px(4.)).bg(rgb(TEXT_STRONG));
    let pill = if active {
        pill.top(px(4.)).h(px(40.))
    } else {
        pill.top(px(24.)).h(px(0.)).group_hover(group.clone(), |style| style.top(px(14.)).h(px(20.)))
    };
    let button = div()
        .id(id)
        .size(px(48.))
        .rounded(px(if active { 16. } else { 24. }))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(rgb(if active { BRAND } else { BG_CHAT }));
    let button = if active {
        button
    } else {
        button.hover(|style| style.bg(rgb(BRAND)).rounded(px(16.)))
    };
    div()
        .group(group)
        .relative()
        .w(px(48.))
        .h(px(48.))
        .flex_none()
        .child(pill)
        .child(button.child(content).on_click(on_click))
}

fn row_base(id: String, active: bool) -> Stateful<Div> {
    let row = div()
        .id(id)
        .h(px(34.))
        .my(px(1.))
        .px(px(8.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .gap_2()
        .min_w_0()
        .cursor_pointer();
    if active {
        row.bg(rgb(BG_ACTIVE))
    } else {
        row.hover(|style| style.bg(rgb(BG_HOVER)))
    }
}

fn empty_note(text: &'static str) -> impl IntoElement {
    div()
        .px(px(8.))
        .py(px(12.))
        .text_size(px(14.))
        .text_color(rgb(TEXT_MUTED))
        .child(text)
}

fn note(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .text_color(rgb(TEXT_MUTED))
        .child(text.into())
}

fn section_label(text: &'static str) -> impl IntoElement {
    div()
        .pt(px(12.))
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(TEXT_2))
        .child(text)
}

fn header_title(text: String) -> impl IntoElement {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_STRONG))
        .child(text)
}

fn bot_tag() -> impl IntoElement {
    div()
        .px(px(4.))
        .py(px(1.))
        .rounded(px(3.))
        .bg(rgb(BRAND))
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(WHITE))
        .child("APP")
}

fn day_divider(label: String) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .mx(px(16.))
        .mt(px(20.))
        .mb(px(8.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(div().flex_1().h(px(1.)).bg(rgb(DIVIDER)))
        .child(div().px(px(8.)).child(label))
        .child(div().flex_1().h(px(1.)).bg(rgb(DIVIDER)))
}

fn empty_state(title: &'static str, text: &'static str) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(32.))
        .gap_2()
        .child(
            div()
                .size(px(68.))
                .rounded_full()
                .bg(rgb(BG_ACTIVE))
                .flex()
                .items_center()
                .justify_center()
                .mb(px(8.))
                .child(icon("hash", 36., TEXT_STRONG)),
        )
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_STRONG))
                .child(title),
        )
        .child(div().text_size(px(14.)).text_color(rgb(TEXT_MUTED)).child(text))
}

fn attachment_card(attachment: &Attachment) -> impl IntoElement {
    let kind = attachment.content_type.as_deref().unwrap_or("");
    let label = if kind.starts_with("video/") {
        "Vídeo"
    } else if kind.starts_with("audio/") {
        "Áudio"
    } else {
        "Arquivo"
    };
    let meta = match attachment.size {
        Some(size) => format!("{label} · {}", format_size(size)),
        None => label.to_owned(),
    };
    div()
        .mt(px(6.))
        .max_w(px(420.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(6.))
        .bg(rgb(BG_SIDE))
        .border_1()
        .border_color(rgb(CODE_BORDER))
        .flex()
        .items_center()
        .gap_3()
        .min_w_0()
        .child(icon("file", 32., TEXT_2))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(LINK))
                        .child(attachment.filename.clone()),
                )
                .child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED)).child(meta)),
        )
}

/// Mensagem de voz: botão, forma de onda e duração (como `.voice-msg` do WebView).
fn voice_card(attachment: &Attachment) -> impl IntoElement {
    let bars = attachment.waveform.as_deref().map(waveform_bars).unwrap_or_default();
    let mut wave = div().flex_1().min_w_0().h(px(28.)).flex().items_center().gap(px(2.));
    for height in bars {
        wave = wave.child(div().w(px(3.)).h(px(height)).rounded(px(2.)).bg(rgb(BRAND)));
    }
    let duration = attachment.duration_secs.map(format_duration).unwrap_or_default();
    div()
        .mt(px(6.))
        .max_w(px(420.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(rgb(BG_SIDE))
        .flex()
        .items_center()
        .gap_3()
        .min_w_0()
        .child(
            div()
                .size(px(32.))
                .rounded_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(BRAND))
                .child(icon("speaker", 16., WHITE)),
        )
        .child(wave)
        .child(div().flex_none().text_size(px(12.)).text_color(rgb(TEXT_MUTED)).child(duration))
}

/// Linhas de botões de componentes (mensagens de bot e webhook). Só exibem o rótulo.
fn component_rows(components: &[serde_json::Value]) -> impl IntoElement {
    let mut column = div().mt(px(6.)).flex().flex_col().gap_1();
    for row in components {
        let mut line = div().flex().flex_row().flex_wrap().gap_2();
        for button in row.get("components").and_then(|value| value.as_array()).into_iter().flatten() {
            let label = button.get("label").and_then(|value| value.as_str()).unwrap_or("Botão").to_owned();
            let style = button.get("style").and_then(|value| value.as_u64()).unwrap_or(2);
            let (background, text) = match style {
                1 => (BRAND, WHITE),
                3 => (GREEN_DARK, WHITE),
                4 => (DANGER, WHITE),
                5 => (BG_ACTIVE, TEXT),
                _ => (BUTTON_SECONDARY, WHITE),
            };
            line = line.child(
                div()
                    .h(px(32.))
                    .px(px(14.))
                    .rounded(px(3.))
                    .flex()
                    .items_center()
                    .bg(rgb(background))
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(text))
                    .child(label),
            );
        }
        column = column.child(line);
    }
    column
}

fn floating_card() -> Div {
    div()
        .rounded(px(8.))
        .bg(rgb(BG_FLOATING))
        .border_1()
        .border_color(rgb(BG_ACTIVE))
        .shadow_lg()
}

/// Campo de texto com o fundo --bg-input do WebView (o componente do GPUI traz borda e fundo próprios).
fn text_field(state: &Entity<InputState>, masked: bool) -> impl IntoElement {
    let input = Input::new(state).appearance(false).w_full();
    let input = if masked { input.mask_toggle() } else { input };
    div()
        .w_full()
        .min_h(px(32.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(3.))
        .bg(rgb(BG_INPUT))
        .text_size(px(14.))
        .text_color(rgb(TEXT))
        .child(input)
}

/// Campo de texto sem máscara (pesquisa do cabeçalho, com o mesmo fundo dos demais).
fn text_field_plain(state: &Entity<InputState>) -> impl IntoElement {
    Input::new(state).appearance(false).w_full()
}

/// Cartão modal centralizado sobre um véu escuro (configurações de voz e administração).
fn modal_backdrop() -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(rgba(0x00000099))
        .flex()
        .items_center()
        .justify_center()
}

// ---------------------------------------------------------------------------
// Telas
// ---------------------------------------------------------------------------

impl BotcordUi {
    pub(super) fn render_login(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let remember = self.remember_token;
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(BG_CHAT))
            .text_color(rgb(TEXT))
            .child(
                div()
                    .w(px(480.))
                    .p(px(32.))
                    .rounded(px(5.))
                    .bg(rgb(BG_SIDE))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().flex().justify_center().child(icon("logo", 56., TEXT_STRONG)))
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_STRONG))
                            .text_center()
                            .child("Entrar com bot oficial"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(rgb(TEXT_2))
                            .text_center()
                            .child("Seu painel desktop para gerenciar comunidades com um bot oficial do Discord."),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_MUTED))
                            .child("TOKEN DO BOT"),
                    )
                    .child(text_field(&self.token_input, true))
                    .child(
                        div()
                            .id("remember-token")
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.remember_token = !this.remember_token;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .size(px(16.))
                                    .rounded(px(3.))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(rgb(if remember { BRAND } else { BG_GUILDS }))
                                    .child(if remember {
                                        icon("check", 12., WHITE).into_any_element()
                                    } else {
                                        div().into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .text_color(rgb(TEXT_2))
                                    .child("Lembrar token neste computador (Gerenciador de Credenciais)"),
                            ),
                    )
                    .child(primary_button(
                        "connect-button",
                        "Conectar ao Discord",
                        cx.listener(|this, _, window, cx| this.connect(window, cx)),
                    ))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(TEXT_MUTED))
                            .child("Somente tokens de bot criados no Discord Developer Portal. Tokens de usuário não são aceitos."),
                    )
                    .child(div().text_size(px(14.)).text_color(rgb(TEXT_2)).child(self.status.clone())),
            )
    }

    pub(super) fn render_workspace(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut overlays: Vec<AnyElement> = Vec::new();
        if self.show_profile {
            overlays.push(self.render_profile_panel(cx).into_any_element());
        }
        if self.show_settings {
            overlays.push(self.render_settings_modal(cx).into_any_element());
        }
        if self.show_admin && self.selected_guild.is_some() {
            overlays.push(self.render_admin_modal(cx).into_any_element());
        }
        if self.image_editor.is_some() {
            overlays.push(self.render_image_editor(cx));
        }
        div()
            .size_full()
            .relative()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .bg(rgb(BG_CHAT))
            .text_color(rgb(TEXT))
            .child(self.render_server_rail(cx))
            .child(self.render_sidebar(cx))
            .child(self.render_center(cx))
            .child(self.render_members_panel(cx))
            .children(overlays)
    }

    fn members_visible(&self) -> bool {
        self.show_members && !self.show_dms && self.selected_guild.is_some() && self.selected_channel.is_some()
    }

    // -- Trilho de servidores ------------------------------------------------

    fn render_server_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let home_active = self.show_dms;
        let selected = self.selected_guild.clone();
        let mut list = div()
            .id("guild-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .gap_2();
        for guild in self.guilds.clone() {
            let active = !home_active && selected.as_deref() == Some(guild.id.as_str());
            let id = guild.id.clone();
            list = list.child(rail_item(
                format!("guild-{}", guild.id),
                active,
                guild_content(&guild, 48.),
                cx.listener(move |this, _, _, cx| this.open_guild(id.clone(), cx)),
            ));
        }
        let home = rail_item(
            "dm-home".to_owned(),
            home_active,
            icon("logo", 28., WHITE).into_any_element(),
            cx.listener(|this, _, _, cx| this.ui_open_dm_home(cx)),
        );
        div()
            .w(px(72.))
            .h_full()
            .flex_none()
            .min_h_0()
            .bg(rgb(BG_GUILDS))
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py(px(12.))
            .child(home)
            .child(div().w(px(32.)).h(px(2.)).rounded(px(1.)).bg(rgb(BG_CHAT)).flex_none())
            .child(list)
    }

    // -- Barra lateral ---------------------------------------------------------

    fn selected_guild_name(&self) -> Option<String> {
        self.selected_guild
            .as_ref()
            .and_then(|id| self.guilds.iter().find(|guild| &guild.id == id))
            .map(|guild| guild.name.clone())
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.show_dms {
            "Mensagens diretas".to_owned()
        } else {
            self.selected_guild_name().unwrap_or_else(|| "Selecione um servidor".to_owned())
        };
        let server_action = if !self.show_dms && self.selected_guild.is_some() {
            icon_button(
                "server-settings",
                "gear",
                TEXT_2,
                cx.listener(|this, _, _, cx| this.ui_toggle_admin(cx)),
            )
            .into_any_element()
        } else {
            div().into_any_element()
        };
        let header = div()
            .h(px(48.))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .min_w_0()
            .border_b_1()
            .border_color(rgb(BORDER_DARK))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_STRONG))
                    .child(title),
            )
            .child(server_action);
        div()
            .w(px(240.))
            .flex_none()
            .h_full()
            .min_h_0()
            .bg(rgb(BG_SIDE))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(self.render_channel_list(cx))
            .child(self.render_voice_panel(cx))
            .child(self.render_user_panel(cx))
    }

    fn render_channel_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let list = div()
            .id("channel-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .px(px(8.))
            .py(px(8.))
            .flex()
            .flex_col();
        if self.show_dms {
            let mut list = list;
            if self.dm_channels.is_empty() {
                list = list.child(empty_note("Nenhuma conversa carregada."));
            }
            for dm in &self.dm_channels {
                list = list.child(self.render_dm_row(dm, cx));
            }
            return list.into_any_element();
        }
        if self.selected_guild.is_none() {
            return list.child(empty_note("Aguardando o Gateway do Discord…")).into_any_element();
        }
        let mut list = list;
        if self.channels.is_empty() {
            list = list.child(empty_note("Nenhum canal de texto ou voz."));
        }
        for channel in &self.channels {
            if channel.is_category() {
                list = list.child(self.render_category(channel, cx));
                continue;
            }
            if channel
                .parent_id
                .as_ref()
                .is_some_and(|parent| self.collapsed_categories.contains(parent))
            {
                continue;
            }
            list = list.child(self.render_channel_row(channel, cx));
            // Participantes da call ficam logo abaixo do canal de voz (como `.voice-user`).
            if channel.is_voice_channel() {
                for user in self.voice_users.iter().filter(|user| user.channel_id == channel.id) {
                    list = list.child(voice_user_row(user));
                }
            }
        }
        list.into_any_element()
    }

    fn render_category(&self, channel: &Channel, cx: &mut Context<Self>) -> impl IntoElement {
        let key = channel.id.clone();
        let collapsed = self.collapsed_categories.contains(&key);
        let toggle_key = key.clone();
        div()
            .id(format!("category-{key}"))
            .h(px(30.))
            .mt(px(16.))
            .px(px(2.))
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .text_color(rgb(TEXT_MUTED))
            .hover(|style| style.text_color(rgb(TEXT_2)))
            .child(icon(if collapsed { "chevron-right" } else { "chevron" }, 12., TEXT_MUTED))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .child(channel.name.to_uppercase()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.collapsed_categories.remove(&toggle_key) {
                    this.collapsed_categories.insert(toggle_key.clone());
                }
                cx.notify();
            }))
    }

    fn render_channel_row(&self, channel: &Channel, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.selected_channel.as_deref() == Some(channel.id.as_str());
        let live = self.voice_channel.as_deref() == Some(channel.id.as_str());
        let is_voice = channel.is_voice_channel();
        let (icon_color, text_color) = if live {
            (GREEN, GREEN)
        } else if active {
            (TEXT_2, TEXT_STRONG)
        } else {
            (TEXT_MUTED, TEXT_MUTED)
        };
        let target = channel.clone();
        row_base(format!("channel-{}", channel.id), active)
            .child(icon(if is_voice { "speaker" } else { "hash" }, 20., icon_color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(text_color))
                    .child(channel.name.clone()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.open_channel(target.clone(), cx)))
    }

    fn render_dm_row(&self, dm: &DmChannel, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.selected_channel.as_deref() == Some(dm.id.as_str());
        let title = dm_title(dm);
        let avatar_el = match dm.recipients.as_slice() {
            [user] => avatar(&user.id, user.avatar.as_deref(), &display_name(user), 32., None, BG_SIDE, user.bot),
            _ => avatar(&dm.id, None, &title, 32., None, BG_SIDE, false),
        };
        let target = dm.clone();
        row_base(format!("dm-{}", dm.id), active)
            .h(px(42.))
            .px(px(8.))
            .gap_3()
            .child(avatar_el)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(if active { TEXT_STRONG } else { TEXT_MUTED }))
                    .child(title),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.open_dm_channel(target.clone(), cx)))
    }

    fn gateway_label(&self) -> &'static str {
        let status = self.gateway_status.as_str();
        if status.contains("Online") {
            "Online"
        } else if status.contains("Connecting")
            || status.contains("Authenticating")
            || status.contains("Reconnecting")
            || status.contains("iniciando")
        {
            "Conectando…"
        } else if status.contains("Aguardando") {
            "Aguardando conexão"
        } else {
            "Desconectado"
        }
    }

    fn render_voice_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.voice_channel.is_none() {
            return div().into_any_element();
        }
        let channel_name = self
            .voice_channel
            .as_ref()
            .and_then(|id| self.channels.iter().find(|channel| &channel.id == id))
            .map(|channel| channel.name.clone())
            .unwrap_or_else(|| "Canal de voz".to_owned());
        let guild_name = self
            .voice_guild_id
            .as_ref()
            .and_then(|id| self.guilds.iter().find(|guild| &guild.id == id))
            .map(|guild| guild.name.clone())
            .unwrap_or_default();
        let subtitle = if guild_name.is_empty() {
            channel_name
        } else {
            format!("{channel_name} / {guild_name}")
        };
        let status = self.voice_status.clone();
        let lower = status.to_lowercase();
        let connected = lower.contains("conectad") && !lower.contains("desconect");
        div()
            .flex_none()
            .px(px(12.))
            .py(px(8.))
            .bg(rgb(BG_SIDE))
            .border_t_1()
            .border_color(rgb(BG_USER))
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if connected { GREEN } else { YELLOW }))
                            .child(status),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(rgb(TEXT_MUTED))
                            .child(subtitle),
                    ),
            )
            .child(
                div()
                    .id("voice-leave")
                    .size(px(32.))
                    .rounded_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(DANGER))
                    .hover(|style| style.bg(rgb(DANGER_HOVER)))
                    .cursor_pointer()
                    .child(icon("phone-off", 18., WHITE))
                    .on_click(cx.listener(|this, _, _, cx| this.ui_leave_voice(cx))),
            )
            .into_any_element()
    }

    fn render_user_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let online = self.gateway_label() == "Online";
        let (name, user_avatar) = match &self.current_user {
            Some(user) => {
                let name = user_name(user);
                let presence = if online { "online" } else { "offline" };
                let element = avatar(&user.id, user.avatar.as_deref(), &name, 32., Some(presence), BG_USER, user.bot);
                (name, element)
            }
            None => ("Bot".to_owned(), avatar("bot", None, "Bot", 32., None, BG_USER, true)),
        };
        let sub = self.gateway_label();
        let (mute_icon, mute_color) = if self.muted { ("mic-off", RED) } else { ("mic", TEXT_2) };
        let (deaf_icon, deaf_color) = if self.deafened { ("headphones-off", RED) } else { ("headphones", TEXT_2) };
        div()
            .h(px(52.))
            .flex_none()
            .px(px(8.))
            .bg(rgb(BG_USER))
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .id("user-id")
                    .flex_1()
                    .min_w_0()
                    .h(px(40.))
                    .px(px(4.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(BG_HOVER)))
                    .child(user_avatar)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_STRONG))
                                    .child(name),
                            )
                            .child(div().truncate().text_size(px(12.)).text_color(rgb(TEXT_MUTED)).child(sub)),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.ui_toggle_profile(window, cx))),
            )
            .child(icon_button(
                "mute-btn",
                mute_icon,
                mute_color,
                cx.listener(|this, _, _, cx| this.ui_toggle_mute(cx)),
            ))
            .child(icon_button(
                "deafen-btn",
                deaf_icon,
                deaf_color,
                cx.listener(|this, _, _, cx| this.ui_toggle_deafen(cx)),
            ))
            .child(icon_button(
                "settings-btn",
                "gear",
                TEXT_2,
                cx.listener(|this, _, _, cx| this.ui_toggle_settings(cx)),
            ))
    }

    // -- Área central ----------------------------------------------------------

    fn render_center(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(BG_CHAT))
            .overflow_hidden()
            .child(self.render_chat_header(cx))
            .child(self.render_message_area(cx))
            .child(self.render_status_toast(cx))
            .child(self.render_composer(cx))
    }

    fn render_chat_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut title = div().flex_1().min_w_0().flex().items_center().gap_2();
        if self.show_dms {
            let dm = self
                .dm_channels
                .iter()
                .find(|dm| self.selected_channel.as_deref() == Some(dm.id.as_str()));
            match dm {
                Some(dm) => {
                    if let [user] = dm.recipients.as_slice() {
                        title = title.child(avatar(
                            &user.id,
                            user.avatar.as_deref(),
                            &display_name(user),
                            24.,
                            None,
                            BG_CHAT,
                            user.bot,
                        ));
                    }
                    title = title.child(header_title(dm_title(dm)));
                }
                None => title = title.child(header_title("Selecione uma conversa".to_owned())),
            }
        } else {
            let channel = self
                .selected_channel
                .as_ref()
                .and_then(|id| self.channels.iter().find(|channel| &channel.id == id));
            match channel {
                Some(channel) => {
                    let name = if channel.is_voice_channel() { "speaker" } else { "hash" };
                    title = title
                        .child(icon(name, 24., TEXT_MUTED))
                        .child(header_title(channel.name.clone()));
                }
                None => title = title.child(header_title("Selecione um canal".to_owned())),
            }
        }

        let mut right = div().flex_none().flex().items_center().gap_2();
        if !self.show_dms && self.selected_channel.is_some() {
            right = right.child(
                div()
                    .w(px(144.))
                    .h(px(24.))
                    .rounded(px(4.))
                    .bg(rgb(BG_GUILDS))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px(px(6.))
                    .flex_none()
                    .child(icon("search", 16., TEXT_MUTED))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(text_field_plain(&self.search_input)),
                    ),
            );
            let members_color = if self.show_members { TEXT_STRONG } else { TEXT_2 };
            right = right.child(header_button(
                "members-btn",
                "users",
                members_color,
                cx.listener(|this, _, _, cx| {
                    this.show_members = !this.show_members;
                    cx.notify();
                }),
            ));
        }

        div()
            .h(px(48.))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .min_w_0()
            .border_b_1()
            .border_color(rgb(BORDER_DARK))
            .child(title)
            .child(right)
    }

    fn render_message_area(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.selected_channel.is_none() {
            let (title, text) = if self.show_dms {
                (
                    "Nenhuma conversa aberta",
                    "Escolha uma conversa na lista ou abra uma pelo ID do usuário.",
                )
            } else {
                (
                    "Escolha um canal",
                    "Selecione um canal de texto na barra lateral para ver as mensagens.",
                )
            };
            return empty_state(title, text).into_any_element();
        }

        let query = self.search_input.read(cx).value().to_string().trim().to_lowercase();
        let visible: Vec<&DiscordMessage> = self
            .messages
            .iter()
            .filter(|message| query.is_empty() || message.content.to_lowercase().contains(&query))
            .collect();

        let mut list = div()
            .id("message-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.messages_scroll)
            .flex()
            .flex_col()
            .pb(px(16.));
        if !self.messages.is_empty() && query.is_empty() {
            list = list.child(self.render_load_more(cx));
        }
        if visible.is_empty() {
            let text = if query.is_empty() {
                "Ainda não há mensagens neste canal."
            } else {
                "Nenhuma mensagem encontrada."
            };
            return list
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(32.))
                        .text_size(px(14.))
                        .text_color(rgb(TEXT_MUTED))
                        .child(text),
                )
                .into_any_element();
        }

        let mut previous: Option<&DiscordMessage> = None;
        for message in visible {
            let new_day = previous.map_or(true, |before| day_key(&before.timestamp) != day_key(&message.timestamp));
            if new_day {
                list = list.child(day_divider(day_label(&message.timestamp)));
            }
            let compact = !new_day && previous.is_some_and(|before| groups_together(before, message));
            list = list.child(self.render_message(message, compact));
            previous = Some(message);
        }
        list.into_any_element()
    }

    fn render_load_more(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let before = self.messages.first().map(|message| message.id.clone());
        let channel_id = self.selected_channel.clone();
        div()
            .id("load-more")
            .mx(px(16.))
            .mt(px(16.))
            .text_size(px(14.))
            .text_color(rgb(LINK))
            .cursor_pointer()
            .child("Carregar mensagens anteriores")
            .on_click(cx.listener(move |this, _, _, cx| {
                if let (Some(channel_id), Some(before)) = (channel_id.clone(), before.clone()) {
                    this.with_token(|token| {
                        this.send_command(UiCommand::LoadMessages {
                            token,
                            channel_id,
                            before: Some(before),
                        })
                    });
                }
                cx.notify();
            }))
    }

    fn member_roles(&self, user_id: &str) -> Vec<String> {
        self.members
            .iter()
            .find(|member| member.user_id == user_id)
            .map(|member| member.roles.clone())
            .unwrap_or_default()
    }

    /// Cor do cargo de maior posição que tenha cor definida, como no WebView.
    fn role_color_for(&self, role_ids: &[String]) -> Option<u32> {
        self.roles
            .iter()
            .filter(|role| role.color != 0 && role_ids.contains(&role.id))
            .max_by_key(|role| role.position)
            .map(|role| role.color)
    }

    fn message_text(&self, content: &str) -> String {
        let mut text = content.to_owned();
        for member in &self.members {
            let mention = format!("{MENTION_START}@{}{MENTION_END}", member.name);
            text = text.replace(&format!("<@{}>", member.user_id), &mention);
            text = text.replace(&format!("<@!{}>", member.user_id), &mention);
        }
        plain_emoji(&text)
    }

    fn render_message(&self, message: &DiscordMessage, compact: bool) -> AnyElement {
        // Mensagens de sistema (entrada no servidor) ocupam uma linha simples, sem avatar.
        if message.kind == 7 {
            return div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .px(px(16.))
                .py(px(6.))
                .mt(px(8.))
                .gap_2()
                .child(
                    div()
                        .w(px(56.))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .text_size(px(11.))
                        .text_color(rgb(TEXT_MUTED))
                        .child(time_hm(&message.timestamp)),
                )
                .child(icon("users", 16., GREEN))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(15.))
                        .text_color(rgb(TEXT_2))
                        .child(format!("{} entrou no servidor.", display_name(&message.author))),
                )
                .into_any_element();
        }

        let author = &message.author;
        let name = display_name(author);
        let roles = self.member_roles(&author.id);
        let name_color = self.role_color_for(&roles).unwrap_or(TEXT_STRONG);

        let left = if compact {
            div()
                .w(px(56.))
                .flex_none()
                .pt(px(4.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(TEXT_MUTED))
                        .child(time_hm(&message.timestamp)),
                )
        } else {
            div()
                .w(px(56.))
                .flex_none()
                .pt(px(2.))
                .flex()
                .justify_center()
                .child(avatar(&author.id, author.avatar.as_deref(), &name, 40., None, BG_CHAT, author.bot))
        };

        let mut column = div().flex_1().min_w_0().flex().flex_col();
        if !compact {
            let mut head = div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(name_color))
                        .child(name),
                );
            if author.bot {
                head = head.child(bot_tag());
            }
            head = head.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(time_full(&message.timestamp)),
            );
            column = column.child(head);
        }
        column = column.child(self.render_message_body(message));

        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_start()
            .px(px(16.))
            .py(px(2.))
            .mt(px(if compact { 0. } else { 17. }))
            .hover(|style| style.bg(rgba(0x0202020f)))
            .child(left)
            .child(column)
            .into_any_element()
    }

    fn render_message_body(&self, message: &DiscordMessage) -> AnyElement {
        let mut body = div().min_w_0().flex().flex_col();
        let mut has_parts = false;

        let text = self.message_text(&message.content);
        for (is_code, part) in code_segments(&text) {
            has_parts = true;
            body = if is_code {
                body.child(
                    div()
                        .mt(px(4.))
                        .max_w(px(560.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(rgb(CODE_BORDER))
                        .bg(rgb(CODE_BG))
                        .font_family("Consolas")
                        .text_size(px(14.))
                        .text_color(rgb(TEXT))
                        .child(strip_marks(&part)),
                )
            } else {
                body.child(div().text_size(px(16.)).text_color(rgb(TEXT)).child(rich_text(&part)))
            };
        }

        let is_voice_note = message.flags & 8192 != 0;
        for attachment in &message.attachments {
            has_parts = true;
            let kind = attachment.content_type.as_deref().unwrap_or("");
            body = if is_voice_note && kind.starts_with("audio/") {
                body.child(voice_card(attachment))
            } else if kind.starts_with("image/") && !attachment.url.is_empty() {
                body.child(
                    div().mt(px(6.)).child(
                        img(ImageSource::from(SharedString::from(attachment.url.clone())))
                            .max_w(px(400.))
                            .max_h(px(300.))
                            .rounded(px(8.))
                            .object_fit(gpui::ObjectFit::Contain),
                    ),
                )
            } else {
                // Vídeos e arquivos usam o cartão com tipo e tamanho (sem player nesta versão).
                body.child(attachment_card(attachment))
            };
        }

        for sticker in &message.sticker_items {
            has_parts = true;
            let name = sticker.get("name").and_then(|value| value.as_str()).unwrap_or("Figurinha").to_owned();
            let id = sticker.get("id").and_then(|value| value.as_str()).unwrap_or("").to_owned();
            let format_type = sticker.get("format_type").and_then(|value| value.as_u64()).unwrap_or(1);
            body = if !id.is_empty() && format_type != 3 {
                let extension = if format_type == 4 { "gif" } else { "png" };
                let url = format!("https://cdn.discordapp.com/stickers/{id}.{extension}?size=160");
                body.child(
                    div()
                        .mt(px(6.))
                        .child(img(ImageSource::from(SharedString::from(url))).size(px(160.))),
                )
            } else {
                body.child(
                    div()
                        .mt(px(6.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(px(6.))
                        .bg(rgb(BG_SIDE))
                        .text_size(px(14.))
                        .text_color(rgb(TEXT_2))
                        .child(format!("Figurinha: {name}")),
                )
            };
        }

        for embed in &message.embeds {
            let title = embed.get("title").and_then(|value| value.as_str()).map(|value| self.message_text(value));
            let description = embed
                .get("description")
                .and_then(|value| value.as_str())
                .map(|value| self.message_text(value));
            let image_url = embed
                .get("image")
                .and_then(|value| value.get("url"))
                .and_then(|value| value.as_str())
                .map(str::to_owned);
            if title.is_none() && description.is_none() && image_url.is_none() {
                continue;
            }
            has_parts = true;
            if title.is_none() && description.is_none() {
                // Embed só de imagem (GIF do seletor): mostra a imagem direto na mensagem.
                if let Some(url) = image_url {
                    body = body.child(
                        div().mt(px(6.)).child(
                            img(ImageSource::from(SharedString::from(url)))
                                .max_w(px(400.))
                                .max_h(px(300.))
                                .rounded(px(8.))
                                .object_fit(gpui::ObjectFit::Contain),
                        ),
                    );
                }
                continue;
            }
            let accent = embed
                .get("color")
                .and_then(|value| value.as_u64())
                .filter(|value| *value != 0)
                .map(|value| value as u32)
                .unwrap_or(EMBED_BORDER);
            let mut card = div()
                .mt(px(6.))
                .max_w(px(520.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(4.))
                .bg(rgb(BG_SIDE))
                .border_l_4()
                .border_color(rgb(accent))
                .flex()
                .flex_col()
                .gap_1();
            if let Some(title) = title {
                card = card.child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_STRONG))
                        .child(rich_text(&title)),
                );
            }
            if let Some(description) = description {
                card = card.child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(TEXT_2))
                        .child(rich_text(&description)),
                );
            }
            for field in embed.get("fields").and_then(|value| value.as_array()).into_iter().flatten() {
                let field_name = field.get("name").and_then(|value| value.as_str()).unwrap_or("").to_owned();
                let field_value = field.get("value").and_then(|value| value.as_str()).unwrap_or("").to_owned();
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_STRONG))
                                .child(field_name),
                        )
                        .child(div().text_size(px(14.)).text_color(rgb(TEXT_2)).child(field_value)),
                );
            }
            if let Some(footer) = embed
                .get("footer")
                .and_then(|value| value.get("text"))
                .and_then(|value| value.as_str())
                .map(str::to_owned)
            {
                card = card.child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED)).child(footer));
            }
            body = body.child(card);
        }

        if !message.components.is_empty() {
            has_parts = true;
            body = body.child(component_rows(&message.components));
        }

        if !has_parts {
            body = body.child(
                div()
                    .text_size(px(14.))
                    .italic()
                    .text_color(rgb(TEXT_MUTED))
                    .child(format!("Mensagem sem conteúdo compatível (tipo {}).", message.kind)),
            );
        }
        body.into_any_element()
    }

    fn render_status_toast(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.status.trim().is_empty() {
            return div().into_any_element();
        }
        let lower = self.status.to_lowercase();
        let accent = if lower.contains("erro") || lower.contains("falh") || lower.contains("não") {
            RED
        } else {
            BRAND
        };
        div()
            .mx(px(16.))
            .mb(px(8.))
            .px(px(16.))
            .py(px(10.))
            .rounded(px(4.))
            .bg(rgb(BG_FLOATING))
            .border_l_4()
            .border_color(rgb(accent))
            .shadow_lg()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .text_color(rgb(TEXT))
                    .child(self.status.clone()),
            )
            .child(icon_button(
                "status-close",
                "close",
                TEXT_2,
                cx.listener(|this, _, _, cx| {
                    this.status.clear();
                    cx.notify();
                }),
            ))
            .into_any_element()
    }

    // -- Compositor ------------------------------------------------------------

    fn render_composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.selected_channel.is_some();
        let panel = self.composer_panel;
        let mut attach = div()
            .id("attach-btn")
            .size(px(24.))
            .rounded_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(TEXT_2))
            .ml(px(16.))
            .mr(px(12.))
            .my(px(10.))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(TEXT)))
            .child(icon("plus", 16., BG_INPUT))
            .on_click(cx.listener(|this, _, _, cx| this.ui_pick_file(cx)));
        if !enabled {
            attach = attach.opacity(0.4);
        }
        let tools = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .pr(px(8.))
            .child(icon_button(
                "gif-btn",
                "gif",
                if panel == ComposerPanel::Gif { TEXT_STRONG } else { TEXT_2 },
                cx.listener(|this, _, _, cx| this.ui_toggle_panel(ComposerPanel::Gif, cx)),
            ))
            .child(icon_button(
                "sticker-btn",
                "sticker",
                if panel == ComposerPanel::Stickers { TEXT_STRONG } else { TEXT_2 },
                cx.listener(|this, _, _, cx| this.ui_toggle_panel(ComposerPanel::Stickers, cx)),
            ))
            .child(icon_button(
                "emoji-btn",
                "emoji",
                if panel == ComposerPanel::Emoji { TEXT_STRONG } else { TEXT_2 },
                cx.listener(|this, _, _, cx| this.ui_toggle_panel(ComposerPanel::Emoji, cx)),
            ))
            .child(icon_button(
                "send-button",
                "send",
                TEXT_2,
                cx.listener(|this, _, window, cx| this.send_message(window, cx)),
            ));
        let field = div()
            .flex_1()
            .min_w_0()
            .py(px(6.))
            .child(Textarea::new(&self.composer).appearance(false).bordered(false).w_full());
        let box_row = div()
            .min_h(px(44.))
            .rounded(px(8.))
            .bg(rgb(BG_INPUT))
            .flex()
            .items_center()
            .child(attach)
            .child(field)
            .child(tools);

        div()
            .flex_none()
            .px(px(16.))
            .pb(px(24.))
            .flex()
            .flex_col()
            .gap_2()
            .child(self.render_composer_panel(cx))
            .child(box_row)
    }

    fn render_composer_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.composer_panel {
            ComposerPanel::None => div().into_any_element(),
            ComposerPanel::Emoji => self.render_emoji_panel(cx).into_any_element(),
            ComposerPanel::Stickers => self.render_sticker_panel(cx).into_any_element(),
            ComposerPanel::Gif => self.render_gif_panel(cx).into_any_element(),
        }
    }

    fn render_emoji_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const UNICODE: [&str; 24] = [
            "😀", "😄", "😁", "😂", "🥹", "😊", "😍", "😘", "😎", "🤔", "😭", "😡", "👍", "👎", "👏", "🙏", "❤️",
            "🔥", "🎉", "✅", "💀", "🤝", "🚀", "✨",
        ];
        let custom: Vec<(String, Option<(String, bool)>)> = self
            .emojis
            .iter()
            .filter_map(|emoji| {
                let id = emoji.get("id")?.as_str()?.to_owned();
                let name = emoji.get("name")?.as_str()?.to_owned();
                if emoji.get("available").and_then(|value| value.as_bool()) == Some(false) {
                    return None;
                }
                let animated = emoji.get("animated").and_then(|value| value.as_bool()).unwrap_or(false);
                let syntax = if animated { format!("<a:{name}:{id}>") } else { format!("<:{name}:{id}>") };
                Some((syntax, Some((id, animated))))
            })
            .collect();
        let items: Vec<(String, Option<(String, bool)>)> = UNICODE
            .iter()
            .map(|symbol| (symbol.to_string(), None))
            .chain(custom)
            .collect();

        let mut grid = div().flex().flex_row().flex_wrap().gap_1();
        for (symbol, custom) in items {
            let cell_id = format!("emoji-{symbol}");
            let content: AnyElement = match &custom {
                Some((id, animated)) => {
                    let extension = if *animated { "gif" } else { "png" };
                    let url = format!("https://cdn.discordapp.com/emojis/{id}.{extension}?size=64");
                    img(ImageSource::from(SharedString::from(url)))
                        .size(px(32.))
                        .into_any_element()
                }
                None => div().text_size(px(22.)).child(symbol.clone()).into_any_element(),
            };
            let target = symbol.clone();
            grid = grid.child(
                div()
                    .id(cell_id)
                    .size(px(36.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(BG_HOVER)))
                    .child(content)
                    .on_click(cx.listener(move |this, _, window, cx| this.add_emoji(&target, window, cx))),
            );
        }
        floating_card()
            .id("emoji-panel")
            .max_h(px(320.))
            .overflow_y_scroll()
            .p(px(8.))
            .shadow_lg()
            .child(grid)
    }

    fn render_sticker_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = div().flex().flex_row().flex_wrap().gap_2();
        for sticker in self.stickers.iter().cloned() {
            let name = sticker.get("name").and_then(|value| value.as_str()).unwrap_or("Figurinha").to_owned();
            let id = sticker.get("id").and_then(|value| value.as_str()).unwrap_or("").to_owned();
            let format_type = sticker.get("format_type").and_then(|value| value.as_u64()).unwrap_or(1);
            let cell_id = format!("sticker-{id}");
            let preview: AnyElement = if !id.is_empty() && format_type != 3 {
                let extension = if format_type == 4 { "gif" } else { "png" };
                let url = format!("https://cdn.discordapp.com/stickers/{id}.{extension}?size=160");
                img(ImageSource::from(SharedString::from(url)))
                    .size(px(80.))
                    .into_any_element()
            } else {
                div()
                    .size(px(80.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(if format_type == 3 { "Lottie" } else { "Figurinha" })
                    .into_any_element()
            };
            grid = grid.child(
                div()
                    .id(cell_id)
                    .w(px(104.))
                    .p(px(8.))
                    .rounded(px(6.))
                    .bg(rgb(BG_SIDE))
                    .hover(|style| style.bg(rgb(BG_HOVER)))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(preview)
                    .child(div().text_size(px(12.)).text_color(rgb(TEXT)).child(name))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.send_sticker(&sticker);
                        cx.notify();
                    })),
            );
        }
        floating_card()
            .id("sticker-panel")
            .max_h(px(320.))
            .overflow_y_scroll()
            .p(px(8.))
            .shadow_lg()
            .child(grid)
    }

    fn render_gif_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut results = div().flex().flex_row().flex_wrap().gap_2();
        for gif in self.gif_results.clone() {
            let label = if gif.title.chars().count() > 26 {
                format!("{}…", gif.title.chars().take(26).collect::<String>())
            } else {
                gif.title.clone()
            };
            let cell_id = format!("gif-{}", gif.preview_url);
            let preview_url = gif.preview_url.clone();
            results = results.child(
                div()
                    .id(cell_id)
                    .w(px(160.))
                    .p(px(6.))
                    .rounded(px(6.))
                    .bg(rgb(BG_SIDE))
                    .hover(|style| style.bg(rgb(BG_HOVER)))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        img(ImageSource::from(SharedString::from(preview_url)))
                            .w(px(148.))
                            .h(px(92.))
                            .rounded(px(4.)),
                    )
                    .child(div().text_size(px(12.)).text_color(rgb(TEXT)).child(label))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(LINK))
                            .child("Enviar GIF"),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.send_gif(&gif);
                        cx.notify();
                    })),
            );
        }
        floating_card()
            .id("gif-panel")
            .max_h(px(380.))
            .overflow_y_scroll()
            .p(px(12.))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_STRONG))
                    .child("GIFs do GIPHY"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(text_field(&self.giphy_search_input, false)))
                    .child(tool_button(
                        "Pesquisar",
                        cx.listener(|this, _, _, cx| this.search_gifs(cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(text_field(&self.giphy_key_input, true)),
                    )
                    .child(tool_button(
                        "Salvar chave",
                        cx.listener(|this, _, _, cx| this.save_giphy_key(cx)),
                    )),
            )
            .child(note(
                "A chave fica no Gerenciador de Credenciais do Windows. O GIF é enviado como link do GIPHY.",
            ))
            .child(div().text_size(px(12.)).text_color(rgb(TEXT_2)).child(self.gif_status.clone()))
            .child(results)
    }

    // -- Membros ---------------------------------------------------------------

    /// Grupos como no WebView: cargos com "exibir separadamente", depois Online e Offline.
    fn member_groups(&self) -> Vec<(String, Vec<&Member>)> {
        let guild_id = self.selected_guild.as_deref().unwrap_or("");
        let mut hoisted: Vec<&Role> = self
            .roles
            .iter()
            .filter(|role| role.hoist && !role.managed && role.id != guild_id)
            .collect();
        hoisted.sort_by(|a, b| b.position.cmp(&a.position));

        let mut groups: Vec<(String, Vec<&Member>)> = hoisted
            .iter()
            .map(|role| (role.name.clone(), Vec::new()))
            .collect();
        let mut online: Vec<&Member> = Vec::new();
        let mut offline: Vec<&Member> = Vec::new();
        for member in &self.members {
            if is_offline(&member.status) {
                offline.push(member);
                continue;
            }
            match hoisted.iter().position(|role| member.roles.contains(&role.id)) {
                Some(index) => groups[index].1.push(member),
                None => online.push(member),
            }
        }

        let mut result: Vec<(String, Vec<&Member>)> = groups.into_iter().filter(|(_, list)| !list.is_empty()).collect();
        if !online.is_empty() {
            result.push(("Online".to_owned(), online));
        }
        if !offline.is_empty() {
            result.push(("Offline".to_owned(), offline));
        }
        for (_, list) in result.iter_mut() {
            list.sort_by_key(|member| member.name.to_lowercase());
        }
        result
    }

    fn render_members_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.members_visible() {
            return div().into_any_element();
        }
        let mut panel = div()
            .id("members-panel")
            .w(px(240.))
            .flex_none()
            .h_full()
            .min_h_0()
            .bg(rgb(BG_SIDE))
            .overflow_y_scroll()
            .px(px(8.))
            .py(px(16.))
            .flex()
            .flex_col();
        for (label, members) in self.member_groups() {
            panel = panel.child(
                div()
                    .px(px(8.))
                    .pt(px(20.))
                    .pb(px(4.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT_MUTED))
                    .child(format!("{} — {}", label, members.len()).to_uppercase()),
            );
            for member in members {
                let user_id = member.user_id.clone();
                let offline = is_offline(&member.status);
                let name_color = if offline {
                    TEXT_MUTED
                } else {
                    self.role_color_for(&member.roles).unwrap_or(TEXT_2)
                };
                panel = panel.child(
                    div()
                        .id(format!("member-{user_id}"))
                        .h(px(42.))
                        .px(px(8.))
                        .rounded(px(4.))
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_w_0()
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(BG_HOVER)))
                        .child(avatar(
                            &member.user_id,
                            member.avatar.as_deref(),
                            &member.name,
                            32.,
                            Some(member_status(&member.status)),
                            BG_SIDE,
                            member.bot,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(name_color))
                                .child(member.name.clone()),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_dm_for_user(user_id.clone());
                            cx.notify();
                        })),
                );
            }
        }
        panel.into_any_element()
    }

    // -- Painéis flutuantes -----------------------------------------------------

    /// Cartão de perfil do bot (popout de 340px), igual ao WebView: banner, foto, nome, status e ações.
    fn render_profile_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let user = self.current_user.clone();
        let bot_id = user.as_ref().map(|user| user.id.clone()).unwrap_or_default();
        let name = user.as_ref().map(user_name).unwrap_or_else(|| "Bot".to_owned());
        let username = user.as_ref().map(|user| user.username.clone()).unwrap_or_default();
        let online = self.gateway_label() == "Online";
        let status_color = if online { GREEN } else { OFFLINE };
        let status_text = if online { "Online" } else { "Offline" };

        // Banner: imagem do CDN quando existe; senão a cor da marca, como no WebView.
        let mut banner = div().relative().w_full().h(px(135.)).flex_none().bg(rgb(BRAND)).overflow_hidden();
        if let Some(hash) = user.as_ref().and_then(|user| user.banner.clone()).filter(|value| !value.is_empty()) {
            let extension = if hash.starts_with("a_") { "gif" } else { "png" };
            let url = format!("https://cdn.discordapp.com/banners/{bot_id}/{hash}.{extension}?size=600");
            banner = banner.child(
                img(ImageSource::from(SharedString::from(url)))
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(135.))
                    .object_fit(gpui::ObjectFit::Cover),
            );
        }

        // Foto de 96px com anel de 6px da cor do cartão e bolinha de status de 22px.
        let avatar_hash = user.as_ref().and_then(|user| user.avatar.as_deref());
        let photo = avatar(&bot_id, avatar_hash, &name, 84., None, BG_FLOATING, true);
        let ring = div()
            .absolute()
            .top(px(87.))
            .left(px(16.))
            .size(px(96.))
            .rounded_full()
            .bg(rgb(BG_FLOATING))
            .p(px(6.))
            .child(photo)
            .child(
                div()
                    .absolute()
                    .right(px(2.))
                    .bottom(px(2.))
                    .size(px(22.))
                    .rounded_full()
                    .bg(rgb(status_color))
                    .border_4()
                    .border_color(rgb(BG_FLOATING)),
            );

        let mut body = div().px(px(16.)).pt(px(60.)).pb(px(16.)).flex().flex_col().min_w_0();
        body = body.child(
            div()
                .truncate()
                .text_size(px(22.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_STRONG))
                .child(name),
        );
        if !username.is_empty() {
            body = body.child(
                div()
                    .truncate()
                    .mt(px(2.))
                    .text_size(px(14.))
                    .text_color(rgb(TEXT_2))
                    .child(username),
            );
        }
        body = body
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .mt(px(10.))
                    .text_size(px(14.))
                    .text_color(rgb(TEXT))
                    .child(div().size(px(10.)).rounded_full().bg(rgb(status_color)))
                    .child(status_text),
            )
            .child(div().h(px(1.)).my(px(12.)).bg(rgb(DIVIDER)))
            .child(
                div()
                    .rounded(px(8.))
                    .bg(rgb(BG_SIDE))
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mb(px(8.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_2))
                            .child("PERFIL DO BOT"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(secondary_button(
                                "bot-change-avatar",
                                "Trocar foto",
                                cx.listener(|this, _, _, cx| this.ui_pick_image(false, cx)),
                            ))
                            .child(secondary_button(
                                "bot-change-banner",
                                "Trocar banner",
                                cx.listener(|this, _, _, cx| this.ui_pick_image(true, cx)),
                            )),
                    )
                    .child(
                        div()
                            .mt(px(12.))
                            .mb(px(8.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_2))
                            .child("NOME DO BOT"),
                    )
                    .child(
                        div()
                            .h(px(40.))
                            .px(px(10.))
                            .mb(px(8.))
                            .rounded(px(3.))
                            .bg(rgb(BG_GUILDS))
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.bot_name_input).appearance(false).w_full()),
                            ),
                    )
                    .child(small_primary_button(
                        "bot-save-name",
                        "Salvar nome",
                        cx.listener(|this, _, _, cx| this.update_bot_name(cx)),
                    ))
                    .child(
                        div()
                            .mt(px(10.))
                            .text_size(px(12.))
                            .text_color(rgb(TEXT_MUTED))
                            .child("O Discord limita essas alterações. Se aparecer erro de limite, aguarde alguns minutos."),
                    ),
            );

        floating_card()
            .absolute()
            .left(px(320.))
            .bottom(px(60.))
            .w(px(340.))
            .overflow_hidden()
            .shadow_lg()
            .child(banner)
            .child(body)
            .child(ring)
    }

    /// Editor de foto ou banner: a imagem se move dentro da área e tem zoom; o recorte é enviado ao Discord.
    fn render_image_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(editor) = self.image_editor.as_ref() else {
            return div().into_any_element();
        };
        let frame = editor.frame();
        let (width, height) = image_edit::displayed_size(editor.natural, frame, editor.zoom);
        let (left, top) = image_edit::displayed_origin(editor.natural, frame, editor.zoom, editor.offset);
        let title = if editor.is_banner { "Ajustar banner" } else { "Ajustar foto do bot" };

        let mut area = div()
            .id("image-editor-area")
            .relative()
            .w(px(frame.0))
            .h(px(frame.1))
            .overflow_hidden()
            .bg(rgb(BG_GUILDS))
            .cursor_pointer()
            .child(
                img(ImageSource::from(editor.path.clone()))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(width))
                    .h(px(height)),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, ev: &gpui::MouseDownEvent, _, _| {
                    if let Some(editor) = this.image_editor.as_mut() {
                        editor.drag = Some(((f32::from(ev.position.x), f32::from(ev.position.y)), editor.offset));
                    }
                }),
            );
        area = if editor.is_banner { area.rounded(px(4.)) } else { area.rounded_full() };

        let zoom_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(tool_button("−", cx.listener(|this, _, _, cx| this.change_editor_zoom(-0.25, cx))))
            .child(
                div()
                    .flex_1()
                    .text_size(px(14.))
                    .text_color(rgb(TEXT_2))
                    .child(format!("Zoom {:.0}%", editor.zoom * 100.0)),
            )
            .child(tool_button("+", cx.listener(|this, _, _, cx| this.change_editor_zoom(0.25, cx))));

        let buttons = div()
            .flex()
            .gap_2()
            .child(secondary_button(
                "image-editor-cancel",
                "Cancelar",
                cx.listener(|this, _, _, cx| this.close_image_editor(cx)),
            ))
            .child(div().flex_1().child(small_primary_button(
                "image-editor-save",
                "Salvar",
                cx.listener(|this, _, _, cx| this.save_image_editor(cx)),
            )));

        let card = div()
            .id("image-editor-card")
            .relative()
            .w(px(520.))
            .p(px(20.))
            .rounded(px(6.))
            .bg(rgb(BG_CHAT))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap_3()
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, _, cx| {
                if let Some(editor) = this.image_editor.as_mut() {
                    if let Some((start, origin)) = editor.drag {
                        let target = (origin.0 + f32::from(ev.position.x) - start.0, origin.1 + f32::from(ev.position.y) - start.1);
                        editor.offset = image_edit::clamp_offset(editor.natural, editor.frame(), editor.zoom, target);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    if let Some(editor) = this.image_editor.as_mut() {
                        editor.drag = None;
                    }
                }),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT_STRONG))
                    .child(title),
            )
            .child(note("Arraste a imagem para posicionar. Use + e − para ampliar."))
            .child(div().flex().justify_center().child(area))
            .child(zoom_row)
            .child(buttons);

        modal_backdrop().child(card).into_any_element()
    }

    /// Escolhe a foto ou o banner e abre o editor de ajuste.
    fn ui_pick_image(&mut self, is_banner: bool, cx: &mut Context<Self>) {
        let title = if is_banner { "Escolher banner do bot" } else { "Escolher foto do bot" };
        match rfd::FileDialog::new()
            .set_title(title)
            .add_filter("Imagens", &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_file()
        {
            Some(path) => self.open_image_editor(path, is_banner, cx),
            None => cx.notify(),
        }
    }

    /// Configurações de áudio e voz: modal de 440px com botão de fechar (como o modal de voz do WebView).
    fn render_settings_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut card = div()
            .id("settings-modal")
            .relative()
            .w(px(440.))
            .max_h(px(640.))
            .overflow_y_scroll()
            .p(px(24.))
            .rounded(px(5.))
            .bg(rgb(BG_CHAT))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT_STRONG))
                    .child("Áudio e voz"),
            )
            .child(close_button(
                "settings-close",
                cx.listener(|this, _, _, cx| {
                    this.show_settings = false;
                    cx.notify();
                }),
            ))
            .child(switch_row(
                "Supressão de ruído WebRTC — Alta",
                self.config.noise_suppression,
                cx.listener(|this, _, _, cx| {
                    this.toggle_audio_setting("noise");
                    cx.notify();
                }),
            ))
            .child(switch_row(
                "RNNoise — filtro neural",
                self.config.noise_cancellation,
                cx.listener(|this, _, _, cx| {
                    this.toggle_audio_setting("rnnoise");
                    cx.notify();
                }),
            ))
            .child(note(
                "Escolha apenas um modo de redução de ruído por vez. A alteração vale na próxima conexão de voz.",
            ))
            .child(switch_row(
                "Cancelamento de eco AEC3",
                self.config.echo_cancellation,
                cx.listener(|this, _, _, cx| {
                    this.toggle_audio_setting("echo");
                    cx.notify();
                }),
            ))
            .child(switch_row(
                "Ganho automático AGC2",
                self.config.auto_gain_control,
                cx.listener(|this, _, _, cx| {
                    this.toggle_audio_setting("gain");
                    cx.notify();
                }),
            ))
            .child(switch_row(
                "Compressão dinâmica",
                self.config.dynamic_compression,
                cx.listener(|this, _, _, cx| {
                    this.toggle_audio_setting("compress");
                    cx.notify();
                }),
            ))
            .child(note(format!("Atraso de referência AEC: {} ms", self.config.echo_delay_ms)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(tool_button("− 10 ms", cx.listener(|this, _, _, cx| {
                        this.adjust_echo_delay(-10);
                        cx.notify();
                    })))
                    .child(tool_button("+ 10 ms", cx.listener(|this, _, _, cx| {
                        this.adjust_echo_delay(10);
                        cx.notify();
                    }))),
            )
            .child(section_label("MICROFONE"));

        let input_choices = std::iter::once(None)
            .chain(self.audio_devices.inputs.iter().cloned().map(Some))
            .collect::<Vec<Option<String>>>();
        for device in input_choices {
            let label = device.clone().unwrap_or_else(|| "Padrão do sistema".to_owned());
            let selected = self.config.input_device == device;
            let default_option = device.is_none();
            card = card.child(option_row(
                format!("input-device-{label}"),
                label,
                selected,
                default_option,
                cx.listener(move |this, _, _, cx| {
                    this.choose_input_device(device.clone());
                    cx.notify();
                }),
            ));
        }

        card = card.child(section_label("SAÍDA DE ÁUDIO"));
        let output_choices = std::iter::once(None)
            .chain(self.audio_devices.outputs.iter().cloned().map(Some))
            .collect::<Vec<Option<String>>>();
        for device in output_choices {
            let label = device.clone().unwrap_or_else(|| "Padrão do sistema".to_owned());
            let selected = self.config.output_device == device;
            let default_option = device.is_none();
            card = card.child(option_row(
                format!("output-device-{label}"),
                label,
                selected,
                default_option,
                cx.listener(move |this, _, _, cx| {
                    this.choose_output_device(device.clone());
                    cx.notify();
                }),
            ));
        }

        card = card
            .child(div().h(px(1.)).bg(rgb(DIVIDER)))
            .child(section_label("DIAGNÓSTICO DE ÁUDIO"));
        if let Some(metrics) = &self.voice_diagnostics {
            card = card
                .child(note(format!(
                    "Microfone: {:.1} dBFS  →  processado: {:.1} dBFS",
                    metrics.input_rms_dbfs, metrics.output_rms_dbfs
                )))
                .child(note(format!(
                    "Diferença RMS: {:.1} dB  ·  VAD: {:.0}%",
                    metrics.rms_reduction_db,
                    metrics.vad_probability * 100.0
                )))
                .child(note(format!("Tempo do processamento: {} µs/bloco", metrics.processing_micros)))
                .child(note(format!(
                    "Referência render: {} blocos · descartes: {}",
                    metrics.render_blocks, metrics.render_queue_drops
                )))
                .child(note(format!(
                    "AEC ERLE: {}",
                    metrics
                        .echo_return_loss_enhancement_db
                        .map(|value| format!("{value:.1} dB"))
                        .unwrap_or_else(|| "sem medição (aguardando áudio de saída)".into())
                )));
        } else {
            card = card.child(note("Entre em uma call para receber medições em tempo real."));
        }
        let footer = note(
            "A diferença RMS mede a variação total de nível, não o SNR isolado. AEC só cancela o som que o Botcord reproduz e depende da latência real dos dispositivos.",
        );
        modal_backdrop().child(card.child(footer))
    }

    // -- Administração do servidor (modal 960x680 com abas, como .gs-modal) ----

    fn gs_tab_item(&self, tab: GsTab, label: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.gs_tab == tab;
        div()
            .id(label)
            .h(px(34.))
            .px(px(12.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if active { TEXT_STRONG } else { TEXT_2 }))
            .bg(rgb(if active { BG_ACTIVE } else { BG_SIDE }))
            .hover(|style| style.bg(rgb(if active { BG_ACTIVE } else { BG_HOVER })))
            .cursor_pointer()
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.gs_tab = tab;
                cx.notify();
            }))
    }

    fn render_admin_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let guild_name = self.selected_guild_name().unwrap_or_default();
        let content: AnyElement = match self.gs_tab {
            GsTab::Overview => self.admin_overview(cx),
            GsTab::Channels => self.admin_channels(cx),
            GsTab::Roles => self.admin_roles(cx),
            GsTab::Members => self.admin_members(cx),
            GsTab::Bans => self.admin_bans(cx),
        };
        let nav = div()
            .w(px(220.))
            .flex_none()
            .h_full()
            .p(px(16.))
            .bg(rgb(BG_SIDE))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .mb(px(8.))
                    .truncate()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT_STRONG))
                    .child(guild_name),
            )
            .child(self.gs_tab_item(GsTab::Overview, "Visão geral", cx))
            .child(self.gs_tab_item(GsTab::Channels, "Canais", cx))
            .child(self.gs_tab_item(GsTab::Roles, "Cargos", cx))
            .child(self.gs_tab_item(GsTab::Members, "Membros", cx))
            .child(self.gs_tab_item(GsTab::Bans, "Banimentos", cx));
        let body = div()
            .id("gs-content")
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(24.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .child(content);
        modal_backdrop().child(
            div()
                .relative()
                .w(px(960.))
                .h(px(680.))
                .rounded(px(5.))
                .bg(rgb(BG_CHAT))
                .shadow_lg()
                .flex()
                .flex_row()
                .overflow_hidden()
                .child(nav)
                .child(body)
                .child(close_button(
                    "admin-close",
                    cx.listener(|this, _, _, cx| {
                        this.show_admin = false;
                        cx.notify();
                    }),
                )),
        )
    }

    fn admin_access(&self) -> (bool, bool, bool, bool, bool, bool, bool) {
        let access = self.guild_access;
        (
            access.is_some_and(|a| a.manage_guild || a.administrator),
            access.is_some_and(|a| a.manage_channels || a.administrator),
            access.is_some_and(|a| a.manage_roles || a.administrator),
            access.is_some_and(|a| a.manage_nicknames || a.administrator),
            access.is_some_and(|a| a.moderate_members || a.administrator),
            access.is_some_and(|a| a.kick_members || a.administrator),
            access.is_some_and(|a| a.ban_members || a.administrator),
        )
    }

    fn admin_overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let (can_manage_guild, ..) = self.admin_access();
        let mut column = div().flex().flex_col().gap_3().child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_STRONG))
                .child("Visão geral"),
        );
        column = column.child(note("A interface respeita as permissões do bot neste servidor."));
        if self.guild_access.is_none() {
            column = column.child(note("Consultando permissões…"));
        }
        if can_manage_guild {
            column = column
                .child(section_label("NOME DO SERVIDOR"))
                .child(text_field(&self.admin_name_input, false))
                .child(tool_button("Renomear servidor", cx.listener(|this, _, _, cx| {
                    let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                    if !name.is_empty() {
                        this.submit_admin_action(AdminAction::RenameGuild { name });
                    }
                    cx.notify();
                })));
        }
        column.into_any_element()
    }

    fn admin_channels(&self, cx: &mut Context<Self>) -> AnyElement {
        let (_, can_manage_channels, ..) = self.admin_access();
        let mut column = div().flex().flex_col().gap_3().child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_STRONG))
                .child("Canais"),
        );
        if can_manage_channels {
            column = column
                .child(text_field(&self.admin_name_input, false))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(tool_button("Criar canal de texto", cx.listener(|this, _, _, cx| {
                            let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                            if !name.is_empty() {
                                this.submit_admin_action(AdminAction::CreateChannel { name, kind: 0, parent_id: None });
                            }
                            cx.notify();
                        })))
                        .child(tool_button("Criar canal de voz", cx.listener(|this, _, _, cx| {
                            let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                            if !name.is_empty() {
                                this.submit_admin_action(AdminAction::CreateChannel { name, kind: 2, parent_id: None });
                            }
                            cx.notify();
                        }))),
                );
        } else {
            column = column.child(note("Seu bot não tem permissão para gerenciar canais."));
        }
        for channel in self.channels.iter().filter(|channel| !channel.is_category()) {
            column = column.child(
                div()
                    .h(px(34.))
                    .px(px(12.))
                    .rounded(px(4.))
                    .bg(rgb(BG_SIDE))
                    .flex()
                    .items_center()
                    .text_size(px(14.))
                    .text_color(rgb(TEXT))
                    .child(format!("{} {}", if channel.is_voice_channel() { "🔊" } else { "#" }, channel.name)),
            );
        }
        column.into_any_element()
    }

    fn admin_roles(&self, cx: &mut Context<Self>) -> AnyElement {
        let (_, _, can_manage_roles, ..) = self.admin_access();
        let mut column = div().flex().flex_col().gap_3().child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_STRONG))
                .child("Cargos"),
        );
        if can_manage_roles {
            column = column
                .child(text_field(&self.admin_name_input, false))
                .child(tool_button("Criar cargo", cx.listener(|this, _, _, cx| {
                    let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                    if !name.is_empty() {
                        this.submit_admin_action(AdminAction::CreateRole { name });
                    }
                    cx.notify();
                })));
        }
        for role in self.roles.iter().filter(|role| !role.managed) {
            let color = if role.color == 0 { TEXT_MUTED } else { role.color };
            column = column.child(
                div()
                    .h(px(34.))
                    .px(px(12.))
                    .rounded(px(4.))
                    .bg(rgb(BG_SIDE))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(12.)).rounded_full().bg(rgb(color)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.))
                            .text_color(rgb(TEXT))
                            .child(format!("{}  ·  {}", role.name, role.id)),
                    ),
            );
        }
        column.into_any_element()
    }

    fn admin_members(&self, cx: &mut Context<Self>) -> AnyElement {
        let (_, _, can_manage_roles, can_nick, can_moderate, can_kick, can_ban) = self.admin_access();
        let mut column = div().flex().flex_col().gap_3().child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_STRONG))
                .child("Membros"),
        );
        if !(can_manage_roles || can_nick || can_moderate || can_kick || can_ban) {
            return column.child(note("Seu bot não tem permissão para moderar membros.")).into_any_element();
        }
        column = column
            .child(note("Informe o ID do membro (copie do Discord) e o motivo para auditoria."))
            .child(text_field(&self.admin_target_input, false))
            .child(text_field(&self.admin_reason_input, false));
        if can_nick {
            column = column.child(tool_button("Aplicar apelido (campo Nome)", cx.listener(|this, _, _, cx| {
                let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                let nick = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                if !user_id.is_empty() {
                    this.submit_admin_action(AdminAction::SetNickname { user_id, nick: Some(nick) });
                }
                cx.notify();
            })));
        }
        if can_manage_roles {
            column = column
                .child(text_field(&self.admin_roles_input, false))
                .child(tool_button("Aplicar IDs de cargos ao membro", cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    let roles = this
                        .admin_roles_input
                        .read(cx)
                        .value()
                        .to_string()
                        .split(',')
                        .map(str::trim)
                        .filter(|id| !id.is_empty())
                        .map(str::to_owned)
                        .collect::<Vec<_>>();
                    if !user_id.is_empty() {
                        this.submit_admin_action(AdminAction::SetMemberRoles { user_id, roles });
                    }
                    cx.notify();
                })));
        }
        if can_moderate {
            column = column
                .child(tool_button("Aplicar timeout de 10 minutos", cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    if !user_id.is_empty() {
                        this.submit_admin_action(AdminAction::Timeout { user_id, minutes: Some(10) });
                    }
                    cx.notify();
                })))
                .child(tool_button("Remover timeout", cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    if !user_id.is_empty() {
                        this.submit_admin_action(AdminAction::Timeout { user_id, minutes: None });
                    }
                    cx.notify();
                })));
        }
        if can_kick {
            let armed = self
                .pending_admin_confirmation
                .as_deref()
                .is_some_and(|value| value.starts_with("kick:"));
            column = column.child(tool_button(
                if armed { "Confirmar expulsão (clique novamente)" } else { "Expulsar membro…" },
                cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    let reason = this.admin_reason_input.read(cx).value().to_string().trim().to_owned();
                    let key = format!("kick:{user_id}");
                    if user_id.is_empty() {
                        this.status = "Informe o ID do membro.".into();
                    } else if this.pending_admin_confirmation.as_deref() == Some(key.as_str()) {
                        this.pending_admin_confirmation = None;
                        this.submit_admin_action(AdminAction::Kick { user_id, reason });
                    } else {
                        this.pending_admin_confirmation = Some(key);
                        this.status = "Clique novamente para confirmar a expulsão do ID informado.".into();
                    }
                    cx.notify();
                }),
            ));
        }
        if can_ban {
            let armed = self
                .pending_admin_confirmation
                .as_deref()
                .is_some_and(|value| value.starts_with("ban:"));
            column = column.child(tool_button(
                if armed { "Confirmar banimento (clique novamente)" } else { "Banir membro…" },
                cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    let reason = this.admin_reason_input.read(cx).value().to_string().trim().to_owned();
                    let key = format!("ban:{user_id}");
                    if user_id.is_empty() {
                        this.status = "Informe o ID do membro.".into();
                    } else if this.pending_admin_confirmation.as_deref() == Some(key.as_str()) {
                        this.pending_admin_confirmation = None;
                        this.submit_admin_action(AdminAction::Ban { user_id, reason, delete_days: 0 });
                    } else {
                        this.pending_admin_confirmation = Some(key);
                        this.status = "Clique novamente para confirmar o banimento do ID informado.".into();
                    }
                    cx.notify();
                }),
            ));
        }
        column.into_any_element()
    }

    fn admin_bans(&self, cx: &mut Context<Self>) -> AnyElement {
        let (.., can_ban) = self.admin_access();
        let mut column = div().flex().flex_col().gap_3().child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_STRONG))
                .child("Banimentos"),
        );
        if !can_ban {
            return column.child(note("Seu bot não tem permissão para banir membros.")).into_any_element();
        }
        column = column.child(tool_button("Atualizar lista de banimentos", cx.listener(|this, _, _, cx| {
            this.submit_admin_action(AdminAction::LoadBans);
            cx.notify();
        })));
        if self.bans.is_empty() {
            column = column.child(note("Nenhum banimento carregado."));
        }
        for ban in self.bans.iter().cloned() {
            let user_id = ban.user_id.clone();
            let key = format!("unban:{user_id}");
            let armed = self.pending_admin_confirmation.as_deref() == Some(key.as_str());
            let label = if armed {
                format!("Confirmar desbanimento de {}", ban.name)
            } else {
                format!("Desbanir {}…", ban.name)
            };
            column = column.child(tool_button(label, cx.listener(move |this, _, _, cx| {
                if this.pending_admin_confirmation.as_deref() == Some(key.as_str()) {
                    this.pending_admin_confirmation = None;
                    this.submit_admin_action(AdminAction::Unban { user_id: user_id.clone() });
                } else {
                    this.pending_admin_confirmation = Some(key.clone());
                    this.status = "Clique novamente para confirmar o desbanimento.".into();
                }
                cx.notify();
            })));
        }
        column.into_any_element()
    }

    // -- Ações de interface (estado visual + comandos já existentes) -------------

    fn ui_open_dm_home(&mut self, cx: &mut Context<Self>) {
        self.cache_current_channel();
        self.show_dms = true;
        self.selected_guild = None;
        self.selected_channel = None;
        self.selected_dm_name = None;
        self.channels.clear();
        self.messages.clear();
        self.with_token(|token| self.send_command(UiCommand::LoadDms { token }));
        cx.notify();
    }

    fn ui_toggle_admin(&mut self, cx: &mut Context<Self>) {
        self.show_admin = !self.show_admin;
        self.show_profile = false;
        if self.show_admin {
            if let Some(guild_id) = self.selected_guild.clone() {
                self.with_token(|token| self.send_command(UiCommand::LoadAccess { token, guild_id }));
            }
        }
        cx.notify();
    }

    fn ui_toggle_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_profile = !self.show_profile;
        self.show_admin = false;
        if self.show_profile {
            if let Some(user) = self.current_user.clone() {
                // Preenche o campo com o nome atual e atualiza banner e foto pelo Discord.
                let name = user_name(&user);
                self.bot_name_input.update(cx, |state, cx| state.set_value(name, window, cx));
                self.with_token(|token| self.send_command(UiCommand::FetchProfile { token, user_id: user.id.clone() }));
            }
        }
        cx.notify();
    }

    fn ui_toggle_settings(&mut self, cx: &mut Context<Self>) {
        self.show_settings = !self.show_settings;
        cx.notify();
    }

    fn ui_toggle_panel(&mut self, panel: ComposerPanel, cx: &mut Context<Self>) {
        self.composer_panel = if self.composer_panel == panel { ComposerPanel::None } else { panel };
        cx.notify();
    }

    fn ui_toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.muted = !self.muted;
        if self.muted {
            self.deafened = false;
        }
        self.send_command(UiCommand::SetSelfState { muted: self.muted, deafened: self.deafened });
        cx.notify();
    }

    fn ui_toggle_deafen(&mut self, cx: &mut Context<Self>) {
        self.deafened = !self.deafened;
        if self.deafened {
            self.muted = false;
        }
        self.send_command(UiCommand::SetSelfState { muted: self.muted, deafened: self.deafened });
        cx.notify();
    }

    fn ui_leave_voice(&mut self, cx: &mut Context<Self>) {
        if let Some(guild_id) = self.voice_guild_id.clone() {
            self.send_command(UiCommand::LeaveVoice { guild_id });
            self.voice_channel = None;
            self.voice_guild_id = None;
            self.voice_status = "Desconectando da call...".into();
        }
        cx.notify();
    }

    fn ui_pick_file(&mut self, cx: &mut Context<Self>) {
        let Some(channel_id) = self.selected_channel.clone() else {
            self.status = "Selecione um canal primeiro.".into();
            cx.notify();
            return;
        };
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Escolher arquivo para enviar")
            .pick_file()
        {
            self.with_token(|token| {
                self.send_command(UiCommand::UploadFile {
                    token,
                    channel_id,
                    path,
                    caption: String::new(),
                })
            });
        }
        cx.notify();
    }
}

/// Participante de call abaixo do canal de voz (`.voice-user` no WebView).
fn voice_user_row(user: &VoiceUser) -> impl IntoElement {
    div()
        .id(format!("voice-user-{}", user.user_id))
        .h(px(28.))
        .pl(px(36.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap_2()
        .min_w_0()
        .child(avatar(&user.user_id, None, &user.name, 20., None, BG_SIDE, false))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(14.))
                .text_color(rgb(TEXT_2))
                .child(user.name.clone()),
        )
}
