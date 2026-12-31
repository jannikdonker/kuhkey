use crate::shared::{ChevronDownIcon, ExternalLinkIcon, LockIcon, PlusIcon};
use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
pub struct VaultOption {
    pub label: String, // vault name
    pub value: String, // vault uuid
    pub entries: u32,
}

fn entries_text(entries: u32, unlocked: bool) -> String {
    let word = if entries == 1 { "entry" } else { "entries" };
    let state = if unlocked { " · unlocked" } else { "" };
    format!("{entries} {word}{state}")
}

// one row in the menu
const ITEM: &str = "flex w-full items-center gap-2.5 px-2.5 rounded-[10px] text-[13px] text-card-fg text-left cursor-pointer outline-none hover:bg-accent-faint focus-visible:bg-accent-faint";

#[component]
pub fn VaultSelect(
    value: String,                  // uuid
    vaults: Vec<VaultOption>,       // label + entry count
    onchange: EventHandler<String>, // gives back the uuid
    on_create: EventHandler<()>,
    on_open_file: EventHandler<()>,
    #[props(default, into)] placeholder: String,
    #[props(default)] unlocked: bool,
) -> Element {
    let mut open = use_signal(|| false);

    // name of the selected vault
    let mut shown = placeholder;
    for vault in &vaults {
        if vault.value == value {
            shown = vault.label.clone();
        }
    }

    // open: thicker pink border, chevron points up
    let border = if open() {
        "border-2 border-focus"
    } else {
        "border border-neutral-500"
    };
    let chevron = if open() { "flex rotate-180" } else { "flex" };

    rsx! {
        div {
            class: "relative w-full",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    open.set(false);
                }
            },

            //field
            button {
                class: "flex h-10 w-full items-center gap-2 {border} bg-surface px-3 rounded-xl text-card-fg text-sm font-medium text-left cursor-pointer outline-none",
                r#type: "button", // so it doesnt submit the form
                onclick: move |_| open.toggle(),
                if unlocked {
                    span { class: "size-2 shrink-0 rounded-full bg-success" }
                }
                span { class: "flex-1 min-w-0 truncate", "{shown}" }
                span { class: chevron,
                    ChevronDownIcon { stroke_width: "1.75" }
                }
            }

            if open() {
                // click anywhere outside closes the menu
                div {
                    class: "fixed inset-0 z-10",
                    onclick: move |_| open.set(false),
                }

                //menu
                div { class: "absolute left-0 top-full z-20 mt-1.5 flex w-full flex-col gap-0.5 overflow-hidden bg-card border border-menu-line p-1.5 rounded-[14px] shadow-menu",
                    for vault in vaults {
                        button {
                            class: "{ITEM} py-[7px] font-semibold",
                            r#type: "button",
                            onclick: move |_| {
                                open.set(false);
                                onchange.call(vault.value.clone());
                            },
                            if unlocked && vault.value == value {
                                span { class: "flex size-4 shrink-0 items-center justify-center",
                                    span { class: "size-2 rounded-full bg-success" }
                                }
                            } else {
                                span { class: "flex shrink-0 text-muted", LockIcon {} }
                            }
                            span { class: "flex flex-1 min-w-0 flex-col",
                                span { class: "leading-[normal] truncate", "{vault.label}" }
                                span { class: "text-[11px] leading-[normal] font-normal text-muted truncate",
                                    {entries_text(vault.entries, unlocked && vault.value == value)}
                                }
                            }
                        }
                    }

                    div { class: "h-px w-full shrink-0 bg-menu-line" }

                    button {
                        class: "{ITEM} py-2 font-medium",
                        r#type: "button",
                        onclick: move |_| {
                            open.set(false);
                            on_create.call(());
                        },
                        span { class: "flex shrink-0", PlusIcon {} }
                        "Create new vault"
                    }
                    button {
                        class: "{ITEM} py-2 font-medium",
                        r#type: "button",
                        onclick: move |_| {
                            open.set(false);
                            on_open_file.call(());
                        },
                        span { class: "flex shrink-0", ExternalLinkIcon {} }
                        "Open vault file…"
                    }
                }
            }
        }
    }
}
