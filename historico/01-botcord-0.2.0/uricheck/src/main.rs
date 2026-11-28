use tokio_tungstenite::tungstenite::client::IntoClientRequest;
fn main() {
    for url in ["wss://gateway.discord.gg?v=10&encoding=json", "wss://gateway.discord.gg/?v=10&encoding=json"] {
        let req = url.into_client_request().unwrap();
        println!("{url}\n  request-target: {:?}", req.uri().path_and_query().map(|p| p.as_str().to_owned()));
    }
}
