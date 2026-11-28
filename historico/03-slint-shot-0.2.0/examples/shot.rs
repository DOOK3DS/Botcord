// Renderiza a interface com dados de exemplo em PNG (só para conferir o layout).
use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ModelRc, SharedString, VecModel};

slint::include_modules!();

struct Shot {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for Shot {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn main() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Shot { window: window.clone() })).unwrap();

    let app = AppWindow::new().unwrap();
    let (w, h) = (1280u32, 820u32);
    window.set_size(slint::PhysicalSize::new(w, h));
    app.show().unwrap();

    let mode = std::env::args().nth(1).unwrap_or_default();
    app.set_screen(1);
    app.set_self_name("DAVI".into());
    app.set_self_initials("D".into());
    app.set_self_online(true);
    app.set_sidebar_title("Checkpoint".into());
    app.set_guilds(model(vec![
        GuildRow { id: "1".into(), name: "Checkpoint".into(), initials: "CK".into(), selected: true, ..Default::default() },
        GuildRow { id: "2".into(), name: "Outro".into(), initials: "OT".into(), selected: false, ..Default::default() },
    ]));
    app.set_chat_ready(true);
    app.set_chat_title("pedidos-de-musica".into());
    app.set_is_dm_chat(false);
    app.set_voice_connected(true);
    app.set_voice_channel_name("Trenó-1".into());
    app.set_warning_text("".into());
    app.set_status_text("".into());
    app.set_channels(model(vec![
        ChannelRow { id: "c0".into(), name: "CORAL NATALINO".into(), kind: 2, selected: false },
        ChannelRow { id: "c1".into(), name: "pedidos-de-musica".into(), kind: 0, selected: true },
        ChannelRow { id: "c2".into(), name: "jingle-bells".into(), kind: 1, selected: false },
        ChannelRow { id: "c3".into(), name: "noite-feliz".into(), kind: 1, selected: false },
        ChannelRow { id: "c4".into(), name: "PRAÇA DOS TRENÓS".into(), kind: 2, selected: false },
        ChannelRow { id: "c5".into(), name: "Trenó-1".into(), kind: 1, selected: false },
    ]));
    app.set_voice_members(model(vec![
        VoiceMemberRow { channel_id: "c5".into(), user_id: "u1".into(), name: "DAVI".into(), initials: "D".into(), ..Default::default() },
        VoiceMemberRow { channel_id: "c5".into(), user_id: "u2".into(), name: "poucasombra".into(), initials: "P".into(), ..Default::default() },
    ]));
    let attach_text = AttachmentRow { filename: "arquivo.mp4".into(), ..Default::default() };
    app.set_messages(model(vec![
        MessageRow { id: "m1".into(), author_name: "DAVI".into(), author_initials: "D".into(), is_bot: true, time: "16:18".into(), content: "oi bl".into(), attachments: model(vec![]), ..Default::default() },
        MessageRow { id: "m2".into(), author_name: "poucasombra".into(), author_initials: "P".into(), is_bot: false, time: "16:18".into(), content: "Opa mn, tudo bem por aí? Esta é uma mensagem um pouco mais longa para testar a quebra de linha no chat.".into(), attachments: model(vec![]), ..Default::default() },
        MessageRow { id: "m3".into(), author_name: "DAVI".into(), author_initials: "D".into(), is_bot: true, time: "16:31".into(), content: "".into(), attachments: model(vec![attach_text]), ..Default::default() },
    ]));
    app.set_member_groups(model(vec![
        MemberGroupRow { title: "CAPITÕES — 2".into(), rows: model(vec![
            MemberRow { user_id: "a".into(), name: "DAVI".into(), initials: "D".into(), status: 0, color: slint::Color::from_rgb_u8(0x4d,0x56,0xfd), ..Default::default() },
            MemberRow { user_id: "b".into(), name: "poucasombra".into(), initials: "P".into(), status: 1, color: slint::Color::from_rgb_u8(0xee,0xf0,0xf3), ..Default::default() },
        ]) },
        MemberGroupRow { title: "OFFLINE — 1".into(), rows: model(vec![
            MemberRow { user_id: "c".into(), name: "Alex".into(), initials: "A".into(), status: 3, color: slint::Color::from_rgb_u8(0x96,0x9c,0xa7), ..Default::default() },
        ]) },
    ]));
    if mode == "settings" {
        app.set_settings_open(true);
        app.set_settings_tab(1);
        app.set_bot_name_input("NEXY".into());
    }
    if mode == "profile" {
        app.set_profile_open(true);
    }

    slint::platform::update_timers_and_animations();
    let mut buffer = vec![PremultipliedRgbaColor { red: 0, green: 0, blue: 0, alpha: 255 }; (w * h) as usize];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, w as usize);
    });
    let bytes: Vec<u8> = buffer.iter().flat_map(|p| [p.red, p.green, p.blue]).collect();
    let image = image::RgbImage::from_raw(w, h, bytes).unwrap();
    let out = format!("/tmp/claude-0/-home-claude/44a8b16d-69af-5a6d-b74a-3a48bb923790/scratchpad/shot-{}.png", if mode.is_empty() { "chat".to_owned() } else { mode });
    image.save(&out).unwrap();
    println!("{out}");
}
