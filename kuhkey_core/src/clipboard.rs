use cli_clipboard::ClipboardProvider;

pub struct KuhKeyClipboard {
    // Cargo yells on Linux that this clipboard is never used, even though it is used everywhere else except linux...
    #[allow(dead_code)]
    clipboard: cli_clipboard::ClipboardContext,
}

impl KuhKeyClipboard {
    pub fn new() -> Option<Self> {
        let clipboard = cli_clipboard::ClipboardContext::new().ok()?;
        Some(Self { clipboard })
    }

    pub fn copy_item(&mut self, item: &str) -> Option<()> {
        #[cfg(not(target_os = "linux"))]
        self.clipboard.set_contents(item.to_string()).ok()?;

        // Use custom clipboard implementation on linux
        #[cfg(target_os = "linux")]
        linux_copy_item(item).ok()?;

        Some(())
    }

    //TODO: remove_item, clear_clipboard
}

#[cfg(target_os = "linux")]
fn linux_copy_item(item: &str) -> anyhow::Result<()> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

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

        // Leave early when copied successfully
        return Ok(());
    }

    anyhow::bail!("No clipboard tool found, install `wl-clipboard`, `xclip` or `xsel`");
}
