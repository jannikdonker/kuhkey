use std::ffi::OsStr;

use crate::shared::{SpinnerIcon, VaultOption, VaultSelect};
use dioxus::prelude::*;
use kuhkey_core::{APP_ID, VaultLocked, VaultUnlocked};

// label above a field
#[component]
fn FieldLable(text: String) -> Element {
    rsx! {
        label { class: "text-xs font-medium uppercase tracking-wide text-neutral-600", "{text}" }
    }
}

struct LogInProps {
    unlocked_vault: VaultUnlocked,
    vault_key: [u8; 32],
}

/// Returns all the vaults in the data dir of the user
#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn load_vaults() -> Result<Vec<VaultLocked>> {
    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    let vaults_dir = data_dir.join(APP_ID);

    let mut vaults = Vec::new();
    if !vaults_dir.exists() {
        return Ok(vaults);
    }

    let mut entries = tokio::fs::read_dir(&vaults_dir).await?;

    while let Some(entry) = entries.next_entry().await? {
        let vault_path = entry.path();

        let Some(extension) = vault_path.extension() else {
            continue;
        };

        if extension != OsStr::new("barn") {
            continue;
        }

        let Ok(vault) = VaultLocked::async_read_from_disk(&vault_path).await else {
            // TODO: Once we have the ui for error reporting we can display that here
            info!("Invalid vault read: `{vault_path:?}`");
            continue;
        };
        vaults.push(vault);
    }

    Ok(vaults)
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn load_vaults() -> Result<Vec<VaultLocked>> {
    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    let vaults_dir = data_dir.join(APP_ID);

    let mut vaults = Vec::new();
    if !vaults_dir.exists() {
        return Ok(vaults);
    }

    for entry in std::fs::read_dir(&vaults_dir)? {
        let entry = entry?;
        let vault_path = entry.path();

        let Some(extension) = vault_path.extension() else {
            continue;
        };

        if extension != OsStr::new("barn") {
            continue;
        }

        let vault = VaultLocked::read_from_disk(&vault_path)?;
        vaults.push(vault);
    }

    Ok(vaults)
}

/// Returns the unlocked vault
#[cfg(not(target_arch = "wasm32"))]
async fn try_unlock_vault(vault_uuid: String, password: String) -> Option<LogInProps> {
    let data_dir = dirs::data_dir()
        .context("Could not find data directory")
        .ok()?;
    let vaults_dir = data_dir.join(APP_ID);
    let vault_path = vaults_dir.join(&format!("{}.barn", vault_uuid));
    let locked_vault = VaultLocked::async_read_from_disk(&vault_path).await.ok()?;
    let vault_key = *locked_vault.derive_key(&password).ok()?;
    // Unlock the vault in a separate thread so the UI does not freeze
    let unlocked_vault = tokio::task::spawn_blocking(move || locked_vault.unlock(&password))
        .await
        .ok()?
        .ok()?;

    Some(LogInProps {
        unlocked_vault,
        vault_key,
    })
}

#[cfg(target_arch = "wasm32")]
fn try_unlock_vault(vault_uuid: String, password: String) -> Option<LogInProps> {
    let data_dir = dirs::data_dir()
        .context("Could not find data directory")
        .ok()?;
    let vaults_dir = data_dir.join(APP_ID);
    let vault_path = vaults_dir.join(&format!("{}.barn", vault_uuid));
    let locked_vault = VaultLocked::read_from_disk(&vault_path).ok()?;
    let vault_key = *locked_vault.derive_key(&password).ok()?;
    let unlocked_vault = locked_vault.unlock(&password).ok()?;

    Some(LogInProps {
        unlocked_vault,
        vault_key,
    })
}

#[component]
pub fn Login(
    #[props(default)] initial_vault: String,
    on_login: EventHandler<(VaultUnlocked, [u8; 32])>,
    on_create: EventHandler<()>,
) -> Element {
    let mut password = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut vault = use_signal(move || initial_vault); // uuid of the selected vault
    let mut unlocking_vault = use_signal(|| false);
    let vaults_resource = use_resource(move || async move {
        #[cfg(not(target_arch = "wasm32"))]
        {
            load_vaults().await
        }
        #[cfg(target_arch = "wasm32")]
        {
            load_vaults().await
        }
    });

    let mut vaults: Vec<VaultOption> = Vec::new();
    let mut select_placeholder = "Select vault";

    match &*vaults_resource.read() {
        None => {
            select_placeholder = "Loading vaults...";
        }
        Some(Err(_)) => {
            select_placeholder = "Error loading vaults";
        }
        Some(Ok(loaded_vaults)) => {
            vaults.extend(loaded_vaults.iter().map(|v| VaultOption {
                label: v.get_name().to_string(),
                value: v.get_id().to_string(),
                entries: v.get_header().get_entries_count(),
            }));
        }
    }

    rsx! {
        div { class: "min-h-screen bg-cow-spots text-brand-white flex flex-col items-center justify-center gap-6 p-5",
            //logo & name
            div { class: "flex items-center gap-4",
                img {
                    src: crate::images::LOGO,
                    class: "w-[70px] h-[70px] rounded-xl",
                    alt: "KuhKey logo",
                }
                h1 { class: "text-5xl tracking-tight",
                    span { class: "font-bold", "Kuh" }
                    span { class: "font-normal", "Key" }
                }
            }

            //card
            form {
                // light-only: the card is still white in dark mode, so the dropdown stays light too
                class: "light-only flex w-[300px] flex-col items-start gap-3.5 bg-brand-white text-brand-ink shadow-card p-6 rounded-[20px]",
                // Pressing the "unlock" button
                onsubmit: move |evt| {
                    evt.prevent_default();
                    if unlocking_vault() {
                        return;
                    }

                    unlocking_vault.set(true);
                    let vault_uuid = vault.read().clone();
                    let password = password.read().clone();

                    if password.is_empty() || vault_uuid.is_empty() {
                      unlocking_vault.set(false);
                      return;
                    }

                    spawn(async move {
                        #[cfg(not(target_arch = "wasm32"))]
                        let unlocked_result = try_unlock_vault(vault_uuid, password).await;

                        #[cfg(target_arch = "wasm32")]
                        let unlocked_result = try_unlock_vault(vault_uuid, password);

                        unlocking_vault.set(false);

                        if let Some(props) = unlocked_result {
                            let vault = props.unlocked_vault;
                            let key = props.vault_key;
                            on_login.call((vault, key));
                        } else {
                            info!("Vault password did not match!");
                        }
                    });
                },

                //title
                div {
                    h2 { class: "text-lg font-semibold", "Welcome back" }
                    p { class: "text-xs text-neutral-600", "Unlock a vault to see your passwords." }
                }

                // vault
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Vault" }
                    VaultSelect {
                        value: "{vault}",
                        vaults: vaults,
                        placeholder: select_placeholder,
                        onchange: move |id: String| vault.set(id),
                        on_create: move |_| on_create.call(()),
                        on_open_file: move |_| {
                            //TODO: kuhkey_core, pick a vault file and open it
                        },
                    }
                }

                //password
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Password" }
                    div { class: "flex h-10 w-full items-center gap-2 border border-neutral-500 bg-neutral-100 px-3 rounded-xl focus-within:border-brand-udder-pink-hover",
                        input {
                            class: "flex-1 min-w-0 bg-transparent outline-none text-sm",
                            r#type: if show_password() { "text" } else { "password" },
                            placeholder: "Enter master password",
                            value: "{password}",
                            oninput: move |e| password.set(e.value()),
                        }
                        button {
                            class: "text-xs font-semibold cursor-pointer",
                            r#type: "button",
                            onclick: move |_| show_password.toggle(),
                            if show_password() { "Hide" } else { "Show" }
                        }
                    }
                }

                button {
                    class: "flex h-[42px] w-full justify-center items-center gap-2 bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-brand-ink font-semibold rounded-xl cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed",
                    r#type: "submit",
                    disabled: unlocking_vault(),
                    if unlocking_vault() {
                        SpinnerIcon {}
                    }
                    "Unlock"
                }
            }
        }
    }
}
