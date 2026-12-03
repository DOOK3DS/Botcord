//! Worker assíncrono: REST, Gateway e voz. Recebe [`UiCommand`] da camada de
//! interface e devolve [`UiEvent`] por um canal std. Não conhece a janela.

use std::sync::Arc;

use tokio::sync::mpsc as tokio_mpsc;

use crate::admin::{self, AdminOutput};
use crate::discord::DiscordApi;
use crate::events::{ProfileDetails, ProfileMutualGuild, UiCommand, UiEvent};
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
                        let self_state = self_state.clone();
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
                                UiCommand::LoadStickerPacks { token } => {
                                    match DiscordApi::new(token).sticker_packs().await {
                                        Ok(packs) => {
                                            let _ = events.send(UiEvent::StickerPacksLoaded(packs));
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
                                UiCommand::SearchGifs { token, query } => {
                                    match DiscordApi::new(token).search_gifs(&query, 24).await {
                                        Ok(gifs) => {
                                            let _ = events.send(UiEvent::GifsLoaded { query: Some(query), gifs });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::TrendingGifs { token } => {
                                    match DiscordApi::new(token).trending_gifs(24).await {
                                        Ok(gifs) => {
                                            let _ = events.send(UiEvent::GifsLoaded { query: None, gifs });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SendSticker { token, channel_id, sticker_id } => {
                                    match DiscordApi::new(token).send_sticker(&channel_id, &sticker_id).await {
                                        Ok(message) => {
                                            let _ = events.send(UiEvent::MessageSent(message));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SendGif { token, channel_id, gif_url } => {
                                    match DiscordApi::new(token).send_gif(&channel_id, &gif_url).await {
                                        Ok(message) => {
                                            let _ = events.send(UiEvent::MessageSent(message));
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
                                UiCommand::FetchProfile { token, user_id, guild_id } => {
                                    let api = DiscordApi::new(token);
                                    match api.user_profile(&user_id).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileLoaded { user: user.clone() });
                                            // Perfil de cliente (opcional; bots costumam receber 403).
                                            let full = api.user_profile_full(&user_id, guild_id.as_deref()).await.ok();
                                            // O membro é acessível a bots e traz a bio do servidor
                                            // e os cosméticos que valem naquele servidor.
                                            let member = match guild_id.as_deref().filter(|g| !g.is_empty()) {
                                                Some(gid) => api.guild_member(gid, &user_id).await.ok(),
                                                None => None,
                                            };
                                            if let Some(details) = profile_details_of(full.as_ref(), member.as_ref()) {
                                                let _ = events.send(UiEvent::ProfileDetailsLoaded {
                                                    user_id: user_id.clone(),
                                                    details,
                                                });
                                            }
                                            let collectibles = member
                                                .as_ref()
                                                .and_then(|m| m.get("collectibles").filter(|v| !v.is_null()).cloned())
                                                .or_else(|| user.collectibles.clone())
                                                .or_else(|| full.as_ref().and_then(profile_collectibles_of));
                                            let effect = member
                                                .as_ref()
                                                .and_then(|m| member_profile_effect(m, &collectibles))
                                                .or_else(|| user.profile_effect.clone())
                                                .or_else(|| full.as_ref().and_then(profile_effect_of));
                                            let decoration = member
                                                .as_ref()
                                                .and_then(|m| m.get("avatar_decoration_data").filter(|v| !v.is_null()).cloned())
                                                .or_else(|| user.avatar_decoration_data.clone());
                                            let product = match effect.as_ref().and_then(sku_of) {
                                                Some(sku) => api.collectible_product(&sku).await.ok(),
                                                None => None,
                                            };
                                            let frame_product = match collectibles.as_ref().and_then(frame_sku_of) {
                                                Some(sku) => api.collectible_product(&sku).await.ok(),
                                                None => None,
                                            };
                                            let _ = events.send(UiEvent::CosmeticsLoaded {
                                                user_id,
                                                avatar_decoration_data: decoration,
                                                collectibles,
                                                profile_effect: effect,
                                                profile_effect_product: product,
                                                profile_frame_product: frame_product,
                                            });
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
                                            if let Some(details) = profile_details_of(None, Some(&member)) {
                                                let _ = events.send(UiEvent::ProfileDetailsLoaded {
                                                    user_id: user_id.clone(),
                                                    details,
                                                });
                                            }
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
                                            let collectibles = pick("collectibles");
                                            let effect = member_profile_effect(&member, &collectibles);
                                            let frame_product = match collectibles.as_ref().and_then(frame_sku_of) {
                                                Some(sku) => api.collectible_product(&sku).await.ok(),
                                                None => None,
                                            };
                                            let _ = events.send(UiEvent::CosmeticsLoaded {
                                                user_id: user_id.clone(),
                                                avatar_decoration_data: pick("avatar_decoration_data"),
                                                collectibles,
                                                profile_effect: effect,
                                                profile_effect_product: None,
                                                profile_frame_product: frame_product,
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
                                UiCommand::LoadSoundboard => {
                                    match crate::soundboard::categories().await {
                                        Ok(categories) => {
                                            let _ = events.send(UiEvent::SoundboardCategories(categories));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadSounds { category } => {
                                    match crate::soundboard::sounds(&category).await {
                                        Ok(sounds) => {
                                            let _ = events.send(UiEvent::SoundsLoaded {
                                                source: category,
                                                sounds,
                                            });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SearchSounds { query } => {
                                    match crate::soundboard::search(&query).await {
                                        Ok(sounds) => {
                                            let source = format!("Busca: {query}");
                                            let _ = events.send(UiEvent::SoundsLoaded { source, sounds });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::PlaySound { url, name } => {
                                    match crate::soundboard::play(&url, &self_state).await {
                                        Ok(seconds) => {
                                            let _ = events.send(UiEvent::SoundQueued { name, seconds });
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

/// Lê o efeito de perfil de um perfil completo. O Discord devolve os dados
/// dentro de `user_profile` (e às vezes `guild_member_profile`).
fn profile_effect_of(profile: &serde_json::Value) -> Option<serde_json::Value> {
    let roots = [
        profile.get("guild_member_profile"),
        profile.get("user_profile"),
        Some(profile),
    ];
    for root in roots.into_iter().flatten() {
        if let Some(effect) = root.get("profile_effect").filter(|v| !v.is_null()) {
            return Some(effect.clone());
        }
        if let Some(effect) = root
            .get("collectibles")
            .and_then(|c| c.get("profile_effect"))
            .filter(|v| !v.is_null())
        {
            return Some(effect.clone());
        }
    }
    None
}

/// Colecionáveis de um perfil completo (a resposta aninha em `user_profile`).
fn profile_collectibles_of(profile: &serde_json::Value) -> Option<serde_json::Value> {
    let roots = [
        profile.get("guild_member_profile"),
        profile.get("user_profile"),
        Some(profile),
    ];
    let mut fallback = None;
    for root in roots.into_iter().flatten() {
        let Some(items) = root.get("collectibles").filter(|v| !v.is_null()) else { continue };
        let empty = items.as_array().map(|list| list.is_empty()).unwrap_or(false);
        if !empty {
            return Some(items.clone());
        }
        if fallback.is_none() {
            fallback = Some(items.clone());
        }
    }
    fallback
}

/// Bio, pronomes e servidores em comum. A bio pode vir do perfil completo
/// (`user_profile.bio`) ou, quando o endpoint é recusado para bots, do próprio
/// objeto do membro (`bio`, específica daquele servidor).
fn profile_details_of(
    profile: Option<&serde_json::Value>,
    member: Option<&serde_json::Value>,
) -> Option<ProfileDetails> {
    let text = |value: Option<&serde_json::Value>| {
        value
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let meta = profile.map(|full| {
        full.get("user_profile")
            .filter(|value| value.is_object())
            .unwrap_or(full)
    });
    let bio = text(meta.and_then(|value| value.get("bio"))).or_else(|| {
        text(member.and_then(|value| value.get("bio")))
            .or_else(|| text(member.and_then(|value| value.get("user")).and_then(|user| user.get("bio"))))
    });
    let pronouns = text(meta.and_then(|value| value.get("pronouns")));
    let mutual_guilds = profile
        .and_then(|full| full.get("mutual_guilds"))
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item
                        .get("id")
                        .and_then(serde_json::Value::as_str)
                        .filter(|id| !id.is_empty())?;
                    Some(ProfileMutualGuild {
                        id: id.to_owned(),
                        nick: text(item.get("nick")),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if bio.is_none() && pronouns.is_none() && mutual_guilds.is_empty() {
        return None;
    }
    Some(ProfileDetails { bio, pronouns, mutual_guilds })
}

/// Extrai o `sku_id` de um efeito/moldura.
fn sku_of(value: &serde_json::Value) -> Option<String> {
    value
        .get("sku_id")
        .or_else(|| value.get("skuId"))
        .or_else(|| value.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}

/// Sku da moldura nova dentro de `collectibles` (objeto ou lista de itens).
fn frame_sku_of(collectibles: &serde_json::Value) -> Option<String> {
    if let Some(items) = collectibles.as_array() {
        return items
            .iter()
            .find(|item| {
                item.get("type").and_then(|v| v.as_u64()) == Some(3)
                    || item.get("avatar_frame").is_some()
                    || item.get("profile_frame").is_some()
            })
            .and_then(sku_of);
    }
    for key in ["avatar_frame", "avatarFrame", "profile_frame", "profileFrame"] {
        if let Some(frame) = collectibles.get(key).filter(|v| !v.is_null()) {
            return sku_of(frame);
        }
    }
    None
}

/// Efeito de perfil que veio no membro (campo próprio ou dentro de `collectibles`).
fn member_profile_effect(member: &serde_json::Value, collectibles: &Option<serde_json::Value>) -> Option<serde_json::Value> {
    member
        .get("profile_effect")
        .or_else(|| member.get("profileEffect"))
        .filter(|v| !v.is_null())
        .cloned()
        .or_else(|| {
            collectibles
                .as_ref()
                .and_then(|c| c.get("profile_effect").or_else(|| c.get("profileEffect")))
                .filter(|v| !v.is_null())
                .cloned()
        })
        .or_else(|| {
            member
                .get("profile_effect_id")
                .and_then(|v| v.as_str())
                .filter(|id| !id.is_empty())
                .map(|id| serde_json::json!({ "id": id }))
        })
}

#[cfg(test)]
mod tests {
    use super::{frame_sku_of, profile_collectibles_of, profile_details_of, profile_effect_of};
    use serde_json::json;

    #[test]
    fn le_efeito_e_moldura_dentro_do_perfil_de_cliente() {
        let profile = json!({
            "user": { "id": "1" },
            "user_profile": {
                "profile_effect": { "id": "fx-1" },
                "collectibles": [{ "type": 3, "sku_id": "frame-1" }]
            }
        });
        assert_eq!(profile_effect_of(&profile).expect("efeito")["id"], "fx-1");
        let collectibles = profile_collectibles_of(&profile).expect("colecionáveis");
        assert_eq!(frame_sku_of(&collectibles).as_deref(), Some("frame-1"));
    }

    #[test]
    fn perfil_do_servidor_vence_o_global() {
        let profile = json!({
            "user_profile": {
                "profile_effect": { "id": "global" },
                "collectibles": []
            },
            "guild_member_profile": {
                "profile_effect": { "id": "servidor" },
                "collectibles": [{ "type": 3, "sku_id": "frame-servidor" }]
            }
        });
        assert_eq!(profile_effect_of(&profile).expect("efeito")["id"], "servidor");
        let collectibles = profile_collectibles_of(&profile).expect("colecionáveis");
        assert_eq!(frame_sku_of(&collectibles).as_deref(), Some("frame-servidor"));
    }

    #[test]
    fn moldura_tambem_e_lida_no_formato_de_objeto() {
        let collectibles = json!({
            "avatar_frame": { "sku_id": "frame-2", "layers": [{ "id": "1" }] }
        });
        assert_eq!(frame_sku_of(&collectibles).as_deref(), Some("frame-2"));
    }

    #[test]
    fn le_bio_pronomes_e_servidores_em_comum() {
        let profile = json!({
            "user_profile": { "bio": "  olá  ", "pronouns": "ela/dela" },
            "mutual_guilds": [{ "id": "10", "nick": "Ana" }, { "id": "11" }]
        });
        let details = profile_details_of(Some(&profile), None).expect("detalhes");
        assert_eq!(details.bio.as_deref(), Some("olá"));
        assert_eq!(details.pronouns.as_deref(), Some("ela/dela"));
        assert_eq!(details.mutual_guilds.len(), 2);
        assert_eq!(details.mutual_guilds[0].nick.as_deref(), Some("Ana"));
    }

    #[test]
    fn usa_a_bio_do_membro_quando_o_perfil_completo_falha() {
        let member = json!({ "user": { "id": "1" }, "bio": "bio do servidor" });
        let details = profile_details_of(None, Some(&member)).expect("detalhes");
        assert_eq!(details.bio.as_deref(), Some("bio do servidor"));
        assert!(details.mutual_guilds.is_empty());
    }
}
