use std::{
    env, fs,
    io::{IsTerminal, stdout},
    process::ExitCode,
};

use anyhow::{Context, Result, bail};
use clap::{
    Args, Parser, Subcommand,
    builder::{PossibleValuesParser, TypedValueParser},
};
use colored::Colorize;
use kuhkey_core::{
    APP_ID, KEY_LEN, VaultLocked, VaultUnlocked,
    generator::{
        MAXIMUM_PASSWORD_LENGTH, PasswordOptions, UsernameOptions, WordCase, generate_password,
        generate_username,
    },
    session::{DEFAULT_SESSION_TTL, SESSION_ENV_VAR, Session},
};
use zeroize::Zeroizing;

const DEFAULT_PASSWORD_LENGTH: usize = 16;

// =============================================================================
// Entrypoint
// =============================================================================

fn main() -> ExitCode {
    if let Err(err) = Cli::parse().command.run() {
        eprintln!("{} {err:#}", "Error:".red().bold());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

// =============================================================================
// CLI Definition
// =============================================================================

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

// =============================================================================
// Shared CLI Argument Groups
// =============================================================================

#[derive(Debug, Args)]
struct CopyArg {
    /// Copy the generated value to the clipboard instead of printing it
    #[arg(short, long)]
    copy: bool,
}

#[derive(Debug, Args)]
#[group(required = true, multiple = false)]
struct VaultSelector {
    /// Id of the vault
    #[arg(long)]
    id: Option<String>,

    /// Name of the vault
    #[arg(long)]
    name: Option<String>,
}

impl VaultSelector {
    /// Finds and removes the matching vault from `vaults`.
    fn select(self, vaults: &mut Vec<VaultLocked>) -> Result<VaultLocked> {
        let index = match (self.id, self.name) {
            (Some(id), _) => vaults
                .iter()
                .position(|v| v.get_id().to_string() == id)
                .with_context(|| format!("No vault with id {id} found"))?,
            (_, Some(name)) => vaults
                .iter()
                .position(|v| v.get_name() == name)
                .with_context(|| format!("No vault with name {name} found"))?,
            (None, None) => bail!("No vault selected. Select one by --name or --id."),
        };

        Ok(vaults.swap_remove(index))
    }
}

// =============================================================================
// Vault & Session Commands
// =============================================================================

#[derive(Debug, Args)]
struct CreateArgs {
    /// Name of the new vault
    name: String,
}

impl CreateArgs {
    fn run(self) -> Result<()> {
        let name = self.name.trim();
        if name.is_empty() {
            bail!("Vault name cannot be empty.");
        }

        let password = loop {
            eprintln!("Enter a master password for your Vault:");
            let password = Zeroizing::new(rpassword::read_password()?);

            eprintln!("Confirm your master password:");
            let password_confirm = Zeroizing::new(rpassword::read_password()?);

            if password == password_confirm {
                break password;
            }

            eprintln!("{}", "Passwords don't match, please try again.".red());
        };

        let vault = VaultUnlocked::new(name)?;
        let vault_locked = vault.lock(&password)?;
        vault_locked.write_to_disk(None)?;

        Ok(())
    }
}

#[derive(Debug, Args)]
struct ListArgs;

impl ListArgs {
    fn run(self) -> Result<()> {
        let vaults = load_vaults()?;

        if vaults.is_empty() {
            println!("No vaults found.");
            return Ok(());
        }

        for vault in vaults {
            println!("{} ({})", vault.get_name(), vault.get_id());
        }

        Ok(())
    }
}

#[derive(Debug, Args)]
struct UnlockArgs {
    #[command(flatten)]
    vault: VaultSelector,
}

impl UnlockArgs {
    /// Unlock the vault, create a split session, and print the `export` command for the shell.
    fn run(self) -> Result<()> {
        let mut vaults = load_vaults()?;
        if vaults.is_empty() {
            bail!("No vaults found. Create one with `create` first.");
        }

        let vault = self.vault.select(&mut vaults)?;

        eprintln!("Master password for {}:", vault.get_name());
        let password = Zeroizing::new(rpassword::read_password()?);
        let vault_key = vault.derive_key(&password)?;
        vault
            .unlock_with_key(&vault_key)
            .context("Failed to unlock vault, wrong password?")?;

        let session_key = Session::create(&vault_key, DEFAULT_SESSION_TTL)?;

        eprintln!(
            "{}",
            format!("Vault {} unlocked, welcome back :)", vault.get_name()).green()
        );
        eprintln!("To use this session in your shell, run:");
        println!("export {SESSION_ENV_VAR}=\"{}\"", session_key.as_str());

        Ok(())
    }
}

#[derive(Debug, Args)]
struct LockArgs;

impl LockArgs {
    /// Lock the vault by destroying the active session.
    fn run(self) -> Result<()> {
        match env::var(SESSION_ENV_VAR) {
            Ok(env_key) => {
                Session::destroy(&env_key)?;
                eprintln!(
                    "{}",
                    "Vault locked. To remove the ENV variable run:".green()
                );
                println!("unset {SESSION_ENV_VAR}");
            }
            Err(_) => {
                eprintln!("No active session found.");
            }
        }
        Ok(())
    }
}

// =============================================================================
// Generator Commands
// =============================================================================

#[derive(Debug, Args)]
struct GenArgs {
    #[command(flatten)]
    clipboard: CopyArg,

    /// The length of the password
    #[arg(
        long = "len",
        default_value_t = DEFAULT_PASSWORD_LENGTH,
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new()
            .range(1..=MAXIMUM_PASSWORD_LENGTH as u64),
    )]
    length: usize,

    /// Include uppercase characters
    #[arg(short, long = "upper")]
    uppercase: bool,

    /// Include lowercase characters
    #[arg(short, long = "lower")]
    lowercase: bool,

    /// Include numbers
    #[arg(short, long)]
    numbers: bool,

    /// Include symbols
    #[arg(short, long)]
    symbols: bool,

    /// Exclude look-alike characters (0Oo1Il)
    #[arg(long = "no-alikes")]
    exclude_lookalikes: bool,
}

impl GenArgs {
    fn run(self) -> Result<()> {
        let any_class_selected = self.uppercase || self.lowercase || self.numbers || self.symbols;
        let options = if any_class_selected {
            PasswordOptions {
                length: self.length,
                uppercase: self.uppercase,
                lowercase: self.lowercase,
                numbers: self.numbers,
                symbols: self.symbols,
                exclude_lookalikes: self.exclude_lookalikes,
            }
        } else {
            PasswordOptions {
                length: self.length,
                exclude_lookalikes: self.exclude_lookalikes,
                ..Default::default()
            }
        };

        let password = generate_password(&options).context("Unable to generate password")?;

        output_generated("password", &password, self.clipboard.copy);
        Ok(())
    }
}

#[derive(Debug, Args)]
struct GenUserArgs {
    #[command(flatten)]
    clipboard: CopyArg,

    /// Max length of the username
    #[arg(long = "len", default_value_t = UsernameOptions::default().max_length)]
    max_length: usize,

    /// How many words
    #[arg(short, long = "words", default_value_t = UsernameOptions::default().word_count)]
    word_count: usize,

    /// Casing of the words
    #[arg(
        long,
        default_value = "capitalized",
        value_parser = PossibleValuesParser::new(["lower", "capitalized", "upper"]).map(|s| {
            match s.as_str() {
                "lower" => WordCase::Lower,
                "upper" => WordCase::Upper,
                _ => WordCase::Capitalized,
            }
        }),
    )]
    case: WordCase,

    /// Put a "_" between the words
    #[arg(short, long)]
    separator: bool,

    /// Add random numbers to the username
    #[arg(short, long)]
    numbers: bool,

    /// Put the numbers in front instead of the end
    #[arg(long = "front", short = 'f', requires = "numbers")]
    numbers_front: bool,

    /// How many numbers
    #[arg(
        long = "num-len",
        default_value_t = UsernameOptions::default().numbers_len,
        requires = "numbers",
    )]
    numbers_len: usize,
}

impl GenUserArgs {
    fn run(self) -> Result<()> {
        let options = UsernameOptions {
            max_length: self.max_length,
            word_count: self.word_count,
            case: self.case,
            seperator: self.separator,
            numbers: self.numbers,
            numbers_front: self.numbers_front,
            numbers_len: self.numbers_len,
        };
        let username = generate_username(&options).context("Unable to generate username")?;

        output_generated("username", &username, self.clipboard.copy);
        Ok(())
    }
}

// =============================================================================
// Vault Storage & Session Helpers
// =============================================================================

/// Reads all vaults from the data directory.
fn load_vaults() -> Result<Vec<VaultLocked>> {
    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    let vaults_dir = data_dir.join(APP_ID);

    let mut vaults = Vec::new();
    if !vaults_dir.exists() {
        return Ok(vaults);
    }

    for entry in fs::read_dir(&vaults_dir)? {
        let path = entry?.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "barn") {
            vaults.push(VaultLocked::read_from_disk(&path)?);
        }
    }

    Ok(vaults)
}

/// Loads the vault key from the active CLI session.
#[allow(dead_code)] // Used by upcoming vault entry commands
fn check_unlocked() -> Result<Zeroizing<[u8; KEY_LEN]>> {
    let env_key =
        env::var(SESSION_ENV_VAR).context("KuhKey Vault not unlocked! Run `unlock` first.")?;
    Session::load(&env_key).context("Failed to load session. Run `unlock` to unlock again.")
}

// =============================================================================
// Output & Clipboard Helpers
// =============================================================================

/// Copies `value` to the clipboard if requested, otherwise prints it to `stdout`.
fn output_generated(label: &str, value: &str, copy: bool) {
    if copy {
        match copy_to_clipboard(value) {
            Ok(()) => {
                eprintln!("{}", format!("The {label} is in your clipboard").green());
                return;
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    format!(
                        "Failed to put the {label} into your clipboard ({err}). Printing instead:"
                    )
                    .red()
                );
            }
        }
    }

    if stdout().is_terminal() {
        eprintln!("Your {label}:");
    }
    println!("{value}");
}

// TODO: Figure out how to clear the clipboard after a timeout
#[cfg(not(target_os = "linux"))]
fn copy_to_clipboard(text: &str) -> Result<()> {
    use cli_clipboard::ClipboardProvider;

    let mut ctx = cli_clipboard::ClipboardContext::new()
        .map_err(|err| anyhow::anyhow!("Could not access clipboard: {err}"))?;
    ctx.set_contents(text.to_owned())
        .map_err(|err| anyhow::anyhow!("Could not set clipboard contents: {err}"))
}

#[cfg(target_os = "linux")]
fn copy_to_clipboard(text: &str) -> Result<()> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    // Try Wayland first, then X11 fallbacks
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];

    for (bin, args) in candidates {
        let Ok(mut child) = Command::new(bin)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue; // binary not installed, try next
        };

        match child.stdin.take() {
            Some(mut stdin) => stdin.write_all(text.as_bytes())?,
            None => bail!("Could not write to clipboard helper stdin"),
        }

        // Don't wait(): the tool forks/stays alive to serve the selection
        return Ok(());
    }

    bail!("No clipboard tool found (install wl-clipboard, xclip or xsel)")
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn gen_args(
        length: usize,
        uppercase: bool,
        lowercase: bool,
        numbers: bool,
        symbols: bool,
    ) -> GenArgs {
        GenArgs {
            clipboard: CopyArg { copy: false },
            length,
            uppercase,
            lowercase,
            numbers,
            symbols,
            exclude_lookalikes: false,
        }
    }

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

    #[test]
    fn cli_gen_succeeds() {
        assert!(gen_args(16, false, false, true, true).run().is_ok());
    }

    #[test]
    fn cli_gen_zero_length_fails() {
        assert!(gen_args(0, false, false, false, false).run().is_err());
    }

    #[test]
    fn cli_gen_defaults_all_classes_when_none_specified() {
        assert!(gen_args(16, false, false, false, false).run().is_ok());
    }

    #[test]
    fn cli_gen_too_short_for_classes_fails() {
        assert!(gen_args(1, false, false, false, false).run().is_err());
    }

    #[test]
    fn cli_gen_password_length_one() {
        assert!(gen_args(1, true, false, false, false).run().is_ok());
    }
}
