pub mod create;
pub mod list;
pub mod lock;
pub mod unlock;

use std::{env, fs};

use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use kuhkey_core::{
    APP_ID, VaultLocked, VaultUnlocked,
    session::{SESSION_ENV_VAR, Session, SessionData},
};

use self::{create::CreateArgs, list::ListArgs, lock::LockArgs, unlock::UnlockArgs};

#[derive(Debug, Args)]
pub struct VaultArgs {
    #[command(subcommand)]
    pub command: VaultCommands,
}

#[derive(Debug, Subcommand)]
pub enum VaultCommands {
    /// Create a new KuhKey Vault
    Create(CreateArgs),

    /// List all available Vaults
    List(ListArgs),

    /// Unlock your vault
    Unlock(UnlockArgs),

    /// Lock your vault and destroy the active session
    Lock(LockArgs),
}

impl VaultArgs {
    pub fn run(self) -> Result<()> {
        match self.command {
            VaultCommands::Create(args) => args.run(),
            VaultCommands::List(args) => args.run(),
            VaultCommands::Unlock(args) => args.run(),
            VaultCommands::Lock(args) => args.run(),
        }
    }
}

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

/// Loads the active CLI session (vault ID and derived key).
pub fn check_unlocked() -> Result<SessionData> {
    let env_key = env::var(SESSION_ENV_VAR)
        .context("KuhKey Vault not unlocked! Run `vault unlock` first.")?;
    Session::load(&env_key).context("Failed to load session. Run `vault unlock` to unlock again.")
}

/// Loads and unlocks the vault associated with the active CLI session.
pub fn get_unlocked_vault() -> Result<VaultUnlocked> {
    let session = check_unlocked()
        .context("No active session. Run `vault unlock` to unlock a vault.")?;
    let id = session.get_vault_id();

    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    let direct_path = data_dir.join(APP_ID).join(format!("{id}.barn"));
    let locked = VaultLocked::read_from_disk(&direct_path)
        .with_context(|| format!("Unlocked vault ({id}) could not be found on disk"))?;

    locked
        .unlock_with_key(session.get_vault_key())
        .context("Failed to unlock vault with active session. Run `vault unlock` to unlock again.")
}
