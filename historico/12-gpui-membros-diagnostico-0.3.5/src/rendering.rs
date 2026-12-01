//! Seleção e contrato de renderização do Botcord.
//!
//! GPUI é o renderer principal e já usa a camada nativa acelerada por GPU do GPUI.
//! A antiga WebView é mantida apenas como modo opcional de comparação/recuperação.
//! O núcleo Discord não depende de HTML, JavaScript, GPUI nem APIs de janela.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererKind {
    GpuiNative,
    LegacyWebView,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RendererSurface {
    WebViewDocument(String),
    NativeSurface,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RendererAction {
    EvaluateWebScript(String),
    NativeEvent(String),
}

pub trait RendererBackend {
    fn backend_id(&self) -> &'static str;
    fn surface(&self) -> RendererSurface;
    fn dispatch_event(&self, serialized_event: &str) -> RendererAction;
}

pub struct WebViewRenderer;

impl RendererBackend for WebViewRenderer {
    fn backend_id(&self) -> &'static str {
        "legacy-tao-wry-webview"
    }

    fn surface(&self) -> RendererSurface {
        let html = include_str!("../ui/web/index.html");
        let css = include_str!("../ui/web/app.css");
        let js = include_str!("../ui/web/app.js");
        let document = html
            .replace("/*__CSS__*/", css)
            .replace("/*__JS__*/", js);
        RendererSurface::WebViewDocument(document)
    }

    fn dispatch_event(&self, serialized_event: &str) -> RendererAction {
        // O JSON é passado como literal JSON válido dentro da chamada JavaScript.
        RendererAction::EvaluateWebScript(format!(
            "window.botcord && window.botcord.onBackend({serialized_event});"
        ))
    }
}

#[cfg(not(feature = "legacy-webview"))]
pub const ACTIVE_RENDERER: RendererKind = RendererKind::GpuiNative;
#[cfg(feature = "legacy-webview")]
pub const ACTIVE_RENDERER: RendererKind = RendererKind::LegacyWebView;

#[cfg(not(feature = "legacy-webview"))]
pub const RENDERER_ID: &str = "gpui-pre-0.3.12";
#[cfg(feature = "legacy-webview")]
pub const RENDERER_ID: &str = "legacy-tao-wry-webview";
/// Reserva para shaders/pipelines WGPU próprios; GPUI já usa GPU para a UI nativa.
pub const FUTURE_GPU_PIPELINE_FEATURE: &str = "future-gpu-renderer";

pub fn backend_id() -> &'static str {
    RENDERER_ID
}

#[cfg(test)]
mod tests {
    use super::{
        backend_id, RendererAction, RendererBackend, RendererKind, RendererSurface,
        WebViewRenderer, ACTIVE_RENDERER,
    };

    #[test]
    #[cfg(not(feature = "legacy-webview"))]
    fn gpui_is_the_primary_window_renderer() {
        assert_eq!(ACTIVE_RENDERER, RendererKind::GpuiNative);
        assert_eq!(backend_id(), "gpui-pre-0.3.12");
    }

    #[test]
    #[cfg(feature = "legacy-webview")]
    fn legacy_webview_is_selected_only_when_feature_is_explicit() {
        assert_eq!(ACTIVE_RENDERER, RendererKind::LegacyWebView);
        assert_eq!(backend_id(), "legacy-tao-wry-webview");
    }

    #[test]
    fn legacy_webview_remains_an_explicit_fallback() {
        let renderer = WebViewRenderer;
        let RendererSurface::WebViewDocument(document) = renderer.surface() else {
            panic!("fallback legado deve fornecer documento");
        };
        assert!(document.contains("window.botcord"));
        assert!(!document.contains("/*__CSS__*/"));
        assert!(!document.contains("/*__JS__*/"));
        assert!(matches!(
            renderer.dispatch_event(r#"{"kind":"connected"}"#),
            RendererAction::EvaluateWebScript(_)
        ));
    }
}
