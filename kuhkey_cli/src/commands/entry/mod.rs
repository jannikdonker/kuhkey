pub mod list;

use anyhow::Result;
use clap::{Args, Subcommand};

use self::list::ListArgs;

#[derive(Debug, Args)]
pub struct EntryArgs {
    #[command(subcommand)]
    pub command: EntryCommands,
}

#[derive(Debug, Subcommand)]
pub enum EntryCommands {
    /// List all entries in the unlocked vault
    List(ListArgs),
}

impl EntryArgs {
    pub fn run(self) -> Result<()> {
        match self.command {
            EntryCommands::List(args) => args.run(),
        }
    }
}
