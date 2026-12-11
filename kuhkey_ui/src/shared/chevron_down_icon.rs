use dioxus::prelude::*;

// arrow down ICON
#[component]
pub fn ChevronDownIcon() -> Element {
    rsx! {
        svg {
            width: "16",
            height: "16",
            view_box: "0 0 16 16",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.33333",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M4 6L8 10L12 6" }
        }
    }
}
