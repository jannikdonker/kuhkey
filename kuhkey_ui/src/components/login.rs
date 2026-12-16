use crate::shared::{SelectOption, VaultSelect};
use dioxus::prelude::*;
use kuhkey_core::{APP_ID, VaultLocked};

// label above a field
#[component]
fn FieldLable(text: String) -> Element {
    rsx! {
        label { class: "text-xs font-medium uppercase tracking-wide text-neutral-600", "{text}" }
    }
}

async fn load_vaults() -> Result<Vec<VaultLocked>> {
    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    let vaults_dir = data_dir.join(APP_ID);

    let mut vaults = Vec::new();
    if !vaults_dir.exists() {
        return Ok(vaults);
    }

    let mut entries = tokio::fs::read_dir(&vaults_dir).await?;

    while let Some(entry) = entries.next_entry().await? {
        let vault_path = entry.path();
        let vault = VaultLocked::async_read_from_disk(&vault_path).await?;
        vaults.push(vault);
    }

    Ok(vaults)
}

#[component]
pub fn Login(on_login: EventHandler<()>, on_create: EventHandler<()>) -> Element {
    let mut password = use_signal(String::new);
    let mut show_password = use_signal(|| false);
    let mut vault = use_signal(String::new); // uuid of the selected vault
    let vaults_resource = use_resource(move || async move { load_vaults().await });

    let mut vaults: Vec<SelectOption> = Vec::new();
    let mut select_placeholder = "Select vault";

    match &*vaults_resource.read() {
        None => {
            select_placeholder = "Loading vaults...";
        }
        Some(Err(_)) => {
            select_placeholder = "Error loading vaults";
        }
        Some(Ok(loaded_vaults)) => {
            vaults.extend(loaded_vaults.iter().map(|v| SelectOption {
                label: v.get_name().to_string(),
                value: v.get_id().to_string(),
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
                onsubmit: move |evt| {
                    evt.prevent_default();
                    //TODO: kuhkey_core
                    on_login.call(());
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
                    class: "flex h-[42px] w-full justify-center items-center bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-brand-ink font-semibold rounded-xl cursor-pointer",
                    r#type: "submit",
                    "Unlock"
                }
            }
        }
    }
}
