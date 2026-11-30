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
            class: "px-2 py-1 border border-black dark:border-white rounded hover:border-[#FA8DAD] cursor-pointer {class}",
            onclick: move |e| onclick.call(e),
            {children}
        }
    }
}
