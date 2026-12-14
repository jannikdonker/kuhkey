mod commands;

use std::{env, process::ExitCode, thread, time::Duration};

use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;
use kuhkey_core::clipboard::{CLIPBOARD_CLEAR_ARG, KuhKeyClipboard};

use crate::commands::{
    CLIPBOARD_CLEAR_TIMEOUT, EntryArgs, GenArgs, GenPhraseArgs, GenUserArgs, VaultArgs,
};

fn main() -> ExitCode {
    if env::args().nth(1).as_deref() == Some(CLIPBOARD_CLEAR_ARG) {
        let delay = env::args()
            .nth(2)
            .and_then(|s| s.parse::<u64>().ok())
            .map(Duration::from_millis)
            .unwrap_or(CLIPBOARD_CLEAR_TIMEOUT);
        thread::sleep(delay);
        if let Some(mut cb) = KuhKeyClipboard::new() {
            cb.clear_clipboard_instantly();
        }
        return ExitCode::SUCCESS;
    }

    if let Err(err) = Cli::parse().command.run() {
        eprintln!("{} {err:#}", "Error:".red().bold());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[derive(Debug, Parser)]
#[command(version, about, propagate_version = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Manage KuhKey vaults
    Vault(VaultArgs),

    /// Manage entries in the unlocked vault
    Entry(EntryArgs),

    /// Generate a new password
    Gen(GenArgs),

    /// Generate a new username
    GenUser(GenUserArgs),

    /// Generate a new passphrase
    GenPhrase(GenPhraseArgs),
}

impl Commands {
    fn run(self) -> Result<()> {
        match self {
            Commands::Vault(args) => args.run(),
            Commands::Entry(args) => args.run(),
            Commands::Gen(args) => args.run(),
            Commands::GenUser(args) => args.run(),
            Commands::GenPhrase(args) => args.run(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{
        entry::EntryCommands, gen_password::DEFAULT_PASSWORD_LENGTH, vault::VaultCommands,
    };
    use clap::CommandFactory;
    use kuhkey_core::generator::{PassphraseOptions, UsernameOptions, WordCase};

    #[test]
    fn cli_args_are_valid() {
        // Catches clap configuration mistakes (duplicate flags, bad requires, etc.)
        Cli::command().debug_assert();
    }

    #[test]
    fn cli_vault_create_requires_name() {
        assert!(Cli::try_parse_from(["kuhkey", "vault", "create"]).is_err());

        let cli = Cli::try_parse_from(["kuhkey", "vault", "create", "personal"]).unwrap();
        let Commands::Vault(VaultArgs {
            command: VaultCommands::Create(args),
        }) = cli.command
        else {
            panic!("expected vault create subcommand");
        };
        assert_eq!(args.name, "personal");
    }

    #[test]
    fn cli_vault_list_and_lock_parse() {
        let cli = Cli::try_parse_from(["kuhkey", "vault", "list"]).unwrap();
        let Commands::Vault(VaultArgs {
            command: VaultCommands::List(args),
        }) = cli.command
        else {
            panic!("expected vault list subcommand");
        };
        assert!(!args.id && !args.entries && !args.all);

        let cli = Cli::try_parse_from(["kuhkey", "vault", "list", "-i", "-e", "-a"]).unwrap();
        let Commands::Vault(VaultArgs {
            command: VaultCommands::List(args),
        }) = cli.command
        else {
            panic!("expected vault list subcommand");
        };
        assert!(args.id && args.entries && args.all);

        assert!(Cli::try_parse_from(["kuhkey", "vault", "lock"]).is_ok());
    }

    #[test]
    fn cli_vault_unlock_requires_id_or_name_exclusively() {
        assert!(Cli::try_parse_from(["kuhkey", "vault", "unlock"]).is_err());
        assert!(
            Cli::try_parse_from([
                "kuhkey", "vault", "unlock", "--id", "123", "--name", "personal"
            ])
            .is_err()
        );
        assert!(Cli::try_parse_from(["kuhkey", "vault", "unlock", "--id", "123"]).is_ok());
        assert!(Cli::try_parse_from(["kuhkey", "vault", "unlock", "--name", "personal"]).is_ok());
    }

    #[test]
    fn cli_vault_unlock_ttl_default_and_value() {
        // no --ttl, run() uses the 30 min default
        let cli = Cli::try_parse_from(["kuhkey", "vault", "unlock", "--name", "personal"]).unwrap();
        let Commands::Vault(VaultArgs {
            command: VaultCommands::Unlock(args),
        }) = cli.command
        else {
            panic!("expected vault unlock subcommand");
        };
        assert_eq!(args.ttl, None);

        // --ttl together with --name
        let cli = Cli::try_parse_from([
            "kuhkey", "vault", "unlock", "--name", "personal", "--ttl", "120",
        ])
        .unwrap();
        let Commands::Vault(VaultArgs {
            command: VaultCommands::Unlock(args),
        }) = cli.command
        else {
            panic!("expected vault unlock subcommand");
        };
        assert_eq!(args.ttl, Some(120));
        assert_eq!(args.name, Some(String::from("personal")));
    }

    // true if "vault unlock --name personal --ttl <ttl>" parses
    fn unlock_ttl_parses(ttl: &str) -> bool {
        let result = Cli::try_parse_from([
            "kuhkey", "vault", "unlock", "--name", "personal", "--ttl", ttl,
        ]);
        result.is_ok()
    }

    #[test]
    fn cli_vault_unlock_ttl_range() {
        // only 1 to 1440 min
        assert!(unlock_ttl_parses("1"));
        assert!(unlock_ttl_parses("1440"));
        assert!(!unlock_ttl_parses("0"));
        assert!(!unlock_ttl_parses("1441"));

        // only plain numbers
        assert!(!unlock_ttl_parses("2h"));
        assert!(!unlock_ttl_parses("-5"));
        assert!(!unlock_ttl_parses(""));
    }

    #[test]
    fn cli_vault_unlock_ttl_needs_id_or_name() {
        // --ttl works with --id too
        assert!(
            Cli::try_parse_from(["kuhkey", "vault", "unlock", "--id", "123", "--ttl", "90"])
                .is_ok()
        );

        // --ttl alone is not enough
        assert!(Cli::try_parse_from(["kuhkey", "vault", "unlock", "--ttl", "120"]).is_err());
    }

    #[test]
    fn cli_entry_list_parses() {
        assert!(Cli::try_parse_from(["kuhkey", "entry"]).is_err());

        let cli = Cli::try_parse_from(["kuhkey", "entry", "list"]).unwrap();
        let Commands::Entry(EntryArgs {
            command: EntryCommands::List(args),
        }) = cli.command
        else {
            panic!("expected entry list subcommand");
        };
        assert!(!args.id && !args.username && !args.url && !args.all);

        let cli = Cli::try_parse_from(["kuhkey", "entry", "list", "-i", "-u", "-U", "-a"]).unwrap();
        let Commands::Entry(EntryArgs {
            command: EntryCommands::List(args),
        }) = cli.command
        else {
            panic!("expected entry list subcommand");
        };
        assert!(args.id && args.username && args.url && args.all);
    }

    #[test]
    fn cli_gen_parses_defaults_and_rejects_zero_length() {
        let cli = Cli::try_parse_from(["kuhkey", "gen"]).unwrap();
        let Commands::Gen(args) = cli.command else {
            panic!("expected gen subcommand");
        };
        assert_eq!(args.password.length, None);
        assert_eq!(args.password.to_options().length, DEFAULT_PASSWORD_LENGTH);
        assert!(!args.clipboard.copy);

        assert!(Cli::try_parse_from(["kuhkey", "gen", "--len", "0"]).is_err());
    }

    #[test]
    fn cli_gen_user_parses_defaults_and_enforces_number_flag_deps() {
        let cli = Cli::try_parse_from(["kuhkey", "gen-user"]).unwrap();
        let Commands::GenUser(args) = cli.command else {
            panic!("expected gen-user subcommand");
        };
        let def = UsernameOptions::default();
        assert_eq!(args.max_length, def.max_length);
        assert_eq!(args.word_count, def.word_count);
        assert_eq!(args.case, WordCase::Capitalized);
        assert!(!args.numbers);

        assert!(Cli::try_parse_from(["kuhkey", "gen-user", "--front"]).is_err());
        assert!(Cli::try_parse_from(["kuhkey", "gen-user", "--num-len", "2"]).is_err());
        assert!(Cli::try_parse_from(["kuhkey", "gen-user", "--case", "invalid"]).is_err());
        assert!(Cli::try_parse_from(["kuhkey", "gen-user", "-n", "-f", "--num-len", "2"]).is_ok());
    }

    #[test]
    fn cli_gen_phrase_parses_defaults_and_separator_conflict() {
        let cli = Cli::try_parse_from(["kuhkey", "gen-phrase"]).unwrap();
        let Commands::GenPhrase(args) = cli.command else {
            panic!("expected gen-phrase subcommand");
        };
        assert_eq!(args.word_count, PassphraseOptions::default().word_count);
        assert_eq!(args.case, WordCase::Capitalized);
        assert!(!args.number);
        assert_eq!(args.separator, None);
        assert!(!args.no_separator);

        assert!(Cli::try_parse_from(["kuhkey", "gen-phrase", "-s", "_"]).is_ok());
        assert!(Cli::try_parse_from(["kuhkey", "gen-phrase", "--no-separator"]).is_ok());
        assert!(
            Cli::try_parse_from(["kuhkey", "gen-phrase", "-s", "_", "--no-separator"]).is_err()
        );
        assert!(Cli::try_parse_from(["kuhkey", "gen-phrase", "--case", "invalid"]).is_err());
    }
}
