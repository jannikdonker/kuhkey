use anyhow::Result;
use clap::Args;
use kuhkey_core::strength::{password_strength, strength_text};

use crate::commands::vault::get_unlocked_vault;

#[derive(Debug, Args)]
pub struct StrengthArgs {
    /// name or ID of the entry
    pub entry: String,
}

impl StrengthArgs {
    pub fn run(self) -> Result<()> {
        let vault = get_unlocked_vault()?;

        let entry = vault.find_entry(&self.entry)?;

        let name = entry.get_name();
        let username = entry.get_username();
        let password = entry.get_password();

        let words = [name, username];

        let points = password_strength(password, &words);

        let text = strength_text(points);

        println!("{name}: {text} ({points}/4)");
        Ok(())
    }
}
