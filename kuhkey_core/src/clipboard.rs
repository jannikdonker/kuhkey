#[cfg(target_arch = "wasm32")]
use std::sync::Arc;
use std::time::Duration;

pub const CLIPBOARD_CLEAR_ARG: &str = "--internal-clear-clipboard";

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
    pub fn copy_item(&mut self, item: &str, timer: Duration) -> Option<()> {
        self.copy_item_os(item).ok()?;

        self.clear_clipboard_os(timer).ok()?;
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

    fn clear_clipboard_os(&mut self, timer: Duration) -> anyhow::Result<()> {
        // Wasm
        #[cfg(target_arch = "wasm32")]
        wasm_write_clipboard("", Some(timer))?;

        // Mac & Windows
        #[cfg(not(any(target_arch = "wasm32", target_os = "linux")))]
        self.clipboard.clear()?;

        // Linux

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

#[cfg(all(not(target_arch = "wasm32"), target_os = "linux"))]
fn linux_copy_item(item: &str) -> anyhow::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};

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

#[cfg(all(not(target_arch = "wasm32"), target_os = "linux"))]
#[allow(dead_code)]
fn linux_clear_clipboard() {
    use std::process::{Command, Stdio};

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

    // Clearing failure should not be an error on my opinion
    eprintln!("KuhKey was unable to clear your clipboard");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_clear_arg_is_expected() {
        assert_eq!(CLIPBOARD_CLEAR_ARG, "--internal-clear-clipboard");
    }

    #[test]
    fn new_does_not_panic() {
        let _ = KuhKeyClipboard::new();
    }

    #[cfg(not(target_arch = "wasm32"))]
    mod os_tests {
        use super::*;
        use std::sync::Mutex;

        // Prevent Cargo's parallel test runner from clobbering the shared OS clipboard.
        static CLIPBOARD_LOCK: Mutex<()> = Mutex::new(());

        fn test_clipboard() -> Option<KuhKeyClipboard> {
            #[cfg(target_os = "linux")]
            {
                let has_display = std::env::var_os("WAYLAND_DISPLAY").is_some()
                    || std::env::var_os("DISPLAY").is_some();
                if !has_display {
                    eprintln!("Skipping clipboard test: no DISPLAY or WAYLAND_DISPLAY set");
                    return None;
                }
            }

            let cb = KuhKeyClipboard::new();
            if cb.is_none() {
                eprintln!("Skipping clipboard test: system clipboard unavailable");
            }
            cb
        }

        fn get_system_clipboard() -> Option<String> {
            #[cfg(not(target_os = "linux"))]
            {
                let mut cb = arboard::Clipboard::new().ok()?;
                cb.get_text().ok()
            }

            #[cfg(target_os = "linux")]
            {
                use std::process::Command;

                let candidates: &[(&str, &[&str])] = &[
                    ("wl-paste", &["--no-newline"]),
                    ("xclip", &["-selection", "clipboard", "-o"]),
                    ("xsel", &["--clipboard", "--output"]),
                ];

                for (bin, args) in candidates {
                    if let Ok(output) = Command::new(bin).args(*args).output()
                        && output.status.success()
                    {
                        return String::from_utf8(output.stdout).ok();
                    }
                }
                None
            }
        }

        fn assert_roundtrip(cb: &mut KuhKeyClipboard, text: &str, timer: Duration) {
            assert!(
                cb.copy_item(text, timer).is_some(),
                "KuhKeyClipboard::copy_item failed for {text:?}"
            );
            assert_eq!(get_system_clipboard().as_deref(), Some(text));
        }

        #[test]
        fn copy_item_writes_text_to_system_clipboard() {
            let _guard = CLIPBOARD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let Some(mut cb) = test_clipboard() else {
                return;
            };

            assert_roundtrip(&mut cb, "kuhkey_super_secret_123!", Duration::from_secs(10));
        }

        #[test]
        fn copy_item_overwrites_previous_clipboard_contents() {
            let _guard = CLIPBOARD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let Some(mut cb) = test_clipboard() else {
                return;
            };

            assert_roundtrip(&mut cb, "first_secret", Duration::from_secs(10));
            assert_roundtrip(&mut cb, "second_secret", Duration::from_secs(10));
        }

        #[test]
        fn copy_item_handles_special_characters_and_unicode() {
            let _guard = CLIPBOARD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let Some(mut cb) = test_clipboard() else {
                return;
            };

            let tricky_payload = "line1\nline2\t\"quotes\" 'single' $VAR `backticks` äöü🔐";
            assert_roundtrip(&mut cb, tricky_payload, Duration::from_secs(10));
        }

        #[test]
        fn copy_item_handles_empty_string() {
            let _guard = CLIPBOARD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let Some(mut cb) = test_clipboard() else {
                return;
            };

            assert!(
                cb.copy_item("", Duration::from_secs(10)).is_some(),
                "KuhKeyClipboard::copy_item failed for empty string"
            );
            let content = get_system_clipboard().unwrap_or_default();
            assert!(
                content.is_empty(),
                "Expected empty clipboard, found: {content:?}"
            );
        }

        #[test]
        fn copy_item_accepts_zero_and_nonzero_timers() {
            let _guard = CLIPBOARD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let Some(mut cb) = test_clipboard() else {
                return;
            };

            assert_roundtrip(&mut cb, "zero_timer_secret", Duration::ZERO);
            assert_roundtrip(&mut cb, "long_timer_secret", Duration::from_secs(60));
        }
    }
}
