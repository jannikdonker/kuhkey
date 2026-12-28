use crate::shared::{BackIcon, IconButton, LockIcon, Select, SelectOption, Toggle};
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    Light,
    Dark,
    Auto,
}

static THEME: GlobalSignal<Theme> = Signal::global(|| Theme::Auto);

fn set_theme(theme: Theme) {
    *THEME.write() = theme;
    document::eval(match theme {
        Theme::Light => r#"document.documentElement.dataset.theme = "light";"#,
        Theme::Dark => r#"document.documentElement.dataset.theme = "dark";"#,
        Theme::Auto => "delete document.documentElement.dataset.theme;",
    });
}

fn option(label: &str) -> SelectOption {
    SelectOption {
        label: label.into(),
        value: label.into(),
    }
}

#[component]
fn Card(title: String, children: Element) -> Element {
    rsx! {
        section { class: "rounded-[14px] border border-neutral-300 bg-brand-white px-5 pt-4 pb-2",
            h2 { class: "text-[11px] font-semibold uppercase tracking-[0.06em] text-neutral-600 mb-1",
                "{title}"
            }
            div { class: "divide-y divide-neutral-300", {children} }
        }
    }
}

#[component]
fn Row(title: String, #[props(default)] subtitle: String, children: Element) -> Element {
    rsx! {
        div { class: "flex items-center gap-3 py-2.5",
            div { class: "flex-1 min-w-0",
                div { class: "text-sm font-medium", "{title}" }
                if !subtitle.is_empty() {
                    div { class: "text-xs text-muted", "{subtitle}" }
                }
            }
            {children}
        }
    }
}

//TODO: functionality
#[component]
pub fn Settings(on_back: EventHandler<()>, vault_name: String, entry_count: usize) -> Element {
    let version = env!("CARGO_PKG_VERSION");
    rsx! {
        div { class: "light-only min-h-screen flex flex-col bg-neutral-100 text-brand-ink",
            div { class: "flex h-14 shrink-0 items-center gap-2 px-4",
                IconButton { title: "Back", onclick: move |_| on_back.call(()), BackIcon {} }
                h1 { class: "text-xl font-bold", "Settings" }
                div { class: "flex-1" }
                span { class: "text-xs text-muted", "KuhKey {version}" }
            }

                div { class: "grid grid-cols-1 sm:grid-cols-2 gap-4 items-start px-4 pb-4",                Card { title: "Security",
                    Row { title: "Auto-lock", subtitle: "After inactivity",
                        div { class: "w-28",
                            Select { value: "15 min", options: vec![option("5 min"), option("15 min"), option("30 min")], onchange: move |_| {} }
                        }
                    }
                    Row { title: "Clear clipboard", subtitle: "After copying a password",
                        div { class: "w-28",
                            Select { value: "30 sec", options: vec![option("30 sec"), option("60 sec")], onchange: move |_| {} }
                        }
                    }
                    div { class: "py-2.5",
                        Toggle { text: "Lock on browser close", value: true, on_change: move |_| {} }
                    }
                    div { class: "py-2.5",
                        Toggle { text: "Reveal on hover", value: true, on_change: move |_| {} }
                    }
                }
                div { class: "flex flex-col gap-4",
                    Card { title: "Appearance",
                        Row { title: "Theme",
                            div { class: "flex rounded-xl border border-neutral-300 bg-neutral-100 p-1",
                                for (theme, name) in [(Theme::Light, "Light"), (Theme::Dark, "Dark"), (Theme::Auto, "Auto")] {
                                    button {
                                        key: "{name}",
                                        r#type: "button",
                                        class: if THEME() == theme {
                                            "px-3.5 py-1 rounded-lg bg-brand-white shadow-sm text-[13px] font-semibold cursor-pointer"
                                        } else {
                                            "px-3.5 py-1 rounded-lg text-[13px] text-muted hover:text-brand-ink cursor-pointer"
                                        },
                                        onclick: move |_| set_theme(theme),
                                        "{name}"
                                    }
                                }
                            }
                        }
                        div { class: "py-2.5",
                            Toggle { text: "Autofill suggestions", value: true, on_change: move |_| {} }
                        }
                    }
                    Card { title: "Vault · {vault_name}",
                        Row { title: "{entry_count} entries", subtitle: "Modified today",
                            button {
                                class: "flex h-[38px] items-center px-3.5 rounded-xl border border-neutral-500 bg-brand-white hover:bg-neutral-100 text-[13px] font-semibold cursor-pointer",
                                onclick: move |_| {},
                                "Export"
                            }
                        }
                        button {
                            class: "flex w-full items-center gap-2 py-3 text-sm font-semibold hover:text-brand-udder-pink-hover cursor-pointer",
                            onclick: move |_| {},
                            LockIcon {}
                            "Change master password"
                        }
                    }
                }
            }
        }
    }
}
