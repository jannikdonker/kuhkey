use anyhow::{Result, bail};
use clap::Args;
use colored::Colorize;
use kuhkey_core::{
    Entry,
    clipboard::{KuhKeyClipboard, UserAgent},
};
use uuid::Uuid;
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
        let entry = find_entry(vault.get_entries(), self.entry)?;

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

/// Looks up an entry by name first and then UUID.
/// Names are matched case-insensitively and ignore surrounding whitespace.
/// Errors if more than one entry has the given name.
fn find_entry(entries: &[Entry], query: String) -> Result<&Entry> {
    let query = query.trim();
    let name = query.to_lowercase();

    let matches: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.get_name().trim().to_lowercase() == name)
        .collect();

    if matches.len() == 1 {
        return Ok(matches[0]);
    }

    if matches.len() > 1 {
        let mut message = format!(
            "Found {} entries named '{query}'. Use the ID instead:",
            matches.len()
        );
        for entry in matches {
            message.push_str(&format!(
                "\n  {}  {}  {}",
                entry.get_id(),
                entry.get_name(),
                entry.get_username()
            ));
        }
        bail!(message);
    }

    // No entry has that name, so try it as a UUID (any format works)
    let id = match Uuid::parse_str(query) {
        Ok(id) => id,
        Err(_) => bail!("No entry named '{query}' found"),
    };

    match entries.iter().find(|entry| entry.get_id() == &id) {
        Some(entry) => Ok(entry),
        None => bail!("No entry with id '{query}' found"),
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
    fn find_entry_by_name_and_id() {
        let a = Entry::new("GitHub", "pw1", "octocat", "github.com", "");
        let b = Entry::new("GitLab", "pw2", "tanuki", "gitlab.com", "");
        let entries = [a.clone(), b.clone()];

        assert_eq!(
            find_entry(&entries, "GitHub".into()).unwrap().get_id(),
            a.get_id()
        );
        assert_eq!(
            find_entry(&entries, b.get_id().to_string())
                .unwrap()
                .get_id(),
            b.get_id()
        );
        assert!(find_entry(&entries, "Missing".into()).is_err());
        assert!(find_entry(&entries, "missing-id".into()).is_err());
    }

    #[test]
    fn find_entry_errors_on_duplicate_names() {
        let personal = Entry::new("GitHub", "pw1", "octocat", "github.com", "");
        let work = Entry::new("GitHub", "pw2", "", "github.com", "");
        let entries = [personal.clone(), work.clone()];

        let err = find_entry(&entries, "GitHub".into())
            .err()
            .expect("duplicate names should error")
            .to_string();
        assert!(err.contains("Found 2 entries named 'GitHub'"), "{err}");
        assert!(err.contains(&personal.get_id().to_string()), "{err}");
        assert!(err.contains("octocat"), "{err}");
        assert!(err.contains(&work.get_id().to_string()), "{err}");

        // Duplicates can still be resolved by ID
        assert_eq!(
            find_entry(&entries, work.get_id().to_string())
                .unwrap()
                .get_id(),
            work.get_id()
        );
    }

    #[test]
    fn find_entry_ignores_case_and_whitespace() {
        let github = Entry::new("GitHub", "pw1", "", "", "");
        let doctor = Entry::new("Ärztekammer ", "pw2", "", "", "");
        let entries = [github.clone(), doctor.clone()];

        for query in ["github", "GITHUB", "  GitHub  "] {
            assert_eq!(
                find_entry(&entries, query.into()).unwrap().get_id(),
                github.get_id(),
                "{query}"
            );
        }
        assert_eq!(
            find_entry(&entries, "ärztekammer".into()).unwrap().get_id(),
            doctor.get_id()
        );
    }

    #[test]
    fn find_entry_errors_on_names_differing_only_in_case() {
        let entries = [
            Entry::new("GitHub", "pw1", "", "", ""),
            Entry::new("github", "pw2", "", "", ""),
        ];

        assert!(find_entry(&entries, "GitHub".into()).is_err());
    }

    #[test]
    fn find_entry_accepts_any_uuid_format() {
        let a = Entry::new("GitHub", "pw1", "octocat", "github.com", "");
        let id = *a.get_id();
        let entries = [a];

        for query in [
            id.to_string().to_uppercase(),
            id.simple().to_string(),
            id.braced().to_string(),
            id.urn().to_string(),
        ] {
            assert_eq!(
                find_entry(&entries, query.clone()).unwrap().get_id(),
                &id,
                "{query}"
            );
        }
        assert!(find_entry(&entries, Uuid::nil().to_string()).is_err());
    }

    #[test]
    fn find_entry_prefers_name_over_id() {
        let by_id = Entry::new("Target", "pw1", "", "", "");
        let id = by_id.get_id().to_string();
        let by_name = Entry::new(&id, "pw2", "", "", "");
        let entries = [by_id.clone(), by_name.clone()];

        assert_eq!(find_entry(&entries, id).unwrap().get_id(), by_name.get_id());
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
