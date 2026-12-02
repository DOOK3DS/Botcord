//! Worker assíncrono: REST, Gateway e voz. Recebe [`UiCommand`] da camada de
//! interface e devolve [`UiEvent`] por um canal std. Não conhece a janela.

use std::sync::Arc;

use tokio::sync::mpsc as tokio_mpsc;

use crate::admin::{self, AdminOutput};
use crate::discord::DiscordApi;
use crate::events::{UiCommand, UiEvent};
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
                    UiCommand::JoinVoice { guild_id, channel_id, input_device, output_device } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::VoiceJoin { guild_id, channel_id, input_device, output_device });
                        }
                    }
                    UiCommand::SetSelfState { muted, deafened } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::SetSelfState { muted, deafened });
                        }
                    }
                    UiCommand::SetPresence { status } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::SetPresence { status });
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
                                                UiEvent::OlderMessagesLoaded(messages)
                                            } else {
                                                UiEvent::MessagesLoaded(messages)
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
                                UiCommand::FetchCosmetics { token, guild_id, user_ids } => {
                                    let api = DiscordApi::new(token);
                                    for user_id in user_ids.into_iter().take(200) {
                                        // Uma consulta por vez, com pausa, para não estourar o limite do Discord.
                                        if guild_id.is_empty() {
                                            if let Ok(user) = api.user_profile(&user_id).await {
                                                let _ = events.send(UiEvent::ProfileLoaded { user });
                                            }
                                        } else if let Ok(member) = api.guild_member(&guild_id, &user_id).await {
                                            // O dado do membro vence o global; o objeto `user` cobre o resto.
                                            let pick = |key: &str| -> Option<serde_json::Value> {
                                                member
                                                    .get(key)
                                                    .filter(|value| !value.is_null())
                                                    .or_else(|| {
                                                        member
                                                            .get("user")
                                                            .and_then(|user| user.get(key))
                                                            .filter(|value| !value.is_null())
                                                    })
                                                    .cloned()
                                            };
                                            let _ = events.send(UiEvent::CosmeticsLoaded {
                                                user_id: user_id.clone(),
                                                avatar_decoration_data: pick("avatar_decoration_data"),
                                                collectibles: pick("collectibles"),
                                            });
                                        }
                                        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                                    }
                                    Ok(())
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
                                        Ok(value) => {
                                            // Atualiza o ícone na tela sem precisar reconectar.
                                            if let Ok(guild) = serde_json::from_value::<crate::models::Guild>(value) {
                                                let _ = events.send(UiEvent::GuildUpsert(guild));
                                            }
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
                                | UiCommand::SetSelfState { .. }
                                | UiCommand::SetPresence { .. } => Ok(()),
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
