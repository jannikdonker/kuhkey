use anyhow::Result;
use clap::Args;

use crate::vault::load_vaults;

#[derive(Debug, Args)]
pub struct ListArgs;

impl ListArgs {
    pub fn run(self) -> Result<()> {
        let vaults = load_vaults()?;

        if vaults.is_empty() {
            println!("No vaults found.");
            return Ok(());
        }

        for vault in vaults {
            println!("{} ({})", vault.get_name(), vault.get_id());
        }

        Ok(())
    }
}
