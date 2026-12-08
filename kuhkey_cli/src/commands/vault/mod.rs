pub mod create;
pub mod list;
pub mod lock;
pub mod unlock;

use anyhow::Result;
use clap::{Args, Subcommand};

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
