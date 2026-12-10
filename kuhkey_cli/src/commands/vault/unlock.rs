use anyhow::{Context, Result, bail};
use clap::Args;
use colored::Colorize;
use kuhkey_core::session::{DEFAULT_SESSION_TTL, SESSION_ENV_VAR, Session};
use std::time::Duration;
use zeroize::Zeroizing;

use super::load_vaults;

// max for --ttl, 24h
const MAX_TTL_MINUTES: u64 = 1440;

#[derive(Debug, Args)]
pub struct UnlockArgs {
    #[command(flatten)]
    pub vault: WhichVault,

    /// how long the session lasts in minutes
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..=MAX_TTL_MINUTES))]
    pub ttl: Option<u64>,
}

// own struct so the "only one" rule is just for id and name, not for ttt
#[derive(Debug, Args)]
#[group(required = true, multiple = false)]
pub struct WhichVault {
    /// Id of the vault
    #[arg(long)]
    pub id: Option<String>,

    /// Name of the vault
    #[arg(long)]
    pub name: Option<String>,
}

impl UnlockArgs {
    /// Unlock the vault, create a split session, and print the `export` command for the shell.
    pub fn run(self) -> Result<()> {
        let vaults = load_vaults()?;
        if vaults.is_empty() {
            bail!("No vaults found. Create one with `vault create` first.");
        }

        let vault = if let Some(id) = self.vault.id {
            vaults
                .into_iter()
                .find(|v| v.get_id().to_string() == id)
                .with_context(|| format!("No vault with id {id} found"))?
        } else if let Some(name) = self.vault.name {
            vaults
                .into_iter()
                .find(|v| v.get_name() == name)
                .with_context(|| format!("No vault with name {name} found"))?
        } else {
            unreachable!("clap enforces --id or --name")
        };

        eprintln!("Master password for {}:", vault.get_name());
        let password = Zeroizing::new(rpassword::read_password()?);
        let vault_key = vault.derive_key(&password)?;
        vault
            .unlock_with_key(&vault_key)
            .context("Failed to unlock vault, wrong password?")?;

        // no --ttl means the normal 30 min
        let ttl = match self.ttl {
            Some(minutes) => Duration::from_secs(minutes * 60),
            None => DEFAULT_SESSION_TTL,
        };
        let session_key = Session::create(vault.get_id(), &vault_key, ttl)?;

        eprintln!(
            "{}",
            format!("Vault {} unlocked, welcome back :)", vault.get_name()).green()
        );
        eprintln!("To use this session in your shell, run:");
        println!("export {SESSION_ENV_VAR}=\"{}\"", session_key.as_str());

        Ok(())
    }
}
