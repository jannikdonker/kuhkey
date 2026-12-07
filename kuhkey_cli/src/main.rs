use std::{fs, io::stdin};

use anyhow::{Context, bail};
use clap::{Parser, Subcommand, ValueEnum};
use cli_clipboard::ClipboardProvider;
use colored::Colorize;
use kuhkey_core::{
    APP_ID, Entry, VaultLocked, VaultUnlocked,
    generator::{PasswordOptions, UsernameOptions, WordCase, generate_password, generate_username},
};
use zeroize::Zeroizing;

const DEFAULT_PASSWORD_LENGTH: usize = 16;
pub const MINIMUM_PASSWORD_LENGTH: usize = 1;

// cli-seitiges enum weil core kein clap hat
#[derive(Clone, Copy, ValueEnum)]
enum CaseArg {
    Lower,
    Capitalized,
    Upper,
}

impl CaseArg {
    fn as_wordcase(self) -> WordCase {
        match self {
            CaseArg::Lower => WordCase::Lower,
            CaseArg::Capitalized => WordCase::Capitalized,
            CaseArg::Upper => WordCase::Upper,
        }
    }
}

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    commands: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new KuhKey Vault
    Create,

    /// List all available Vaults
    List,

    /// Unlock your vault
    Unlock {
        /// Id of the vault to unlock
        #[arg(long = "id", conflicts_with = "name")]
        id: Option<String>,

        /// Name of the vault to unlock
        #[arg(long = "name")]
        name: Option<String>,
    },

    /// Generate a new password
    Gen {
        /// Put the password into the users clipboard after generating
        #[arg(long = "copy", short = 'c')]
        copy: bool,

        /// The length of the password
        #[arg(long = "len")]
        length: Option<usize>,

        /// Include uppercase characters
        #[arg(long = "upper", short = 'u')]
        uppercase: bool,

        /// Include lowercase characters
        #[arg(long = "lower", short = 'l')]
        lowercase: bool,

        /// Include numbers
        #[arg(long = "numbers", short = 'n')]
        numbers: bool,

        /// Include symbols
        #[arg(long = "symbols", short = 's')]
        symbols: bool,

        /// Exclude look alikes
        #[arg(long = "no-alikes")]
        exclude_lookalikes: bool,
    },

    /// Generate a new username
    GenUser {
        /// Put the username into the users clipboard after generating
        #[arg(long = "copy", short = 'c')]
        copy: bool,

        /// max len of the username
        #[arg(long = "len")]
        max_length: Option<usize>,

        /// how many words
        #[arg(long = "words", short = 'w')]
        word_count: Option<usize>,

        /// casing of the words
        #[arg(long = "case", value_enum)]
        case: Option<CaseArg>,

        /// put a "_" between the words
        #[arg(long = "separator", short = 's')]
        separator: bool,

        /// add random numbers to the username
        #[arg(long = "numbers", short = 'n')]
        numbers: bool,

        /// put the numbers in front instead of the end
        #[arg(long = "front", short = 'f')]
        numbers_front: bool,

        /// how many numbers
        #[arg(long = "num-len")]
        numbers_len: Option<usize>,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match &cli.commands {
        Commands::Create => cli_create_vault()?,
        Commands::List => cli_list_vaults()?,
        Commands::Unlock { id, name } => cli_unlock(id.as_deref(), name.as_deref())?,
        Commands::Gen {
            copy,
            length,
            uppercase,
            lowercase,
            numbers,
            symbols,
            exclude_lookalikes,
        } => {
            let length = length.unwrap_or(DEFAULT_PASSWORD_LENGTH);

            cli_gen_password(
                *copy,
                length,
                *uppercase,
                *lowercase,
                *numbers,
                *symbols,
                *exclude_lookalikes,
            )?
        }
        Commands::GenUser {
            copy,
            max_length,
            word_count,
            case,
            separator,
            numbers,
            numbers_front,
            numbers_len,
        } => cli_gen_username(
            *copy,
            *max_length,
            *word_count,
            *case,
            *separator,
            *numbers,
            *numbers_front,
            *numbers_len,
        )?,
    }

    Ok(())
}

/// Unlock the kuh key vault and ask the user for further operations
fn cli_unlock(id: Option<&str>, name: Option<&str>) -> anyhow::Result<()> {
    let mut vaults = load_vaults()?;
    if vaults.is_empty() {
        bail!("No vaults found. Create one with `kuhkey_cli create` first.");
    }

    let index = match (id, name) {
        (Some(id), _) => vaults
            .iter()
            .position(|v| v.get_id().to_string() == id)
            .with_context(|| format!("No vault with id {id} found"))?,
        (_, Some(name)) => vaults
            .iter()
            .position(|v| v.get_name() == name)
            .with_context(|| format!("No vault with name {name} found"))?,
        (None, None) => select_vault(&vaults)?,
    };
    let vault = vaults.swap_remove(index);

    println!("Master password for {}:", vault.get_name());
    let password = Zeroizing::new(rpassword::read_password()?);
    let mut vault = vault
        .unlock(&password)
        .context("Failed to unlock vault, wrong password?")?;

    println!("{}", format!("Vault {} unlocked", vault.get_name()).green());

    loop {
        println!("What do you want to do?");
        println!("  1) Search entries");
        println!("  2) Add entry");
        println!("  q) Quit");

        let mut input = String::new();
        stdin().read_line(&mut input)?;

        match input.trim() {
            "1" => {
                if cli_search(&vault)? {
                    return Ok(());
                }
            }
            "2" => cli_add_entry(&mut vault, &password)?,
            "q" | "" => return Ok(()),
            _ => println!("Invalid option"),
        }
    }
}

/// Asks the user for the entry fields, adds the entry and saves the vault to disk
fn cli_add_entry(vault: &mut VaultUnlocked, master_password: &str) -> anyhow::Result<()> {
    let name = prompt("Name:")?;
    let username = prompt("Username:")?;
    println!("Password:");
    let password = Zeroizing::new(rpassword::read_password()?);
    let url = prompt("URL:")?;
    let notes = prompt("Notes:")?;

    vault.add_entry(Entry::new(&name, &password, &username, &url, &notes));
    // need to write here to make sure nothing gets lost on potential cli crash/cancel
    vault.lock(master_password)?.write_to_disk(None)?;

    println!("{}", format!("Entry {} added", name.as_str()).green());
    Ok(())
}

/// Searches entry names and urls, lets the user pick one and copy its fields.
/// Returns true if the user chose to quit
fn cli_search(vault: &VaultUnlocked) -> anyhow::Result<bool> {
    let query = prompt("Search:")?.to_lowercase();
    let found: Vec<&Entry> = vault
        .get_entries()
        .iter()
        .filter(|e| {
            e.get_name().to_lowercase().contains(&query)
                || e.get_url().to_lowercase().contains(&query)
        })
        .collect();

    loop {
        for (i, e) in found.iter().enumerate() {
            println!("  {}) {} ({})", i + 1, e.get_name(), e.get_url());
        }
        println!("  b) Back\n  q) Quit");

        let input = prompt("Select an entry:")?;
        let entry = match input.as_str() {
            "b" => return Ok(false),
            "q" => return Ok(true),
            n => match n
                .parse::<usize>()
                .ok()
                .and_then(|n| found.get(n.checked_sub(1)?))
            {
                Some(e) => e,
                None => {
                    println!("Invalid option");
                    continue;
                }
            },
        };

        let fields = [
            ("Name", entry.get_name()),
            ("Username", entry.get_username()),
            ("Password", entry.get_password()),
            ("URL", entry.get_url()),
            ("Notes", entry.get_notes()),
        ];

        loop {
            for (i, (label, value)) in fields.iter().enumerate() {
                let value = if *label == "Password" { "******" } else { value };
                println!("  {}) {label}: {value}", i + 1);
            }
            println!("  b) Back\n  q) Quit");

            let input = prompt("Copy which field?")?;
            let (label, value) = match input.as_str() {
                "b" => break,
                "q" => return Ok(true),
                n => match n
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| fields.get(n.checked_sub(1)?))
                {
                    Some(f) => f,
                    None => {
                        println!("Invalid option");
                        continue;
                    }
                },
            };

            match copy_to_clipboard(value) {
                Ok(_) => println!("{}", format!("{label} copied").green()),
                Err(e) => println!("{}", format!("Failed to copy: {e}").red()),
            }
        }
    }
}

/// Prints `label` and returns the trimmed line the user entered, zeroized on drop
fn prompt(label: &str) -> anyhow::Result<Zeroizing<String>> {
    println!("{label}");
    let mut input = Zeroizing::new(String::new());
    stdin().read_line(&mut input)?;
    Ok(Zeroizing::new(input.trim().to_string()))
}

/// Lists the vaults and lets the user pick one, returns the index into `vaults`
fn select_vault(vaults: &[VaultLocked]) -> anyhow::Result<usize> {
    println!("Which vault do you want to unlock?");
    for (i, vault) in vaults.iter().enumerate() {
        println!("  {}) {} ({})", i + 1, vault.get_name(), vault.get_id());
    }

    loop {
        let mut input = String::new();
        stdin().read_line(&mut input)?;

        match input.trim().parse::<usize>() {
            Ok(n) if (1..=vaults.len()).contains(&n) => return Ok(n - 1),
            _ => println!("Please enter a number between 1 and {}", vaults.len()),
        }
    }
}

/// Reads all vaults from the data directory
fn load_vaults() -> anyhow::Result<Vec<VaultLocked>> {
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

fn cli_create_vault() -> anyhow::Result<()> {
    println!("What should the Vault be called? (Name):");

    let mut name = String::new();
    stdin().read_line(&mut name)?;
    let name = name.trim();

    println!("Enter a master password for your Vault:");
    let password = Zeroizing::new(rpassword::read_password()?);

    println!("Confirm your master password:");
    let password_confirm = Zeroizing::new(rpassword::read_password()?);

    if password != password_confirm {
        bail!("Passwords don't match, please try again.")
    }

    let vault = VaultUnlocked::new(&name)?;
    let vault_locked = vault.lock(&password)?;
    vault_locked.write_to_disk(None)?;

    Ok(())
}

fn cli_list_vaults() -> anyhow::Result<()> {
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

// The generic parameter is necessary as T will be a WindowsClipboard on Windows or a MacClipboard on Mac...
fn cli_gen_password(
    copy: bool,
    length: usize,
    uppercase: bool,
    lowercase: bool,
    numbers: bool,
    symbols: bool,
    exclude_lookalikes: bool,
) -> Result<(), anyhow::Error> {
    if length < MINIMUM_PASSWORD_LENGTH {
        let err = format!("InvalidPassword - Expected a minimum password length of {MINIMUM_PASSWORD_LENGTH}, found {length}").red();
        bail!(err)
    }

    // Has the user supplied any options?
    let user_options = [uppercase, lowercase, numbers, symbols].iter().any(|&b| b);

    // TODO: Figure out how to clear the clipboard later
    let clipboard = cli_clipboard::ClipboardContext::new().ok();

    let options = if user_options {
        PasswordOptions {
            length,
            uppercase,
            lowercase,
            numbers,
            symbols,
            exclude_lookalikes,
        }
    } else {
        PasswordOptions {
            length,
            exclude_lookalikes,
            ..Default::default()
        }
    };

    let password = generate_password(&options);

    let generated_password = match password {
        Ok(p) => p,
        Err(err) => {
            println!("{:?}", err);
            bail!("Unable to generate password");
        }
    };

    if copy && clipboard.is_some() {
        // Unwrap here is safe because we know from the check above that clipboard is some
        #[cfg(not(target_os = "linux"))]
        let res = clipboard.unwrap().set_contents(generated_password.clone());

        #[cfg(target_os = "linux")]
        let res = copy_to_clipboard(&generated_password);

        match res {
            Ok(_) => {
                println!("{}", "The password is in your clipboard".green());
            }
            Err(_) => {
                println!(
                  "{}",
                  "Failed to put the password into your clipboard! Maybe try again, or without the `--copy` flag"
                      .red()
              )
            }
        }
    } else {
        // Check if we landed here because the clipboard failed
        if copy {
            println!("It looks like KuhKey was unable to put the password into your clipboard");
        }

        println!("Your password: \n{}", generated_password)
    }

    Ok(())
}

fn cli_gen_username(
    copy: bool,
    max_length: Option<usize>,
    word_count: Option<usize>,
    case: Option<CaseArg>,
    separator: bool,
    numbers: bool,
    numbers_front: bool,
    numbers_len: Option<usize>,
) -> anyhow::Result<()> {
    // alles was der user nicht angibt kommt aus dem default
    let def = UsernameOptions::default();
    let opts = UsernameOptions {
        max_length: max_length.unwrap_or(def.max_length),
        word_count: word_count.unwrap_or(def.word_count),
        case: case.map(CaseArg::as_wordcase).unwrap_or(def.case),
        seperator: separator,
        numbers,
        numbers_front,
        numbers_len: numbers_len.unwrap_or(def.numbers_len),
    };

    let username = match generate_username(&opts) {
        Ok(u) => u,
        Err(err) => bail!("{}", format!("Unable to generate username: {err}").red()),
    };

    if copy {
        #[cfg(not(target_os = "linux"))]
        let res = cli_clipboard::ClipboardContext::new()
            .and_then(|mut c| c.set_contents(username.clone()));

        #[cfg(target_os = "linux")]
        let res = copy_to_clipboard(&username);

        if res.is_ok() {
            println!("{}", "The username is in your clipboard".green());
            return Ok(());
        }
        println!("{}", "Failed to put the username into your clipboard".red());
    }

    println!("Your username: \n{}", username);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn copy_to_clipboard(text: &str) -> anyhow::Result<()> {
    cli_clipboard::ClipboardContext::new()
        .and_then(|mut c| c.set_contents(text.to_owned()))
        .map_err(|e| anyhow::anyhow!("{e}"))
}

#[cfg(target_os = "linux")]
fn copy_to_clipboard(text: &str) -> anyhow::Result<()> {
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
            Some(mut s) => s.write_all(text.as_bytes())?,
            None => bail!("Could not write to child stdin"),
        }

        // Don't wait(): the tool forks/stays alive to serve the selection
        return Ok(());
    }
    anyhow::bail!("No clipboard tool found (install wl-clipboard, xclip or xsel)")
}

#[cfg(test)]
mod tests {
    use crate::{Cli, cli_gen_password};
    use clap::CommandFactory;

    #[test]
    fn cli_args_are_valid() {
        // should catch clap config mistakes (dup flags etc) without running anything
        Cli::command().debug_assert();
    }

    #[test]
    fn cli_gen_succeeds() {
        assert!(cli_gen_password(false, 16, false, false, true, true, false).is_ok());
    }

    #[test]
    fn cli_gen_zero_length_fails() {
        assert!(cli_gen_password(false, 0, false, false, false, false, false).is_err());
    }

    #[test]
    fn cli_gen_no_upper_and_no_lower_fails() {
        assert!(cli_gen_password(false, 16, false, false, false, false, false).is_ok());
    }

    #[test]
    fn cli_gen_too_short_for_classes_fails() {
        assert!(cli_gen_password(false, 1, false, false, false, false, false).is_err());
    }

    #[test]
    fn cli_gen_password_length_one() {
        assert!(cli_gen_password(false, 1, true, false, false, false, false).is_ok());
    }
}
