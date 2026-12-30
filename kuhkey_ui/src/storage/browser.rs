//! The browser version of the storage functions.
//!
//! The extension can't open files, so it asks the desktop app for the vaults.
//! `kuhkey_desktop/src/native_host.rs` answers the messages and explains what they look like.

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use dioxus::core::bail;
use dioxus::prelude::*;
use js_sys::JSON;
use kuhkey_core::{APP_ID, VaultLocked};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::VaultInfo;

#[wasm_bindgen]
extern "C" {
    // The function from Chrome that sends a message to the desktop app
    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = sendNativeMessage, catch)]
    async fn send_native_message(app: &str, message: JsValue) -> Result<JsValue, JsValue>;
}

/// Sends a message to the desktop app and returns its answer
async fn ask_desktop_app(message: Value) -> Result<Value> {
    // Chrome wants a JavaScript object, so go through JSON text
    let message = JSON::parse(&message.to_string())
        .ok()
        .context("Could not create the message")?;

    let answer = match send_native_message(APP_ID, message).await {
        Ok(answer) => answer,
        Err(error) => {
            warn!("Could not reach the desktop app: {error:?}");
            bail!("Open the KuhKey desktop app once to connect");
        }
    };

    // And the same way back
    let text = JSON::stringify(&answer)
        .ok()
        .context("Could not read the answer")?;
    let answer: Value = serde_json::from_str(&String::from(text))?;

    if let Some(error) = answer["error"].as_str() {
        bail!("{error}");
    }
    Ok(answer)
}

/// Returns all vaults of the user
pub async fn list_vaults() -> Result<Vec<VaultInfo>> {
    let mut answer = ask_desktop_app(json!({ "type": "list" })).await?;
    let vaults = serde_json::from_value(answer["vaults"].take())?;
    Ok(vaults)
}

/// Reads one vault, still locked
pub async fn read_vault(vault_id: &str) -> Result<VaultLocked> {
    let answer = ask_desktop_app(json!({ "type": "read", "id": vault_id })).await?;
    let vault = answer["vault"].as_str().context("The vault is missing")?;
    Ok(VaultLocked::from_bytes(&BASE64.decode(vault)?)?)
}

/// Saves a locked vault
pub async fn save_vault(vault: &VaultLocked) -> Result<()> {
    let vault = BASE64.encode(vault.to_bytes());
    ask_desktop_app(json!({ "type": "write", "vault": vault })).await?;
    Ok(())
}
