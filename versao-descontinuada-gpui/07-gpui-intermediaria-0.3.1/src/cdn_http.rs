//! Cliente HTTP sem credenciais para mídias públicas usadas pela interface GPUI.
//!
//! Adaptado do padrão CdnHttpClient do Project Phoenix. O cliente bloqueia hosts
//! arbitrários e nunca envia o token do bot para CDNs ou provedores de imagem.

use std::sync::Arc;

use futures::{future::BoxFuture, io::AsyncReadExt, FutureExt};
use gpui::http_client::{self, AsyncBody, HttpClient, Request, Response, Url, http::HeaderValue};

const MAX_MEDIA_BYTES: usize = 24 * 1024 * 1024;
const ALLOWED_HOSTS: &[&str] = &[
    "cdn.discordapp.com",
    "media.discordapp.net",
    "images-ext-1.discordapp.net",
    "images-ext-2.discordapp.net",
];

pub fn media_host_allowed(raw_url: &str) -> bool {
    Url::parse(raw_url).ok().is_some_and(|url| {
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some_and(|port| port != 443)
        {
            return false;
        }
        let Some(host) = url.host_str() else {
            return false;
        };
        ALLOWED_HOSTS.contains(&host)
            || host == "giphy.com"
            || host.ends_with(".giphy.com")
    })
}

pub struct CdnHttpClient {
    client: reqwest::Client,
    runtime: tokio::runtime::Handle,
    user_agent: HeaderValue,
}

impl CdnHttpClient {
    pub fn new(runtime: tokio::runtime::Handle, user_agent: &str) -> Self {
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .pool_max_idle_per_host(8)
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .connect_timeout(std::time::Duration::from_secs(8))
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .expect("não foi possível criar cliente HTTP de mídia");
        Self {
            client,
            runtime,
            user_agent: HeaderValue::from_str(user_agent)
                .unwrap_or_else(|_| HeaderValue::from_static("Botcord/0.3.1")),
        }
    }
}

impl HttpClient for CdnHttpClient {
    fn user_agent(&self) -> Option<&HeaderValue> {
        Some(&self.user_agent)
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(&self, request: Request<AsyncBody>) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        let url = request.uri().to_string();
        if !media_host_allowed(&url) {
            return async move { Err(anyhow::anyhow!("host de mídia não permitido pelo Botcord")) }.boxed();
        }

        let (parts, mut body) = request.into_parts();
        let client = self.client.clone();
        let runtime = self.runtime.clone();

        async move {
            let mut request_body = Vec::new();
            body.read_to_end(&mut request_body).await?;
            if request_body.len() > 1024 * 1024 {
                anyhow::bail!("corpo de requisição de mídia excede o limite local");
            }

            let method = reqwest::Method::from_bytes(parts.method.as_str().as_bytes())?;
            let task = runtime.spawn(async move {
                let mut builder = client.request(method, &url);
                for (name, value) in parts.headers.iter() {
                    // Nunca encaminhar Authorization, Cookie ou credenciais da UI.
                    if name.as_str().eq_ignore_ascii_case("authorization")
                        || name.as_str().eq_ignore_ascii_case("cookie")
                        || name.as_str().eq_ignore_ascii_case("proxy-authorization")
                        || name.as_str().eq_ignore_ascii_case("host")
                    {
                        continue;
                    }
                    builder = builder.header(name.as_str(), value.as_bytes());
                }
                if !request_body.is_empty() {
                    builder = builder.body(request_body);
                }
                let response = builder.send().await?;
                let status = response.status().as_u16();
                let headers: Vec<(String, Vec<u8>)> = response
                    .headers()
                    .iter()
                    .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes().to_vec()))
                    .collect();
                if response.content_length().is_some_and(|length| length > MAX_MEDIA_BYTES as u64) {
                    anyhow::bail!("arquivo de mídia excede o limite local de 24 MiB");
                }
                let bytes = response.bytes().await?;
                if bytes.len() > MAX_MEDIA_BYTES {
                    anyhow::bail!("arquivo de mídia excede o limite local de 24 MiB");
                }
                Ok::<_, anyhow::Error>((status, headers, bytes))
            });

            let (status, headers, bytes) = task.await??;
            let mut response = http_client::http::Response::builder().status(status);
            for (name, value) in headers {
                response = response.header(name, value);
            }
            Ok(response.body(AsyncBody::from(bytes.to_vec()))?)
        }
        .boxed()
    }
}

pub fn runtime() -> anyhow::Result<Arc<tokio::runtime::Runtime>> {
    Ok(Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("botcord-media")
            .enable_all()
            .build()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::media_host_allowed;

    #[test]
    fn only_https_discord_and_giphy_media_hosts_are_allowed() {
        assert!(media_host_allowed("https://cdn.discordapp.com/icons/1/a.png?size=96"));
        assert!(media_host_allowed("https://media.discordapp.net/attachments/1/2/x.png"));
        assert!(media_host_allowed("https://media1.giphy.com/media/abc/giphy.gif"));
        assert!(!media_host_allowed("http://cdn.discordapp.com/x.png"));
        assert!(!media_host_allowed("https://cdn.discordapp.com.evil.example/x.png"));
        assert!(!media_host_allowed("https://cdn.discordapp.com:8443/x.png"));
        assert!(!media_host_allowed("https://user@cdn.discordapp.com/x.png"));
        assert!(!media_host_allowed("https://evil.example/x.png"));
    }
}
