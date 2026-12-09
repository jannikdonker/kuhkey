use anyhow::Result;
use clap::Args;
use kuhkey_core::{Entry, VaultUnlocked};

use crate::commands::vault::get_unlocked_vault;

#[derive(Debug, Args)]
pub struct ListArgs;

impl ListArgs {
    pub fn run(self) -> Result<()> {
        let vault = get_unlocked_vault()?;
        write_entries(&vault)
    }
}

fn format_entry(entry: &Entry) -> String {
    let url = entry.get_url();
    if url.is_empty() {
        format!("{} - {}", entry.get_name(), entry.get_id())
    } else {
        format!("{} ({url}) - {}", entry.get_name(), entry.get_id())
    }
}

fn write_entries(vault: &VaultUnlocked) -> Result<()> {
    let entries = vault.get_entries();

    if entries.is_empty() {
        println!("No entries in vault: {}", vault.get_name());
        return Ok(());
    }

    for entry in entries {
        println!("{}", format_entry(entry));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_entries_empty_vault() {
        let vault = VaultUnlocked::new("Personal").unwrap();
        assert!(write_entries(&vault).is_ok());
    }

    #[test]
    fn write_entries_with_entries() {
        let mut vault = VaultUnlocked::new("Work").unwrap();
        vault.add_entry(Entry::new("GitHub", "pw", "octocat", "github.com", ""));
        vault.add_entry(Entry::new("SSH Key", "pw2", "root", "", "server key"));

        assert!(write_entries(&vault).is_ok());
    }

    #[test]
    fn format_entry_with_and_without_url() {
        let with_url = Entry::new("GitHub", "pw", "octocat", "github.com", "");
        let without_url = Entry::new("SSH Key", "pw2", "root", "", "server key");

        assert_eq!(
            format_entry(&with_url),
            format!("GitHub (github.com) - {}", with_url.get_id())
        );
        assert_eq!(
            format_entry(&without_url),
            format!("SSH Key - {}", without_url.get_id())
        );
    }
}
