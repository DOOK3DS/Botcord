//! Modo de demonstração visual: os mesmos dados fictícios do Demo do WebView (ui/web/app.js).
//! Só é compilado com `--features design-demo`, para comparar as duas telas no mesmo estado.
//! Não entra no build normal e não toca na rede.

use serde_json::json;

use super::{BotcordUi, VoiceUser};
use crate::admin::GuildAccess;
use crate::models::{Attachment, Channel, DiscordMessage, DiscordUser, DmChannel, Guild, Member, MessageAuthor, Role};

const ME: &str = "900000000000000001";
const GUILD: &str = "800000000000000001";
const GENERAL: &str = "700000000000000004";
const VOICE_ROOM: &str = "700000000000000007";

fn author(id: &str, name: &str) -> MessageAuthor {
    MessageAuthor {
        id: id.to_owned(),
        username: name.to_lowercase().replace(' ', ""),
        global_name: Some(name.to_owned()),
        avatar: None,
        bot: false,
    }
}

fn ch(id: &str, name: &str, kind: u64, parent: Option<&str>, position: i64) -> Channel {
    Channel { id: id.into(), name: name.into(), kind, parent_id: parent.map(str::to_owned), position }
}

fn message(id: &str, channel: &str, minutes_ago: i64, author: MessageAuthor, content: &str) -> DiscordMessage {
    DiscordMessage {
        id: id.into(),
        channel_id: channel.into(),
        guild_id: Some(GUILD.into()),
        content: content.into(),
        timestamp: at(minutes_ago),
        author,
        kind: 0,
        ..Default::default()
    }
}

fn at(minutes_ago: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::minutes(minutes_ago)).to_rfc3339()
}

fn file(id: &str, name: &str, content_type: &str, size: u64) -> Attachment {
    Attachment {
        id: id.into(),
        filename: name.into(),
        url: format!("https://exemplo.com/{name}"),
        content_type: Some(content_type.into()),
        size: Some(size),
        ..Default::default()
    }
}

/// Preenche a interface com o estado do WebView em `?voice`: #geral aberto e a call "Sala de voz" conectada.
pub fn seed(view: &mut BotcordUi) {
    let bot = DiscordUser {
        id: ME.into(),
        username: "botdemo".into(),
        global_name: Some("Bot Demo".into()),
        avatar: None,
        banner: None,
        bot: true,
    };
    view.current_user = Some(bot);
    view.guilds = vec![
        Guild { id: GUILD.into(), name: "Servidor de Exemplo".into(), icon: None },
        Guild { id: "800000000000000002".into(), name: "Estúdio Pixel".into(), icon: None },
    ];
    view.selected_guild = Some(GUILD.into());
    view.channels = vec![
        ch("700000000000000001", "INFORMAÇÕES", 4, None, 0),
        ch("700000000000000002", "avisos", 5, Some("700000000000000001"), 0),
        ch("700000000000000003", "regras", 0, Some("700000000000000001"), 1),
        ch(GENERAL, "geral", 0, None, 0),
        ch("700000000000000005", "ideias", 0, None, 1),
        ch("700000000000000006", "TEXTO EXTRA", 4, None, 1),
        ch(VOICE_ROOM, "Sala de voz", 2, Some("700000000000000008"), 0),
        ch("700000000000000009", "Jogos", 2, Some("700000000000000008"), 1),
        ch("700000000000000008", "VOZ", 4, None, 2),
    ];
    super::sort_channels(&mut view.channels);
    view.selected_channel = Some(GENERAL.into());
    view.roles = vec![
        Role { id: GUILD.into(), name: "@everyone".into(), color: 0, position: 0, managed: false, hoist: false, permissions: String::new() },
        Role { id: "600000000000000001".into(), name: "Moderação".into(), color: 0x57f287, position: 3, managed: false, hoist: true, permissions: String::new() },
        Role { id: "600000000000000002".into(), name: "Artistas".into(), color: 0xeb459e, position: 2, managed: false, hoist: true, permissions: String::new() },
    ];
    let members = [
        ("100000000000000001", "Ana Lima", vec!["600000000000000001"], "online"),
        ("100000000000000002", "Bruno Costa", vec!["600000000000000002"], "idle"),
        ("100000000000000003", "Carla Souza", vec!["600000000000000002"], "online"),
        ("100000000000000004", "Diego Alves", vec![], "online"),
        ("100000000000000005", "Elisa Rocha", vec![], "dnd"),
        ("100000000000000006", "Fábio Mota", vec![], "offline"),
        ("100000000000000007", "Gabi Nunes", vec![], "offline"),
        ("100000000000000008", "Hugo Dias", vec!["600000000000000001"], "offline"),
    ];
    view.members = members
        .iter()
        .map(|(id, name, roles, status)| Member {
            user_id: (*id).into(),
            name: (*name).into(),
            avatar: None,
            roles: roles.iter().map(|role| (*role).to_owned()).collect(),
            bot: false,
            status: (*status).into(),
        })
        .collect();

    let ana = author("100000000000000001", "Ana Lima");
    let bruno = author("100000000000000002", "Bruno Costa");
    let carla = author("100000000000000003", "Carla Souza");
    let diego = author("100000000000000004", "Diego Alves");
    let elisa = author("100000000000000005", "Elisa Rocha");
    let hugo = author("100000000000000008", "Hugo Dias");
    let mut messages = vec![
        message("500000000000000001", GENERAL, 260, ana.clone(), "Bom dia, pessoal! Quem vai na call hoje à noite?"),
        message("500000000000000002", GENERAL, 258, bruno.clone(), "Eu vou! Só preciso terminar uma coisa antes."),
        message("500000000000000003", GENERAL, 250, carla.clone(), "Bora. Vou fazer **pizza** pra quem chegar primeiro, combinado? Lembrem de olhar o canal de #avisos."),
        message("500000000000000004", GENERAL, 240, diego.clone(), "Segue a captura do projeto que estou testando:"),
        message("500000000000000005", GENERAL, 238, elisa.clone(), "Ficou ótimo! O link é https://exemplo.com/projeto"),
        message("500000000000000006", GENERAL, 60, ana.clone(), "```\nfn main() {\n    println!(\"olá\");\n}\n```"),
        message("500000000000000007", GENERAL, 30, carla.clone(), "Marcando o <@100000000000000002> pra ver se ele topa."),
        message("500000000000000008", GENERAL, 29, bruno.clone(), "Topo sim! Já estou com o microfone pronto."),
        message("500000000000000009", GENERAL, 4, diego.clone(), "Planilha de roteiro: `roteiro-final.pdf`"),
        message("500000000000000010", GENERAL, 1, elisa.clone(), "Estou no servidor agora. Até mais tarde!"),
    ];
    messages[3].attachments = vec![Attachment { size: Some(2048), ..file("1", "captura.png", "image/png", 2048) }];
    messages[8].attachments = vec![file("2", "roteiro-final.pdf", "application/pdf", 482_000)];
    let join = DiscordMessage { kind: 7, ..message("500000000000000011", GENERAL, 45, hugo.clone(), "") };
    messages.insert(5, join);
    let welcome = DiscordMessage {
        id: "500000000000000012".into(),
        channel_id: GENERAL.into(),
        guild_id: Some(GUILD.into()),
        kind: 0,
        webhook_id: Some("960000000000000001".into()),
        timestamp: at(44),
        author: MessageAuthor {
            id: "950000000000000001".into(),
            username: "Lorita".into(),
            global_name: Some("Lorita".into()),
            avatar: None,
            bot: true,
        },
        embeds: vec![json!({
            "type": "rich",
            "title": "Bem-vindo(a) ao servidor!",
            "description": "Olá, <@100000000000000008>! Leia as **regras** e apresente-se em #geral.",
            "color": 0x5865f2,
            "fields": [
                { "name": "Membros", "value": "142", "inline": true },
                { "name": "Canal de voz", "value": "Sala de voz", "inline": true }
            ],
            "footer": { "text": "Mensagem automática" },
            "timestamp": at(44)
        })],
        components: vec![json!({
            "type": 1,
            "components": [
                { "type": 2, "style": 5, "label": "Ver regras", "url": "https://exemplo.com/regras" },
                { "type": 2, "style": 1, "label": "Apresentar-se" }
            ]
        })],
        ..Default::default()
    };
    messages.insert(6, welcome);
    let gif = DiscordMessage {
        sticker_items: vec![json!({ "id": "880000000000000001", "name": "Joinha", "format_type": 4 })],
        embeds: vec![json!({ "type": "image", "image": { "url": "https://exemplo.com/gif.gif" } })],
        content: "https://tenor.com/view/exemplo".into(),
        ..message("500000000000000013", GENERAL, 20, carla.clone(), "")
    };
    messages.insert(7, gif);
    let voice_note = DiscordMessage {
        flags: 8192,
        attachments: vec![Attachment {
            id: "3".into(),
            filename: "voice-message.ogg".into(),
            url: "https://exemplo.com/voice.ogg".into(),
            content_type: Some("audio/ogg".into()),
            size: Some(22_000),
            flags: 0,
            duration_secs: Some(12.4),
            waveform: Some(waveform_demo()),
            width: None,
            height: None,
        }],
        ..message("500000000000000014", GENERAL, 15, bruno.clone(), "")
    };
    messages.insert(8, voice_note);
    let video = DiscordMessage {
        attachments: vec![file("4", "clipe.mp4", "video/mp4", 5_400_000)],
        ..message("500000000000000015", GENERAL, 12, elisa.clone(), "Gravei um clipe rápido")
    };
    messages.insert(9, video);
    view.messages = messages;

    view.dm_channels = vec![
        DmChannel {
            id: "400000000000000001".into(),
            kind: 1,
            name: None,
            last_message_id: None,
            recipients: vec![author("100000000000000002", "Bruno Costa")],
        },
        DmChannel {
            id: "400000000000000002".into(),
            kind: 1,
            name: None,
            last_message_id: None,
            recipients: vec![author("100000000000000003", "Carla Souza")],
        },
    ];
    view.voice_channel = Some(VOICE_ROOM.into());
    view.voice_guild_id = Some(GUILD.into());
    view.voice_status = "Voz conectada".into();
    view.voice_users = vec![
        VoiceUser { user_id: "100000000000000001".into(), channel_id: VOICE_ROOM.into(), name: "Ana Lima".into() },
        VoiceUser { user_id: "100000000000000003".into(), channel_id: VOICE_ROOM.into(), name: "Carla Souza".into() },
    ];
    view.gateway_status = "Online".into();
    view.show_members = true;
    view.guild_access = Some(GuildAccess {
        administrator: true,
        manage_guild: true,
        manage_channels: true,
        manage_roles: true,
        manage_nicknames: true,
        kick_members: true,
        ban_members: true,
        moderate_members: true,
    });
    view.status.clear();

    // Para conferir os painéis sem clicar: BOTCORD_DEMO_VIEW=settings | admin | admin-members | emoji | gif | sticker.
    match std::env::var("BOTCORD_DEMO_VIEW").as_deref() {
        Ok("settings") => view.show_settings = true,
        Ok("admin") => view.show_admin = true,
        Ok("admin-members") => {
            view.show_admin = true;
            view.gs_tab = super::GsTab::Members;
        }
        Ok("emoji") => view.composer_panel = super::ComposerPanel::Emoji,
        Ok("gif") => view.composer_panel = super::ComposerPanel::Gif,
        Ok("sticker") => view.composer_panel = super::ComposerPanel::Stickers,
        Ok("profile") => view.show_profile = true,
        Ok(mode @ ("avatar-editor" | "banner-editor")) => {
            // Imagem de teste vem de BOTCORD_DEMO_IMAGE; sem ela o editor não abre.
            if let Ok(path) = std::env::var("BOTCORD_DEMO_IMAGE") {
                let path = std::path::PathBuf::from(path);
                if let Ok(natural) = super::image_edit::natural_size(&path) {
                    view.image_editor = Some(super::ImageEditor {
                        path,
                        is_banner: mode == "banner-editor",
                        natural,
                        zoom: 1.0,
                        offset: (0.0, 0.0),
                        drag: None,
                    });
                }
            }
        }
        _ => {}
    }
}

/// Forma de onda de exemplo (base64, 1 byte por amostra), como a do WebView.
fn waveform_demo() -> String {
    let bytes: Vec<u8> = (0..120u32).map(|i| ((i * 37) % 200 + 20) as u8).collect();
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes)
}
