use std::io::{IsTerminal, stdout};

use anyhow::Result;
use clap::Args;
use colored::Colorize;

#[derive(Debug, Args)]
pub struct CopyArg {
    /// Copy the generated value to the clipboard instead of printing it
    #[arg(short, long)]
    pub copy: bool,
}

/// Copies `value` to the clipboard if requested, otherwise prints it to `stdout`.
pub fn output_generated(label: &str, value: &str, copy: bool) {
    if copy {
        match copy_to_clipboard(value) {
            Ok(()) => {
                eprintln!("{}", format!("The {label} is in your clipboard").green());
                return;
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    format!(
                        "Failed to put the {label} into your clipboard ({err}). Printing instead:"
                    )
                    .red()
                );
            }
        }
    }

    if stdout().is_terminal() {
        eprintln!("Your {label}:");
    }
    println!("{value}");
}

// TODO: Figure out how to clear the clipboard after a timeout
#[cfg(not(target_os = "linux"))]
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    use cli_clipboard::ClipboardProvider;

    let mut ctx = cli_clipboard::ClipboardContext::new()
        .map_err(|err| anyhow::anyhow!("Could not access clipboard: {err}"))?;
    ctx.set_contents(text.to_owned())
        .map_err(|err| anyhow::anyhow!("Could not set clipboard contents: {err}"))
}

#[cfg(target_os = "linux")]
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    use anyhow::bail;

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
            Some(mut stdin) => stdin.write_all(text.as_bytes())?,
            None => bail!("Could not write to clipboard helper stdin"),
        }

        // Don't wait(): the tool forks/stays alive to serve the selection
        return Ok(());
    }

    bail!("No clipboard tool found (install wl-clipboard, xclip or xsel)")
}
