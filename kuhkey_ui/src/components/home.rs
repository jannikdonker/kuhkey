use super::edit_add::EditAdd;
use crate::shared::{Button, Input};
use dioxus::prelude::*;
use kuhkey_core::Entry;

// TODO: replace with entries from kuhkey_core::open_vault
fn mock_entries() -> Vec<Entry> {
    let e = |url: &str, username: &str, name: &str, password: &str, notes: &str| {
        Entry::new(name, password, username, url, notes)
    };

    vec![
        e(
            "github.com",
            "flo2505",
            "github",
            "hunter2-hunter2",
            "Personal account",
        ),
        e(
            "users.rust-lang.org",
            "kyara",
            "rust",
            "correct-horse-battery",
            "",
        ),
        e(
            "uni.example.edu",
            "s1234567",
            "uni",
            "s3cret!pass",
            "Student portal",
        ),
        e("github.com", "yoshi-dev", "GitHub", "muh-1234", ""),
        e(
            "mail.example.com",
            "yoshi.kuh@example.com",
            "Email",
            "grass-is-green",
            "",
        ),
        e(
            "bank.example.de",
            "DE-4471-2093",
            "Bank",
            "milk&cookies!",
            "",
        ),
        e(
            "netflix.com",
            "moovie.night@example.com",
            "Netflix",
            "Moo!Flix#2026",
            "",
        ),
        e(
            "spotify.com",
            "cowbell_beats",
            "Spotify",
            "cowbell-4ever",
            "",
        ),
        e(
            "amazon.de",
            "hay.shopper@example.de",
            "Amazon",
            "Hay$Bale_77",
            "",
        ),
        e(
            "discord.com",
            "UdderChaos#0420",
            "Discord",
            "udder.chaos.9",
            "",
        ),
        e(
            "store.steampowered.com",
            "pasture_gamer",
            "Steam",
            "pasture-gamer-42",
            "",
        ),
        e("reddit.com", "u/holy_cow_99", "Reddit", "r/cows<3moo", ""),
        e(
            "accounts.google.com",
            "grazing.field@gmail.example",
            "Google",
            "Gr4zing!Field",
            "",
        ),
        e(
            "portal.uni.example.de",
            "s1234567@uni.example.de",
            "University Portal",
            "semester_Kuh_WS26",
            "",
        ),
        e(
            "a-very-long-subdomain.for-layout-testing.example.com",
            "a.very.long.username.for.layout.testing@example.com",
            "Very Long Name For Testing",
            "xK9#mP2$vL7@qR4!nB8&wT5^zF3*hJ6",
            "",
        ),
    ]
}

fn copy_to_clipboard(_text: &str) {
    //TODO;
}

#[component]
pub fn Home(on_logout: EventHandler<()>) -> Element {
    let mut entries = use_signal(mock_entries);
    let mut search = use_signal(String::new);
    let mut selected = use_signal(|| 0usize);
    let mut show_password = use_signal(|| false);
    let mut editing = use_signal(|| None::<usize>);

    let query = search().to_lowercase();
    let filtered: Vec<(usize, Entry)> = entries()
        .into_iter()
        .enumerate()
        .filter(|(_, e)| {
            query.is_empty()
                || e.get_url().to_lowercase().contains(&query)
                || e.get_name().to_lowercase().contains(&query)
                || e.get_username().to_lowercase().contains(&query)
        })
        .collect();

    let current = entries().get(selected()).cloned();

    //TODO: make reusable for add-function
    if let Some(idx) = editing() {
        if let Some(entry) = entries().get(idx).cloned() {
            return rsx! {
                EditAdd {
                    entry,
                    on_save: move |updated: Entry| {
                        //TODO: actually save in vault
                        entries.write()[idx] = updated;
                        editing.set(None);
                    },
                    on_cancel: move |_| editing.set(None),
                }
            };
        }
    }

    rsx! {
        div { class: "h-screen bg-white dark:bg-[#242424] text-black dark:text-white flex gap-4 p-4",
            //left: search & entry list
            div { class: "w-64 shrink-0 flex flex-col gap-3",
                aside { class: "flex-1 min-h-0 flex flex-col gap-3 border border-black dark:border-white rounded-xl p-3",                    //search & add-button
                    div { class: "flex items-stretch gap-3",
                        Input {
                            input_type: "search",
                            placeholder: "🔍︎ Search",
                            value: "{search}",
                            oninput: move |e: FormEvent| search.set(e.value()),
                        }
                        button {
                            class: "px-3 flex items-center justify-center bg-[#F7A8B8] rounded hover:bg-[#FA8DAD] text-black cursor-pointer",
                            onclick: move |_| editing.set(Some(selected())),
                            "✚"
                        }
                    }

                    //entry list
                    div { class: "min-h-0 flex flex-col gap-2 overflow-y-auto",
                        for (idx, entry) in filtered {
                            button {
                                key: "{idx}",
                                class: if idx == selected() {
                                    "text-left px-3 py-2 border border-[#FA8DAD] rounded-lg cursor-pointer"
                                } else {
                                    "text-left px-3 py-2 border border-black dark:border-white rounded-lg hover:border-[#FA8DAD] cursor-pointer"
                                },
                                onclick: move |_| {
                                    selected.set(idx);
                                    show_password.set(false);
                                },
                                div { class: "font-semibold truncate", "{entry.get_name()}" }
                                div { class: "text-sm opacity-70 truncate", "{entry.get_username()}" }
                            }
                        }
                    }
                }
                //Logout button
                button {
                    class: "w-full py-2 bg-[#F7A8B8] hover:bg-[#FA8DAD] text-black rounded-xl cursor-pointer",
                    onclick: move |_| on_logout.call(()),
                    "Logout"
                }
            }

            //right: detail view
            main { class: "flex-1 flex flex-col gap-5",
                if let Some(entry) = current {
                    //header: logo & name & website
                    div { class: "flex items-center gap-5",
                        //TODO: logo
                        div { class: "w-20 h-20 border-2 border-black dark:border-white rounded-xl flex items-center justify-center",
                            "logo"
                        }
                        div {
                            h1 { class: "text-2xl font-bold", "{entry.get_name()}" }
                            h2 { class: "text-xl font-semibold", "{entry.get_url()}" }
                        }

                        //edit button
                        Button {
                            class: "ml-auto self-start",
                            onclick: move |_| editing.set(Some(selected())),
                            "edit"
                        }
                    }

                    //username
                    div { class: "flex items-center gap-3",
                        div { class: "flex-1 px-3 py-2 border-b border-black dark:border-white", "{entry.get_username()}" }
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
                        div { class: "flex-1 px-3 py-2 border-b border-black dark:border-white",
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
                        div { class: "min-h-24 px-3 py-2 border border-black dark:border-white rounded-xl whitespace-pre-wrap",
                            "{entry.get_notes()}"
                        }
                    }
                } else {
                    div { class: "opacity-70", "No entry selected" }
                }
            }
        }
    }
}
