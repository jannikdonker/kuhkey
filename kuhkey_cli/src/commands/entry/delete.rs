use anyhow::{Context, Result};
use clap::Args;
use colored::Colorize;
use std::io::stdin;

use crate::commands::vault::{check_unlocked, get_unlocked_vault};

#[derive(Debug, Args)]
pub struct DeleteArgs {
    /// Name or ID of entry
    pub entry: String,

    /// Skip confirmation
    #[arg(short, long)]
    pub force: bool,
}

impl DeleteArgs {
    pub fn run(self) -> Result<()> {
        let session = check_unlocked()?;
        let mut vault = get_unlocked_vault()?;
        let entry = vault.find_entry(&self.entry)?;
        let id = *entry.get_id();
        let name = entry.get_name().to_owned();

        if !self.force && !confirm(&name)? {
            eprintln!("Cancelled, nothing was deleted.");
            return Ok(());
        }

        vault.remove_entry(&id).context("entry not found")?;

        vault
            .lock_with_key(session.get_vault_key())?
            .write_to_disk(None)?;

        println!(
            "{}",
            format!("Entry '{name}' deleted from vault '{}'.", vault.get_name()).green()
        );
        Ok(())
    }
}

fn confirm(name: &str) -> Result<bool> {
    eprint!("Delete entry '{name}'? This cannot be undone. [y/n] ");
    let mut answer = String::new();
    stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: DeleteArgs,
    }

    #[test]
    fn cli_requires_exactly_one_entry() {
        assert!(TestCli::try_parse_from(["delete"]).is_err());
        assert!(TestCli::try_parse_from(["delete", "GitHub", "GitLab"]).is_err());

        let parsed = TestCli::try_parse_from(["delete", "GitHub"]).unwrap();
        assert_eq!(parsed.args.entry, "GitHub");
        assert!(!parsed.args.force);
    }

    #[test]
    fn cli_parses_force_flag() {
        for flag in ["--force", "-f"] {
            let parsed = TestCli::try_parse_from(["delete", "GitHub", flag]).unwrap();
            assert_eq!(parsed.args.entry, "GitHub");
            assert!(parsed.args.force);
        }

        assert!(TestCli::try_parse_from(["delete", "--force"]).is_err());
    }
}
