use super::delete_entry::DeleteEntry;
use super::edit_add::EditAdd;
use super::entry_logo::EntryLogo;
use super::generator_settings::{GeneratorSettings, SettingsKind};
use super::header::Header;
use super::settings::Settings;
use crate::images::MARK;
use crate::shared::{Button, GeneratorIcon, PlusIcon, SearchIcon};
use dioxus::prelude::*;
use kuhkey_core::generator::{PassphraseOptions, PasswordOptions, UsernameOptions};
use kuhkey_core::{Entry, VaultUnlocked};

fn copy_to_clipboard(_text: &str) {
    //TODO;
}

// Not async because I don't have time for it rn and we can always change it later
//
// this is a big TODO!
fn vault_add_entry_and_update(
    vault: &mut VaultUnlocked,
    key: &[u8; 32],
    new_entry: &Entry,
) -> Result<()> {
    let entry_id = new_entry.get_id();

    if let Some(existing) = vault.get_entry_mut(entry_id) {
        // The entry does already exist, update it
        *existing = new_entry.clone();
    } else {
        vault.add_entry(new_entry.clone())?;
    }

    let locked = vault.lock_with_key(key)?;
    locked.write_to_disk(None)?;

    Ok(())
}

#[component]
pub fn Home(
    vault_session: Signal<Option<(VaultUnlocked, [u8; 32])>>,
    on_logout: EventHandler<()>,
    on_switch_vault: EventHandler<String>,
    on_create_vault: EventHandler<()>,
) -> Element {
    let vault_entries = {
        let guard = vault_session.read();
        let v = guard
            .as_ref()
            .expect("Vault has to be unlocked at this point");
        v.0.get_entries().to_vec()
    };
    let vault_name = {
        let guard = vault_session.read();
        let v = guard
            .as_ref()
            .expect("Vault has to be unlocked at this point");
        v.0.get_name().to_string()
    };
    let vault_id = {
        let guard = vault_session.read();
        let v = guard
            .as_ref()
            .expect("Vault has to be unlocked at this point");
        v.0.get_id().to_string()
    };
    let mut search = use_signal(String::new);
    let mut selected = use_signal(|| 0usize);
    let mut show_password = use_signal(|| false);
    let mut editing = use_signal(|| None::<Entry>);
    let mut deleting = use_signal(|| None::<Entry>);
    let mut show_generator = use_signal(|| false);
    let password_options = use_signal(PasswordOptions::default);
    let username_options = use_signal(UsernameOptions::default);
    let passphrase_options = use_signal(PassphraseOptions::default);
    let gen_mode = use_signal(|| SettingsKind::Password);
    let mut show_settings = use_signal(|| false);

    let query = search().to_lowercase();
    let filtered: Vec<(usize, Entry)> = vault_entries
        .clone()
        .into_iter()
        .enumerate()
        .filter(|(_, e)| {
            query.is_empty()
                || e.get_url().to_lowercase().contains(&query)
                || e.get_name().to_lowercase().contains(&query)
                || e.get_username().to_lowercase().contains(&query)
        })
        .collect();

    let current = vault_entries.get(selected()).cloned();

    if let Some(entry) = editing() {
        let can_delete = vault_entries.contains(&entry);

        return rsx! {
            EditAdd {
                entry,
                can_delete,
                // Click on the new entry button
                on_save: move |updated: Entry| {
                    let mut guard = vault_session.write();
                    if let Some((vault, key)) = guard.as_mut() {
                      let _ = vault_add_entry_and_update(vault, key, &updated);
                    }

                  show_password.set(false);
                  editing.set(None);
                },
                on_cancel: move |_| editing.set(None),
                // go back to the entry and ask there
                on_delete: move |_| {
                    deleting.set(editing());
                    editing.set(None);
                },
            }
        };
    }

    if show_generator() {
        return rsx! {
            GeneratorSettings {
                kind: gen_mode(),
                password_options, username_options, passphrase_options,
                mode: gen_mode,
                home_gen: true,
                on_back: move |_| show_generator.set(false),
            }
        };
    }

    if show_settings() {
        return rsx! {
            Settings { on_back: move |_| show_settings.set(false) }
        };
    }

    let count = vault_entries.len();
    let is_empty = vault_entries.is_empty();

    rsx! {
        div { class: "light-only h-screen flex flex-col bg-brand-white text-brand-ink",
            Header {

                vault: &vault_name,
                vault_id: &vault_id,
                on_switch_vault,
                on_create_vault,
                on_settings: move |_| show_settings.set(true),
                on_generator: move |_| show_generator.set(true),
                on_lock: move |_| {
                    // Lock the vault by dropping it
                    vault_session.set(None);
                    on_logout.call(())
                },
            }

            //body: sidebar & detail view
            div { class: "flex flex-1 min-h-0",
                //left: search & entry list
                aside { class: "w-[260px] shrink-0 flex flex-col gap-2.5 p-3 border-r border-neutral-300",
                    //search
                    div { class: "flex h-10 w-full shrink-0 items-center gap-2 border border-neutral-500 bg-neutral-100 px-3 rounded-xl focus-within:border-brand-udder-pink-hover",
                        input {
                            class: "flex-1 min-w-0 bg-transparent outline-none text-sm placeholder:text-neutral-600",
                            r#type: "search",
                            placeholder: "Search entries",
                            value: "{search}",
                            oninput: move |e| search.set(e.value()),
                        }
                        span { class: "text-neutral-600", SearchIcon {} }
                    }

                    //how many entries
                    p { class: "text-[10px] font-semibold uppercase tracking-[0.06em] text-neutral-600",
                        "All entries · {count}"
                    }

                    //entry list
                    if is_empty {
                        div { class: "flex flex-1 items-center justify-center text-xs text-neutral-600",
                            "Nothing here yet"
                        }
                    } else {
                        div { class: "flex-1 min-h-0 flex flex-col gap-0.5 overflow-y-auto",
                            for (idx, entry) in filtered {
                                button {
                                    key: "{idx}",
                                    class: if idx == selected() {
                                        "flex items-center gap-2.5 px-[9px] py-[7px] text-left border border-brand-udder-pink bg-accent-faint rounded-xl cursor-pointer"
                                    } else {
                                        "flex items-center gap-2.5 px-[9px] py-[7px] text-left border border-transparent rounded-xl hover:bg-surface cursor-pointer"
                                    },
                                    onclick: move |_| {
                                        selected.set(idx);
                                        show_password.set(false);
                                    },
                                    //favicon, first letter if it doesnt load
                                    EntryLogo {
                                        url: entry.get_url().to_string(),
                                        name: entry.get_name().to_string(),
                                        small: true,
                                        selected: idx == selected(),
                                    }
                                    div { class: "flex-1 min-w-0 flex flex-col gap-px",
                                        div { class: "text-[13px] leading-[normal] font-semibold truncate",
                                            "{entry.get_name()}"
                                        }
                                        div { class: "text-xs leading-[normal] text-muted truncate",
                                            "{entry.get_username()}"
                                        }
                                    }
                                }
                            }
                        }
                    }

                    //new entry button
                    button {
                        class: "flex h-[38px] w-full shrink-0 items-center justify-center gap-1.5 px-3.5 rounded-xl bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-[13px] font-semibold cursor-pointer",
                        onclick: move |_| editing.set(Some(Entry::new("", "", "", "", ""))),
                        PlusIcon {}
                        "New entry"
                    }
                }

                //right: detail view
                main { class: "flex-1 min-w-0 flex flex-col bg-neutral-100 p-5 overflow-y-auto",
                    if is_empty {
                        //empty vault
                        div { class: "flex flex-1 flex-col items-center justify-center gap-2 text-center",
                            img {
                                src: MARK,
                                class: "w-16 h-[72px] mb-3.5",
                                alt: "",
                            }
                            h2 { class: "text-base font-bold", "Your vault is empty" }
                            p { class: "text-xs leading-[18px] text-neutral-600",
                                "Moo! Add your first login and KuhKey"
                                br {}
                                "will keep it safe in the “{vault_name}” vault."
                            }

                            div { class: "flex gap-2 pt-2",
                                button {
                                    class: "flex h-[38px] items-center justify-center gap-1.5 px-3.5 rounded-xl bg-brand-udder-pink hover:bg-brand-udder-pink-hover text-[13px] font-semibold cursor-pointer",
                                    onclick: move |_| editing.set(Some(Entry::new("", "", "", "", ""))),
                                    PlusIcon {}
                                    "Add first login"
                                }
                                button { class: "flex h-[38px] items-center justify-center gap-1.5 px-3.5 rounded-xl border border-neutral-500 bg-brand-white hover:bg-neutral-100 text-[13px] font-semibold cursor-pointer",
                                    onclick: move |_| show_generator.set(true),
                                    GeneratorIcon {}
                                    "Generate password"
                                }
                            }
                        }
                    } else if let Some(entry) = current {
                        div { class: "flex flex-col gap-5",
                            //header: logo & name & website
                            div { class: "flex items-center gap-5",
                                EntryLogo {
                                    url: entry.get_url().to_string(),
                                    name: entry.get_name().to_string(),
                                }
                                div {
                                    h1 { class: "text-2xl font-bold", "{entry.get_name()}" }
                                    h2 { class: "text-xl font-semibold", "{entry.get_url()}" }
                                }

                                //edit button
                                Button {
                                    class: "ml-auto self-start",
                                    onclick: move |_| editing.set(vault_entries.get(selected()).cloned()),
                                    "edit"
                                }
                            }

                            //username
                            div { class: "flex items-center gap-3",
                                div { class: "flex-1 px-3 py-2 border-b border-neutral-500",
                                    "{entry.get_username()}"
                                }
                                {
                                    let username = entry.get_username().to_owned();
                                    rsx! {
                                        Button {
                                            onclick: move |_| copy_to_clipboard(&username),
                                            "⧉"
                                        }
                                    }
                                }
                            }

                            //password
                            div { class: "flex items-center gap-3",
                                div { class: "flex-1 px-3 py-2 border-b border-neutral-500",
                                    if show_password() {
                                        "{entry.get_password()}"
                                    } else {
                                        "••••••••••"
                                    }
                                }
                                Button {
                                    onclick: move |_| show_password.toggle(),
                                    //TODO: Icon for hide and show
                                    if show_password() { "hide" } else { "show" }
                                }
                                {
                                    let password = entry.get_password().to_owned();
                                    rsx! {
                                        Button {
                                            onclick: move |_| copy_to_clipboard(&password),
                                            "⧉"
                                        }
                                    }
                                }
                            }

                            //notes
                            div { class: "flex flex-col gap-1",
                                label { class: "text-sm opacity-70", "Notes" }
                                div { class: "min-h-24 px-3 py-2 border border-neutral-500 rounded-xl whitespace-pre-wrap",
                                    "{entry.get_notes()}"
                                }
                            }
                        }
                    } else {
                        div { class: "opacity-70", "No entry selected" }
                    }
                }
            }

            if let Some(entry) = deleting() {
                DeleteEntry {
                    name: entry.get_name(),
                    vault: vault_name,
                    on_cancel: move |_| deleting.set(None),
                    //TODO: really delete the entry, for now this only closes the popup
                    on_delete: move |_| deleting.set(None),
                }
            }
        }
    }
}
