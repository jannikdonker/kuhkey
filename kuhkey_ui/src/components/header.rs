use crate::images::{LOGO, WORDMARK};
use crate::shared::{ChevronDownIcon, GeneratorIcon, IconButton, LockIcon, SettingsIcon};
use dioxus::prelude::*;

// switches light / dark mode
fn toggle_theme() {
    document::eval(
        r#"
        const root = document.documentElement;
        const dark = root.dataset.theme
            ? root.dataset.theme === "dark"
            : matchMedia("(prefers-color-scheme: dark)").matches;
        root.dataset.theme = dark ? "light" : "dark";
        "#,
    );
}

// top bar when a vault is unlocked
#[component]
pub fn Header(vault: String, on_lock: EventHandler<()>, on_generator: EventHandler<()>) -> Element {
    rsx! {
        header { class: "flex h-14 shrink-0 items-center gap-2 border-b border-neutral-300 bg-brand-white pl-4 pr-3",
            //logo & name
            div { class: "flex items-center gap-2",
                img { src: LOGO, class: "size-7", alt: "" }
                img { src: WORDMARK, class: "h-5", alt: "KuhKey" }
            }

            //pushes the rest to the right
            div { class: "flex-1" }

            //vault chip, TODO: open the vault switcher
            button {
                class: "flex h-8 shrink-0 items-center gap-1.5 rounded-[10px] bg-neutral-100 pl-2.5 pr-2 cursor-pointer",
                r#type: "button",
                //green dot = unlocked
                svg {
                    width: "8",
                    height: "8",
                    view_box: "0 0 8 8",
                    circle {
                        cx: "4",
                        cy: "4",
                        r: "4",
                        fill: "#1F7A4D",
                    }
                }
                span { class: "text-[13px] font-semibold", "{vault}" }
                span { class: "text-neutral-600", ChevronDownIcon {} }
            }

            //open the generator
            IconButton { title: "Generator", onclick: move |_| on_generator.call(()), GeneratorIcon {} }

            //for now the settings button switches light / dark mode
            IconButton { title: "Light / dark mode", onclick: move |_| toggle_theme(), SettingsIcon {} }

            IconButton { title: "Lock", onclick: move |_| on_lock.call(()), LockIcon {} }
        }
    }
}
