use anyhow::{Context, Result, bail};
use clap::Args;
use colored::Colorize;
use kuhkey_core::{
    APP_ID, VaultHeader, VaultLocked, get_vaults_sync,
    session::{DEFAULT_SESSION_TTL, SESSION_ENV_VAR, Session},
};
use std::time::Duration;
use uuid::Uuid;
use zeroize::Zeroizing;

// max for --ttl, 24h
const MAX_TTL_MINUTES: u64 = 1440;

#[derive(Debug, Args)]
pub struct UnlockArgs {
    /// Name or ID of the vault
    pub vault: String,

    /// how long the session lasts in minutes
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..=MAX_TTL_MINUTES))]
    pub ttl: Option<u64>,
}

impl UnlockArgs {
    /// Unlock the vault, create a split session, and print the `export` command for the shell.
    pub fn run(self) -> Result<()> {
        let vaults = get_vaults_sync(None)?;
        if vaults.is_empty() {
            bail!("No vaults found. Create one with `vault create` first.");
        }

        let id = find_vault(&vaults, self.vault)?.get_id();
        let data_dir = dirs::data_dir().context("Could not find data directory")?;
        let vault = VaultLocked::read_from_disk(&data_dir.join(APP_ID).join(format!("{id}.barn")))?;

        eprintln!("Master password for {}:", vault.get_name());
        let password = Zeroizing::new(rpassword::read_password()?);
        let vault_key = vault.derive_key(&password)?;
        vault
            .unlock_with_key(&vault_key)
            .context("Failed to unlock vault, wrong password?")?;

        // no --ttl means the normal 30 min
        let ttl = match self.ttl {
            Some(minutes) => Duration::from_secs(minutes * 60),
            None => DEFAULT_SESSION_TTL,
        };
        let session_key = Session::create(vault.get_id(), &vault_key, ttl)?;

        eprintln!(
            "{}",
            format!("Vault {} unlocked, welcome back :)", vault.get_name()).green()
        );
        eprintln!("To use this session in your shell, run:");
        println!("export {SESSION_ENV_VAR}=\"{}\"", session_key.as_str());

        Ok(())
    }
}

/// Looks up a vault by name first and then UUID.
/// Errors if more than one vault has the given name.
fn find_vault(vaults: &[VaultHeader], query: String) -> Result<&VaultHeader> {
    let query = query.trim();
    let name = query.to_lowercase();

    let matches: Vec<&VaultHeader> = vaults
        .iter()
        .filter(|v| v.get_name().trim().to_lowercase() == name)
        .collect();

    if matches.len() == 1 {
        return Ok(matches[0]);
    }

    if matches.len() > 1 {
        let mut message = format!(
            "Found {} vaults named '{query}'. Use the ID instead:",
            matches.len()
        );
        for vault in matches {
            message.push_str(&format!("\n  {}  {}", vault.get_id(), vault.get_name()));
        }
        bail!(message);
    }

    // No vault has that name, so try it as a UUID (any format works)
    let id = match Uuid::parse_str(query) {
        Ok(id) => id,
        Err(_) => bail!("No vault named '{query}' found"),
    };

    match vaults.iter().find(|vault| vault.get_id() == &id) {
        Some(vault) => Ok(vault),
        None => bail!("No vault with id '{query}' found"),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use kuhkey_core::VaultUnlocked;

    use super::*;

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: UnlockArgs,
    }

    /// Builds a vault header without running Argon2.
    fn header(name: &str) -> VaultHeader {
        VaultUnlocked::new(name).unwrap().get_header().clone()
    }

    #[test]
    fn find_vault_by_name_and_id() {
        let vaults = [header("Personal"), header("Work")];
        let personal = *vaults[0].get_id();
        let work = *vaults[1].get_id();

        assert_eq!(
            find_vault(&vaults, "Personal".into()).unwrap().get_id(),
            &personal
        );
        assert_eq!(
            find_vault(&vaults, work.to_string()).unwrap().get_id(),
            &work
        );
        assert!(find_vault(&vaults, "Missing".into()).is_err());
        assert!(find_vault(&vaults, "missing-id".into()).is_err());
    }

    #[test]
    fn find_vault_errors_on_duplicate_names() {
        let vaults = [header("Personal"), header("Personal")];
        let first = *vaults[0].get_id();
        let second = *vaults[1].get_id();

        let err = find_vault(&vaults, "Personal".into())
            .err()
            .expect("duplicate names should error")
            .to_string();
        assert!(err.contains("Found 2 vaults named 'Personal'"), "{err}");
        assert!(err.contains(&first.to_string()), "{err}");
        assert!(err.contains(&second.to_string()), "{err}");

        // Duplicates can still be resolved by ID
        assert_eq!(
            find_vault(&vaults, second.to_string()).unwrap().get_id(),
            &second
        );
    }

    #[test]
    fn find_vault_ignores_case_and_whitespace() {
        let vaults = [header("Personal"), header("Ärztekammer ")];
        let personal = *vaults[0].get_id();
        let doctor = *vaults[1].get_id();

        for query in ["personal", "PERSONAL", "  Personal  "] {
            assert_eq!(
                find_vault(&vaults, query.into()).unwrap().get_id(),
                &personal,
                "{query}"
            );
        }
        assert_eq!(
            find_vault(&vaults, "ärztekammer".into()).unwrap().get_id(),
            &doctor
        );
    }

    #[test]
    fn find_vault_errors_on_names_differing_only_in_case() {
        let vaults = [header("Personal"), header("personal")];

        assert!(find_vault(&vaults, "Personal".into()).is_err());
    }

    #[test]
    fn find_vault_accepts_any_uuid_format() {
        let vaults = [header("Personal")];
        let id = *vaults[0].get_id();

        for query in [
            id.to_string().to_uppercase(),
            id.simple().to_string(),
            id.braced().to_string(),
            id.urn().to_string(),
        ] {
            assert_eq!(
                find_vault(&vaults, query.clone()).unwrap().get_id(),
                &id,
                "{query}"
            );
        }
        assert!(find_vault(&vaults, Uuid::nil().to_string()).is_err());
    }

    #[test]
    fn find_vault_prefers_name_over_id() {
        let target = header("Target");
        let id = target.get_id().to_string();
        let vaults = [target, header(&id)];
        let by_name = *vaults[1].get_id();

        assert_eq!(find_vault(&vaults, id).unwrap().get_id(), &by_name);
    }

    #[test]
    fn cli_requires_single_vault() {
        let parsed = TestCli::try_parse_from(["unlock", "Personal"]).unwrap();
        assert_eq!(parsed.args.vault, "Personal");

        assert!(TestCli::try_parse_from(["unlock"]).is_err());
        assert!(TestCli::try_parse_from(["unlock", "Personal", "Work"]).is_err());
        assert!(TestCli::try_parse_from(["unlock", "--id", "123"]).is_err());
        assert!(TestCli::try_parse_from(["unlock", "--name", "Personal"]).is_err());
    }
}
