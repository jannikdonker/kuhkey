use dioxus::prelude::*;

// label aboce a field
#[component]
pub fn FieldLable(text: String) -> Element {
    rsx! {
        label { class: "text-[11px] font-semibold uppercase tracking-[0.06em] text-neutral-600", "{text}" }
    }
}
