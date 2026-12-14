use anyhow::{Context, Result};
use clap::{ArgGroup, Args};
use kuhkey_core::Entry;

use crate::commands::vault::get_unlocked_vault;

#[derive(Debug, Default, Args)]
#[command(group(ArgGroup::new("target").required(true).multiple(false).args(["id", "name"])))]
pub struct GetArgs {
    /// ID of the entry
    #[arg(long)]
    pub id: Option<String>,

    /// Name of the entry
    #[arg(long)]
    pub name: Option<String>,

    /// Print only the raw value of a single field (for scripting/piping)
    #[arg(
        short,
        long,
        value_parser = ["id", "name", "username", "password", "url", "notes"],
        conflicts_with_all = ["show_id", "password", "notes", "all"]
    )]
    pub field: Option<String>,

    /// Show entry UUID
    #[arg(long)]
    pub show_id: bool,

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
        let entry = find_entry(
            vault.get_entries(),
            self.id.as_deref(),
            self.name.as_deref(),
        )?;

        if let Some(field) = self.field.as_deref() {
            match field {
                "id" => println!("{}", entry.get_id()),
                "name" => println!("{}", entry.get_name()),
                "username" => println!("{}", entry.get_username()),
                "password" => println!("{}", entry.get_password()),
                "url" => println!("{}", entry.get_url()),
                "notes" => println!("{}", entry.get_notes()),
                _ => unreachable!("clap validates --field"),
            }
            return Ok(());
        }

        println!("{}", entry.get_name());
        if self.show_id || self.all {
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

fn find_entry(entries: &[Entry], id: Option<&str>, name: Option<&str>) -> Result<Entry> {
    if let Some(id) = id {
        entries
            .iter()
            .find(|e| e.get_id().to_string() == id)
            .cloned()
            .with_context(|| format!("No entry with id {id} found"))
    } else if let Some(name) = name {
        entries
            .iter()
            .find(|e| e.get_name() == name)
            .cloned()
            .with_context(|| format!("No entry with name {name} found"))
    } else {
        unreachable!("clap enforces --id or --name")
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
            find_entry(&entries, None, Some("GitHub")).unwrap().get_id(),
            a.get_id()
        );
        assert_eq!(
            find_entry(&entries, Some(&b.get_id().to_string()), None)
                .unwrap()
                .get_id(),
            b.get_id()
        );
        assert!(find_entry(&entries, None, Some("Missing")).is_err());
        assert!(find_entry(&entries, Some("missing-id"), None).is_err());
    }

    #[test]
    fn cli_requires_id_or_name_exclusively_and_enforces_field_conflicts() {
        let parsed =
            TestCli::try_parse_from(["get", "--name", "GitHub", "--show-id", "-p", "-n"]).unwrap();
        assert_eq!(parsed.args.name.as_deref(), Some("GitHub"));
        assert!(parsed.args.id.is_none());
        assert!(
            parsed.args.show_id && parsed.args.password && parsed.args.notes && !parsed.args.all
        );

        let parsed = TestCli::try_parse_from(["get", "--id", "123", "-f", "password"]).unwrap();
        assert_eq!(parsed.args.id.as_deref(), Some("123"));
        assert_eq!(parsed.args.field.as_deref(), Some("password"));

        assert!(TestCli::try_parse_from(["get"]).is_err());
        assert!(TestCli::try_parse_from(["get", "--id", "123", "--name", "GitHub"]).is_err());
        assert!(TestCli::try_parse_from(["get", "--name", "GitHub", "-f", "invalid"]).is_err());
        assert!(
            TestCli::try_parse_from(["get", "--name", "GitHub", "-f", "password", "-a"]).is_err()
        );
        assert!(
            TestCli::try_parse_from(["get", "--name", "GitHub", "-f", "password", "--show-id"])
                .is_err()
        );
    }
}
