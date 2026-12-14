use anyhow::Result;
use clap::Args;
use kuhkey_core::Entry;

use crate::commands::vault::get_unlocked_vault;

#[derive(Debug, Default, Args)]
pub struct ListArgs {
    /// Show entry UUIDs
    #[arg(short, long)]
    pub id: bool,

    /// Show entry usernames
    #[arg(short, long)]
    pub username: bool,

    /// Show entry URLs
    #[arg(short = 'U', long)]
    pub url: bool,

    /// Show all entry details
    #[arg(short, long)]
    pub all: bool,
}

impl ListArgs {
    pub fn run(self) -> Result<()> {
        let vault = get_unlocked_vault()?;
        let entries = vault.get_entries();

        if entries.is_empty() {
            eprintln!("No entries in vault: {}", vault.get_name());
            return Ok(());
        }

        for entry in entries {
            println!("{}", self.format_entry(entry));
        }
        Ok(())
    }

    fn format_entry(&self, entry: &Entry) -> String {
        let mut parts = vec![entry.get_name().to_string()];

        if self.id || self.all {
            parts.push(entry.get_id().to_string());
        }

        if self.username || self.all {
            parts.push(non_empty_or_dash(entry.get_username()).to_string());
        }

        if self.url || self.all {
            parts.push(non_empty_or_dash(entry.get_url()).to_string());
        }

        parts.join(" | ")
    }
}

fn non_empty_or_dash(value: &str) -> &str {
    if value.is_empty() { "-" } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_entry_default_only_prints_name() {
        let entry = Entry::new("GitHub", "pw", "octocat", "github.com", "");
        assert_eq!(ListArgs::default().format_entry(&entry), "GitHub");
    }

    #[test]
    fn format_entry_with_individual_flags() {
        let entry = Entry::new("GitHub", "pw", "octocat", "github.com", "");
        let sparse = Entry::new("SSH Key", "pw2", "", "", "server key");

        let with_id = ListArgs {
            id: true,
            ..Default::default()
        };
        assert_eq!(
            with_id.format_entry(&entry),
            format!("GitHub | {}", entry.get_id())
        );

        let with_username = ListArgs {
            username: true,
            ..Default::default()
        };
        assert_eq!(with_username.format_entry(&entry), "GitHub | octocat");
        assert_eq!(with_username.format_entry(&sparse), "SSH Key | -");

        let with_url = ListArgs {
            url: true,
            ..Default::default()
        };
        assert_eq!(with_url.format_entry(&entry), "GitHub | github.com");
        assert_eq!(with_url.format_entry(&sparse), "SSH Key | -");
    }

    #[test]
    fn format_entry_with_all_flag() {
        let with_url = Entry::new("GitHub", "pw", "octocat", "github.com", "");
        let without_url = Entry::new("SSH Key", "pw2", "root", "", "server key");

        let with_all = ListArgs {
            all: true,
            ..Default::default()
        };
        assert_eq!(
            with_all.format_entry(&with_url),
            format!("GitHub | {} | octocat | github.com", with_url.get_id())
        );
        assert_eq!(
            with_all.format_entry(&without_url),
            format!("SSH Key | {} | root | -", without_url.get_id())
        );
    }
}
