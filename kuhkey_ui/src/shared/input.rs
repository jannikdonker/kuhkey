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
            class: "flex h-10 items-center gap-2 self-stretch border border-[color:var(--neutral-500,#737373)] [background:var(--neutral-100,#F4F4F4)] px-3 py-0 rounded-xl border-solid text-[#161616] text-sm font-medium leading-[normal]",
            r#type: "{input_type}",
            placeholder: "{placeholder}",
            value: "{value}",
            oninput: move |e| oninput.call(e),
        }
    }
}
