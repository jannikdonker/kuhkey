use std::env;

use anyhow::Result;
use clap::Args;
use colored::Colorize;
use kuhkey_core::session::{SESSION_ENV_VAR, Session};

#[derive(Debug, Args)]
pub struct LockArgs;

impl LockArgs {
    /// Lock the vault by destroying the active session.
    pub fn run(self) -> Result<()> {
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
