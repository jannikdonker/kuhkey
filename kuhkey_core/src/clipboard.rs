use std::process::{Command, Stdio};
use std::{thread, time::Duration};

use cli_clipboard::ClipboardProvider;

pub const CLIPBOARD_CLEAR_ARG: &str = "--internal-clear-clipboard";

pub struct KuhKeyClipboard {
    // Cargo yells on Linux that this clipboard is never used, even though it is used everywhere else except linux...
    #[allow(dead_code)]
    clipboard: cli_clipboard::ClipboardContext,
}

impl KuhKeyClipboard {
    /// Create a new KuhKey Clipboard
    pub fn new() -> Option<Self> {
        let clipboard = cli_clipboard::ClipboardContext::new().ok()?;
        Some(Self { clipboard })
    }

    /// Put an item into the clipboard
    pub fn copy_item(&mut self, item: &str) -> Option<()> {
        #[cfg(not(target_os = "linux"))]
        self.clipboard.set_contents(item.to_string()).ok()?;

        // Use custom clipboard implementation on linux
        #[cfg(target_os = "linux")]
        linux_copy_item(item).ok()?;

        Some(())
    }

    /// Clear the clipboard in a seperate thread.
    ///
    /// Use this when the user won't close the app before we try to clear the clipboard.
    ///
    /// So in the desktop app, web extension or tui

    pub fn clear_clipboard_after_threaded(&self, time: Duration) {
        thread::spawn(move || {
            thread::sleep(time);
            if let Some(mut clipboard) = KuhKeyClipboard::new() {
                clipboard.clear_clipboard();
            }
        });
    }

    /// Clear the clipboard by starting the current application with a hidden argument.
    ///
    /// In case of the cli, this would execute:
    ///
    /// `./kuhkey_cli --internal-clear-clipboard`
    ///
    /// Use this when it is okay to start the application in the background
    ///
    /// Best suited for the CLI
    pub fn clear_clipboard_after_detached(&self, time: Duration) {
        let Ok(current_exe) = std::env::current_exe() else {
            eprintln!("Failed to clear clipboard");
            return;
        };

        let Ok(_) = Command::new(current_exe)
            .args([CLIPBOARD_CLEAR_ARG, &time.as_millis().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            eprintln!("Failed to clear clipboard");
            return;
        };
    }

    /// Clears the clipboard instantly
    ///
    /// This function is called by the other clearing functions after the timer runs out
    pub fn clear_clipboard(&mut self) {
        #[cfg(not(target_os = "linux"))]
        let _ = self.clipboard.clear();

        #[cfg(target_os = "linux")]
        linux_clear_clipboard();
    }
}

#[cfg(target_os = "linux")]
fn linux_copy_item(item: &str) -> anyhow::Result<()> {
    use std::io::Write;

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
            // binary not installed, try next
            continue;
        };

        match child.stdin.take() {
            Some(mut s) => s.write_all(item.as_bytes())?,
            None => anyhow::bail!("Could not write to child stdin"),
        }

        // Wait for the child process to exit
        child.wait()?;

        // Leave early when copied successfully
        return Ok(());
    }

    anyhow::bail!("No clipboard tool found, install `wl-clipboard`, `xclip` or `xsel`");
}

#[cfg(target_os = "linux")]
fn linux_clear_clipboard() {
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &["--clear"]),
        ("xclip", &["-selection", "clipboard", "/dev/null"]),
        ("xsel", &["--clipboard", "--clear"]),
    ];

    for (bin, args) in candidates {
        if let Ok(mut child) = Command::new(bin)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            let _ = child.wait();
            return;
        }
    }

    // Clearing failure should not be an error on my opinion
    eprintln!("KuhKey was unable to clear your clipboard");
}
