use dioxus::prelude::*;

// one entry in the dropdown: label is shown, value is what onchange gives back
#[derive(Clone, PartialEq)]
pub struct SelectOption {
    pub label: String, // e.g. vault name
    pub value: String, // e.g. vault uuid
}

// dropdown menu
#[component]
pub fn Select(
    value: String,
    options: Vec<SelectOption>,
    onchange: EventHandler<FormEvent>,
    #[props(default, into)] placeholder: String,
) -> Element {
    rsx! {
        select {
            class: "h-10 w-full border border-neutral-500 bg-neutral-100 px-3 rounded-xl text-brand-ink text-sm font-medium leading-[normal] outline-none focus:border-brand-udder-pink-hover cursor-pointer",
            value: "{value}",
            onchange: move |e| onchange.call(e),
            option { value: "", hidden: true, selected: value.is_empty(), "{placeholder}" }
            for option in options {
                option { value: "{option.value}", selected: option.value == value, "{option.label}" }
            }
        }
    }
}
