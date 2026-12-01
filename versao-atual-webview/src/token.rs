//! Token do bot guardado no Gerenciador de Credenciais do Windows (nunca em arquivo
//! nem em log). Fora do Windows o token não é lembrado.

#[cfg(windows)]
fn saved_token_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("Botcord", "discord-bot-token").map_err(|error| error.to_string())
}

#[cfg(windows)]
pub fn load() -> Option<String> {
    saved_token_entry().ok()?.get_password().ok()
}

#[cfg(windows)]
pub fn save(token: &str) -> Result<(), String> {
    saved_token_entry()?.set_password(token).map_err(|error| error.to_string())
}

#[cfg(windows)]
pub fn delete() -> Result<(), String> {
    let entry = saved_token_entry()?;
    // A ausência de credencial é um estado normal: não há nada a remover.
    if entry.get_password().is_err() {
        return Ok(());
    }
    entry.delete_credential().map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub fn load() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn save(_token: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn delete() -> Result<(), String> {
    Ok(())
}
