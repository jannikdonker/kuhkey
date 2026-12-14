use anyhow::{Context, Result};
use clap::Args;
use kuhkey_core::generator::{MAXIMUM_PASSWORD_LENGTH, PasswordOptions, generate_password};

use super::{CopyArg, output_generated};

pub const DEFAULT_PASSWORD_LENGTH: usize = 16;

#[derive(Debug, Args)]
pub struct PasswordGenArgs {
    /// The length of the password (default: 16)
    #[arg(
        long = "len",
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new()
            .range(1..=MAXIMUM_PASSWORD_LENGTH as u64),
    )]
    pub length: Option<usize>,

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

impl PasswordGenArgs {
    pub fn any_set(&self) -> bool {
        self.length.is_some()
            || self.uppercase
            || self.lowercase
            || self.numbers
            || self.symbols
            || self.exclude_lookalikes
    }

    pub fn to_options(&self) -> PasswordOptions {
        let length = self.length.unwrap_or(DEFAULT_PASSWORD_LENGTH);
        let any_class_selected = self.uppercase || self.lowercase || self.numbers || self.symbols;
        if any_class_selected {
            PasswordOptions {
                length,
                uppercase: self.uppercase,
                lowercase: self.lowercase,
                numbers: self.numbers,
                symbols: self.symbols,
                exclude_lookalikes: self.exclude_lookalikes,
            }
        } else {
            PasswordOptions {
                length,
                exclude_lookalikes: self.exclude_lookalikes,
                ..Default::default()
            }
        }
    }
}

#[derive(Debug, Args)]
pub struct GenArgs {
    #[command(flatten)]
    pub clipboard: CopyArg,

    #[command(flatten)]
    pub password: PasswordGenArgs,
}

impl GenArgs {
    pub fn run(self) -> Result<()> {
        let options = self.password.to_options();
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
            password: PasswordGenArgs {
                length: Some(length),
                uppercase,
                lowercase,
                numbers,
                symbols,
                exclude_lookalikes: false,
            },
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
