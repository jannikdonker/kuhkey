use anyhow::{Result, bail};
use clap::Args;
use colored::Colorize;
use kuhkey_core::VaultUnlocked;
use zeroize::Zeroizing;

#[derive(Debug, Args)]
pub struct CreateArgs {
    /// Name of the new vault
    pub name: String,
}

impl CreateArgs {
    pub fn run(self) -> Result<()> {
        let name = self.name.trim();
        if name.is_empty() {
            bail!("Vault name cannot be empty.");
        }

        let password = loop {
            eprintln!("Enter a master password for your Vault:");
            let password = Zeroizing::new(rpassword::read_password()?);

            eprintln!("Confirm your master password:");
            let password_confirm = Zeroizing::new(rpassword::read_password()?);

            if password == password_confirm {
                break password;
            }

            eprintln!("{}", "Passwords don't match, please try again.".red());
        };

        let vault = VaultUnlocked::new(name)?;
        let vault_locked = vault.lock(&password)?;
        vault_locked.write_to_disk(None)?;

        Ok(())
    }
}
