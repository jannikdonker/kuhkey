use crate::shared::{Select, SelectOption};
use dioxus::prelude::*;

// label above a field
#[component]
fn FieldLable(text: String) -> Element {
    rsx! {
        label { class: "text-xs font-medium uppercase tracking-wide text-neutral-600", "{text}" }
    }
}

#[component]
pub fn Login(on_login: EventHandler<()>, on_create: EventHandler<()>) -> Element {
    let mut password = use_signal(String::new);
    let mut show_password = use_signal(|| false);

    // TODO: real vaults from kuhkey_core (VaultHeader::get_name / get_id)
    let mut vaults = vec![
        SelectOption {
            label: "personal".to_string(),
            value: "3f6c2a8e-1b4d-4c9a-9e2f-7d5b8a1c0e42".to_string(),
        },
        SelectOption {
            label: "work".to_string(),
            value: "a91d7e40-5c2b-4f8e-b3a6-2e9c4d7f1b05".to_string(),
        },
        SelectOption {
            label: "+ Create new vault".to_string(),
            value: "new".to_string(),
        },
    ];
    
    let mut vault = use_signal(String::new); // uuid of the selected vault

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
                class: "flex w-[300px] flex-col items-start gap-3.5 bg-brand-white text-brand-ink shadow-card p-6 rounded-[20px]",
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

                //vault
                div { class: "flex w-full flex-col gap-1.5",
                    FieldLable { text: "Vault" }
                    Select {
                        value: "{vault}",
                        options: vaults.clone(),
                        placeholder: "Select vault",
                        onchange: move |e: FormEvent| {
                            if e.value() == "new" {
                                on_create.call(());
                            } else {
                                vault.set(e.value());
                            }                    }
                } }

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
