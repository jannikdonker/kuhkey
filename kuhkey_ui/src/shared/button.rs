use dioxus::prelude::*;

// class = extra classes
#[component]
pub fn Button(
    onclick: EventHandler<MouseEvent>,
    #[props(default, into)] class: String,
    children: Element,
) -> Element {
    rsx! {
        button {
            class: "px-2 py-1 border border-line rounded hover:border-brand-udder-pink-hover cursor-pointer {class}",
            onclick: move |e| onclick.call(e),
            {children}
        }
    }
}
