use anyhow::{Context, Result};
use clap::{
    Args,
    builder::{PossibleValuesParser, TypedValueParser},
};
use kuhkey_core::generator::{UsernameOptions, WordCase, generate_username};

use crate::clipboard::{CopyArg, output_generated};

#[derive(Debug, Args)]
pub struct GenUserArgs {
    #[command(flatten)]
    pub clipboard: CopyArg,

    /// Max length of the username
    #[arg(long = "len", default_value_t = UsernameOptions::default().max_length)]
    pub max_length: usize,

    /// How many words
    #[arg(short, long = "words", default_value_t = UsernameOptions::default().word_count)]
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

    /// Put a "_" between the words
    #[arg(short, long)]
    pub separator: bool,

    /// Add random numbers to the username
    #[arg(short, long)]
    pub numbers: bool,

    /// Put the numbers in front instead of the end
    #[arg(long = "front", short = 'f', requires = "numbers")]
    pub numbers_front: bool,

    /// How many numbers
    #[arg(
        long = "num-len",
        default_value_t = UsernameOptions::default().numbers_len,
        requires = "numbers",
    )]
    pub numbers_len: usize,
}

impl GenUserArgs {
    pub fn run(self) -> Result<()> {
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
