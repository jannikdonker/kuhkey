pub mod list;
pub mod add;

use anyhow::Result;
use clap::{Args, Subcommand};

use self::list::ListArgs;
use self::add::AddArgs;

#[derive(Debug, Args)]
pub struct EntryArgs {
    #[command(subcommand)]
    pub command: EntryCommands,
}

#[derive(Debug, Subcommand)]
pub enum EntryCommands {
    /// List all entries in the unlocked vault
    List(ListArgs),

    /// Add a new entry to the unlocked vault
    Add(AddArgs),
}

impl EntryArgs {
    pub fn run(self) -> Result<()> {
        match self.command {
            EntryCommands::List(args) => args.run(),
            EntryCommands::Add(args) => args.run(),
        }
    }
}
