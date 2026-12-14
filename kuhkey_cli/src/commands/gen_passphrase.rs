use anyhow::{Context, Result};
use clap::{
    Args,
    builder::{PossibleValuesParser, TypedValueParser},
};
use kuhkey_core::generator::{PassphraseOptions, WordCase, generate_passphrase};

use super::{CopyArg, output_generated};

#[derive(Debug, Args)]
pub struct GenPhraseArgs {
    #[command(flatten)]
    pub clipboard: CopyArg,

    /// How many words
    #[arg(short, long = "words", default_value_t = PassphraseOptions::default().word_count)]
    pub word_count: usize,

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
    pub case: WordCase,

    /// Add a random digit to one of the words
    #[arg(short, long)]
    pub number: bool,

    /// Separator between the words (default: '-')
    #[arg(short, long, conflicts_with = "no_separator")]
    pub separator: Option<char>,

    /// Join the words without a separator
    #[arg(long)]
    pub no_separator: bool,
}

impl GenPhraseArgs {
    pub fn run(self) -> Result<()> {
        let options = PassphraseOptions {
            word_count: self.word_count,
            case: self.case,
            number: self.number,
            seperator: if self.no_separator {
                None
            } else {
                self.separator.or(PassphraseOptions::default().seperator)
            },
        };
        let passphrase = generate_passphrase(&options).context("Unable to generate passphrase")?;

        output_generated("passphrase", &passphrase, self.clipboard.copy);
        Ok(())
    }
}
