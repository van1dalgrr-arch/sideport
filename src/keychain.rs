use anyhow::{Context, Result};
use keyring::Entry;

const SERVICE: &str = "sideport";
const ACCOUNT_KEY: &str = "apple_id";
const PASSWORD_KEY: &str = "apple_password";

pub fn save_apple_id(apple_id: &str, password: &str) -> Result<()> {
    let entry_id = Entry::new(SERVICE, ACCOUNT_KEY);
    let entry_pw = Entry::new(SERVICE, PASSWORD_KEY);

    entry_id.set_password(apple_id).context("save apple id to keychain")?;
    entry_pw.set_password(password).context("save password to keychain")?;

    Ok(())
}

pub fn load_apple_id() -> Result<Option<(String, String)>> {
    let entry_id = Entry::new(SERVICE, ACCOUNT_KEY);
    let entry_pw = Entry::new(SERVICE, PASSWORD_KEY);

    let apple_id = match entry_id.get_password() {
        Ok(id) => id,
        Err(keyring::Error::NoEntry) => return Ok(None),
        Err(e) => return Err(e).context("load apple id from keychain"),
    };

    let password = entry_pw.get_password().context("load password from keychain")?;

    Ok(Some((apple_id, password)))
}

#[allow(dead_code)]
pub fn delete_apple_id() -> Result<()> {
    let entry_id = Entry::new(SERVICE, ACCOUNT_KEY);
    let entry_pw = Entry::new(SERVICE, PASSWORD_KEY);

    let _ = entry_id.delete_password();
    let _ = entry_pw.delete_password();

    Ok(())
}