use anyhow::Result;
use clap::Args;
use kuhkey_core::VaultHeader;

use super::load_vaults;

#[derive(Debug, Default, Args)]
pub struct ListArgs {
    /// Show vault UUIDs
    #[arg(short, long)]
    pub id: bool,

    /// Show number of entries in each vault
    #[arg(short, long)]
    pub entries: bool,

    /// Show all vault details
    #[arg(short, long)]
    pub all: bool,
}

impl ListArgs {
    pub fn run(self) -> Result<()> {
        let vaults = load_vaults()?;

        if vaults.is_empty() {
            println!("No vaults found.");
            return Ok(());
        }

        for vault in vaults {
            println!("{}", self.format_vault(vault.get_header()));
        }

        Ok(())
    }

    fn format_vault(&self, header: &VaultHeader) -> String {
        let mut parts = vec![header.get_name().to_string()];

        if self.id || self.all {
            parts.push(header.get_id().to_string());
        }

        if self.entries || self.all {
            let count = header.get_entries_count();
            let label = if count == 1 { "entry" } else { "entries" };
            parts.push(format!("{count} {label}"));
        }

        parts.join(" | ")
    }
}

#[cfg(test)]
mod tests {
    use kuhkey_core::{Entry, VaultUnlocked};

    use super::*;

    #[test]
    fn format_vault_default_only_prints_name() {
        let vault = VaultUnlocked::new("Personal").unwrap();
        assert_eq!(
            ListArgs::default().format_vault(vault.get_header()),
            "Personal"
        );
    }

    #[test]
    fn format_vault_with_individual_flags() {
        let mut vault = VaultUnlocked::new("Work").unwrap();
        vault
            .add_entry(Entry::new("GitHub", "pw", "octocat", "github.com", ""))
            .unwrap();

        let with_id = ListArgs {
            id: true,
            ..Default::default()
        };
        assert_eq!(
            with_id.format_vault(vault.get_header()),
            format!("Work | {}", vault.get_id())
        );

        let with_entries = ListArgs {
            entries: true,
            ..Default::default()
        };
        assert_eq!(
            with_entries.format_vault(vault.get_header()),
            "Work | 1 entry"
        );
    }

    #[test]
    fn format_vault_with_all_flag() {
        let vault = VaultUnlocked::new("Personal").unwrap();
        let args = ListArgs {
            all: true,
            ..Default::default()
        };

        assert_eq!(
            args.format_vault(vault.get_header()),
            format!("Personal | {} | 0 entries", vault.get_id())
        );
    }
}
