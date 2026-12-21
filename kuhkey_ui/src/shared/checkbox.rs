use dioxus::prelude::*;

// checkbox with a text next to it
#[component]
pub fn Checkbox(text: String, value: bool, on_change: EventHandler<bool>) -> Element {
    rsx! {
        label { class: "flex items-center gap-2 cursor-pointer",
            input {
                class: "accent-brand-udder-pink-hover",
                r#type: "checkbox",
                checked: value,
                onchange: move |e| on_change.call(e.checked()),
            }
            "{text}"
        }
    }
}
