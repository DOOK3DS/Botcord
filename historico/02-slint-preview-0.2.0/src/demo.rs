//! Prévia visual com dados de exemplo (só existe na cópia de teste, não no app).
use crate::ui::*;
use slint::{Color, Image, ModelRc, SharedString, VecModel};

fn s(text: &str) -> SharedString { SharedString::from(text) }

pub fn run(mode: &str, out: String) -> Result<(), Box<dyn std::error::Error>> {
    let app = AppWindow::new()?;
    app.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    app.set_screen(1);
    app.set_self_id(s("1"));
    app.set_self_name(s("DAVI"));
    app.set_self_initials(s("D"));
    app.set_self_online(true);
    app.set_voice_connected(true);
    app.set_voice_channel_name(s("trenó-1"));
    app.set_sidebar_title(s("Natal"));
    app.set_dm_unread_total(0);

    let guilds = vec![
        GuildRow { id: s("1"), name: s("Checkpoint"), initials: s("CK"), icon: Image::default(), selected: false },
        GuildRow { id: s("2"), name: s("Natal"), initials: s("NT"), icon: Image::default(), selected: true },
    ];
    app.set_guilds(ModelRc::new(VecModel::from(guilds)));

    let channels = vec![
        ChannelRow { id: s("c1"), name: s("CORAL NATALINO"), kind: 2, selected: false },
        ChannelRow { id: s("c2"), name: s("pedidos-de-musica"), kind: 0, selected: true },
        ChannelRow { id: s("c3"), name: s("jingle-bells"), kind: 1, selected: false },
        ChannelRow { id: s("c4"), name: s("noite-feliz"), kind: 1, selected: false },
        ChannelRow { id: s("c5"), name: s("PRAÇA DOS TRENÓS"), kind: 2, selected: false },
        ChannelRow { id: s("c6"), name: s("trenó-1"), kind: 1, selected: false },
        ChannelRow { id: s("c7"), name: s("trenó-2"), kind: 1, selected: false },
    ];
    app.set_channels(ModelRc::new(VecModel::from(channels)));
    let voice = vec![
        VoiceMemberRow { channel_id: s("c6"), user_id: s("1"), name: s("DAVI"), initials: s("D"), avatar: Image::default() },
        VoiceMemberRow { channel_id: s("c6"), user_id: s("2"), name: s("poucasombra"), initials: s("P"), avatar: Image::default() },
    ];
    app.set_voice_members(ModelRc::new(VecModel::from(voice)));

    let mk_member = |id: &str, name: &str, status: i32, color: Color| MemberRow {
        user_id: s(id), name: s(name), initials: s(&name[..1]), avatar: Image::default(), status, color,
    };
    let groups = vec![
        MemberGroupRow { title: s("CAPITÕES — 2"), rows: ModelRc::new(VecModel::from(vec![
            mk_member("1", "DAVI", 0, Color::from_rgb_u8(0xf0, 0xb2, 0x32)),
            mk_member("2", "poucasombra", 0, Color::from_rgb_u8(0xeb, 0x45, 0x9f)),
        ])) },
        MemberGroupRow { title: s("OS CARAS — 3"), rows: ModelRc::new(VecModel::from(vec![
            mk_member("3", "Alex", 0, Color::from_rgb_u8(0x58, 0x65, 0xf2)),
            mk_member("4", "Cronos", 2, Color::from_rgb_u8(0x58, 0x65, 0xf2)),
            mk_member("5", "Luau", 1, Color::from_rgb_u8(0x58, 0x65, 0xf2)),
        ])) },
        MemberGroupRow { title: s("OFFLINE — 1"), rows: ModelRc::new(VecModel::from(vec![
            mk_member("6", "Criança", 3, Color::from_rgb_u8(0x98, 0x9c, 0xa6)),
        ])) },
    ];
    app.set_member_groups(ModelRc::new(VecModel::from(groups)));

    let msg = |id: &str, author: &str, bot: bool, time: &str, content: &str, attachments: Vec<AttachmentRow>| MessageRow {
        id: s(id), author_name: s(author), author_initials: s(&author[..1]), author_avatar: Image::default(),
        is_bot: bot, time: s(time), content: s(content), attachments: ModelRc::new(VecModel::from(attachments)),
    };
    let messages = vec![
        msg("m1", "DAVI", true, "Hoje às 16:18", "Está disponível? Bora um fort então?", vec![]),
        msg("m2", "poucasombra", false, "Hoje às 16:19", "Jae br", vec![]),
        msg("m3", "DAVI", true, "Hoje às 16:31", "Entra aí", vec![AttachmentRow { filename: s("video-1794.mp4"), url: s(""), preview: Image::default(), is_image: false }]),
        msg("m4", "poucasombra", false, "Hoje às 16:43", "kkkk olha essa", vec![]),
    ];
    app.set_messages(ModelRc::new(VecModel::from(messages)));
    app.set_chat_ready(true);
    app.set_is_dm_chat(false);
    app.set_chat_title(s("pedidos-de-musica"));
    app.set_chat_peer_initials(s("#"));
    app.set_composer(s(""));
    app.set_status_text(s(""));

    let dms = vec![DmRow { id: s("9"), name: s("poucasombra"), initials: s("P"), avatar: Image::default(), unread: s("2"), is_group: false }];

    match mode {
        "dm" => {
            app.set_dm_mode(true);
            app.set_dms(ModelRc::new(VecModel::from(dms)));
            app.set_is_dm_chat(true);
            app.set_chat_title(s("poucasombra"));
            app.set_chat_peer_initials(s("P"));
        }
        "profile" => {
            app.set_profile_open(true);
            app.set_edit_name(s("DAVI"));
            app.set_profile(ProfileData {
                user_id: s("1"), name: s("DAVI"), username: s("davi_bot"), initials: s("D"),
                avatar: Image::default(), banner: Image::default(), status: 0, is_bot: true,
            });
        }
        _ => {}
    }

    let path = out.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        let _ = std::process::Command::new("import").args(["-window", "root", &path]).status();
        std::process::exit(0);
    });
    app.run()?;
    Ok(())
}
