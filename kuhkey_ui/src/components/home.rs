use super::delete_entry::DeleteEntry;
use super::edit_add::EditAdd;
use super::entry_logo::EntryLogo;
use super::generator_settings::{GeneratorSettings, SettingsKind};
use super::header::Header;
use super::settings::Settings;
use crate::images::MARK;
use crate::shared::{
    CloseIcon, CopyIcon, ExternalLinkIcon, EyeIcon, EyeOffIcon, GeneratorIcon, PencilIcon,
    PlusIcon, SearchIcon,
};
use dioxus::core::bail;
use dioxus::prelude::*;
use kuhkey_core::generator::{PassphraseOptions, PasswordOptions, UsernameOptions};
use kuhkey_core::{Entry, VaultUnlocked};

fn copy_to_clipboard(_text: &str) {
    //TODO;
}

fn format_days_ago(secs: u64) -> String {
    match secs / 86_400 {
        0 => "today".to_string(),
        1 => "yesterday".to_string(),
        n => format!("{n} days ago"),
    }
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

fn delete_entry(vault: &mut VaultUnlocked, key: &[u8; 32], entry: &Entry) -> Result<()> {
    let entry_id = entry.get_id();

    let Some(_) = vault.remove_entry(entry_id) else {
        bail!("Tried to remove selected entry but it did not exist!");
    };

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
    let mut search = use_signal(String::new);
    let mut selected = use_signal(|| Some(0usize));
    let mut show_password = use_signal(|| false);
    let mut editing = use_signal(|| None::<Entry>);
    let mut deleting = use_signal(|| None::<Entry>);
    let mut show_generator = use_signal(|| false);
    let password_options = use_signal(PasswordOptions::default);
    let username_options = use_signal(UsernameOptions::default);
    let passphrase_options = use_signal(PassphraseOptions::default);
    let gen_mode = use_signal(|| SettingsKind::Password);
    let mut show_settings = use_signal(|| false);

    let session = vault_session.read();
    let (vault, _) = session
        .as_ref()
        .expect("Vault has to be unlocked at this point");
    let vault_entries = vault.get_entries();
    let vault_name = vault.get_name();
    let vault_id = vault.get_id().to_string();

    let query = search().to_lowercase();
    let filtered: Vec<(usize, &Entry)> = vault_entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            query.is_empty()
                || e.get_url().to_lowercase().contains(&query)
                || e.get_name().to_lowercase().contains(&query)
                || e.get_username().to_lowercase().contains(&query)
        })
        .collect();

    let current = selected().and_then(|i| vault_entries.get(i));

    let mut lock = move || {
        // Lock the vault by dropping it
        vault_session.set(None);
        on_logout.call(());
    };

    let mut search_input = use_signal(|| None::<std::rc::Rc<MountedData>>);

    let mut shortcut_root = use_signal(|| None::<std::rc::Rc<MountedData>>);
    use_effect(move || {
        // _view isnt actually used, dioxus needs the calls to know to call use_effect when view is changed
        let _view = (editing.read().is_some(), show_generator(), show_settings());
        if let Some(root) = shortcut_root() {
            spawn(async move {
                let _ = root.set_focus(true).await;
            });
        }
    });

    let with_shortcuts = move |content: Element| {
        rsx! {
            div {
                class: "outline-none",
                tabindex: "-1",
                onmounted: move |e| shortcut_root.set(Some(e.data())),
                onkeydown: move |e| {
                     if e.key() == Key::Escape {
                        if deleting.read().is_some() {
                            deleting.set(None);
                        } else {
                            editing.set(None);
                            show_generator.set(false);
                            show_settings.set(false);
                        }
                        return;
                    }
                    let m = e.modifiers();
                    if m.ctrl() || m.meta() {
                        let on_home = editing.read().is_none()
                        && deleting.read().is_none()
                        && !show_generator()
                        && !show_settings();

                        match e.key() {
                            Key::Character(c) if c.eq_ignore_ascii_case("l") => {
                                e.prevent_default();
                                lock();
                            }
                            Key::Character(c) if c.eq_ignore_ascii_case("n") && on_home => {
                                e.prevent_default();
                                editing.set(Some(Entry::new("", "", "", "", "")));
                            }
                            Key::Character(c) if c.eq_ignore_ascii_case("f") => {
                                e.prevent_default();
                                if let Some(input) = search_input() {
                                    spawn(async move {
                                        let _ = input.set_focus(true).await;
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                },
                {content}
            }
        }
    };

    if let Some(entry) = editing() {
        let can_delete = vault_entries.contains(&entry);

        return with_shortcuts(rsx! {
            EditAdd {
                entry,
                can_delete,
                // Click on the new entry button
                on_save: move |updated: Entry| {
                    let mut guard = vault_session.write();
                    if let Some((vault, key)) = guard.as_mut() {
                      let _ = vault_add_entry_and_update(vault, key, &updated);
                      if selected().is_none() {
                          selected.set(Some(vault.get_entries().len().saturating_sub(1)));
                      }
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
        });
    }

    if show_generator() {
        return with_shortcuts(rsx! {
            GeneratorSettings {
                kind: gen_mode(),
                password_options, username_options, passphrase_options,
                mode: gen_mode,
                home_gen: true,
                on_back: move |_| show_generator.set(false),
            }
        });
    }

    if show_settings() {
        return with_shortcuts(rsx! {
            Settings { on_back: move |_| show_settings.set(false) }
        });
    }

    let count = vault_entries.len();
    let is_empty = vault_entries.is_empty();

    with_shortcuts(rsx! {
        div { class: "light-only h-screen flex flex-col bg-brand-white text-brand-ink",

            Header {

                vault: vault_name,
                vault_id: &vault_id,
                on_switch_vault,
                on_create_vault,
                on_settings: move |_| show_settings.set(true),
                on_generator: move |_| show_generator.set(true),
                on_lock: move |_| lock(),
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
                            onmounted: move |e| search_input.set(Some(e.data())),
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
                                    class: if selected() == Some(idx) {
                                        "flex items-center gap-2.5 px-[9px] py-[7px] text-left border border-brand-udder-pink bg-accent-faint rounded-xl cursor-pointer"
                                    } else {
                                        "flex items-center gap-2.5 px-[9px] py-[7px] text-left border border-transparent rounded-xl hover:bg-surface cursor-pointer"
                                    },
                                    onclick: move |_| {
                                        selected.set(Some(idx));
                                        show_password.set(false);
                                    },
                                    //favicon, first letter if it doesnt load
                                    EntryLogo {
                                        url: entry.get_url().to_string(),
                                        name: entry.get_name().to_string(),
                                        small: true,
                                        selected: selected() == Some(idx),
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
                        {
                            let url = entry.get_url();
                            let notes = entry.get_notes();
                            let modified = format_days_ago(
                                entry.get_modified().elapsed().unwrap_or_default().as_secs(),
                            );
                            let last_used = if entry.get_last_used() < entry.get_created() {
                                "never".to_string()
                            } else {
                                format_days_ago(
                                    entry.get_last_used().elapsed().unwrap_or_default().as_secs(),
                                )
                            };
                            let pw_row_class = if show_password() {
                                "flex items-center gap-2 px-3.5 py-2.5 bg-accent-faint"
                            } else {
                                "flex items-center gap-2 px-3.5 py-2.5"
                            };

                            rsx! {
                                div { class: "flex flex-1 flex-col gap-3.5",
                                    //header: logo & name + edit/close buttons
                                    div { class: "flex items-center gap-3",
                                        EntryLogo {
                                            url: url.to_string(),
                                            name: entry.get_name().to_string(),
                                        }
                                        div { class: "flex-1 min-w-0",
                                            h1 { class: "text-xl leading-tight font-bold truncate",
                                                "{entry.get_name()}"
                                            }
                                        }

                                        div { class: "flex items-center gap-1.5 shrink-0",
                                            button {
                                                class: "flex size-8 items-center justify-center rounded-[10px] bg-brand-white hover:bg-neutral-300/30 cursor-pointer",
                                                r#type: "button",
                                                title: "Edit",
                                                onclick: move |_| {
                                                    let entry = vault_session
                                                        .read()
                                                        .as_ref()
                                                        .and_then(|(v, _)| {
                                                            selected().and_then(|i| v.get_entries().get(i)).cloned()
                                                        });
                                                    editing.set(entry);
                                                },
                                                PencilIcon {}
                                            }
                                            button {
                                                class: "flex size-8 items-center justify-center rounded-[10px] hover:bg-neutral-300/40 cursor-pointer",
                                                r#type: "button",
                                                title: "Close",
                                                onclick: move |_| {
                                                    selected.set(None);
                                                    show_password.set(false);
                                                },
                                                CloseIcon {}
                                            }
                                        }
                                    }

                                    //credentials card: username, password, website
                                    div { class: "overflow-hidden rounded-[14px] border border-neutral-300 bg-brand-white divide-y divide-neutral-300",
                                        //username
                                        div { class: "flex items-center gap-2 px-3.5 py-2.5",
                                            div { class: "flex-1 min-w-0",
                                                div { class: "text-[11px] font-medium text-muted", "Username" }
                                                div { class: "text-sm font-medium text-brand-ink truncate",
                                                    "{entry.get_username()}"
                                                }
                                            }
                                            button {
                                                class: "flex size-8 shrink-0 items-center justify-center rounded-[10px] text-brand-ink hover:bg-brand-ink/5 cursor-pointer",
                                                r#type: "button",
                                                title: "Copy username",
                                                onclick: move |_| {
                                                    if let Some((v, _)) = vault_session.read().as_ref()
                                                        && let Some(e) = selected().and_then(|i| v.get_entries().get(i))
                                                    {
                                                        copy_to_clipboard(e.get_username());
                                                    }
                                                },
                                                CopyIcon {}
                                            }
                                        }

                                        //password
                                        div { class: pw_row_class,
                                            div { class: "flex-1 min-w-0",
                                                div { class: "text-[11px] font-medium text-muted", "Password" }
                                                if show_password() {
                                                    div { class: "text-sm font-semibold text-brand-ink break-all",
                                                        "{entry.get_password()}"
                                                    }
                                                } else {
                                                    div { class: "text-sm tracking-[0.12em] text-brand-ink select-none",
                                                        "••••••••••••"
                                                    }
                                                }
                                            }
                                            div { class: "flex items-center gap-0.5 shrink-0",
                                                button {
                                                    class: "flex size-8 items-center justify-center rounded-[10px] text-brand-ink hover:bg-brand-ink/5 cursor-pointer",
                                                    r#type: "button",
                                                    title: if show_password() { "hide" } else { "show" },
                                                    onclick: move |_| show_password.toggle(),
                                                    if show_password() {
                                                        EyeOffIcon {}
                                                    } else {
                                                        EyeIcon {}
                                                    }
                                                }
                                                button {
                                                    class: "flex size-8 items-center justify-center rounded-[10px] text-brand-ink hover:bg-brand-ink/5 cursor-pointer",
                                                    r#type: "button",
                                                    title: "Copy password",
                                                    onclick: move |_| {
                                                        if let Some((v, _)) = vault_session.read().as_ref()
                                                            && let Some(e) = selected().and_then(|i| v.get_entries().get(i))
                                                        {
                                                            copy_to_clipboard(e.get_password());
                                                        }
                                                    },
                                                    CopyIcon {}
                                                }
                                            }
                                        }

                                        //website
                                        if !url.is_empty() {
                                            div { class: "flex items-center gap-2 px-3.5 py-2.5",
                                                div { class: "flex-1 min-w-0",
                                                    div { class: "text-[11px] font-medium text-muted", "Website" }
                                                    div { class: "text-sm font-medium text-brand-ink truncate",
                                                        "{url}"
                                                    }
                                                }
                                                button {
                                                    class: "flex size-8 shrink-0 items-center justify-center rounded-[10px] text-brand-ink hover:bg-brand-ink/5 cursor-pointer",
                                                    r#type: "button",
                                                    title: "Open website",
                                                    ExternalLinkIcon {}
                                                }
                                            }
                                        }
                                    }

                                    //notes
                                    if !notes.is_empty() {
                                        div { class: "rounded-[14px] border border-neutral-300 bg-brand-white px-3.5 py-2.5",
                                            div { class: "text-[11px] font-medium text-muted mb-0.5", "Notes" }
                                            div { class: "text-[13px] leading-relaxed text-brand-ink whitespace-pre-wrap break-words",
                                                "{notes}"
                                            }
                                        }
                                    }

                                    //timestamps
                                    p { class: "text-xs text-muted",
                                        "Last used {last_used} · Modified {modified}"
                                    }
                                }
                            }
                        }
                    } else {
                        div { class: "flex flex-1 items-center justify-center text-xs text-neutral-600",
                            "No entry selected"
                        }
                    }
                }
            }

            if let Some(entry) = deleting() {
                DeleteEntry {
                    name: entry.get_name(),
                    vault: vault_name.to_string(),
                    on_cancel: move |_| deleting.set(None),
                    on_delete: move |_| {
                        let mut guard = vault_session.write();
                        if let Some((vault, key)) = guard.as_mut() {
                            let Ok(_) = delete_entry(vault, key, &entry) else {
                                warn!("Failed to remove entry!");
                                return;
                            };

                        }
                        show_password.set(false);
                        deleting.set(None)
                    },
                }
            }
        }
    })
}
