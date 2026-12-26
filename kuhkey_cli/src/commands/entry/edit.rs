use anyhow::Result;
use clap::{ArgGroup, Args};
use colored::Colorize;
use kuhkey_core::Entry;
use zeroize::Zeroizing;

use crate::commands::vault::{check_unlocked, get_unlocked_vault};

#[derive(Debug, Default, Args)]
#[command(group(
    ArgGroup::new("updates")
        .required(true)
        .multiple(true)
        .args(["name", "username", "url", "notes", "password"]),
))]
pub struct EditArgs {
    /// Name or ID of the entry
    pub entry: String,

    /// New name/title of the entry
    #[arg(long)]
    pub name: Option<String>,

    /// New username of the entry
    #[arg(long)]
    pub username: Option<String>,

    /// New URL of the entry
    #[arg(long)]
    pub url: Option<String>,

    /// New notes for the entry
    #[arg(long)]
    pub notes: Option<String>,

    /// Prompt for a new password
    #[arg(long)]
    pub password: bool,
}

impl EditArgs {
    pub fn run(self) -> Result<()> {
        let session = check_unlocked()?;
        let mut vault = get_unlocked_vault()?;
        let entry = vault.find_entry_mut(&self.entry)?;

        let new_password = if self.password {
            Some(Zeroizing::new(rpassword::prompt_password(
                "New password: ",
            )?))
        } else {
            None
        };

        self.apply(entry, new_password.as_deref().map(String::as_str))?;
        let name = entry.get_name().to_owned();

        vault
            .lock_with_key(session.get_vault_key())?
            .write_to_disk(None)?;

        println!(
            "{}",
            format!("Entry '{name}' updated in vault '{}'.", vault.get_name()).green()
        );

        Ok(())
    }

    fn apply(&self, entry: &mut Entry, password: Option<&str>) -> Result<()> {
        if let Some(name) = &self.name {
            entry.set_name(name)?;
        }
        if let Some(username) = &self.username {
            entry.set_username(username);
        }
        if let Some(url) = &self.url {
            entry.set_url(url);
        }
        if let Some(notes) = &self.notes {
            entry.set_notes(notes);
        }
        if let Some(password) = password {
            entry.set_password(password);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: EditArgs,
    }

    #[test]
    fn cli_requires_entry_and_at_least_one_field() {
        assert!(TestCli::try_parse_from(["edit"]).is_err());
        assert!(TestCli::try_parse_from(["edit", "GitHub"]).is_err());
        assert!(TestCli::try_parse_from(["edit", "GitHub", "--password", "secret"]).is_err());

        let parsed = TestCli::try_parse_from([
            "edit",
            "GitHub",
            "--name",
            "GH",
            "--username",
            "octocat",
            "--url",
            "https://github.com",
            "--notes",
            "work",
            "--password",
        ])
        .unwrap();
        assert_eq!(parsed.args.entry, "GitHub");
        assert_eq!(parsed.args.name.as_deref(), Some("GH"));
        assert_eq!(parsed.args.username.as_deref(), Some("octocat"));
        assert_eq!(parsed.args.url.as_deref(), Some("https://github.com"));
        assert_eq!(parsed.args.notes.as_deref(), Some("work"));
        assert!(parsed.args.password);

        let pw_only = TestCli::try_parse_from(["edit", "GitHub", "--password"]).unwrap();
        assert!(pw_only.args.password);
        assert!(pw_only.args.name.is_none());
    }
    #[test]
    fn apply_with_empty_name_fails() {
        let mut entry = Entry::new("GitHub", "pw", "octocat", "", "");
        let args = EditArgs {
            entry: "GitHub".into(),
            name: Some("".into()),
            username: Some("new_user".into()),
            ..Default::default()
        };

        let result = args.apply(&mut entry, None);

        // nothing should have changed
        assert!(result.is_err());
        assert_eq!(entry.get_name(), "GitHub");
        assert_eq!(entry.get_username(), "octocat");
    }

    #[test]
    fn apply_updates_only_provided_fields() {
        let mut entry = Entry::new("GitHub", "old_pw", "octocat", "github.com", "old notes");
        let args = EditArgs {
            entry: "GitHub".into(),
            username: Some("new_user".into()),
            notes: Some("".into()),
            password: true,
            ..Default::default()
        };

        args.apply(&mut entry, Some("new_pw")).unwrap();

        assert_eq!(entry.get_name(), "GitHub");
        assert_eq!(entry.get_username(), "new_user");
        assert_eq!(entry.get_url(), "github.com");
        assert_eq!(entry.get_notes(), "");
        assert_eq!(entry.get_password(), "new_pw");
    }
}
