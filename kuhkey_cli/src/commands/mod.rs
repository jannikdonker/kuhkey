pub mod entry;
pub mod gen_passphrase;
pub mod gen_password;
pub mod gen_user;
pub mod vault;

use std::{
    io::{IsTerminal, stdout},
    time::Duration,
};

use clap::Args;
use colored::Colorize;
use kuhkey_core::clipboard::{KuhKeyClipboard, UserAgent};

pub use entry::EntryArgs;
pub use gen_passphrase::GenPhraseArgs;
pub use gen_password::GenArgs;
pub use gen_user::GenUserArgs;
pub use vault::VaultArgs;

pub const CLIPBOARD_CLEAR_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Args)]
pub struct CopyArg {
    /// Copy the generated value to the clipboard instead of printing it
    #[arg(short, long)]
    pub copy: bool,
}

/// Copies `value` to the clipboard if requested, otherwise prints it to `stdout`.
pub fn output_generated(label: &str, value: &str, copy: bool) {
    if copy {
        let copied = KuhKeyClipboard::new()
            .and_then(|mut cb| cb.copy_item(value, CLIPBOARD_CLEAR_TIMEOUT, UserAgent::Cli));

        if copied.is_some() {
            eprintln!("{}", format!("The {label} is in your clipboard").green());
            return;
        }

        eprintln!(
            "{}",
            format!("Failed to put the {label} into your clipboard. Printing instead:").red()
        );
    }

    if stdout().is_terminal() {
        eprintln!("Your {label}:");
    }
    println!("{value}");
}
