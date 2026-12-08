mod clipboard;
mod commands;
mod vault;

use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;

use crate::commands::{CreateArgs, GenArgs, GenUserArgs, ListArgs, LockArgs, UnlockArgs};

fn main() -> ExitCode {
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
    /// Create a new KuhKey Vault
    Create(CreateArgs),

    /// List all available Vaults
    List(ListArgs),

    /// Unlock your vault
    Unlock(UnlockArgs),

    /// Lock your vault and destroy the active session
    Lock(LockArgs),

    /// Generate a new password
    Gen(GenArgs),

    /// Generate a new username
    GenUser(GenUserArgs),
}

impl Commands {
    fn run(self) -> Result<()> {
        match self {
            Commands::Create(args) => args.run(),
            Commands::List(args) => args.run(),
            Commands::Unlock(args) => args.run(),
            Commands::Lock(args) => args.run(),
            Commands::Gen(args) => args.run(),
            Commands::GenUser(args) => args.run(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::gen_password::DEFAULT_PASSWORD_LENGTH;
    use clap::CommandFactory;
    use kuhkey_core::generator::{UsernameOptions, WordCase};

    #[test]
    fn cli_args_are_valid() {
        // Catches clap configuration mistakes (duplicate flags, bad requires, etc.)
        Cli::command().debug_assert();
    }

    #[test]
    fn cli_create_requires_name() {
        assert!(Cli::try_parse_from(["kuhkey", "create"]).is_err());

        let cli = Cli::try_parse_from(["kuhkey", "create", "personal"]).unwrap();
        let Commands::Create(args) = cli.command else {
            panic!("expected create subcommand");
        };
        assert_eq!(args.name, "personal");
    }

    #[test]
    fn cli_unlock_requires_id_or_name_exclusively() {
        assert!(Cli::try_parse_from(["kuhkey", "unlock"]).is_err());
        assert!(
            Cli::try_parse_from(["kuhkey", "unlock", "--id", "123", "--name", "personal"]).is_err()
        );
        assert!(Cli::try_parse_from(["kuhkey", "unlock", "--id", "123"]).is_ok());
        assert!(Cli::try_parse_from(["kuhkey", "unlock", "--name", "personal"]).is_ok());
    }

    #[test]
    fn cli_gen_parses_defaults_and_rejects_zero_length() {
        let cli = Cli::try_parse_from(["kuhkey", "gen"]).unwrap();
        let Commands::Gen(args) = cli.command else {
            panic!("expected gen subcommand");
        };
        assert_eq!(args.length, DEFAULT_PASSWORD_LENGTH);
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
}
