use super::generator_settings::{GeneratorSettings, SettingsKind};
use crate::shared::{BackIcon, FieldLable, GeneratorIcon, IconButton, SettingsIcon, TrashIcon};
use dioxus::prelude::*;
use kuhkey_core::Entry;
use kuhkey_core::generator::{
    PassphraseOptions, PasswordOptions, UsernameOptions, generate_passphrase, generate_password,
    generate_username,
};

const FIELD: &str = "flex flex-col gap-1.5";
const INPUT: &str = "h-12 w-full px-3 rounded-xl border border-neutral-500 bg-brand-white text-sm outline-none focus:border-brand-udder-pink-hover";
const INPUT_WRAP: &str = "flex h-12 items-center gap-0.5 pl-3 pr-1 rounded-xl border border-neutral-500 bg-brand-white focus-within:border-brand-udder-pink-hover";
const INNER_INPUT: &str = "flex-1 min-w-0 bg-transparent text-sm outline-none";
const ERROR: &str = "text-xs text-error";

#[component]
pub fn EditAdd(
    entry: Entry,
    can_delete: bool,
    on_save: EventHandler<Entry>,
    on_cancel: EventHandler<()>,
    on_delete: EventHandler<()>,
) -> Element {
    let mut name = use_signal(|| entry.get_name().to_owned());
    let mut name_error = use_signal(|| None::<String>);
    let mut username = use_signal(|| entry.get_username().to_owned());
    let mut password = use_signal(|| entry.get_password().to_owned());
    let mut url = use_signal(|| entry.get_url().to_owned());
    let mut notes = use_signal(|| entry.get_notes().to_owned());
    let password_options = use_signal(PasswordOptions::default);
    let mut username_error = use_signal(|| None::<String>);
    let username_options = use_signal(UsernameOptions::default);
    let mut password_error = use_signal(|| None::<String>);
    let passphrase_options = use_signal(PassphraseOptions::default);
    let mut passphrase_error = use_signal(|| None::<String>);
    let mode = use_signal(|| SettingsKind::Password);
    let mode_error = match mode() {
        SettingsKind::Passphrase => passphrase_error(),
        _ => password_error(),
    };

    let mut settings = use_signal(|| None::<SettingsKind>);

    if let Some(kind) = settings() {
        return rsx! {
            GeneratorSettings {
                kind,
                password_options,
                username_options,
                passphrase_options,
                mode,
                on_back: move |_| settings.set(None),
            }
        };
    }

    let title = if can_delete {
        format!("Edit {}", entry.get_name())
    } else {
        "New entry".to_string()
    };
    let save_label = if can_delete {
        "Save changes"
    } else {
        "Save entry"
    };

    rsx! {
        div { class: "light-only min-h-screen flex flex-col gap-3 px-4 pb-4 bg-neutral-100 text-brand-ink",
            div { class: "flex h-14 shrink-0 items-center gap-2",
                IconButton { title: "Back", onclick: move |_| on_cancel.call(()), BackIcon {} }
                h1 { class: "text-xl font-bold truncate", "{title}" }
            }

            div { class: "grid grid-cols-2 gap-3",
                div { class: FIELD,
                    FieldLable { text: "Name" }
                    input {
                        class: INPUT,
                        value: "{name}",
                        oninput: move |e| {
                            name.set(e.value());
                            name_error.set(None);
                        },
                    }
                    if let Some(msg) = name_error() {
                        p { class: ERROR, "{msg}" }
                    }
                }
                div { class: FIELD,
                    FieldLable { text: "Website" }
                    input { class: INPUT, value: "{url}", oninput: move |e| url.set(e.value()) }
                }
            }

            div { class: FIELD,
                FieldLable { text: "Username" }
                div { class: INPUT_WRAP,
                    input { class: INNER_INPUT, value: "{username}", oninput: move |e| username.set(e.value()) }
                    IconButton {
                        title: "Generate username",
                        onclick: move |_| {
                            match generate_username(&username_options()) {
                                Ok(u) => { username.set(u); username_error.set(None); }
                                Err(e) => username_error.set(Some(e.to_string())),
                            }
                        },
                        GeneratorIcon {}
                    }
                    IconButton {
                        title: "Username settings",
                        onclick: move |_| settings.set(Some(SettingsKind::Username)),
                        SettingsIcon {}
                    }
                }
                if let Some(msg) = username_error() {
                    p { class: ERROR, "{msg}" }
                }
            }

            //TODO: Password strength
            div { class: FIELD,
                FieldLable { text: "Password" }
                div { class: INPUT_WRAP,
                    input { class: "{INNER_INPUT} font-mono", value: "{password}", oninput: move |e| password.set(e.value()) }
                    IconButton {
                        title: "Generate password",
                        onclick: move |_| {
                            match mode() {
                                SettingsKind::Passphrase => match generate_passphrase(&passphrase_options()) {
                                    Ok(p) => { password.set(p); passphrase_error.set(None); }
                                    Err(e) => passphrase_error.set(Some(e.to_string())),
                                },
                                _ => match generate_password(&password_options()) {
                                    Ok(p) => { password.set(p); password_error.set(None); }
                                    Err(e) => password_error.set(Some(e.to_string())),
                                },
                            }
                        },
                        GeneratorIcon {}
                    }
                    IconButton {
                        title: "Password settings",
                        onclick: move |_| settings.set(Some(mode())),
                        SettingsIcon {}
                    }
                }
                if let Some(msg) = mode_error {
                    p { class: ERROR, "{msg}" }
                }
            }

            div { class: FIELD,
                FieldLable { text: "Notes" }
                textarea {
                    class: "{INPUT} h-auto min-h-20 py-2 resize-y",
                    placeholder: "Optional",
                    value: "{notes}",
                    oninput: move |e| notes.set(e.value()),
                }
            }

            div { class: "flex items-center gap-2 pt-3",
                if can_delete {
                    button {
                        class: "flex h-[38px] items-center justify-center gap-1.5 px-3.5 rounded-xl text-[13px] font-semibold text-danger hover:bg-danger/12 cursor-pointer",
                        r#type: "button",
                        onclick: move |_| on_delete.call(()),
                        TrashIcon {}
                        "Delete"
                    }
                }
                div { class: "flex-1" }
                button {
                    class: "flex h-[38px] items-center justify-center px-3.5 rounded-xl border border-neutral-500 bg-brand-white hover:bg-neutral-100 text-[13px] font-semibold cursor-pointer",
                    r#type: "button",
                    onclick: move |_| on_cancel.call(()),
                    "Cancel"
                }
                button {
                    class: "flex h-[38px] items-center justify-center px-3.5 rounded-xl bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-[13px] font-semibold cursor-pointer",
                    r#type: "button",
                    onclick: move |_| {
                        let mut updated = entry.clone();
                        if let Err(e) = updated.set_name(&name.read()) {
                            name_error.set(Some(e.to_string()));
                            return;
                        }
                        updated.set_url(&url.read());
                        updated.set_username(&username.read());
                        updated.set_password(&password.read());
                        updated.set_notes(&notes.read());
                        on_save.call(updated);
                    },
                    "{save_label}"
                }
            }
        }
    }
}
