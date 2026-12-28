use dioxus::prelude::*;

// on/off switch
#[component]
pub fn Toggle(
    text: String,
    #[props(default)] subtitle: String,
    value: bool,
    on_change: EventHandler<bool>,
) -> Element {
    rsx! {
        label { class: "flex items-center justify-between gap-2 cursor-pointer select-none",
            input {
                class: "peer sr-only",
                r#type: "checkbox",
                checked: value,
                onchange: move |e| on_change.call(e.checked()),
            }
            span { class: "flex min-w-0 flex-col",
                span { class: "text-sm font-medium", "{text}" }
                if !subtitle.is_empty() { span { class: "text-xs text-muted", "{subtitle}" } }
            }
            span { class: "relative h-6 w-11 shrink-0 rounded-full bg-neutral-300 transition-colors peer-checked:bg-brand-udder-pink-hover peer-focus-visible:ring-2 peer-focus-visible:ring-brand-udder-pink
                           after:absolute after:top-0.5 after:left-0.5 after:size-5 after:rounded-full after:bg-brand-white after:shadow after:transition-all peer-checked:after:left-[22px]" }
        }
    }
}
