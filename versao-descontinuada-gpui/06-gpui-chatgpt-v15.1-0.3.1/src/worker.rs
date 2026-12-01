//! Worker assíncrono: REST, Gateway e voz. Recebe [`UiCommand`] da camada de
//! interface e devolve [`UiEvent`] por um canal std. Não conhece a janela.

use std::sync::Arc;

use tokio::sync::mpsc as tokio_mpsc;

use crate::admin::{self, AdminOutput};
use crate::discord::DiscordApi;
use crate::events::{GiphyGif, UiCommand, UiEvent};
use crate::gateway::{self, GatewayCommand};
use crate::token;
use crate::voice;

/// Inicia o worker numa thread própria, com seu runtime Tokio.
pub fn spawn(
    mut command_rx: tokio::sync::mpsc::UnboundedReceiver<UiCommand>,
    event_tx: std::sync::mpsc::Sender<UiEvent>,
) {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("não foi possível iniciar o runtime Tokio");
        runtime.block_on(async move {
            let mut gateway_cancel: Option<tokio::sync::watch::Sender<bool>> = None;
            let mut gateway_commands: Option<tokio_mpsc::UnboundedSender<GatewayCommand>> = None;
            let self_state = Arc::new(voice::SelfState::default());

            while let Some(command) = command_rx.recv().await {
                match command {
                    UiCommand::Connect { token, remember } => {
                        if let Some(cancel) = gateway_cancel.take() {
                            let _ = cancel.send(true);
                        }
                        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
                        gateway_cancel = Some(cancel_tx);
                        let (gateway_tx, gateway_rx) = tokio_mpsc::unbounded_channel();
                        gateway_commands = Some(gateway_tx);
                        let events = event_tx.clone();
                        let self_state = self_state.clone();
                        tokio::spawn(async move {
                            let api = DiscordApi::new(token.clone());
                            match api.current_user().await {
                                Ok(user) if user.bot => {
                                    if remember {
                                        match token::save(&token) {
                                            Ok(()) => { let _ = events.send(UiEvent::TokenSaved(true)); }
                                            Err(error) => { let _ = events.send(UiEvent::TokenStorageError(error)); }
                                        }
                                    } else {
                                        match token::delete() {
                                            Ok(()) => { let _ = events.send(UiEvent::TokenSaved(false)); }
                                            Err(error) => { let _ = events.send(UiEvent::TokenStorageError(error)); }
                                        }
                                    }

                                    let _ = events.send(UiEvent::Connected(user));
                                    match api.gateway_url().await {
                                        Ok(url) => {
                                            tokio::spawn(gateway::run_gateway(
                                                token,
                                                url,
                                                events.clone(),
                                                cancel_rx,
                                                gateway_rx,
                                                self_state.clone(),
                                            ));
                                        }
                                        Err(error) => {
                                            let _ = events.send(UiEvent::GatewayOffline(format!(
                                                "não foi possível obter o endereço do Gateway: {error:#}"
                                            )));
                                        }
                                    }
                                }
                                Ok(_) => {
                                    let _ = events.send(UiEvent::ConnectionFailed(
                                        "Esta credencial não pertence a uma conta de bot. Use somente o token do bot criado no Developer Portal.".to_owned(),
                                    ));
                                }
                                Err(error) => {
                                    let _ = events.send(UiEvent::ConnectionFailed(format!("{error:#}")));
                                }
                            }
                        });
                    }
                    UiCommand::JoinVoice {
                        guild_id, channel_id, input_device, output_device, noise_suppression, noise_cancellation,
                        echo_cancellation, auto_gain_control, dynamic_compression, echo_delay_ms,
                    } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::VoiceJoin {
                                guild_id, channel_id, input_device, output_device, noise_suppression, noise_cancellation,
                                echo_cancellation, auto_gain_control, dynamic_compression, echo_delay_ms,
                            });
                        }
                    }
                    UiCommand::SetSelfState { muted, deafened } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::SetSelfState { muted, deafened });
                        }
                    }
                    UiCommand::LeaveVoice { guild_id } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::VoiceLeave { guild_id });
                        }
                    }
                    other => {
                        let events = event_tx.clone();
                        tokio::spawn(async move {
                            let result = match other {
                                UiCommand::LoadChannels { token, guild_id } => {
                                    match DiscordApi::new(token).guild_channels(&guild_id).await {
                                        Ok(channels) => {
                                            let _ = events.send(UiEvent::ChannelsLoaded(channels));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadMessages { token, channel_id, before } => {
                                    match DiscordApi::new(token).channel_messages(&channel_id, before.as_deref()).await {
                                        Ok(messages) => {
                                            let event = if before.is_some() {
                                                UiEvent::OlderMessagesLoaded { channel_id, messages }
                                            } else {
                                                UiEvent::MessagesLoaded { channel_id, messages }
                                            };
                                            let _ = events.send(event);
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SendMessage { token, channel_id, content } => {
                                    match DiscordApi::new(token).send_message(&channel_id, &content).await {
                                        Ok(message) => {
                                            let _ = events.send(UiEvent::MessageSent(message));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadGuildStickers { token, guild_id } => {
                                    match DiscordApi::new(token).guild_stickers(&guild_id).await {
                                        Ok(stickers) => {
                                            let _ = events.send(UiEvent::GuildStickersLoaded { guild_id, stickers });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadGuildEmojis { token, guild_id } => {
                                    match DiscordApi::new(token).guild_emojis(&guild_id).await {
                                        Ok(emojis) => {
                                            let _ = events.send(UiEvent::GuildEmojisLoaded { guild_id, emojis });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SendSticker { token, channel_id, sticker_id, caption } => {
                                    match DiscordApi::new(token).send_sticker(&channel_id, &sticker_id, &caption).await {
                                        Ok(message) => {
                                            let _ = events.send(UiEvent::MessageSent(message));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SearchGiphy { query } => {
                                    match search_giphy(&query).await {
                                        Ok(gifs) => {
                                            let _ = events.send(UiEvent::GiphyResults(gifs));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::UploadFile { token, channel_id, path, caption } => {
                                    match DiscordApi::new(token).upload_file(&channel_id, &path, &caption).await {
                                        Ok(message) => {
                                            let _ = events.send(UiEvent::MessageSent(message));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadRoles { token, guild_id } => {
                                    match DiscordApi::new(token).guild_roles(&guild_id).await {
                                        Ok(roles) => {
                                            let _ = events.send(UiEvent::RolesLoaded { guild_id, roles });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadDms { token } => {
                                    match DiscordApi::new(token).dm_channels().await {
                                        Ok(channels) => {
                                            let _ = events.send(UiEvent::DmsLoaded(channels));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::OpenDm { token, recipient_id } => {
                                    match DiscordApi::new(token).open_dm(&recipient_id).await {
                                        Ok(dm) => {
                                            let _ = events.send(UiEvent::DmOpened(dm));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::FetchProfile { token, user_id } => {
                                    match DiscordApi::new(token).user_profile(&user_id).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileLoaded { user });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::UpdateName { token, name } => {
                                    match DiscordApi::new(token).update_bot_name(&name).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileUpdated { user, is_banner: false });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::UpdateAvatar { token, path } => {
                                    match DiscordApi::new(token).update_profile_image(&path, false).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileUpdated { user, is_banner: false });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadAccess { token, guild_id } => {
                                    match admin::load_access(&DiscordApi::new(token), &guild_id).await {
                                        Ok(access) => {
                                            let _ = events.send(UiEvent::GuildAccess { guild_id, access });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::Admin { token, guild_id, action } => {
                                    match admin::perform(&DiscordApi::new(token), &guild_id, action).await {
                                        Ok(AdminOutput::Done(message)) => {
                                            let _ = events.send(UiEvent::AdminDone { guild_id, message });
                                            Ok(())
                                        }
                                        Ok(AdminOutput::Bans(bans)) => {
                                            let _ = events.send(UiEvent::GuildBans { guild_id, bans });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::GuildIcon { token, guild_id, path } => {
                                    match DiscordApi::new(token).update_guild_icon(&guild_id, &path).await {
                                        Ok(_) => {
                                            let message = "Ícone do servidor atualizado.".to_owned();
                                            let _ = events.send(UiEvent::AdminDone { guild_id, message });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::UpdateBanner { token, path } => {
                                    match DiscordApi::new(token).update_profile_image(&path, true).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileUpdated { user, is_banner: true });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::Connect { .. }
                                | UiCommand::JoinVoice { .. }
                                | UiCommand::LeaveVoice { .. }
                                | UiCommand::SetSelfState { .. } => Ok(()),
                            };
                            if let Err(error) = result {
                                let _ = events.send(UiEvent::Error(format!("{error:#}")));
                            }
                        });
                    }
                }
            }
        });
    });
}


/// Busca GIFs sem expor a chave do GIPHY em logs ou na interface.
async fn search_giphy(query: &str) -> anyhow::Result<Vec<GiphyGif>> {
    let api_key = token::load_giphy_key()
        .filter(|key| (8..=128).contains(&key.len()))
        .ok_or_else(|| anyhow::anyhow!("Configure uma chave do GIPHY nas opções do seletor de GIF."))?;
    let query = query.trim();
    if query.is_empty() {
        anyhow::bail!("Digite o que deseja pesquisar em GIFs.");
    }
    let query: String = query.chars().take(100).collect();
    let response = reqwest::Client::new()
        .get("https://api.giphy.com/v1/gifs/search")
        .query(&[("api_key", api_key.as_str()), ("q", query.as_str()), ("limit", "18"), ("rating", "pg")])
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("Não foi possível conectar ao GIPHY. Verifique sua internet."))?;
    if !response.status().is_success() {
        anyhow::bail!("O GIPHY recusou a pesquisa (HTTP {}). Confira a chave e o limite de uso.", response.status().as_u16());
    }
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| anyhow::anyhow!("O GIPHY retornou uma resposta inválida."))?;
    let results = body["data"].as_array().into_iter().flatten().filter_map(|item| {
        let id = item["id"].as_str()?.to_owned();
        let url = item["images"]["original"]["url"].as_str()?.to_owned();
        let preview_url = item["images"]["fixed_height_small"]["url"]
            .as_str()
            .or_else(|| item["images"]["fixed_height"]["url"].as_str())
            .unwrap_or(&url)
            .to_owned();
        let title = item["title"].as_str().filter(|value| !value.trim().is_empty()).unwrap_or("GIF").to_owned();
        Some(GiphyGif { id, title, url, preview_url })
    }).collect();
    Ok(results)
}
