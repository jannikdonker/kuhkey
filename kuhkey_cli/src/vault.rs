use std::{env, fs};

use anyhow::{Context, Result};
use kuhkey_core::{
    APP_ID, KEY_LEN, VaultLocked,
    session::{SESSION_ENV_VAR, Session},
};
use zeroize::Zeroizing;

/// Reads all vaults from the data directory.
pub fn load_vaults() -> Result<Vec<VaultLocked>> {
    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    let vaults_dir = data_dir.join(APP_ID);

    let mut vaults = Vec::new();
    if !vaults_dir.exists() {
        return Ok(vaults);
    }

    for entry in fs::read_dir(&vaults_dir)? {
        let path = entry?.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "barn") {
            vaults.push(VaultLocked::read_from_disk(&path)?);
        }
    }

    Ok(vaults)
}

/// Loads the vault key from the active CLI session.
#[allow(dead_code)] // Used by upcoming vault entry commands
pub fn check_unlocked() -> Result<Zeroizing<[u8; KEY_LEN]>> {
    let env_key = env::var(SESSION_ENV_VAR)
        .context("KuhKey Vault not unlocked! Run `vault unlock` first.")?;
    Session::load(&env_key).context("Failed to load session. Run `vault unlock` to unlock again.")
}
