//! API keys owned by Antro, kept in the OS credential store.
//!
//! Agent CLI credentials are never read or written here (ADR 0003), and no command
//! returns a secret to the frontend.

use keyring::Entry;

use crate::error::Result;

const SERVICE: &str = "tech.mnr.antro";

pub fn set(key_ref: &str, secret: &str) -> Result<()> {
    Ok(Entry::new(SERVICE, key_ref)?.set_password(secret)?)
}

pub fn get(key_ref: &str) -> Result<Option<String>> {
    match Entry::new(SERVICE, key_ref)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

pub fn delete(key_ref: &str) -> Result<()> {
    match Entry::new(SERVICE, key_ref)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(err.into()),
    }
}
