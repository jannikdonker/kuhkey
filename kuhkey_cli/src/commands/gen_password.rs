use anyhow::{Context, Result};
use clap::Args;
use kuhkey_core::generator::{MAXIMUM_PASSWORD_LENGTH, PasswordOptions, generate_password};

use crate::clipboard::{CopyArg, output_generated};

pub const DEFAULT_PASSWORD_LENGTH: usize = 16;

#[derive(Debug, Args)]
pub struct GenArgs {
    #[command(flatten)]
    pub clipboard: CopyArg,

    /// The length of the password
    #[arg(
        long = "len",
        default_value_t = DEFAULT_PASSWORD_LENGTH,
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new()
            .range(1..=MAXIMUM_PASSWORD_LENGTH as u64),
    )]
    pub length: usize,

    /// Include uppercase characters
    #[arg(short, long = "upper")]
    pub uppercase: bool,

    /// Include lowercase characters
    #[arg(short, long = "lower")]
    pub lowercase: bool,

    /// Include numbers
    #[arg(short, long)]
    pub numbers: bool,

    /// Include symbols
    #[arg(short, long)]
    pub symbols: bool,

    /// Exclude look-alike characters (0Oo1Il)
    #[arg(long = "no-alikes")]
    pub exclude_lookalikes: bool,
}

impl GenArgs {
    pub fn run(self) -> Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
