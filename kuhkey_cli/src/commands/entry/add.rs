use anyhow::{Result, bail};
use clap::Args;
use colored::Colorize;
use kuhkey_core::{Entry, generator::generate_password};
use zeroize::Zeroizing;

use crate::commands::{
    gen_password::PasswordGenArgs,
    vault::{check_unlocked, get_unlocked_vault},
};

#[derive(Debug, Args)]
pub struct AddArgs {
    /// Name/Title of the entry
    #[arg(long)]
    pub name: String,

    /// Username of the entry
    #[arg(long)]
    pub username: Option<String>,

    /// Url of the entry
    #[arg(long)]
    pub url: Option<String>,

    /// Notes for the entry
    #[arg(long)]
    pub notes: Option<String>,

    /// Should a password be auto-generated
    #[arg(long)]
    pub gen_password: bool,

    #[command(
        flatten,
        next_help_heading = "Password Generation (requires --gen-password)"
    )]
    pub password: PasswordGenArgs,
}

impl AddArgs {
    pub fn run(self) -> Result<()> {
        if !self.gen_password && self.password.any_set() {
            bail!("password options require --gen-password");
        }

        let session = check_unlocked()?;
        let mut vault = get_unlocked_vault()?;

        let password;
        if self.gen_password {
            password = Zeroizing::new(generate_password(&self.password.to_options())?);
        } else {
            password = Zeroizing::new(rpassword::prompt_password(
                "Password (leave empty for no password): ",
            )?);
        }

        vault.add_entry(Entry::new(
            &self.name,
            &password,
            self.username.as_deref().unwrap_or(""),
            self.url.as_deref().unwrap_or(""),
            self.notes.as_deref().unwrap_or(""),
        ))?;

        vault
            .lock_with_key(session.get_vault_key())?
            .write_to_disk(None)?;

        println!(
            "{}",
            format!(
                "Entry '{}' added to vault '{}'.",
                self.name,
                vault.get_name()
            )
            .green()
        );

        Ok(())
    }
}
