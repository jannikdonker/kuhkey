//! Tells Chrome where to find KuhKey, so the browser extension can use it.
//!
//! Chrome wants a small JSON file (the "manifest") for this. On macOS and Linux it looks for the
//! file in its own folder, on Windows the registry says where the file is.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use kuhkey_core::APP_ID;
use serde_json::json;

/// Only this extension can talk to KuhKey.
/// Chrome calculates the ID from the `key` in `kuhkey_ext/web/wxt.config.ts`.
const EXTENSION_ID: &str = "eancgmdcfkepjejkboocdkjiicligfpl";

/// Runs on every start, so it still works after the app was moved
pub fn register() -> Result<()> {
    let dir = manifest_dir()?;
    let program = std::env::current_exe()?;
    write_manifest(&dir, &program)?;

    #[cfg(windows)]
    {
        let key = format!(r"Software\Google\Chrome\NativeMessagingHosts\{APP_ID}");
        let path = manifest_path(&dir).display().to_string();
        // the empty name is the default value of the key
        windows_registry::CURRENT_USER
            .create(key)?
            .set_string("", path)?;
    }

    Ok(())
}

fn manifest_dir() -> Result<PathBuf> {
    let config_dir = dirs::config_dir().context("Could not find config directory")?;

    if cfg!(target_os = "macos") {
        Ok(config_dir.join("Google/Chrome/NativeMessagingHosts"))
    } else if cfg!(windows) {
        Ok(config_dir.join(APP_ID))
    } else {
        Ok(config_dir.join("google-chrome/NativeMessagingHosts"))
    }
}

fn manifest_path(dir: &Path) -> PathBuf {
    dir.join(format!("{APP_ID}.json"))
}

fn write_manifest(dir: &Path, program: &Path) -> Result<()> {
    // No Chrome folder means Chrome isn't installed
    if !dir.parent().is_some_and(|chrome| chrome.exists()) {
        return Ok(());
    }

    let manifest = json!({
        "name": APP_ID,
        "description": "Lets the KuhKey extension access your vaults",
        "path": program.display().to_string(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    });

    std::fs::create_dir_all(dir)?;
    std::fs::write(manifest_path(dir), manifest.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::path::PathBuf;

    /// Stands in for the folder of Chrome, gets deleted at the end of the test
    struct ChromeDir(PathBuf);

    impl ChromeDir {
        fn new() -> Self {
            let name = format!("kuhkey-chrome-{}", uuid::Uuid::new_v4());
            let path = std::env::temp_dir().join(name);
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for ChromeDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn manifest_points_chrome_to_kuhkey() {
        let chrome = ChromeDir::new();
        let dir = chrome.0.join("NativeMessagingHosts");

        write_manifest(&dir, Path::new("/apps/kuhkey")).unwrap();

        let text = std::fs::read_to_string(dir.join("de.kuhkey.json")).unwrap();
        let manifest: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(manifest["name"], "de.kuhkey");
        assert_eq!(manifest["path"], "/apps/kuhkey");
        assert_eq!(manifest["type"], "stdio");
        let origins = json!(["chrome-extension://eancgmdcfkepjejkboocdkjiicligfpl/"]);
        assert_eq!(manifest["allowed_origins"], origins);
    }

    #[test]
    fn manifest_gets_updated_when_the_app_moves() {
        let chrome = ChromeDir::new();
        let dir = chrome.0.join("NativeMessagingHosts");

        write_manifest(&dir, Path::new("/old/kuhkey")).unwrap();
        write_manifest(&dir, Path::new("/new/kuhkey")).unwrap();

        let text = std::fs::read_to_string(dir.join("de.kuhkey.json")).unwrap();
        assert!(text.contains("/new/kuhkey") && !text.contains("/old/kuhkey"));
    }

    #[test]
    fn nothing_is_created_without_chrome() {
        let chrome = ChromeDir::new();
        let missing = chrome.0.join("Chrome");

        write_manifest(
            &missing.join("NativeMessagingHosts"),
            Path::new("/apps/kuhkey"),
        )
        .unwrap();

        assert!(!missing.exists());
    }
}
