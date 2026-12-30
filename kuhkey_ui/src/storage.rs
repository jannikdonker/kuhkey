use dioxus::prelude::*;
use kuhkey_core::{Entry, VaultLocked, VaultUnlocked};

#[cfg(not(target_arch = "wasm32"))]
use kuhkey_core::APP_ID;
#[cfg(not(target_arch = "wasm32"))]
use std::{ffi::OsStr, path::PathBuf};

#[cfg(target_arch = "wasm32")]
use dioxus::core::bail;

/// Adds the entry to the vault, or updates it if it already exists, and saves the vault
pub async fn save_entry(vault: &mut VaultUnlocked, key: &[u8; 32], entry: Entry) -> Result<()> {
    if let Some(existing) = vault.get_entry_mut(entry.get_id()) {
        *existing = entry;
    } else {
        vault.add_entry(entry)?;
    }

    save_vault(&vault.lock_with_key(key)?).await
}

#[cfg(not(target_arch = "wasm32"))]
fn vaults_dir() -> Result<PathBuf> {
    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    Ok(data_dir.join(APP_ID))
}

/// Returns all vaults of the user, still locked
#[cfg(not(target_arch = "wasm32"))]
pub async fn list_vaults() -> Result<Vec<VaultLocked>> {
    let mut vaults = Vec::new();

    let dir = vaults_dir()?;
    if !dir.exists() {
        return Ok(vaults);
    }

    let mut files = tokio::fs::read_dir(&dir).await?;
    while let Some(file) = files.next_entry().await? {
        let path = file.path();
        if path.extension() != Some(OsStr::new("barn")) {
            continue;
        }

        match VaultLocked::async_read_from_disk(&path).await {
            Ok(vault) => vaults.push(vault),
            // TODO: Once we have the ui for error reporting we can display that here
            Err(_) => info!("Invalid vault read: `{path:?}`"),
        }
    }

    Ok(vaults)
}

/// Reads one vault, still locked
#[cfg(not(target_arch = "wasm32"))]
pub async fn read_vault(vault_id: &str) -> Result<VaultLocked> {
    let path = vaults_dir()?.join(format!("{vault_id}.barn"));
    let vault = VaultLocked::async_read_from_disk(&path).await?;
    Ok(vault)
}

/// Saves a locked vault
#[cfg(not(target_arch = "wasm32"))]
pub async fn save_vault(vault: &VaultLocked) -> Result<()> {
    vault.async_write_to_disk(None).await?;
    Ok(())
}

// TODO (#267): get the vaults from the desktop app, until then these only return an error

#[cfg(target_arch = "wasm32")]
pub async fn list_vaults() -> Result<Vec<VaultLocked>> {
    bail!("The extension can't list vaults yet")
}

#[cfg(target_arch = "wasm32")]
pub async fn read_vault(_vault_id: &str) -> Result<VaultLocked> {
    bail!("The extension can't read vaults yet")
}

#[cfg(target_arch = "wasm32")]
pub async fn save_vault(_vault: &VaultLocked) -> Result<()> {
    bail!("The extension can't save vaults yet")
}
