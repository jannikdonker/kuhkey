use super::generator_settings::{GeneratorSettings, SettingsKind};
use crate::shared::Button;
use dioxus::prelude::*;
use kuhkey_core::Entry;
use kuhkey_core::generator::{
    PassphraseOptions, PasswordOptions, UsernameOptions, generate_passphrase, generate_password,
    generate_username,
};

#[component]
pub fn EditAdd(entry: Entry, on_save: EventHandler<Entry>, on_cancel: EventHandler<()>) -> Element {
    let mut name = use_signal(|| entry.get_name().to_owned());
    let mut username = use_signal(|| entry.get_username().to_owned());
    let mut password = use_signal(|| entry.get_password().to_owned());
    let mut url = use_signal(|| entry.get_url().to_owned());
    let mut notes = use_signal(|| entry.get_notes().to_owned());
    // bumped only when Generate replaces the field so typing stays uncontrolled
    let mut username_gen = use_signal(|| 0u32);
    let mut password_gen = use_signal(|| 0u32);
    let password_options = use_signal(PasswordOptions::default);
    let mut username_error = use_signal(|| None::<String>);
    let username_options = use_signal(UsernameOptions::default);
    let mut password_error = use_signal(|| None::<String>);
    let passphrase_options = use_signal(PassphraseOptions::default);
    let mut passphrase_error = use_signal(|| None::<String>);
    let password_mode = use_signal(|| SettingsKind::Password);
    let mode_error = match password_mode() {
        SettingsKind::Passphrase => passphrase_error(),
        _ => password_error(),
    };

    let mut settings = use_signal(|| None::<SettingsKind>);
    let input_class = "w-full px-3 py-2 bg-transparent border border-line rounded outline-none focus:border-brand-udder-pink-hover";

    if let Some(kind) = settings() {
        return rsx! {
            GeneratorSettings {
                kind,
                password_options,
                username_options,
                passphrase_options,
                password_mode,
                on_back: move |_| settings.set(None),
            }
        };
    }

    //TODO: design
    rsx! {
      div { class: "min-h-screen p-4 flex flex-col gap-3 bg-page text-fg",
            div { class: "flex flex-col gap-3 w-full px-3 py-2 border border-line rounded outline-none focus:border-brand-udder-pink-hover",
                input { class: input_class, placeholder: "Name", initial_value: "{name.peek()}", oninput: move |e| name.set(e.value()) }
                input { class: input_class, placeholder: "URL", initial_value: "{url.peek()}", oninput: move |e| url.set(e.value()) }
                div { class: "relative",
                    for k in [username_gen()] {
                        input { key: "{k}", class: "{input_class} pr-24", placeholder: "Username", initial_value: "{username.peek()}", oninput: move |e| username.set(e.value()) }
                    }
                    div { class: "absolute right-2 top-1/2 -translate-y-1/2 flex gap-3",
                        button {
                            class: "px-2 py-1 text-sm border border-line rounded bg-page hover:border-brand-udder-pink-hover cursor-pointer",
                            onclick: move |_| {
                                match generate_username(&username_options()) {
                                    Ok(u) => { username.set(u); username_gen += 1; username_error.set(None); }
                                    Err(e) => username_error.set(Some(e.to_string())),
                                }
                            },
                            "Generate"
                        }
                        button {
                            class: "px-2 py-1 text-sm border border-line rounded bg-page hover:border-brand-udder-pink-hover cursor-pointer",
                            onclick: move |_| {
                                settings.set(Some(SettingsKind::Username))
                            },
                            "Settings"
                        }
                    }
                    if let Some(msg) = username_error() {
                        p { class: "mt-1 text-sm text-error", "{msg}" }
                    }
                }
                div { class: "relative",
                    for k in [password_gen()] {
                        input { key: "{k}", class: "{input_class} pr-48", placeholder: "Password", initial_value: "{password.peek()}", oninput: move |e| password.set(e.value()) }
                    }
                    div { class: "absolute right-2 top-1/2 -translate-y-1/2 flex gap-3",
                        button {
                            class: "px-2 py-1 text-sm border border-line rounded bg-page hover:border-brand-udder-pink-hover cursor-pointer",
                            onclick: move |_| {
                                match password_mode() {
                                    SettingsKind::Passphrase => match generate_passphrase(&passphrase_options()) {
                                        Ok(p) => { password.set(p); password_gen += 1; passphrase_error.set(None); }
                                        Err(e) => passphrase_error.set(Some(e.to_string())),
                                    },
                                    _ => match generate_password(&password_options()) {
                                        Ok(p) => { password.set(p); password_gen += 1; password_error.set(None); }
                                        Err(e) => password_error.set(Some(e.to_string())),
                                    },
                                }
                            },
                            "Generate"
                        }
                        button {
                            class: "px-2 py-1 text-sm border border-line rounded bg-page hover:border-brand-udder-pink-hover cursor-pointer",
                            onclick: move |_| {
                                settings.set(Some(password_mode()))
                            },
                            "Settings"
                        }
                    }
                }
                if let Some(msg) = mode_error {
                    p { class: "mt-1 text-sm text-error", "{msg}" }
                }
                textarea { class: "resize-y min-h-24 px-3 py-2 bg-transparent border border-line rounded outline-none focus:border-brand-udder-pink-hover", placeholder: "Notes", initial_value: "{notes.peek()}", oninput: move |e| notes.set(e.value()) }
            }

            div { class: "flex gap-3",
                Button {
                    onclick: move |_| {
                        let mut updated = entry.clone();
                        updated.set_name(&name.read());
                        updated.set_url(&url.read());
                        updated.set_username(&username.read());
                        updated.set_password(&password.read());
                        updated.set_notes(&notes.read());
                        on_save.call(updated);
                    },
                    "Save"
                }
                Button {
                    onclick: move |_| {
                        on_cancel.call(());
                    },
                    "Cancel"
                }
            }
        }
    }
}
