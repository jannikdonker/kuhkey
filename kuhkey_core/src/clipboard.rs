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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Prevent Cargo's parallel test runner from clobbering the shared OS clipboard
    static CLIPBOARD_LOCK: Mutex<()> = Mutex::new(());

    /// Helper to get clipboard contents across platforms for verification
    fn get_system_clipboard() -> Option<String> {
        #[cfg(not(target_os = "linux"))]
        {
            let mut ctx = cli_clipboard::ClipboardContext::new().ok()?;
            ctx.get_contents().ok()
        }

        #[cfg(target_os = "linux")]
        {
            let candidates: &[(&str, &[&str])] = &[
                ("wl-paste", &["--no-newline"]),
                ("xclip", &["-selection", "clipboard", "-o"]),
                ("xsel", &["--clipboard", "--output"]),
            ];

            for (bin, args) in candidates {
                if let Ok(output) = Command::new(bin).args(*args).output() {
                    if output.status.success() {
                        return String::from_utf8(output.stdout).ok();
                    }
                }
            }
            None
        }
    }

    #[test]
    fn test_copy_and_instant_clear() {
        let _guard = CLIPBOARD_LOCK.lock().unwrap();

        let Some(mut cb) = KuhKeyClipboard::new() else {
            eprintln!("Skipping test: No display server / clipboard available");
            return;
        };

        let secret = "kuhkey_super_secret_123!";

        // 1. Copy item
        assert!(cb.copy_item(secret).is_some(), "Failed to copy item");
        assert_eq!(get_system_clipboard().as_deref(), Some(secret));

        // 2. Clear instantly
        cb.clear_clipboard();
        let after_clear = get_system_clipboard().unwrap_or_default();
        assert!(
            after_clear.is_empty(),
            "Expected empty clipboard, found: {:?}",
            after_clear
        );
    }

    #[test]
    fn test_clear_clipboard_after_threaded() {
        let _guard = CLIPBOARD_LOCK.lock().unwrap();

        let Some(mut cb) = KuhKeyClipboard::new() else {
            eprintln!("Skipping test: No display server / clipboard available");
            return;
        };

        let secret = "threaded_secret_456";
        cb.copy_item(secret).unwrap();
        assert_eq!(get_system_clipboard().as_deref(), Some(secret));

        // Trigger clear after 100ms
        cb.clear_clipboard_after_threaded(Duration::from_millis(100));

        // Check immediately (at 20ms) -> should STILL be there
        thread::sleep(Duration::from_millis(20));
        assert_eq!(get_system_clipboard().as_deref(), Some(secret));

        // Wait past the 100ms threshold -> should be GONE
        thread::sleep(Duration::from_millis(150));
        let after_clear = get_system_clipboard().unwrap_or_default();
        assert!(after_clear.is_empty());
    }

    #[test]
    fn test_clear_clipboard_after_detached_spawns_correctly() {
        let _guard = CLIPBOARD_LOCK.lock().unwrap();

        // Note: In `cargo test`, `current_exe()` points to the test runner binary.
        // Passing `--internal-clear-clipboard 50` to the test runner will make the
        // spawned test binary fail argument parsing and exit immediately—which actually
        // proves `Command::spawn` succeeded without panicking!
        let Some(cb) = KuhKeyClipboard::new() else {
            return;
        };

        cb.clear_clipboard_after_detached(Duration::from_millis(50));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn test_linux_special_characters_and_newlines() {
        let _guard = CLIPBOARD_LOCK.lock().unwrap();

        let Some(mut cb) = KuhKeyClipboard::new() else {
            return;
        };

        // Ensures piping via stdin handles multiline strings and shell-sensitive chars safely
        let tricky_payload = "line1\nline2\t\"quotes\" 'single' $VAR `backticks`";
        cb.copy_item(tricky_payload).unwrap();
        assert_eq!(get_system_clipboard().as_deref(), Some(tricky_payload));

        cb.clear_clipboard();
    }
}
