use anyhow::{Result, bail};
use clap::Args;
use colored::Colorize;
use kuhkey_core::clipboard::{KuhKeyClipboard, UserAgent};
use zeroize::Zeroizing;

use crate::commands::{CLIPBOARD_CLEAR_TIMEOUT, CopyArg, vault::get_unlocked_vault};

#[derive(Debug, Default, Args)]
pub struct GetArgs {
    /// Name or ID of the entry
    pub entry: String,

    /// Print only the raw value of a single field (for scripting/piping)
    #[arg(
        short,
        long,
        value_parser = ["id", "name", "username", "password", "url", "notes"],
        conflicts_with_all = ["id", "password", "notes", "all"],
        required_if_eq("copy", "true")
    )]
    pub field: Option<String>,

    #[command(flatten)]
    pub clipboard: CopyArg,

    /// Show entry UUID
    #[arg(long)]
    pub id: bool,

    /// Show entry password
    #[arg(short, long)]
    pub password: bool,

    /// Show entry notes
    #[arg(short, long)]
    pub notes: bool,

    /// Show all entry details (including UUID, password, and notes)
    #[arg(short, long)]
    pub all: bool,
}

impl GetArgs {
    pub fn run(self) -> Result<()> {
        let vault = get_unlocked_vault()?;
        let entry = vault.find_entry(&self.entry)?;

        // Output a single value: printed, or copied with --copy
        if let Some(field) = self.field.as_deref() {
            let value = Zeroizing::new(match field {
                "id" => entry.get_id().to_string(),
                "name" => entry.get_name().to_string(),
                "username" => entry.get_username().to_string(),
                "password" => entry.get_password().to_string(),
                "url" => entry.get_url().to_string(),
                "notes" => entry.get_notes().to_string(),
                _ => unreachable!("clap validates --field"),
            });

            if self.clipboard.copy {
                // Don't fall back to printing, the user asked for the value to stay off screen
                let copied = KuhKeyClipboard::new().and_then(|mut clipboard| {
                    clipboard.copy_item(&value, CLIPBOARD_CLEAR_TIMEOUT, UserAgent::Cli)
                });
                if copied.is_none() {
                    bail!("Could not copy to the clipboard, run without --copy to print it");
                }

                let message = format!(
                    "Copied the {field} of '{}' to the clipboard (cleared in {}s)",
                    entry.get_name(),
                    CLIPBOARD_CLEAR_TIMEOUT.as_secs()
                );
                eprintln!("{}", message.green());
            } else {
                println!("{}", value.as_str());
            }
            return Ok(());
        }

        println!("{}", entry.get_name());
        if self.id || self.all {
            print_field("ID:", &entry.get_id().to_string());
        }
        print_field("Username:", entry.get_username());
        if self.password || self.all {
            print_field("Password:", entry.get_password());
        }
        print_field("URL:", entry.get_url());
        if self.notes || self.all {
            print_field("Notes:", entry.get_notes());
        }
        Ok(())
    }
}

fn print_field(label: &str, value: &str) {
    let value = if value.is_empty() { "-" } else { value };
    for (i, line) in value.lines().enumerate() {
        if i == 0 {
            println!("  {label:<9} {line}");
        } else if line.is_empty() {
            println!();
        } else {
            println!("            {line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: GetArgs,
    }

    #[test]
    fn cli_requires_single_entry_and_enforces_field_conflicts() {
        let parsed = TestCli::try_parse_from(["get", "GitHub", "--id", "-p", "-n"]).unwrap();
        assert_eq!(parsed.args.entry, "GitHub");
        assert!(parsed.args.id && parsed.args.password && parsed.args.notes && !parsed.args.all);

        let parsed = TestCli::try_parse_from(["get", "123", "-f", "password"]).unwrap();
        assert_eq!(parsed.args.entry, "123");
        assert_eq!(parsed.args.field.as_deref(), Some("password"));

        let parsed = TestCli::try_parse_from(["get", "GitHub", "-c", "-f", "username"]).unwrap();
        assert!(parsed.args.clipboard.copy);
        assert_eq!(parsed.args.field.as_deref(), Some("username"));

        assert!(TestCli::try_parse_from(["get", "GitHub", "-c"]).is_err());

        assert!(TestCli::try_parse_from(["get"]).is_err());
        assert!(TestCli::try_parse_from(["get", "GitHub", "GitLab"]).is_err());
        assert!(TestCli::try_parse_from(["get", "GitHub", "-f", "invalid"]).is_err());
        assert!(TestCli::try_parse_from(["get", "GitHub", "-f", "password", "-a"]).is_err());
        assert!(TestCli::try_parse_from(["get", "GitHub", "-f", "password", "--id"]).is_err());
    }
}
