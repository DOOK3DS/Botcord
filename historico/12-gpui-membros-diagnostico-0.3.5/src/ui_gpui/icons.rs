//! Ícones SVG embutidos no binário.
//!
//! Os caminhos vêm do objeto ICON do design aprovado no WebView (ui/web/app.js), mais
//! alguns ícones extras (GIF, figurinha, emoji, enviar). O GPUI usa só o canal alfa do
//! SVG e pinta a forma com `text_color`, por isso as cores dentro do SVG são neutras.
//!
//! Nomes que não existem aqui são delegados à biblioteca de ícones do gpui-component
//! (gpui-kit-assets), que o próprio componente de campo de texto usa (olho do token).

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

/// Caminho usado por `gpui::svg().path(...)`.
pub fn path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}

macro_rules! svg {
    ($body:expr) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
    };
}

fn svg_body(name: &str) -> Option<&'static str> {
    Some(match name {
        "hash" => svg!(r#"<path d="M9.5 3.5 7.5 20.5M16.5 3.5 14.5 20.5M4.5 8.5h16M3.5 15.5h16"/>"#),
        "speaker" => svg!(r#"<path d="M11 4.5 6.5 8.5H3.5v7h3L11 19.5z" fill="black"/><path d="M15 8.6a4.5 4.5 0 0 1 0 6.8M17.8 6a8.3 8.3 0 0 1 0 12"/>"#),
        "mic" => svg!(r#"<rect x="9" y="3" width="6" height="11" rx="3" fill="black"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M9 21h6"/>"#),
        "mic-off" => svg!(r#"<rect x="9" y="3" width="6" height="11" rx="3" fill="black"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M9 21h6M3 3l18 18"/>"#),
        "headphones" => svg!(r#"<path d="M4.5 14v-2.5a7.5 7.5 0 0 1 15 0V14"/><rect x="3" y="13" width="4.5" height="7" rx="2" fill="black"/><rect x="16.5" y="13" width="4.5" height="7" rx="2" fill="black"/>"#),
        "headphones-off" => svg!(r#"<path d="M4.5 14v-2.5a7.5 7.5 0 0 1 15 0V14"/><rect x="3" y="13" width="4.5" height="7" rx="2" fill="black"/><rect x="16.5" y="13" width="4.5" height="7" rx="2" fill="black"/><path d="M3 3l18 18"/>"#),
        "slash" => svg!(r#"<path d="M4 4l16 16" stroke-width="2.4"/>"#),
        "gear" => svg!(r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"#),
        "phone-off" => svg!(r#"<path d="M3.2 13.4C5.2 11.2 8.4 10 12 10s6.8 1.2 8.8 3.4c.5.6.5 1.4 0 2l-2.2 2.2c-.5.5-1.3.6-1.9.2l-2.3-1.6c-.5-.3-.8-.9-.7-1.5l.1-.9c-.9-.3-1.9-.5-2.9-.5s-2 .2-2.9.5l.1.9c.1.6-.2 1.2-.7 1.5l-2.3 1.6c-.6.4-1.4.3-1.9-.2l-2.2-2.2c-.5-.5-.5-1.4 0-2z" fill="black"/>"#),
        "plus" => svg!(r#"<path d="M12 5v14M5 12h14" stroke-width="2.4"/>"#),
        "users" => svg!(r#"<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20c.5-3.5 3-5.5 6.5-5.5s6 2 6.5 5.5"/><circle cx="17" cy="9" r="2.8"/><path d="M17.5 14.2c2.4.3 3.9 2 4.2 4.8"/>"#),
        "search" => svg!(r#"<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>"#),
        "chevron" => svg!(r#"<path d="M6 9l6 6 6-6" stroke-width="2.6"/>"#),
        "chevron-right" => svg!(r#"<path d="M9 6l6 6-6 6" stroke-width="2.6"/>"#),
        "check" => svg!(r#"<path d="M5 12.5l4.5 4.5L19 7.5" stroke-width="2.6"/>"#),
        "close" => svg!(r#"<path d="M6 6l12 12M18 6L6 18" stroke-width="2.4"/>"#),
        "file" => svg!(r#"<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4"/>"#),
        "arrow" => svg!(r#"<path d="M5 12h13M13 6l6 6-6 6" stroke-width="2.4"/>"#),
        "logo" => svg!(r#"<path d="M7.5 6.5c2-1 3-1.2 4.5-1.3l.4.8c1.3-.2 2.7-.2 4 0l.4-.8c1.5.1 2.5.3 4.5 1.3 1.9 2.8 2.8 5.8 2.9 9.5-1.6 1.3-3.1 2.1-4.6 2.5l-1-1.6c.6-.2 1.2-.5 1.8-.9l-.5-.4c-3.2 1.5-6.8 1.5-10 0l-.5.4c.6.4 1.2.7 1.8.9l-1 1.6c-1.5-.4-3-1.2-4.6-2.5.1-3.7 1-6.7 2.9-9.5zM9.3 13.6c-.9 0-1.6.9-1.6 2s.7 2 1.6 2 1.6-.9 1.6-2-.7-2-1.6-2zm5.4 0c-.9 0-1.6.9-1.6 2s.7 2 1.6 2 1.6-.9 1.6-2-.7-2-1.6-2z" fill="black" stroke="none"/>"#),
        "gif" => svg!(r#"<rect x="2.5" y="5" width="19" height="14" rx="3"/><path d="M8.3 10.3a1.7 1.7 0 1 0 0 3.4h1.2M11.5 9.5v5M14 9.5h2.4M14 9.5v5M14 12h1.8"/>"#),
        "sticker" => svg!(r#"<path d="M14 21H7a4 4 0 0 1-4-4V7a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4v7z"/><path d="M14 21v-4a3 3 0 0 1 3-3h4"/>"#),
        "emoji" => svg!(r#"<circle cx="12" cy="12" r="9"/><path d="M8.5 14a4 4 0 0 0 7 0"/><circle cx="9" cy="10" r="1.1" fill="black"/><circle cx="15" cy="10" r="1.1" fill="black"/>"#),
        "send" => svg!(r#"<path d="M21 3 10 14M21 3l-7 18-4-7-7-4z"/>"#),
        _ => return None,
    })
}

/// Fonte de ativos da janela: ícones próprios primeiro, biblioteca do gpui-component depois.
pub struct BotcordAssets;

impl AssetSource for BotcordAssets {
    fn load(&self, asset_path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let name = asset_path
            .strip_prefix("icons/")
            .and_then(|rest| rest.strip_suffix(".svg"));
        if let Some(svg) = name.and_then(svg_body) {
            return Ok(Some(Cow::Borrowed(svg.as_bytes())));
        }
        gpui_kit_assets::Assets.load(asset_path)
    }

    fn list(&self, asset_path: &str) -> gpui::Result<Vec<SharedString>> {
        gpui_kit_assets::Assets.list(asset_path)
    }
}
