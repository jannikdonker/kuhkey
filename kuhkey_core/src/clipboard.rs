#[cfg(target_arch = "wasm32")]
use std::sync::Arc;
use std::time::Duration;

use std::process::{Command, Stdio};

pub const CLIPBOARD_CLEAR_ARG: &str = "--internal-clear-clipboard";

#[derive(PartialEq)]
pub enum UserAgent {
    Desktop,
    Cli,
    Extension,
}

pub struct KuhKeyClipboard {
    #[cfg(not(any(target_arch = "wasm32", target_os = "linux")))]
    clipboard: arboard::Clipboard,

    #[cfg(target_arch = "wasm32")]
    clipboard: Arc<clipawl::Clipboard>,
}

impl KuhKeyClipboard {
    /// Create a new KuhKey Clipboard
    pub fn new() -> Option<Self> {
        // Mac & Windows
        #[cfg(not(any(target_arch = "wasm32", target_os = "linux")))]
        {
            let clipboard = arboard::Clipboard::new().ok()?;
            Some(Self { clipboard })
        }

        // Wasm
        #[cfg(target_arch = "wasm32")]
        {
            let clipboard = Arc::new(clipawl::Clipboard::new().ok()?);
            Some(Self { clipboard })
        }

        // Linux
        #[cfg(all(not(target_arch = "wasm32"), target_os = "linux"))]
        {
            Some(Self {})
        }
    }

    /// Put an item into the clipboard and clear it after with a timer
    pub fn copy_item(&mut self, item: &str, timer: Duration, agent: UserAgent) -> Option<()> {
        self.copy_item_os(item).ok()?;

        self.clear_clipboard_os(timer, agent).ok()?;
        Some(())
    }

    pub fn clear_clipboard_instantly(&mut self) -> Option<()> {
        #[cfg(target_arch = "wasm32")]
        self.wasm_write_clipboard("", Some(Duration::from_secs(0)))
            .ok()?;

        #[cfg(target_os = "linux")]
        linux_clear_clipboard();

        #[cfg(not(any(target_arch = "wasm32", target_os = "linux")))]
        self.clipboard.clear().ok()?;

        Some(())
    }

    fn copy_item_os(&mut self, item: &str) -> anyhow::Result<()> {
        // Mac & Windows
        #[cfg(not(any(target_arch = "wasm32", target_os = "linux")))]
        self.clipboard.set_text(item)?;

        // Wasm
        #[cfg(target_arch = "wasm32")]
        self.wasm_write_clipboard(item, None)?;

        // Linux
        #[cfg(all(not(target_arch = "wasm32"), target_os = "linux"))]
        linux_copy_item(item)?;

        Ok(())
    }

    fn clear_clipboard_os(&mut self, timer: Duration, agent: UserAgent) -> anyhow::Result<()> {
        // Wasm
        #[cfg(target_arch = "wasm32")]
        return self.wasm_write_clipboard("", Some(timer));

        #[cfg(not(target_arch = "wasm32"))]
        if agent == UserAgent::Desktop {
            std::thread::spawn(move || {
                std::thread::sleep(timer);

                #[cfg(target_os = "linux")]
                linux_clear_clipboard();

                // Windows or Mac
                #[cfg(not(target_os = "linux"))]
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.clear();
                }
            });
        } else if agent == UserAgent::Cli {
            let Ok(exe) = std::env::current_exe() else {
                anyhow::bail!("Unable to acquire current executable");
            };

            let Ok(mut child) = Command::new(exe)
                .args(["--clear-cli-clipboard"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            else {
                anyhow::bail!("Unable to start CLI Process with clipboard clearing flag");
            };

            child.wait()?;
        }

        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn wasm_write_clipboard(&self, text: &str, delay: Option<Duration>) -> anyhow::Result<()> {
        let clipboard = Arc::clone(&self.clipboard);
        let text = text.to_owned();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(delay) = delay {
                let millis = delay.as_millis().min(i32::MAX as u128) as u32;
                gloo_timers::future::TimeoutFuture::new(millis).await;
            }
            if let Err(err) = clipboard.write(&text).await {
                eprintln!("KuhKey was unable to update your clipboard: {err}");
            }
        });
        Ok(())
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

        let Some(mut stdin) = child.stdin.take() else {
            let _ = child.wait();
            continue;
        };

        if stdin.write_all(item.as_bytes()).is_err() {
            drop(stdin);
            let _ = child.wait();
            continue;
        }
        drop(stdin);

        if child.wait().is_ok_and(|status| status.success()) {
            // Leave early when copied successfully
            return Ok(());
        }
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
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            && child.wait().is_ok_and(|status| status.success())
        {
            return;
        }
    }

    eprintln!("Unable to clear user clipboard");
}
