use dioxus::prelude::*;

// text input
#[component]
pub fn Input(
    value: String,
    oninput: EventHandler<FormEvent>,
    #[props(default, into)] placeholder: String,
    #[props(default = "text".to_string(), into)] input_type: String,
) -> Element {
    rsx! {
        input {
            class: "flex h-10 items-center gap-2 self-stretch border border-neutral-500 bg-neutral-100 px-3 py-0 rounded-xl text-brand-ink text-sm font-medium leading-[normal]",
            r#type: "{input_type}",
            placeholder: "{placeholder}",
            value: "{value}",
            oninput: move |e| oninput.call(e),
        }
    }
}
