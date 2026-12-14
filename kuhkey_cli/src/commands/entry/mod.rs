pub mod add;
pub mod list;
pub mod get;

use anyhow::Result;
use clap::{Args, Subcommand};

use self::add::AddArgs;
use self::get::GetArgs;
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

    /// Add a new entry to the unlocked vault
    Add(AddArgs),

    /// Print information of a specific entry
    Get(GetArgs),
}

impl EntryArgs {
    pub fn run(self) -> Result<()> {
        match self.command {
            EntryCommands::List(args) => args.run(),
            EntryCommands::Add(args) => args.run(),
            EntryCommands::Get(args) => args.run(),
        }
    }
}
