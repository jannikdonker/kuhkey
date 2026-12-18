use crate::shared::{BackIcon, CheckIcon, FieldLable, Input, PasswordInput, SpinnerIcon};
use dioxus::prelude::*;
use kuhkey_core::VaultUnlocked;
use kuhkey_core::strength::{password_strength, strength_text};

// class for one piece of the bar
fn bar_class(piece: i32, points: i32) -> String {
    if piece >= points {
        "h-1 flex-1 rounded-[2px] bg-neutral-500/30".to_string() // empty piece
    } else if points >= 3 {
        "h-1 flex-1 rounded-[2px] bg-success".to_string()
    } else {
        "h-1 flex-1 rounded-[2px] bg-error".to_string()
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_vault(vault_name: String, vault_password: String) -> Option<()> {
    let vault = VaultUnlocked::new(&vault_name).ok()?;
    // Lock the vault in a seperate thread so the UI does not freeze
    let vault_locked = tokio::task::spawn_blocking(move || vault.lock(&vault_password))
        .await
        .ok()?
        .ok()?;
    vault_locked.async_write_to_disk(None).await.ok()?;
    Some(())
}

#[cfg(target_arch = "wasm32")]
fn create_vault(vault_name: String, vault_password: String) -> Option<()> {
    let vault = VaultUnlocked::new(&vault_name).ok()?;

    let vault_locked = vault.lock(&vault_password).ok()?;
    vault_locked.write_to_disk(None).ok()?;
    Some(())
}

#[component]
pub fn CreateVault(on_back: EventHandler<()>) -> Element {
    let mut name = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut shown = use_signal(|| 0);

    // 0 to 4 points, the vault name counts as a weak word
    let points = password_strength(&password(), &[&name()]);
    let text = strength_text(points);
    let text_color = if points >= 3 {
        "text-success"
    } else {
        "text-error"
    };

    // both psw fields are the same
    let same = !confirm().is_empty() && confirm() == password();

    // only with a name and the same psw twice
    let can_create = !name().is_empty() && same;
    let mut creating_vault = use_signal(|| false);

    rsx! {
        div { class: "min-h-screen bg-cow-spots flex flex-col items-center justify-center p-5",
            //card
            form {
                class: "flex w-[300px] flex-col items-start gap-3.5 bg-card text-card-fg border border-card-line shadow-card dark:shadow-none p-6 rounded-[20px]",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    if can_create && !creating_vault() {

                        creating_vault.set(true);

                        let vault_name = name.read().clone();
                        let vault_password = password.read().clone();

                        spawn(async move {
                            #[cfg(not(target_arch = "wasm32"))]
                            let result = create_vault(vault_name, vault_password).await;

                            #[cfg(target_arch = "wasm32")]
                            let result = create_vault(vault_name, vault_password);

                            creating_vault.set(false);

                            if result.is_some() {
                                on_back.call(());
                            } else {
                                info!("Something went wrong...!");
                            }
                        });
                    }
                },

                //header with back button
                div { class: "flex w-full items-center gap-2.5",
                    button {
                        class: "flex size-8 shrink-0 items-center justify-center rounded-[10px] hover:bg-surface cursor-pointer",
                        r#type: "button", // so it doesnt submit the form
                        onclick: move |_| on_back.call(()),
                        BackIcon {}
                    }
                    div { class: "flex flex-col gap-0.5",
                        h2 { class: "text-lg font-bold", "Create a new vault" }
                        p { class: "text-xs text-muted", "Name it and set a master password." }
                    }
                }

                //vault name
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Vault name" }
                    Input {
                        value: "{name}",
                        placeholder: "e.g. Work",
                        oninput: move |e: FormEvent| name.set(e.value()),
                    }
                }

                //master psw + strength bar
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Master password" }
                    PasswordInput {
                        value: "{password}",
                        placeholder: "Enter master password",
                        oninput: move |e: FormEvent| password.set(e.value()),
                        show: shown() == 1,
                        on_toggel: move |_| {
                            if shown() == 1 {
                                shown.set(0);
                            } else {
                                shown.set(1);
                            }
                        },

                    }
                    div { class: "flex w-full items-center gap-2.5",
                        div { class: "flex flex-1 gap-1",
                            for piece in 0..4 {
                                div { class: bar_class(piece, points as i32) }
                            }
                        }
                        span { class: "text-xs font-semibold {text_color}", "{text}" }
                    }
                }

                //confirm psw
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Confirm password" }
                    PasswordInput {
                        value: "{confirm}",
                        placeholder: "Repeat master password",
                        oninput: move |e: FormEvent| confirm.set(e.value()),
                        show: shown() == 2,
                        on_toggel: move |_| {
                            if shown() == 2 {
                                shown.set(0);
                            } else {
                                shown.set(2);
                        }
                    },
                }
                    if same {
                        div { class: "flex items-center gap-1.5 text-success",
                            CheckIcon {}
                            span { class: "text-xs font-medium", "Passwords match" }
                        }
                    } else if !confirm().is_empty() {
                        span { class: "text-xs font-medium text-error", "Passwords don't match" }
                    }
                }

                button {
                    class: "flex h-[42px] w-full justify-center items-center gap-2 bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-brand-ink font-semibold rounded-xl cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed",
                    r#type: "submit",
                    disabled: !can_create || creating_vault(),
                    if creating_vault() {
                        SpinnerIcon {}
                    }
                    "Create vault"
                }
            }
        }
    }
}
